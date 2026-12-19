//! **What a window does about what the server says changed** — over the window's own parts only,
//! so it runs, and is tested, with a session and a view and no window.
//!
//! The server reports past facts about the content ([`Change`]). Which workspace is shown, which
//! column is active and where the window came from are the window's own decisions, made here once.

use heca_core::layout::{Before, LayoutMut, PaneId, WorkspaceId};
use std::collections::HashMap;

use crate::input::WmAction;
use crate::server::{Change, Refusal};

/// What a window remembers about where it has been, by workspace — the parts of its state a
/// fact about the layout can make stale.
///
/// **Kept by workspace identity, never by position.** A workspace keeps its id wherever it moves,
/// so reordering the list or removing another workspace leaves every memory on the workspace it
/// belongs to with nothing to shift — and a memory added tomorrow cannot forget to shift.
pub(crate) struct Tracking<'a> {
    /// The workspace shown before this one.
    pub(crate) last_visited_ws: &'a mut Option<WorkspaceId>,
    /// The pane focused before this one, per workspace.
    pub(crate) last_visited_pane_per_ws: &'a mut HashMap<WorkspaceId, PaneId>,
    /// Where the exposé's cursor was, per workspace.
    pub(crate) expose_cursor_per_ws: &'a mut HashMap<WorkspaceId, PaneId>,
}

impl Tracking<'_> {
    /// Forget the workspaces `alive` no longer answers for: what pointed at one points at nothing.
    pub(crate) fn forget_gone(&mut self, alive: impl Fn(WorkspaceId) -> bool) {
        if self.last_visited_ws.is_some_and(|id| !alive(id)) {
            *self.last_visited_ws = None;
        }
        self.last_visited_pane_per_ws.retain(|id, _| alive(*id));
        self.expose_cursor_per_ws.retain(|id, _| alive(*id));
    }
}

/// Show workspace `idx`, remembering the one the window leaves so it can toggle back. The single
/// way a window changes workspace; it does not touch the per-workspace pane history, which belongs
/// to the same-workspace pane toggle.
pub(crate) fn show_workspace(
    layout: &mut LayoutMut<'_>,
    last_visited_ws: &mut Option<WorkspaceId>,
    idx: usize,
) {
    let current = layout.reader().active_workspace_idx();
    if current == idx {
        return;
    }
    *last_visited_ws = layout.reader().session().workspace_id(current);
    layout.switch_to_workspace(idx);
}

/// What is left for the rest of the window to do after a fact.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Reaction {
    /// Draw again.
    pub(crate) redraw: bool,
    /// Say, in the status bar, why the action asked for did nothing.
    pub(crate) refusal: Option<Refusal>,
    /// Names changed: whatever shows them is out of date.
    pub(crate) names_changed: bool,
}

/// The words for why the server did nothing, to follow the action's own label in the status bar.
pub(crate) fn refusal_words(reason: Refusal) -> &'static str {
    match reason {
        Refusal::OnlyPaneInColumn => "it is already the only pane in its column",
        Refusal::InvalidPanePlacement => "the requested pane placement is invalid",
        Refusal::InvalidPaneFactory => "the pane factory or its arguments are invalid",
        Refusal::TerminalUnavailable => "the terminal is no longer available",
    }
}

/// Whether the window that sent `asked` goes where the column it moved went. A column moved with
/// `focus` off stays where it was shown; every other move is followed.
fn follows_column(asked: Option<&WmAction>) -> bool {
    !matches!(
        asked,
        Some(
            WmAction::MoveColumnToWorkspace { focus: false, .. }
                | WmAction::MoveColumn { focus: false, .. }
        )
    )
}

/// Whether the window that sent `asked` goes where the pane it moved went. A pane taken with
/// `focus_after` off stays where it was focused; every other move is followed.
fn follows_pane(asked: Option<&WmAction>) -> bool {
    !matches!(
        asked,
        Some(WmAction::TakePane {
            focus_after: false,
            ..
        })
    )
}

/// The pane the action this window sent names as the one it acts on, when it names one.
fn named_pane(asked: Option<&WmAction>) -> Option<PaneId> {
    match asked {
        Some(WmAction::MovePaneLeft { pane_id } | WmAction::MovePaneRight { pane_id }) => *pane_id,
        _ => None,
    }
}

/// Do what a window does about one fact about the layout, `asked` being the action this window
/// sent (none when the fact is not an answer to one). Another window that gets the same fact
/// passes none of its own and follows nothing.
pub(crate) fn window_reacts<'a>(
    edit_layout: impl FnOnce() -> LayoutMut<'a>,
    tracking: &mut Tracking<'_>,
    change: &Change,
    asked: Option<&WmAction>,
    before: Option<&Before>,
) -> Reaction {
    let mut reaction = Reaction {
        redraw: true,
        ..Reaction::default()
    };
    match *change {
        Change::LayoutChanged => {
            let mut layout = edit_layout();
            // An action that named a pane focuses it even when nothing moved.
            if let Some(pane) = named_pane(asked)
                && let Some((workspace, ..)) = layout.reader().session().pane_location(pane)
            {
                show_workspace(&mut layout, tracking.last_visited_ws, workspace);
                if let Some(mut ws) = layout.workspace_mut(workspace) {
                    ws.activate_pane(pane);
                }
            }
        }
        Change::Arranged {
            workspace,
            ref effects,
        } => {
            let mut layout = edit_layout();
            // Shown from where this window had things when it asked. A window with no picture —
            // the change answers another window — still keeps its place: it has nothing to slide
            // from, so it shows the change from where things are now.
            let now;
            let before = match before {
                Some(before) => before,
                None => {
                    now = layout.reader().before();
                    &now
                }
            };
            layout.show_change(workspace, effects, before);
        }
        Change::ColumnZoomed { workspace, column } => {
            let mut layout = edit_layout();
            // The window shows what it zoomed: the workspace, and the column, which also brings
            // it into view.
            show_workspace(&mut layout, tracking.last_visited_ws, workspace);
            if let Some(mut ws) = layout.workspace_mut(workspace) {
                ws.scroll_mut().activate_column(column);
            }
        }
        Change::PaneAdded {
            pane, workspace, ..
        } => {
            // A pane made for this window is shown and focused.
            if asked.is_some() {
                let mut layout = edit_layout();
                show_workspace(&mut layout, tracking.last_visited_ws, workspace);
                if let Some(mut ws) = layout.workspace_mut(workspace) {
                    ws.activate_pane(pane);
                }
            }
        }
        Change::Floated {
            pane,
            workspace,
            rect,
        } => {
            // The window that asked places and focuses the float where it drew it; another window
            // gets only the float content and draws it at its own centred default.
            if asked.is_some() {
                let mut layout = edit_layout();
                show_workspace(&mut layout, tracking.last_visited_ws, workspace);
                if let Some(mut ws) = layout.workspace_mut(workspace) {
                    ws.float_in_view(pane, rect);
                }
            }
        }
        Change::NamesChanged => reaction.names_changed = true,
        Change::TerminalTitleChanged { .. } => {}
        Change::PaneRemoved { .. } => {
            // A closed float takes its per-window geometry with it; the window forgets it and
            // leaves the floating domain in a workspace with no float left.
            edit_layout().reconcile_floats();
        }
        Change::PaneMoved {
            pane, workspace, ..
        } => {
            let mut layout = edit_layout();
            // A pane moved by this window is shown where it landed, and focused there.
            if asked.is_some() {
                show_workspace(&mut layout, tracking.last_visited_ws, workspace);
            }
            if asked.is_some()
                && follows_pane(asked)
                && let Some(mut ws) = layout.workspace_mut(workspace)
            {
                ws.activate_pane(pane);
            }
            // An unfloated or moved-away pane is no longer floating anywhere it used to; forget its
            // stale per-window geometry.
            layout.reconcile_floats();
        }
        Change::ColumnMoved { workspace, column } => {
            // A column moved by this window is shown where it landed, and active there.
            if asked.is_some() && follows_column(asked) {
                let mut layout = edit_layout();
                show_workspace(&mut layout, tracking.last_visited_ws, workspace);
                if let Some(mut ws) = layout.workspace_mut(workspace) {
                    ws.scroll_mut().activate_column(column);
                }
            }
        }
        // A new workspace has nothing remembered yet: a memory is made by identity when it is.
        Change::WorkspaceAdded { .. } => {}
        Change::WorkspaceRemoved { index } => {
            let mut layout = edit_layout();
            layout.workspace_removed(index);
            let session = layout.reader().session();
            let alive: std::collections::HashSet<WorkspaceId> =
                session.workspaces.iter().map(|ws| ws.id).collect();
            tracking.forget_gone(|id| alive.contains(&id));
        }
        Change::Refused(reason) => reaction.refusal = Some(reason),
        Change::NotificationsChanged => reaction.redraw = false,
    }
    reaction
}

#[cfg(test)]
mod tests;
