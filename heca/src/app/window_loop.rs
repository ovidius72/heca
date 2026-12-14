//! Native window and application event delivery.

use super::events::{AppEvent, LoopEvent, handle_window_event};
use super::interaction::dispatch_intent;
use super::lifecycle::handle_about_to_wait;
use crate::{HecaApp, notify_reload_outcome};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

impl ApplicationHandler<LoopEvent> for HecaApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() && self.parked.is_empty() {
            crate::entry::widgets::freeze();
            if let Err(error) = self.open_window(event_loop, self.launch_mode.clone()) {
                self.startup_error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(key) = self.key_of(window_id) else {
            return;
        };
        self.activate(key);
        let state = match self.state.as_mut() {
            Some(s) => s,
            None => return,
        };

        let _slow = crate::slow_steps::step("client.window_event");
        handle_window_event(&self.registry, &self.keymaps, state, event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Every window's turn: its server updates, its reload, its frame.
        for key in self.window_keys() {
            if self.activate(key) {
                self.window_about_to_wait(event_loop);
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: LoopEvent) {
        match event {
            LoopEvent::NewWindow { session } => self.open_another_window(event_loop, session),
            LoopEvent::Window { window, event } => {
                if self.activate(window) {
                    self.window_event_from_loop(event_loop, event);
                }
            }
        }
    }
}

impl HecaApp {
    /// The end of a turn for the window being handled.
    fn window_about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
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
                crate::app_state::ReloadReason::Explicit => notify_reload_outcome(result),
                crate::app_state::ReloadReason::Session => {
                    if let Err(error) = result
                        && let Some(state) = &mut self.state
                    {
                        state.status_note = Some(error.to_string());
                    }
                }
            }
        }

        if let Some(ref mut state) = self.state {
            handle_about_to_wait(event_loop, state);
            // After this turn's input and server updates, relay our view if a window follows us,
            // and report where we are looking for the `--events` stream.
            let _s = crate::slow_steps::step("wait.report_view");
            state.report_view_if_followed();
            state.report_presence_if_changed();
        }
    }

    /// One of the window being handled's own events.
    fn window_event_from_loop(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        self.receive_server();
        if matches!(event, AppEvent::CloseWindow) {
            self.close_active(event_loop);
            return;
        }
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match event {
            AppEvent::CloseWindow => {}
            // **Only a wake.** The turn this event brings round ends in `about_to_wait`, which reads
            // the terminals and mirrors the chrome once and asks for a frame if anything changed —
            // doing it here as well read everything twice per wake. The wake latch is reset as the
            // frame starts (or at the end of a turn that asks for none), so a terminal writing
            // without pause wakes the loop at most once per frame.
            AppEvent::BackendWake => {}
            // **A widget asked for a frame** (`request_frame`): what it painted differently is found by
            // comparing scenes, so it is not a mark that repaints the whole window.
            AppEvent::RequestRedraw => {
                crate::app::frame_reasons::report("event RequestRedraw");
                state.window.request_redraw();
            }
            AppEvent::ChromeIntent { source, intent } => {
                let _ = dispatch_intent(state, &self.registry, source, intent);
                state.mark_full_redraw();
                crate::app::frame_reasons::report("event ChromeIntent");
                state.window.request_redraw();
            }
            AppEvent::TerminalInput { terminal, input } => {
                let _slow = crate::slow_steps::step("client.terminal_input");
                // **A frame only when the input changed something on screen** — each handler marks
                // that itself (a selection grew, the history scrolled, the view snapped down). A
                // key's echo and a program's answer to the mouse arrive as output, which asks for
                // its own frame; redrawing the whole window on every key and every pointer move
                // over a terminal was most of the frames drawn while typing.
                let marked_before = std::mem::replace(&mut state.needs_redraw, false);
                crate::app::terminal_host::on_terminal_input(
                    state,
                    &self.registry,
                    terminal,
                    input,
                );
                let changed = state.needs_redraw;
                state.needs_redraw |= marked_before;
                if changed {
                    crate::app::frame_reasons::report("event TerminalInput");
                    state.window.request_redraw();
                }
            }
            AppEvent::RaiseNotification { draft } => {
                // `notification::raise` is the host's clock, on the event loop's own turn, never
                // the caller's — shared with the name-keyed `notify` action.
                crate::notification::raise(state, draft);
                crate::app::frame_reasons::report("event RaiseNotification");
                state.window.request_redraw();
            } // Answered before the state guard above (it must reply even while starting).
        }
    }
}
