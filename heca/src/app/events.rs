//! Window event dispatch helpers.
//!
//! This module keeps per-event routing out of `main.rs` while preserving the
//! existing winit-driven behavior.

use crate::actions::ActionRegistry;
use crate::app::input::{KeyInputContext, handle_keyboard_input};
use crate::app::interaction::{InteractionIntent, InteractionSource, dispatch_action};
use crate::app::keyboard::{build_event_combo, is_prefix_match};
use crate::app::mutations::{MutationKind, after_mutation_change};
use crate::app::render::{render_frame, update_session_viewport};
use crate::app::terminal_host::notify_window_focus_changed;
use crate::app::terminal_metrics::refresh_terminal_cell_size;
use crate::app_state::AppState;
use crate::input::{FontZoomStep, WmAction};
use crate::keymap::Keymaps;
use crate::mouse;
use heca_core::layout::Point;
use heca_grid_ui::{Event, Handled, PointerButton, RawPointer, RawPointerKind};
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
/// **Which window an event is for** — given when the window is built, before the system window
/// exists, so everything the window installs can say where its events go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct WindowKey(u64);

impl WindowKey {
    /// A key no window has had in this run.
    pub(crate) fn next() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// **What the event loop is told** — one window's [`AppEvent`], or something for the program as a
/// whole (another window).
#[derive(Clone, Debug)]
pub enum LoopEvent {
    /// For one window.
    Window { window: WindowKey, event: AppEvent },
    /// Open another window on the same server, on `session` (or the most recent running one).
    NewWindow { session: Option<String> },
}

/// The event loop has ended: the program is closing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopEnded;

/// **Where one window's events go** — the event loop's proxy, with the window named, so a timer, a
/// terminal's reader thread or a widget's emitter in window two reaches window two. Cloned freely
/// and safe to send to a background thread, like the proxy it wraps.
#[derive(Clone)]
pub struct WindowProxy {
    proxy: winit::event_loop::EventLoopProxy<LoopEvent>,
    window: WindowKey,
}

impl WindowProxy {
    pub(crate) fn new(
        proxy: winit::event_loop::EventLoopProxy<LoopEvent>,
        window: WindowKey,
    ) -> Self {
        Self { proxy, window }
    }

    /// Send `event` to this window. An error only once the event loop has ended — the program is
    /// closing, and there is nobody left to tell.
    pub fn send_event(&self, event: AppEvent) -> Result<(), LoopEnded> {
        self.proxy
            .send_event(LoopEvent::Window {
                window: self.window,
                event,
            })
            .map_err(|_| LoopEnded)
    }

    /// Ask the program for another window on `session` (or the most recent running one).
    pub(crate) fn new_window(&self, session: Option<String>) {
        let _ = self.proxy.send_event(LoopEvent::NewWindow { session });
    }
}

#[derive(Clone, Debug)]
pub enum AppEvent {
    CloseWindow,
    BackendWake,
    RequestRedraw,
    ChromeIntent {
        source: InteractionSource,
        intent: InteractionIntent,
    },
    /// Posted by `Notification::send` through the host-installed sink (`notification::install_notification_sink`,
    /// wired at startup) — the one door a producer or plugin author raises a notification
    /// through. Handled by reading `Instant::now()` here (the host's clock, never the caller's)
    /// and calling the crate-private `NotificationRuntime::push`.
    RaiseNotification {
        draft: crate::notification::NotificationDraft,
    },
    /// **A terminal said something about its input** — where the pointer was in its grid, what it
    /// did. Sent by the terminal through the seam its owner gave it, and answered by the one handler
    /// that holds the policy needing state (`terminal_host::on_terminal_input`). Not an action: a
    /// wheel turn is not something a user means to do.
    TerminalInput {
        terminal: crate::chrome::panes::terminal::TerminalId,
        input: crate::chrome::panes::terminal::TerminalInput,
    },
}

pub(crate) fn handle_window_event(
    registry: &ActionRegistry,
    keymaps: &Keymaps,
    state: &mut AppState,
    event: WindowEvent,
) {
    match event {
        // Closing a window closes that window; the program ends with its last one.
        WindowEvent::CloseRequested => {
            let _ = state.event_proxy.send_event(AppEvent::CloseWindow);
        }
        WindowEvent::Resized(phys) if phys.width > 0 && phys.height > 0 => {
            state.surface_config.width = phys.width;
            state.surface_config.height = phys.height;
            state
                .surface
                .configure(&state.device, &state.surface_config);
            let log_w = phys.width as f32 / state.scale_factor as f32;
            let log_h = phys.height as f32 / state.scale_factor as f32;
            state.text_renderer.set_target_size(phys.width, phys.height);
            state.grid_renderer.set_target_size(phys.width, phys.height);
            state
                .primitive_renderer
                .set_screen_size(&state.queue, log_w, log_h);
            state
                .text_renderer
                .set_screen_size(&state.queue, log_w, log_h);
            state
                .grid_renderer
                .set_screen_size(&state.queue, log_w, log_h);
            state
                .compositor
                .resize(&state.device, phys.width, phys.height);
            state.blur.resize(&state.device, phys.width, phys.height);
            state
                .background
                .resize(&state.device, phys.width, phys.height);
            update_session_viewport(state);
            after_mutation_change(state, MutationKind::Config);
        }
        // Drawing waits for a surface the system does not give a hidden window; what changed while
        // hidden is drawn in one frame when it shows again.
        WindowEvent::Occluded(occluded) => {
            state.window_occluded = occluded;
            if occluded {
                state.text_renderer.suspend();
                state.gpu_retirement.request();
            } else {
                // A new occlusion must serve its first terminal read immediately.
                state.hidden_read_at = None;
                state.mark_full_redraw();
                state.window.request_redraw();
            }
        }
        // Not drawn while hidden. Nothing asks for a frame while hidden (`about_to_wait`), so this is
        // a request that was already on its way: keep what it wanted for when the window shows.
        WindowEvent::RedrawRequested if state.window_occluded => {
            state.frame_asked = false;
            state.needs_redraw = true;
        }
        WindowEvent::RedrawRequested => {
            // The frame reads what the terminals hold now: output from here on wakes the next one.
            state.frame_asked = false;
            state.wake_latch.reset();
            // Something marked the window (a resize, a theme, a key): it may have changed anything,
            // so the whole window is repainted. A frame asked only by terminal output, an animation
            // or a widget repaints what changed.
            if state.needs_redraw {
                state.repaint.whole();
            }
            state.needs_redraw = true;
            state.frame_times.start();
            // This frame paints every widget, which books its next deadline: the one it reached is
            // served.
            state.widget_frame_due = crate::app::lifecycle::served_by_frame(
                state.widget_frame_due,
                std::time::Instant::now(),
            );
            render_frame(state);
            let passes = state.grid_renderer.passes() + state.text_renderer.passes();
            state.frame_times.finish(passes);
        }
        // **A file dropped on the window goes to what it was dropped on** — a terminal pastes its
        // path. winit says which file (one event per file) but not where, so the system is asked
        // where the pointer is (`drop_point`); the library then delivers it like a click.
        WindowEvent::DroppedFile(path) => {
            match crate::app::drop_point::pointer_in_window(&state.window, state.scale_factor) {
                Some((x, y)) => {
                    let pos = Point::new(f64::from(x), f64::from(y));
                    crate::chrome::deliver(
                        state,
                        &heca_grid_ui::Event::FilesDropped {
                            paths: vec![path],
                            pos,
                        },
                    );
                    state.mark_full_redraw();
                }
                None => eprintln!(
                    "[heca] a file was dropped, but the system did not say where: {}",
                    path.display()
                ),
            }
        }
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            state.scale_factor = scale_factor;
            state.text_renderer.set_scale_factor(scale_factor);
            state.grid_renderer.set_scale_factor(scale_factor);
            state.terminal_layers.clear();
            refresh_terminal_cell_size(state);
            state.mark_full_redraw();
        }
        WindowEvent::Focused(focused) => {
            state.window_focused = focused;
            if focused {
                state.window.request_user_attention(None);
            }
            notify_window_focus_changed(state, focused);
            state.mark_full_redraw();
        }
        WindowEvent::KeyboardInput { event, .. } => {
            // **A release is half a keystroke, and it is delivered.** Returning here meant
            // `Event::Key { pressed: false }` never existed in this app, so
            // `EventExt::on_key_up` was a builder nothing could ever fire — the exposé's
            // delete keys did nothing while a headless test that dispatched both halves passed
            // The same shape as the right-click that never opened a menu because the funnel
            // delivered only presses.
            //
            // Only the key itself goes down this path — no text, no resolved intents — which is
            // `Keymap::deliver_release`'s whole contract; and none of the keymap machinery below
            // runs, because a release resolves to no action and an in-flight prefix sequence is
            // driven by presses.
            if event.state != ElementState::Pressed {
                if layer_holds_keyboard(state) {
                    let key_text = event.logical_key.to_text().unwrap_or("").to_string();
                    let combo = build_event_combo(
                        &event.logical_key,
                        &event.physical_key,
                        &key_text,
                        state.modifiers,
                    );
                    if let Some((key, _)) = crate::app::registry::combo_to_grid(&combo) {
                        let handled = state.widget_keymap.deliver_release(key, |ev| {
                            heca_grid_ui::dispatch(&mut state.window_root, ev)
                        });
                        if matches!(handled, Handled::Yes) {
                            state.mark_full_redraw();
                        }
                    }
                }
                return;
            }
            // **No frame for the key itself yet** — where it goes decides. Every branch below that
            // acts on the window asks for one; a key that only goes to the terminal's program asks
            // for none, because the program's answer arrives as output with a frame of its own.

            let is_shift = state.modifiers.shift_key();
            let log_key = &event.logical_key;
            let key_text = log_key.to_text().unwrap_or("").to_string();
            let event_combo = build_event_combo(
                &event.logical_key,
                &event.physical_key,
                &key_text,
                state.modifiers,
            );
            let is_prefix = is_prefix_match(&event_combo, &state.prefix.combo, log_key, &key_text);

            // A layer in front owns the keyboard — EXCEPT the universal hint picker, which must
            // still reach its buttons (they are collected as hint targets out of the laid-out
            // tree). So the prefix trigger and any in-flight prefix / hint-pick sequence fall
            // through to the keymap machinery below; every other key goes to the tree, which
            // delivers it to whatever holds focus inside that layer and bubbles it back up (a
            // `Dialog` self-handles focus/activation/dismiss, and tracks its own modifier state
            // from the broadcast `ModifiersChanged`).
            let picker_seq = is_prefix
                || matches!(
                    state.input_mode,
                    crate::app_state::InputMode::Prefix
                        | crate::app_state::InputMode::HintPick { .. }
                );
            // Whether the tree has already been offered this key (the layer branch below does it), so
            // the key rules do not offer it a second time.
            let mut offered_to_tree = false;
            if !picker_seq && layer_holds_keyboard(state) {
                // Overlay key resolution via the single host-owned widget keymap
                // (`widget-keys-config`). `Keymap::dispatch` delivers the raw key to the overlay
                // **field-first** (so an `Input`'s typing / caret and a menu's quick-pick letters
                // win), then the semantic `WidgetIntent`(s) the chord resolves to — a `Dialog`
                // takes `Item*`/`Activate`/`Dismiss`, a menu/`Select` takes `Menu*`, a focused
                // field takes `Edit*` (forwarded field-first by the overlay). One dispatch, one map.
                // Use the already-normalized `event_combo` (which carries the macOS
                // physical-key fallback for `Ctrl+letter`, unlike the raw logical key) so vim
                // `Ctrl+h/j/k/l` resolve to the right chord.
                if let Some(handled) = crate::app::tree_keys::deliver_press_to_tree(
                    state,
                    &keymaps.flat,
                    &event_combo,
                    &key_text,
                ) {
                    // **One call: the surface does not write the order.** Committed text, then the
                    // key, then the intents it resolves to — all inside `deliver_press`, so this
                    // surface and every other one feed a widget identically. Writing the sequence
                    // here is how the showcase came to have no `TextInput` step at all while the
                    // same `CommandPalette` typed fine in this app.
                    // **A key the overlay ignored is not consumed by the overlay.** Returning
                    // regardless swallowed every binding an open surface had no use for — which is
                    // why `q`, catalogued and bound to `close_overlay` alongside `Escape`, did
                    // nothing while the map was up: `Escape` resolves to the `dismiss` widget
                    // intent and was handled here, `q` resolves to nothing and died here.
                    offered_to_tree = true;
                    if matches!(handled, Handled::Yes) {
                        state.mark_full_redraw();
                        return;
                    }
                } else {
                    state.mark_full_redraw();
                    return;
                }
            }

            let went = handle_keyboard_input(
                registry,
                keymaps,
                state,
                KeyInputContext {
                    logical_key: &event.logical_key,
                    physical_key: &event.physical_key,
                    key_text: &key_text,
                    event_combo: &event_combo,
                    is_prefix,
                    is_shift,
                    offered_to_tree,
                },
            );
            if went == crate::app::input::KeyWent::Elsewhere {
                state.mark_full_redraw();
            }
        }
        WindowEvent::ModifiersChanged(new_mods) => {
            state.modifiers = new_mods.state();
            // Announce it to the whole tree so a self-contained widget (a `Dialog`) can do
            // Shift+Tab / Ctrl+h-l itself — its `Event::Key` carries no modifiers.
            //
            // No gate and no target: a modifier change is an announcement, and the framework
            // broadcasts it. Picking the front-most modal out of the registry and delivering only
            // there meant every other surface — a dock, a menu, a plugin's panel — tracked
            // modifiers only when it happened to be the thing in front.
            //
            // ⚠️ **Told before anyone is asked.** The framework records what is held from this
            // announcement, and everything that reads it afterwards (the cursor below, a drag's
            // move-versus-swap outline) must see the new answer, not the one before the change.
            let mods = grid_modifiers(state.modifiers);
            let _ = heca_grid_ui::dispatch(&mut state.window_root, &Event::ModifiersChanged(mods));
            // Refresh the cursor affordance: pressing/releasing Cmd over a link
            // toggles the pointer cue even without pointer movement.
            mouse::update_cursor(state, state.mouse.pos);
            state.mark_full_redraw();
        }
        WindowEvent::CursorMoved { position, .. } => {
            let pos = (
                position.x as f32 / state.scale_factor as f32,
                position.y as f32 / state.scale_factor as f32,
            );
            state.mouse.pos = pos;
            // **One event for this device event**, built once and handed to each tree that gets it.
            let moved = raw_pointer(state, RawPointerKind::Moved, PointerButton::Left);
            // A surface above the page gets the move first — hover on a dialog's buttons and menu
            // rows, and a thumb drag inside its body. It declines a move that misses it (a
            // notification card), and the page's own hover work below then runs as usual.
            if crate::chrome::dispatch_surface_pointer(state, &moved) {
                return;
            }
            if let Some(action) = mouse::on_cursor_moved(state, pos) {
                let _ = dispatch_action(state, registry, InteractionSource::MouseContent, &action);
            }
            // Feed the move into the retained chrome tree so sidebar hover affordances
            // (MarkerGroup grip "grab" cue, Row hover) light up — the app otherwise
            // only sends presses.
            //
            // ⚠️ **A drag is NOT a reason to withhold this.** The move is what *drives* a drag in
            // flight: the framework reads the cursor position for the picture that follows it, runs
            // `DragEnter`/`DragOver` to mark the target and pick before/after/onto, and re-reads the
            // modifiers that decide move versus swap. Hold the move back and the gesture freezes
            // where it started — the one move that crosses the threshold gets through, and nothing
            // after it does. Hover is no reason either: the framework lights nothing under a drag
            // (guard `a_drag_in_flight_clears_hover`).
            crate::chrome::deliver(state, &moved);
            // Cursor affordance: Grab over a draggable, Grabbing while dragging.
            mouse::update_cursor(state, pos);
            state.mark_full_redraw();
        }
        // The pointer left the window: nothing may stay lit behind it. Without this a hover — or
        // a gesture the release never came back for — survives the cursor going somewhere else
        // entirely, which reads as a UI frozen mid-interaction.
        WindowEvent::CursorLeft { .. } => {
            // **A drag a widget holds survives leaving the window**: the system keeps sending its
            // moves and its release from outside, so a selection dragged below the window keeps
            // scrolling. Only a pointer nothing holds is cancelled.
            if heca_grid_ui::pointer_held(&state.window_root) {
                return;
            }
            // One walk is enough: `cancel_every_tree` already feeds the whole window tree,
            // and every surface is a node in it. This used to deliver the cancel to the front-most
            // modal first and then again with the tree, which is one event arriving twice.
            let ev = raw_pointer(state, RawPointerKind::Cancelled, PointerButton::Left);
            crate::chrome::cancel_every_tree(state, &ev);
            state.mark_full_redraw();
        }
        WindowEvent::MouseInput {
            state: button_state,
            button,
            ..
        } => {
            // A surface above the page gets the button first. A blocking one swallows it: a press
            // on a button (its `on_click` emits `SubmitOverlay`) or on the scrim
            // (`Dialog::on_dismiss` emits `CloseOverlay`) resolves it, and anything else is
            // consumed so clicks don't leak to the page. A surface that only wants what lands on
            // it — a notification card's × — declines the rest, and the page's own press pipeline
            // below runs untouched.
            // The **release** goes in too — this branch used to forward the press alone, which is
            // what left a body's scrollbar thumb stuck to the cursor: the widget was still waiting
            // for the end of a gesture the host had decided not to deliver.
            // **One event for this device event.** Built here and handed to every tree below and
            // to `mouse::on_mouse_input`, rather than each of them rebuilding one from the winit
            // pair — which is how the same press reached the chrome tree twice.
            let kind = match button_state {
                ElementState::Pressed => RawPointerKind::Pressed,
                ElementState::Released => RawPointerKind::Released,
            };
            let ev = raw_pointer(state, kind, grid_button(button));
            if crate::chrome::dispatch_surface_pointer(state, &ev) {
                return;
            }
            if button == winit::event::MouseButton::Left && button_state == ElementState::Released {
                // Every retained tree that could have started a gesture gets the release, whether
                // or not the cursor is still over it — that is what ends a scrollbar drag. The
                // chrome tree is unconditional: it consumes nothing it did not start, and gating a
                // release on position is precisely how a thumb ends up welded to the cursor.
                if crate::chrome::deliver(state, &ev) {
                    mouse::update_cursor(state, state.mouse.pos);
                    state.mark_full_redraw();
                    return;
                }
            }
            if let Some((action, source)) = mouse::on_mouse_input(state, &ev) {
                let _ = dispatch_action(state, registry, source, &action);
            }
            // A host selection drag ends where the button does, wherever the pointer is.
            if button == winit::event::MouseButton::Left && button_state == ElementState::Released {
                crate::app::terminal_host::on_left_release(state, registry);
            }
            // Snap the cursor on press/release (drag start → Grabbing, drop → Grab/Default)
            // without waiting for the next move.
            mouse::update_cursor(state, state.mouse.pos);
            state.mark_full_redraw();
        }
        WindowEvent::MouseWheel { delta, .. } => {
            // An open modal owns the wheel: its body may be a scroll region, and the page
            // behind must stay still either way.
            let wheel = wheel_event(state, delta);
            if crate::chrome::dispatch_surface_pointer(state, &wheel) {
                return;
            }
            // The trees next. A hovered scroll region in the sidebar takes it; over a terminal, the
            // terminal does — it reads the wheel itself and says what it meant (zoom, scrollback,
            // or the program's own) to the one handler that knows the policy.
            if crate::chrome::deliver(state, &wheel) {
                state.mark_full_redraw();
                return;
            }
            // Nothing took it. Ctrl/Meta+wheel off any terminal still zooms the whole app.
            handle_wheel_font_zoom(state, registry, delta);
            state.mark_full_redraw();
        }
        _ => {}
    }
}

/// Is a **layer** the surface in front of the keyboard?
///
/// The one question the key path needs before it hands a raw key to the tree, and it is asked of
/// the same rule everything else asks — [`focused_surface`](crate::app::input::focused_surface),
/// which AGENTS.md § Keybinding Style states as *a key acts on the surface in front of you*.
///
/// **A dock is deliberately not included.** A focused container answers keys through the actions it
/// declared: the key resolves in its own `[[keys.surface]]` map and arrives
/// as the intent it meant. Offering it the raw key here as well would be a second door onto one
/// input, and the two cannot stay identical — the thing ⭐⭐ RULE ZERO forbids.
///
/// This replaces `top_modal(state).is_some()`. The difference is not the answer
/// but *what is asked*: the old form went on to name a node for the key to be delivered into, and
/// a host that names the target is a second opinion about what is in front. Now the key goes to
/// the tree and the tree delivers it to whatever holds focus — so a dialog's field, its buttons,
/// and a nested surface above it are reached by the rule that already reaches every other widget.
fn layer_holds_keyboard(state: &AppState) -> bool {
    matches!(
        crate::app::input::focused_surface(state),
        crate::app::input::FocusedSurface::Layer { .. }
    )
}

/// A winit wheel delta as grid-ui's [`Event::Scroll`] — through the library's one conversion
/// ([`RawPointer::with_wheel`](heca_grid_ui::RawPointer::with_wheel)).
///
/// The host only flips the device's sign (positive = content down / right), turns a trackpad's
/// physical pixels into logical ones, and says what a line is: one line of the UI text (the UI font
/// size × the library's line height). `Shift`+wheel scrolls sideways.
///
/// No modifiers attached: the framework fills in what is held down, from the `ModifiersChanged`
/// this same loop broadcasts. Attaching them here is the second source of truth that let a drop
/// disagree with its own outline.
fn wheel_event(state: &AppState, delta: MouseScrollDelta) -> Event {
    let scale = if state.scale_factor > 0.0 {
        state.scale_factor as f32
    } else {
        1.0
    };
    let turn = match delta {
        MouseScrollDelta::LineDelta(x, y) => heca_grid_ui::WheelTurn::Lines(-x, -y),
        MouseScrollDelta::PixelDelta(p) => {
            heca_grid_ui::WheelTurn::Pixels(-(p.x as f32) / scale, -(p.y as f32) / scale)
        }
    };
    let line = state.font_config.size.ui * heca_grid_ui::font::MONO_LINE_RATIO;
    let raw = RawPointer::new(
        RawPointerKind::Wheel,
        Point::new(state.mouse.pos.0 as f64, state.mouse.pos.1 as f64),
    )
    .with_wheel(turn, line, state.modifiers.shift_key());
    Event::Raw(raw)
}

/// **Re-check hover where the pointer last was**, without inventing movement when layers change.
///
/// Only the case that is unambiguous: a surface now covers the point, so every tree behind it is told
/// the pointer is not on it (a tooltip under an overlay goes away). When a surface *closes* nothing is
/// re-lit here — the host does not know whether the pointer is still in the window, and lighting a
/// widget under a pointer that has left is worse than waiting for the next move.
pub(crate) fn recheck_pointer_under_surfaces(state: &mut AppState) {
    let recheck = raw_pointer(state, RawPointerKind::Recheck, PointerButton::Left);
    if crate::chrome::dispatch_surface_pointer(state, &recheck) {
        state.mark_full_redraw();
    }
}

/// A raw pointer event at the current cursor, carrying the button and the live modifiers.
///
/// **One kind of pointer event leaves the host.** What it means — which widget it is for, whether
/// a press and a release were a click, whether the pointer just left something, whether a drag
/// began — is the framework's to work out, once, for every tree heca mounts. The host used to
/// answer some of those itself, per surface, and the answers drifted.
fn raw_pointer(state: &AppState, kind: RawPointerKind, button: PointerButton) -> Event {
    Event::Raw(
        RawPointer::new(
            kind,
            Point::new(state.mouse.pos.0 as f64, state.mouse.pos.1 as f64),
        )
        .with_button(button),
    )
}

/// winit's mouse button as the library's.
///
/// The press that reaches a widget now says **which** button it was, so a widget can own its own
/// right-click instead of the app rebuilding "what did you click" from a position.
fn grid_button(button: winit::event::MouseButton) -> PointerButton {
    match button {
        winit::event::MouseButton::Left => PointerButton::Left,
        winit::event::MouseButton::Right => PointerButton::Right,
        winit::event::MouseButton::Middle => PointerButton::Middle,
        winit::event::MouseButton::Back => PointerButton::Other(3),
        winit::event::MouseButton::Forward => PointerButton::Other(4),
        winit::event::MouseButton::Other(n) => PointerButton::Other(n),
    }
}

/// Handle a `Ctrl`/`Meta`+wheel font-zoom gesture. Returns `true` when the wheel
/// event was consumed as a zoom (so the caller must NOT forward it to terminal
/// scroll). Resolution is pointer-based: over a pane → zoom that pane; over
/// chrome/empty space → app-wide zoom. Scroll up zooms in, down zooms out.
fn handle_wheel_font_zoom(
    state: &mut AppState,
    registry: &ActionRegistry,
    delta: MouseScrollDelta,
) {
    if !state.settings.mouse_wheel_change_font_size {
        return;
    }
    let mods = state.modifiers;
    if !(mods.control_key() || mods.super_key()) {
        return;
    }
    let vertical = match delta {
        MouseScrollDelta::LineDelta(_, y) => y,
        MouseScrollDelta::PixelDelta(p) => p.y as f32,
    };
    if vertical == 0.0 {
        return;
    }
    let step = if vertical > 0.0 {
        FontZoomStep::In
    } else {
        FontZoomStep::Out
    };
    let _ = dispatch_action(
        state,
        registry,
        InteractionSource::MouseContent,
        &WmAction::AppFontZoom { step },
    );
}

/// The grid-ui [`Modifiers`](heca_grid_ui::Modifiers) mirror of the current winit modifier state
/// — broadcast to an open overlay so a self-contained widget (e.g. a modal `Dialog`) can do
/// Shift+Tab / Ctrl+h-l without the host special-casing it.
fn grid_modifiers(m: winit::keyboard::ModifiersState) -> heca_grid_ui::Modifiers {
    heca_grid_ui::Modifiers {
        ctrl: m.control_key(),
        alt: m.alt_key(),
        shift: m.shift_key(),
        meta: m.super_key(),
    }
}
