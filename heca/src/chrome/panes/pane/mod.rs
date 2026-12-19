//! **The pane** — a frame around whatever is running inside it, built from a [`PaneShellModel`] and
//! held by the workspace.
//!
//! This file is one of the few in the folder that may touch `AppState`:
//! it reduces the session to [`PaneShellModel`]s and hands them down, so every component below is
//! testable headless.
//!
//! A pane's letter is drawn by the framework from `Base::hint_label`, which the host writes when
//! the picker opens and reads back one keystroke later, so the pane is built once and kept: the
//! workspace transfers it by `PaneId`. Its frame follows the presentation for its current place;
//! the terminal or other component inside stays mounted.

mod model;
pub(crate) mod shell;
#[cfg(test)]
pub(crate) mod testing;

pub(crate) use model::{FloatLook, PanePresentation, PaneShellModel};
pub(crate) use shell::{PaneCallbacks, PaneShell};

use heca_core::layout::PaneId;

pub(crate) fn pane_is_floating(state: &crate::app_state::AppState, pane: PaneId) -> bool {
    state
        .layout()
        .active_workspace()
        .is_some_and(|ws| ws.floating_panes.iter().any(|float| float.pane.id == pane))
}

/// The app's edges, gathered once. A test calls this to get exactly the seams and nothing else.
pub(crate) fn callbacks(state: &crate::app_state::AppState) -> PaneCallbacks {
    PaneCallbacks {
        active_pane: state.chrome_state.workspaces.followed_active_pane(),
        pick: std::rc::Rc::new(move |pane_id: PaneId| {
            // The pane asks; the core does. A pick focuses the pane by name, through the same door
            // a click, a keybinding and RPC use. **A pick is a keyboard gesture, not a click** —
            // and the host says so for every pick it runs (`chrome::fire_hint` sends what a picked
            // widget asks for with `pick_source`, which is `Keyboard` for a pane), so the pane
            // names only its action.
            heca_grid_ui::intent::send(
                crate::chrome::Intent::new("focus_pane")
                    .arg("pane_id", crate::chrome::PropValue::Int(pane_id.0 as i64)),
            );
        }),
    }
}
