//! Apply received content before reacting to its changes. The window keeps its own view.

use super::{AppState, layout_door::Asked};

impl AppState {
    /// The workspace shown and the pane active in it, as the session holds them.
    fn server_focus(&self) -> (usize, Option<heca_core::layout::PaneId>) {
        let layout = self.layout();
        (
            layout.active_workspace_idx(),
            layout
                .active_workspace()
                .and_then(|ws| ws.active_pane())
                .map(|p| p.id),
        )
    }

    pub(crate) fn receive_client(&mut self, update: crate::client::Update) -> Vec<(u64, String)> {
        let before = self.session.shape();
        // **Where the keyboard is, as the server says** — compared as well as the shape: a split
        // arrives as two updates, the new pane first and the focus moving to it second, and that
        // second one changes no shape. Watching the shape alone left the focus on the old pane.
        let focus_before = self.server_focus();
        if update.session_attached {
            self.chrome_state.panes.clear_feedback();
            // Attached replaces backend/view identities even when a restart retains SessionId.
            self.terminals.clear();
            crate::app::frame::workspace::clear_workspace(self);
            self.chrome_state.workspace.forget_session();
            self.terminal_layers.clear();
            self.terminal_zoom = Default::default();
            self.chrome_tree = None;
            if let Some(overlay) = self.session_dialog.take() {
                let emit = crate::chrome::ChromeIntentEmitter::new(
                    &self.event_proxy,
                    crate::app::interaction::InteractionSource::Keyboard,
                );
                overlay.closer(&emit)();
            }
            if self.session.id != self.client.session.id {
                self.pending_reload = Some(super::ReloadReason::Session);
                crate::chrome::discard_overlays(self);
                self.focused_pane = None;
                self.last_focused = None;
                self.last_visited_ws = None;
                self.last_visited_pane_per_ws.clear();
                self.expose_cursor_per_ws.clear();
                self.expose_cursor_ws = None;
                self.selection = super::SelectionState::new();
            }
            self.notifications.clear();
            self.rebuild_toasts();
        }
        if let Some((name, deleted)) = &update.left_session {
            let words = &self.settings.session_text;
            let says = if *deleted {
                &words.moved_deleted
            } else {
                &words.moved_terminated
            };
            self.status_note = Some(
                says.replace("{name}", name)
                    .replace("{to}", &self.client.session.name),
            );
        }
        if let Some(content) = update.content {
            self.client.prune(&content);
            let session = content.rebuild(self.client.session.id, self.session.options.clone());
            if update.session_attached {
                self.view
                    .replace_session(&mut self.session, session, self.scale_factor);
            } else {
                self.view.update_session(&mut self.session, session);
            }
            self.chrome_state.workspace.session_changed(&self.session);
            self.pane_chips.retain_panes(
                &self
                    .session
                    .workspaces
                    .iter()
                    .flat_map(|ws| ws.panes().map(|p| p.id))
                    .collect(),
            );
        }
        self.view
            .retain_sessions(|id| self.client.sessions.iter().any(|session| session.id == id));
        if let Some(views) = update.notifications {
            crate::notification::ReceivedNotification::update(
                &mut self.notifications,
                views,
                heca_grid_ui::clock::now(),
            );
            self.rebuild_toasts();
            self.needs_redraw = true;
        }
        if update.notification_history_answered {
            crate::chrome::open_command_palette(
                self,
                Some(crate::chrome::MODE_NOTIFICATION),
                None,
                None,
            );
        }
        // A session change, or leaving one, resets what services show; then what they sent applies.
        let left = update.session_attached || update.session_deleted || update.session_detached;
        if left || !update.services.is_empty() {
            crate::entry::service::client::apply_updates(left, update.services, |service| {
                self.client.resync_service(service)
            });
            self.needs_redraw = true;
        }
        if let Some(windows) = update.windows {
            // If the window we follow has left the session, resume our own view.
            if let Some(target) = self.client.following()
                && !windows.iter().any(|window| window.id == target)
            {
                self.client.follow(None);
            }
            self.windows = windows;
        }
        if let Some(snapshot) = update.follow_view {
            // Mirror the followed window's view onto ours, keeping our own size and scale.
            self.view.mirror(&snapshot);
            self.layout_mut().reconcile_floats();
            self.needs_redraw = true;
        }
        self.apply(update.changes);
        for answer in update.answers {
            self.apply_answer(
                answer.changes,
                Some(Asked {
                    action: &answer.action,
                    name: &answer.name,
                    before: &answer.before,
                }),
            );
        }
        for (pane, code) in update.exits {
            self.chrome_state
                .events()
                .emit(crate::chrome::ChromeEvent::PaneExited { pane, code });
        }
        for text in update.effects.clipboard_writes {
            crate::handlers::set_system_clipboard(&text);
        }
        for effect in update.reads {
            match effect {
                crate::client::ReadEffect::Clipboard { text, selection } => {
                    crate::handlers::finish_copy(self, selection, text)
                }
                crate::client::ReadEffect::Matches { terminal, matches } => {
                    crate::app::terminal_host::receive_matches(self, terminal, matches)
                }
            }
        }
        for error in update.errors {
            self.status_note = Some(error);
        }
        let mut intents = Vec::new();
        if update.session_deleted || update.session_detached {
            crate::chrome::discard_overlays(self);
            self.notifications.clear();
            self.rebuild_toasts();
            crate::handlers::session_choice(
                self,
                if update.session_deleted {
                    crate::handlers::SessionChoice::Deleted
                } else {
                    crate::handlers::SessionChoice::Detached
                },
            );
        } else if update.session_terminated
            || (self.session_dialog.is_none()
                && !self.client.detached
                && self.client.session.status == crate::server::sessions::SessionStatus::Terminated)
        {
            crate::handlers::session_unavailable(self, false);
        }
        for mut intent in update.intents {
            match self.client.normalize_server_intent(&mut intent) {
                Ok(()) => intents.push(intent),
                Err(error) => self.status_note = Some(error.to_string()),
            }
        }
        crate::providers::emit_queued(self, intents);
        if let Some(kind) = what_changed(
            update.session_attached,
            self.session.shape() != before,
            focus_before != self.server_focus(),
        ) {
            crate::app::mutations::after_mutation_change(self, kind);
        }
        self.needs_redraw |= update.effects.has_data;
        update.rpc
    }
}

/// **What an update from the server changed, for the window to react to**: a session attached or a
/// layout of a new shape is a layout change; the focus moving alone — a pane or workspace becoming
/// active, with nothing added or removed — is a focus change; anything else is nothing to react to.
fn what_changed(
    attached: bool,
    shape_changed: bool,
    focus_changed: bool,
) -> Option<crate::app::mutations::MutationKind> {
    use crate::app::mutations::MutationKind;
    if attached || shape_changed {
        Some(MutationKind::Layout)
    } else if focus_changed {
        Some(MutationKind::Focus)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::what_changed;
    use crate::app::mutations::MutationKind;

    /// **The focus moving on its own is a change too.** A split arrives as two updates — the new
    /// pane, then the focus moving to it — and the second changes no shape. Reacting to the shape
    /// alone left the keyboard and the lit frame on the old pane, and what was typed went there.
    #[test]
    fn the_focus_moving_alone_is_reacted_to() {
        assert_eq!(what_changed(false, false, true), Some(MutationKind::Focus));
        assert_eq!(what_changed(false, true, true), Some(MutationKind::Layout));
        assert_eq!(what_changed(true, false, false), Some(MutationKind::Layout));
        assert_eq!(what_changed(false, false, false), None);
    }
}
