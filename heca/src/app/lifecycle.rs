//! Application lifecycle tick helpers.
//!
//! This module keeps redraw / animation / backend polling orchestration out of
//! `main.rs`.

use crate::app::mutations::after_config_change;
use crate::app::mutations::close_pane_by_id_anywhere;
use crate::app_state::{AppState, InputMode};
use crate::mouse;
use heca_renderer::text::PageTrim;
use std::time::{Duration, Instant};
use winit::event_loop::{ActiveEventLoop, ControlFlow};

/// How often a frame is drawn while something animates (about 60 a second).
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BackendPollResult {
    pub has_data: bool,
    pub closed_any: bool,
    pub terminal_animating: bool,
}

pub(crate) fn poll_backends(state: &mut AppState) -> BackendPollResult {
    let on_screen = super::frame::OnScreen::of(state).ids(state);
    let poll = state.client.poll_views(&on_screen);
    let result = BackendPollResult {
        has_data: poll.has_data,
        terminal_animating: poll.terminal_animating,
        closed_any: !poll.closing_panes.is_empty(),
    };
    for id in poll.shown_changed {
        state.repaint.terminal(id);
    }
    for text in poll.clipboard_writes {
        crate::handlers::set_system_clipboard(&text);
    }
    for pane_id in poll.closing_panes {
        close_pane_by_id_anywhere(state, pane_id);
    }

    result
}

/// **Everything that wants the loop back at a TIME rather than on an event.**
///
/// Gathered as data so the choice below is a pure function: the app cannot be built in a test (it
/// needs a window), and this is the part worth asserting.
pub(crate) struct WakeRequests {
    /// Something on screen is mid-animation, so the next frame is due at the frame interval.
    pub(crate) animating: bool,
    /// Seconds until a widget wants drawing — a tooltip revealing under a resting pointer, a caret
    /// blinking. `None` when no tree is waiting on the clock.
    pub(crate) widget_in: Option<f32>,
    /// When the next toast auto-dismisses, or `None` when the stack is holding its deadlines.
    pub(crate) toast_expiry: Option<Instant>,
    /// **When prefix mode gives up waiting**, or `None` when nothing is waiting.
    ///
    /// It was checked but never booked, so the mode expired when something else happened to wake
    /// the loop — terminal output, a pointer move — and on a quiet window it outlived its own
    /// deadline. A deadline nobody sleeps until is a deadline that is only approximately kept.
    pub(crate) prefix_expiry: Option<Instant>,
    /// A running program is waiting to become the pane's displayed name.
    pub(crate) pane_name_update: Option<Instant>,
}

/// What the loop should do next: sleep until [`wake_at`](Wake::wake_at), or until an event when it
/// is `None`.
pub(crate) struct Wake {
    pub(crate) wake_at: Option<Instant>,
    /// The widget deadline to remember, because **arriving at it is itself the reason to draw**:
    /// by then the widget no longer reports a pending wake, so every other reason is false and the
    /// loop would wake and go straight back to sleep with the bubble still unshown.
    pub(crate) widget_frame_due: Option<Instant>,
}

/// **The nearest pending deadline wins — that is the whole rule.**
///
/// It used to be an if / else-if chain, and only the winning arm ran, so only the winning arm's
/// deadline was booked: a widget that asked to be woken had its request dropped outright whenever
/// anything was animating, and the toast expiry was outranked by both. Nothing looked wrong,
/// because while something animates the frames arrive anyway — the moment the animation stopped,
/// the deadline was simply gone and the widget waited for the user to nudge something.
///
/// A list has no order to get wrong, and the next subsystem that needs a wake adds a field instead
/// of working out what outranks what. Note the widget's deadline is remembered whatever else wins:
/// waking earlier for another reason is harmless, because the wake is recomputed and re-booked on
/// that frame.
///
/// ⚠️ Every entry must be a deadline something is actually waiting for. An entry that is always
/// `Some` turns an idle window into a poller, which is what the whole design avoids.
pub(crate) fn next_wake(now: Instant, req: WakeRequests) -> Wake {
    let widget_frame_due = req
        .widget_in
        .map(|secs| now + Duration::from_secs_f32(secs.max(0.0)));
    let wake_at = [
        req.animating.then(|| now + FRAME_INTERVAL),
        widget_frame_due,
        req.toast_expiry,
        req.prefix_expiry,
        req.pane_name_update,
    ]
    .into_iter()
    .flatten()
    .min();
    Wake {
        wake_at,
        widget_frame_due,
    }
}

/// **What is left of the widgets' deadline once a frame starts at `frame_started`.** The frame paints
/// every widget, and a widget that keeps time books its next deadline in that paint; a deadline
/// already reached is served by this frame. Kept, it made the loop see it as due again right after
/// the frame and draw a second one — every step of a flash cost two frames.
pub(crate) fn served_by_frame(due: Option<Instant>, frame_started: Instant) -> Option<Instant> {
    due.filter(|due| *due > frame_started)
}

pub(crate) fn about_to_wait(app: &mut crate::HecaApp, event_loop: &ActiveEventLoop) {
    let deadlines = app.window_keys().into_iter().map(|key| {
        if app.activate(key) {
            app.window_about_to_wait()
        } else {
            None
        }
    });
    event_loop.set_control_flow(turn_wake(deadlines));
}

// A deadline that elapsed while serving another window still needs a turn.
// Only requests from this pass count, so a served deadline cannot cause a spin.
fn turn_wake(deadlines: impl IntoIterator<Item = Option<Instant>>) -> ControlFlow {
    deadlines
        .into_iter()
        .flatten()
        .min()
        .map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
}

impl crate::HecaApp {
    /// The end of a turn for the window being handled.
    fn window_about_to_wait(&mut self) -> Option<Instant> {
        let _slow = crate::slow_steps::step("client.about_to_wait");
        self.receive_server();
        // Config reload requested via keybinding — do it before borrowing state.
        let reload = self
            .state
            .as_mut()
            .and_then(|state| state.pending_reload.take());
        if let Some(reason) = reload {
            let result = self.reload_config(reason);
            match reason {
                crate::app_state::ReloadReason::Explicit => crate::notify_reload_outcome(result),
                crate::app_state::ReloadReason::Session => {
                    if let Err(error) = result
                        && let Some(state) = &mut self.state
                    {
                        state.status_note = Some(error.to_string());
                    }
                }
            }
        }

        let state = self.state.as_mut()?;
        let wake = handle_about_to_wait(state, &mut self.registry);
        // Report the view after applying this turn's input and server updates.
        let _s = crate::slow_steps::step("wait.report_view");
        state.report_view_if_followed();
        state.report_presence_if_changed();
        wake
    }
}

fn handle_about_to_wait(
    state: &mut AppState,
    registry: &mut crate::actions::ActionRegistry,
) -> Option<Instant> {
    // **Take the standing frame request, so the next one gets through.** Widgets coalesce their
    // asks into one (`heca_grid_ui::request_frame`); this is the point at which that one has been
    // received and a fresh ask is meaningful again. Anything marking itself further down this pass
    // is asking for the *next* frame and must be able to wake us.
    heca_grid_ui::frame_served();
    // Docks added or taken out with `regions(..)` since the last pass — a plugin may do it while
    // the app runs.
    let mut conflicts = crate::app::conflicts::Conflicts::default();
    if state.chrome_host.update(
        crate::chrome::DockChange::Pending,
        registry,
        &mut state.action_catalog,
        &mut conflicts,
    ) {
        conflicts.report();
        state.mark_full_redraw();
    }
    // The same for the bars: an item added, moved or taken out with `bars(..)` while the app runs.
    if state.bars.apply_pending() {
        state.mark_full_redraw();
    }
    let prefix_timeout = state.prefix.timeout;
    let should_timeout = matches!(
        state.input_mode,
        InputMode::Prefix | InputMode::Sequence { .. }
    ) && state
        .prefix_entered_at
        .is_some_and(|entered| entered.elapsed() >= prefix_timeout);
    if should_timeout {
        // A sequence nobody finished does what its keys do alone, as neovim does after `timeoutlen`.
        let then_alone = match std::mem::replace(&mut state.input_mode, InputMode::Normal) {
            InputMode::Sequence { then_alone, .. } => then_alone,
            _ => None,
        };
        state.prefix_entered_at = None;
        crate::app::input::alone_after_waiting(state, then_alone);
        state.mark_full_redraw();
    }

    use crate::slow_steps::step;
    let edge_scrolled = {
        let _s = step("wait.edge_scroll");
        mouse::process_edge_scroll(state)
    };
    if edge_scrolled {
        after_config_change(state);
    }

    if crate::chrome::drag_in_flight(state) {
        state.mark_full_redraw();
    }

    {
        let _s = step("wait.layout_animations");
        state.view.advance_animations(&mut state.session);
    }
    let dt = FRAME_INTERVAL.as_secs_f32();
    // **Which surfaces are mid-exit, before anything advances.** The tick below is the one that
    // advances them — they are children of this tree — so the registry has to look either side of
    // it to catch the frame an exit finishes. Reading it afterwards misses that frame entirely.
    let leaving_before = state.layers.leaving_before_tick(state.window_root.tree());
    let mut chrome_animating = {
        let _s = step("wait.tree_tick");
        state.window_root.advance(dt)
    };
    // **A drag held past a widget's edge scrolls it**, every frame with the mouse still — a
    // terminal's selection dragged above it scrolls the history. The widget does the scrolling;
    // the host only gives the speed the user set.
    if state.settings.auto_scroll_edge {
        let speed = heca_grid_ui::EdgeScroll {
            distance: state.settings.edge_scroll_distance,
            speed: state.settings.edge_scroll_speed,
        };
        chrome_animating |= {
            let _s = step("wait.edge_scroll_held");
            state
                .window_root
                .interact(|tree| heca_grid_ui::edge_scroll(tree, dt, speed))
        };
    }
    // The tree is the one truth about where the keyboard is; the store follows it.
    {
        let _s = step("wait.settle_focus");
        crate::app::tree_focus::settle_window_focus(state);
    }
    // Every surface — an overlay dialog, a plugin panel, the exposé — advanced in the walk above,
    // because it is a child of that tree. All that is left is to **retire the ones whose exit just
    // finished**, which is the registry's bookkeeping and not an animation pass: a surface that was
    // leaving before the tick and is not leaving now has finished, and its absence needs one more
    // frame to be painted.
    chrome_animating |= {
        let _s = step("wait.retire_exits");
        state
            .window_root
            .interact(|tree| state.layers.retire_finished_exits(tree, &leaving_before))
    };
    // A surface that opened under a pointer that is not moving covers what the pointer was on:
    // hover is only worked out on a move, so it is prompted here.
    if state.layers.visible_set_changed() {
        crate::app::events::recheck_pointer_under_surfaces(state);
    }

    // Auto-dismiss notifications past their deadline. `expire_due` only touches the
    // store's own `Signal<Vec<ToastSpec>>`; it is not part of `chrome_runtime_changed`,
    // which tracks the chrome_tree's signature, a tree the toast surface is never part of.
    //
    // **The pointer resting on a card holds the whole stack still**, and the time that costs is
    // handed back when it leaves, so a card resumes with what it had left. The stack reports the
    // hover; what it *means* is decided in the runtime, which is where the lifetime lives.
    // The server owns the clock: it expires cards and hands back a projection on its own turn. The
    // window only tells it when the pointer settles on or leaves the stack — once per change, not
    // every frame — and the server decides what that costs.
    use heca_reactive::SignalGet;
    let hovered = state.notification_hovered.get_untracked();
    if hovered != state.notification_hover_sent {
        state.notification_hover_sent = hovered;
        state
            .client
            .notify(crate::server::NotificationCommand::Hover(hovered));
    }
    // And how many cards fit, once the stack has measured one — the server shows that many.
    let room = state.notification_room.get_untracked();
    if room > 0 && room != state.notification_room_sent {
        state.notification_room_sent = room;
        state
            .client
            .notify(crate::server::NotificationCommand::Room(room));
    }

    // The system's window carries the same title the window shows in its top bar and reports to
    // the server — one title, from the session and the window's number.
    if state.workspace_ui && state.client.title != state.system_title {
        state.system_title.clone_from(&state.client.title);
        state.window.set_title(&state.system_title);
    }
    let backend_poll = {
        let _s = step("wait.poll_backends");
        poll_backends(state)
    };
    let chrome_runtime_changed = {
        let _s = step("wait.sync_chrome_state");
        crate::chrome::sync_chrome_state(state)
    };

    // **What the widgets themselves are waiting for.** A tooltip revealing under a resting pointer,
    // a caret blinking — behaviour due at a time rather than on an event, so nothing would draw it.
    // The widget says when; one question covers every tree the app draws.
    //
    // ⚠️ **Scheduling the wake is only half of it.** Arriving at the deadline, every reason-to-draw
    // above is false — the widget no longer reports a pending wake, because it is due *now* — so the
    // loop would wake and go straight back to sleep, and the bubble would still be waiting for the
    // user to nudge the mouse. The deadline is remembered, and reaching it is itself a reason to
    // draw.
    let widget_wake = {
        let _s = step("wait.next_redraw");
        crate::chrome::next_redraw_across_trees(state)
    };
    let widget_due = state
        .widget_frame_due
        .is_some_and(|due| Instant::now() >= due);
    if widget_due {
        state.widget_frame_due = None;
    }

    let terminal_animating = backend_poll.terminal_animating;
    // An animated inline image (GIF/APNG) keeps the loop ticking so frames advance.
    let image_animating = state.has_animated_images;
    // **Every reason, by name** — see `frame_reasons`. It was a ten-term `||` chain, which cannot
    // say which term was true, so a loop that spins with nothing happening had no way to name what
    // was asking.
    let reasons = super::frame_reasons::FrameReasons {
        marked: state.needs_redraw,
        backend_data: backend_poll.has_data,
        backend_closed: backend_poll.closed_any,
        chrome_runtime: chrome_runtime_changed,
        session_animating: state.layout().are_animations_ongoing(),
        terminal_animating,
        image_animating,
        chrome_animating,
        widget_due,
    };
    if state.window_occluded {
        // **Hidden: no frames, and the terminals read on a slow beat.** A frame asked for now would
        // come back at once without drawing (no surface to wait on) and ask again — a spin at full
        // speed for as long as the window is covered. What changed is drawn in one frame when it
        // shows (`WindowEvent::Occluded`). The server still runs: the latch opens every
        // `HIDDEN_READ_EVERY`, so output keeps being read, slower.
        let now = Instant::now();
        if state
            .hidden_read_at
            .is_none_or(|at| now.duration_since(at) >= HIDDEN_READ_EVERY)
        {
            state.hidden_read_at = Some(now);
            state.wake_latch.reset();
        }
    } else if reasons.any() && state.client.projection_ready() {
        // What moved things the scene comparison does not see as a change of its own: the session
        // animating its columns, a chrome rebuild, a pane closing, an animated image.
        if reasons.session_animating
            || reasons.chrome_runtime
            || reasons.backend_closed
            || reasons.image_animating
        {
            state.repaint.whole();
        }
        reasons.report();
        state.window.request_redraw();
        state.frame_asked = true;
    } else if !state.frame_asked {
        // No frame is coming to reset the wake latch, so reset it here: output that comes next
        // must still wake the loop — the server rides it in standalone, frames or not.
        state.wake_latch.reset();
    }

    let wake_animating = state.layout().are_animations_ongoing()
        || terminal_animating
        || image_animating
        || chrome_animating;
    // The server owns the notification deadline; in standalone it reaches here through the
    // in-process client's local server, and over the socket the daemon wakes the window with the
    // projection itself, so the client is the one wake source the window needs.
    let toast_expiry = state.client.next_wake();
    let schedule = next_wake(
        Instant::now(),
        WakeRequests {
            animating: wake_animating,
            widget_in: widget_wake,
            // **Nothing to wake for while the pointer rests on the stack.** The deadlines are
            // frozen, so waking at one would find nothing due and re-arm at the same instant — a
            // spin, for as long as the pointer stayed. What ends the hold is a pointer event,
            // which wakes the loop on its own.
            toast_expiry,
            // Prefix mode is waiting for a key that may never come, so the loop sleeps until the
            // moment it stops waiting.
            prefix_expiry: matches!(
                state.input_mode,
                InputMode::Prefix | InputMode::Sequence { .. }
            )
            .then(|| state.prefix_entered_at.map(|at| at + prefix_timeout))
            .flatten(),
            pane_name_update: state.chrome_state.panes.next_name_update(),
        },
    );
    state.widget_frame_due = schedule.widget_frame_due;
    let hidden_beat = state
        .window_occluded
        .then(|| state.hidden_read_at.map(|at| at + HIDDEN_READ_EVERY))
        .flatten();
    let trim_wake = match state.text_renderer.trim_idle_pages(Instant::now()) {
        PageTrim::Idle => None,
        PageTrim::CheckAt(due) => Some(due),
        PageTrim::Released => {
            state.gpu_retirement.request();
            None
        }
    };
    let gpu_wake = state
        .gpu_retirement
        .tick(Instant::now(), || state.device.poll(wgpu::PollType::Poll));
    [schedule.wake_at, hidden_beat, trim_wake, gpu_wake]
        .into_iter()
        .flatten()
        .min()
}

/// Poll only after resources are released. A busy queue needs another
/// turn even if no window has a reason to submit a frame.
#[derive(Default)]
pub(crate) struct GpuRetirement {
    due: Option<Instant>,
}

impl GpuRetirement {
    pub(super) fn request(&mut self) {
        self.due.get_or_insert_with(Instant::now);
    }

    fn tick(
        &mut self,
        now: Instant,
        poll: impl FnOnce() -> Result<wgpu::PollStatus, wgpu::PollError>,
    ) -> Option<Instant> {
        if self.due.is_some_and(|at| at <= now) {
            // The host's existing background interval avoids a busy loop.
            self.due = poll()
                .is_ok_and(|status| !status.is_queue_empty())
                .then_some(now + HIDDEN_READ_EVERY);
        }
        self.due
    }
}

/// **How often a hidden window reads its terminals.** It draws nothing, so reading every chunk of
/// output would be work nobody sees; the server still needs its turns (a command ending, an agent
/// asking for attention), and this beat gives them, ten times a second.
pub(crate) const HIDDEN_READ_EVERY: std::time::Duration = std::time::Duration::from_millis(100);

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn retirement_retries_a_busy_queue_without_needing_a_redraw() {
        let mut retirement = GpuRetirement::default();
        assert_eq!(retirement.tick(Instant::now(), || panic!("idle")), None);
        retirement.request();
        let start = Instant::now();
        let mut polls = 0;
        let mut poll = || {
            polls += 1;
            Ok(if polls < 3 {
                wgpu::PollStatus::Poll
            } else {
                wgpu::PollStatus::QueueEmpty
            })
        };
        for beat in 0..5 {
            let now = start + HIDDEN_READ_EVERY * beat;
            let expected = (beat < 2).then_some(now + HIDDEN_READ_EVERY);
            assert_eq!(retirement.tick(now, &mut poll), expected);
            assert_eq!(retirement.tick(now, &mut poll), expected);
        }
        assert_eq!(polls, 3);
    }

    #[test]
    fn retirement_delivers_gpu_completion_without_another_submission() {
        let Some((device, queue)) = heca_renderer::gpu::headless_device() else {
            return;
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("last visible frame"),
            size: wgpu::COPY_BUFFER_ALIGNMENT,
            usage: wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.clear_buffer(&buffer, 0, None);
        queue.submit([encoder.finish()]);
        drop(buffer);
        let (sent, received) = std::sync::mpsc::channel();
        queue.on_submitted_work_done(move || {
            let _ = sent.send(());
        });
        let mut retirement = GpuRetirement::default();
        retirement.request();
        let start = Instant::now();
        // Force one busy turn even on adapters that finish immediately.
        let mut next = retirement.tick(start, || Ok(wgpu::PollStatus::Poll));
        let deadline = start + Duration::from_secs(5);
        while let Some(at) = next {
            assert!(Instant::now() < deadline, "GPU did not become idle");
            next = retirement.tick(at, || device.poll(wgpu::PollType::Poll));
            if next.is_some() {
                std::thread::sleep(HIDDEN_READ_EVERY);
            }
        }
        received
            .try_recv()
            .expect("last submission was never retired");
    }

    #[test]
    fn retirement_survives_a_slow_sibling_and_stops_waking_when_drained() {
        // Put the first poll in the past so its retry is already due by the end of the turn.
        let sibling_finished = Instant::now();
        let retry = sibling_finished - HIDDEN_READ_EVERY;
        let start = retry - HIDDEN_READ_EVERY;
        let mut retirement = GpuRetirement { due: Some(start) };

        let busy = retirement.tick(start, || Ok(wgpu::PollStatus::Poll));
        assert_eq!(turn_wake([busy, None]), ControlFlow::WaitUntil(retry));

        let timer = sibling_finished + HIDDEN_READ_EVERY;
        let drained = retirement.tick(sibling_finished, || Ok(wgpu::PollStatus::QueueEmpty));
        assert_eq!(
            turn_wake([drained, Some(timer)]),
            ControlFlow::WaitUntil(timer)
        );

        let idle = retirement.tick(timer, || panic!("polled a drained queue"));
        assert_eq!(turn_wake([idle, None]), ControlFlow::Wait);
    }

    #[test]
    fn a_slow_sibling_cannot_discard_a_due_gpu_wake() {
        let now = Instant::now();
        let due = now - Duration::from_millis(1);
        let later = now + HIDDEN_READ_EVERY;
        for windows in [
            [Some(due), None, Some(later)],
            [Some(later), Some(due), None],
            [None, Some(later), Some(due)],
            [Some(due), Some(due), None],
        ] {
            assert_eq!(turn_wake(windows), ControlFlow::WaitUntil(due));
        }
    }

    #[test]
    fn a_quiet_turn_does_not_inherit_the_last_windows_deadline() {
        let next = Instant::now() + HIDDEN_READ_EVERY;
        assert_eq!(turn_wake([Some(next), None]), ControlFlow::WaitUntil(next));
        assert_eq!(turn_wake([None, None]), ControlFlow::Wait);
        assert_eq!(turn_wake([]), ControlFlow::Wait);
    }

    /// **A frame serves the deadline it reached**, and only that: one still ahead is kept.
    #[test]
    fn a_frame_serves_the_widget_deadline_it_reached() {
        let start = Instant::now();
        let reached = start - Duration::from_millis(1);
        let ahead = start + Duration::from_millis(30);
        assert_eq!(
            super::served_by_frame(Some(reached), start),
            None,
            "reached: served"
        );
        assert_eq!(
            super::served_by_frame(Some(start), start),
            None,
            "due right now: served"
        );
        assert_eq!(
            super::served_by_frame(Some(ahead), start),
            Some(ahead),
            "ahead: kept"
        );
        assert_eq!(super::served_by_frame(None, start), None);
    }

    fn requests(
        animating: bool,
        widget_in: Option<f32>,
        toast_in: Option<f32>,
        now: Instant,
    ) -> WakeRequests {
        WakeRequests {
            animating,
            widget_in,
            toast_expiry: toast_in.map(|s| now + Duration::from_secs_f32(s)),
            prefix_expiry: None,
            pane_name_update: None,
        }
    }

    /// **Prefix mode's deadline is one of the things the loop sleeps until.**
    ///
    /// It was checked every pass and booked by nobody, so it expired when something else happened
    /// to wake the loop. With terminal output arriving that looks about right; on a quiet window
    /// the mode sat open past its own deadline.
    #[test]
    fn the_loop_sleeps_until_prefix_mode_gives_up() {
        let now = Instant::now();
        let due = now + Duration::from_millis(1000);
        let wake = next_wake(
            now,
            WakeRequests {
                prefix_expiry: Some(due),
                ..requests(false, None, None, now)
            },
        );
        assert_eq!(
            wake.wake_at,
            Some(due),
            "nothing else was waiting, so this is the wake"
        );
    }

    #[test]
    fn a_quiet_program_name_deadline_wakes_the_window_without_polling() {
        let now = Instant::now();
        let due = now + Duration::from_millis(1000);
        let wake = next_wake(
            now,
            WakeRequests {
                pane_name_update: Some(due),
                ..requests(false, None, None, now)
            },
        );
        assert_eq!(wake.wake_at, Some(due));
        assert_eq!(wake.widget_frame_due, None);
        assert_eq!(
            next_wake(due, requests(false, None, None, due)).wake_at,
            None
        );
    }

    /// …and it does not outrank a sooner one — the nearest deadline still wins.
    #[test]
    fn a_sooner_deadline_still_wins_over_the_prefix() {
        let now = Instant::now();
        let wake = next_wake(
            now,
            WakeRequests {
                prefix_expiry: Some(now + Duration::from_millis(1000)),
                ..requests(false, Some(0.1), None, now)
            },
        );
        assert_eq!(
            wake.wake_at,
            Some(now + Duration::from_secs_f32(0.1)),
            "the widget asked first and asked sooner",
        );
    }

    /// **A widget's request survives an animation.** This is the bug the list replaced: the chain
    /// tested "is anything animating" first, so while something moved on screen the widget's
    /// deadline was never even computed — and `widget_frame_due`, which is what makes arriving at
    /// it a reason to draw, stayed empty. It looked fine because the animation was producing
    /// frames; the tooltip went missing the moment the animation stopped.
    #[test]
    fn an_animation_does_not_swallow_a_widget_deadline() {
        let now = Instant::now();
        let wake = next_wake(now, requests(true, Some(0.5), None, now));
        assert_eq!(
            wake.widget_frame_due,
            Some(now + Duration::from_secs_f32(0.5)),
            "the widget asked to be woken and something else was animating",
        );
    }

    /// **The nearest deadline wins, whoever asked for it.** A widget due before the next animation
    /// frame is not made to wait for it, and a toast is not outranked by either.
    #[test]
    fn the_nearest_pending_deadline_is_the_one_chosen() {
        let now = Instant::now();
        let soon = Duration::from_millis(4);
        assert_eq!(
            next_wake(now, requests(true, Some(soon.as_secs_f32()), None, now)).wake_at,
            Some(now + soon),
            "a widget due inside the frame interval",
        );
        assert_eq!(
            next_wake(now, requests(true, None, Some(0.004), now)).wake_at,
            Some(now + soon),
            "a toast due inside the frame interval",
        );
        assert_eq!(
            next_wake(now, requests(true, Some(1.0), Some(2.0), now)).wake_at,
            Some(now + FRAME_INTERVAL),
            "the animation is the soonest of the three",
        );
    }

    /// **Nothing pending, nothing booked.** The window sleeps until an event; an entry that were
    /// always `Some` would turn an idle app into a poller, which is the thing this design avoids.
    #[test]
    fn an_idle_window_books_no_wake() {
        let now = Instant::now();
        let wake = next_wake(now, requests(false, None, None, now));
        assert_eq!(wake.wake_at, None);
        assert_eq!(wake.widget_frame_due, None);
    }
}
