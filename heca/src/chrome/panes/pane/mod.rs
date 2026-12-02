//! **The pane** — a frame around whatever is running inside it, built from a [`PaneShellModel`] and
//! held by the workspace.
//!
//! This file is one of the few in the folder that may touch `AppState`:
//! it reduces the session to [`PaneShellModel`]s and hands them down, so every component below is
//! testable headless.
//!
//! A pane's letter is drawn by the framework from `Base::hint_label`, which the host writes when
//! the picker opens and reads back one keystroke later, so the pane is built once and kept: the
//! workspace rebuilds it only when its model's key changes and otherwise writes what changed (its
//! focus, its rect, its header's words) onto the pane that is there.

mod model;
pub(crate) mod shell;
#[cfg(test)]
pub(crate) mod testing;

pub(crate) use model::{FloatLook, PaneShellModel};
pub(crate) use shell::{PaneCallbacks, PaneShell};

use heca_core::layout::PaneId;

pub(crate) fn pane_is_floating(state: &crate::app_state::AppState, pane: PaneId) -> bool {
    state
        .layout()
        .active_workspace()
        .is_some_and(|ws| ws.floating_panes.iter().any(|float| float.pane.id == pane))
}

/// **Every visible pane, reduced to plain data** — one reading of the session, so a column and the
/// panes in it can never disagree about where anything is (`mod.rs` gathers,
/// everything below takes plain data).
pub(crate) fn pane_models(state: &crate::app_state::AppState) -> Vec<PaneShellModel> {
    let frame_style = state.appearance.effective_pane_border_style();
    let border = state.theme.effective_pane_border();
    let active_border = state.theme.effective_pane_active_border();
    let floating_border = state.theme.float_pane_border;
    // The theme's steps are resolved at the UI font, as the chrome around the panes is.
    let font = state.app_ui_font_size();
    let border_width = state
        .appearance
        .effective_pane_border_width(&state.theme, font);
    let active_border_width = state
        .appearance
        .effective_pane_active_border_width(&state.theme, font);
    let border_radius = state
        .appearance
        .effective_pane_border_radius(&state.theme, font);
    let content_inset = state.appearance.effective_pane_padding(&state.theme, font);
    let active_glow = (
        state.theme.active_glow_radius,
        state.theme.active_glow_strength,
    );

    // A float covers what is under it: it fills itself, or frosts what lies beneath when the
    // config asks for a see-through float with a blur.
    let float_look = crate::chrome::panes::pane::FloatLook {
        background: state.theme.float_background,
        frost: if state.terminal_floating_surface_opacity() < 1.0 {
            state.appearance.terminal_floating_blur_radius()
        } else {
            0.0
        },
    };
    let floating: std::collections::HashSet<PaneId> = state
        .layout()
        .active_workspace()
        .map(|ws| ws.floating_panes.iter().map(|f| f.pane.id).collect())
        .unwrap_or_default();

    let models: Vec<PaneShellModel> = crate::app::terminal_host::pane_outer_frames(state)
        .into_iter()
        .map(|(pane_id, x, y, w, h)| {
            let border_color = if floating.contains(&pane_id) {
                floating_border
            } else {
                border
            };
            PaneShellModel {
                pane_id,
                x,
                y,
                w,
                h,
                frame: frame_style,
                border_color,
                active_border_color: active_border,
                border_width,
                active_border_width,
                border_radius,
                content_inset,
                active_glow,
                float: floating.contains(&pane_id).then_some(float_look),
                move_modifier: state.settings.interactive_move_modifier,
            }
        })
        .collect();
    models
}

/// The app's edges, gathered once. A test calls this to get exactly the seams and nothing else.
pub(crate) fn callbacks(state: &crate::app_state::AppState) -> PaneCallbacks {
    PaneCallbacks {
        active_pane: state.chrome_state.workspaces.active_pane_signal(),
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
