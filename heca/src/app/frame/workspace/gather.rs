//! **The one place the workspace's model is read from the app.**
//!
//! A layout change or an animation sample comes here, not each paint. Nothing here
//! places widgets; only a newly visible pane needs a content factory.

use crate::app_state::AppState;
use crate::chrome::panes::column::{ColumnShellModel, focus_pane_of};
use crate::chrome::panes::pane::{FloatLook, PaneShellModel};
use crate::chrome::panes::workspace::{PaneEntry, PickMark, WorkspaceModel};

fn pane_look(
    state: &AppState,
) -> impl Fn(heca_core::layout::PaneId, heca_core::layout::Rectangle, bool) -> PaneShellModel + use<>
{
    let frame = state.appearance.effective_pane_border_style();
    let border = state.theme.effective_pane_border();
    let active_border_color = state.theme.effective_pane_active_border();
    let floating_border = state.theme.float_pane_border;
    let border_width = state.appearance.effective_pane_border_width(&state.theme);
    let border_radius = state.appearance.effective_pane_border_radius(&state.theme);
    let active_glow = (
        state.theme.active_glow_radius,
        state.theme.active_glow_strength,
    );
    let float_look = if state.terminal_floating_surface_opacity() < 1.0 {
        FloatLook::Frosted(state.appearance.terminal_floating_blur_radius())
    } else {
        FloatLook::Solid(state.theme.float_background)
    };
    let move_modifier = state.settings.interactive_move_modifier;
    move |pane_id, rect, floating| PaneShellModel {
        pane_id,
        x: rect.loc.x as f32,
        y: rect.loc.y as f32,
        w: rect.size.w as f32,
        h: rect.size.h as f32,
        frame,
        border_color: if floating { floating_border } else { border },
        active_border_color,
        border_width,
        border_radius,
        active_glow,
        float: floating.then_some(float_look),
        move_modifier,
    }
}

/// Sample the window's layout and prepare mount-only content for newly visible IDs.
pub(super) fn gather(state: &mut AppState, surface: &super::MountedWorkspace) -> WorkspaceModel {
    let _sample = crate::slow_steps::step("frame.workspace.sample");
    let area = state.pane_area();
    let shell = pane_look(state);
    let origin = crate::app::terminal_host::layout_origin(state);

    let columns: Vec<ColumnShellModel> = crate::app::terminal_host::column_frames(state, origin)
        .iter()
        .map(|col| ColumnShellModel {
            col_id: col.id,
            x: col.rect.loc.x as f32,
            y: col.rect.loc.y as f32,
            w: col.rect.size.w as f32,
            h: col.rect.size.h as f32,
            focus_pane: focus_pane_of(state, col),
            // The panes this column holds, in the order the layout engine placed them.
            panes: col
                .panes
                .iter()
                .map(|p| shell(p.id, p.rect, false))
                .collect(),
        })
        .collect();
    let floats: Vec<PaneShellModel> = state
        .layout()
        .active_workspace()
        .into_iter()
        .flat_map(|ws| ws.floating())
        .map(|f| {
            let mut rect = f.rect;
            rect.loc.x += origin.0;
            rect.loc.y += origin.1;
            shell(f.pane.id, rect, true)
        })
        .collect();

    // Project the server's descriptions after gathering layout. Existing terminals still use their
    // established server process and kept visual handle.
    let widgets = state.client.widgets.clone();
    let panes = columns
        .iter()
        .flat_map(|col| &col.panes)
        .chain(&floats)
        .filter(|m| !surface.contains(m.pane_id))
        .map(|m| {
            let pane = m.pane_id;
            let entry = if widgets.contains_key(&pane) {
                let widgets = widgets.clone();
                PaneEntry::new(move |seams| (seams.registered)(&widgets[&pane]))
            } else {
                let terminal = crate::chrome::panes::terminal::view_of(state, pane);
                let meta = surface.values.header(pane);
                let facts = state.chrome_state.panes.signals(pane);
                PaneEntry::new(move |seams| {
                    use crate::chrome::panes::terminal::content;
                    let header = seams
                        .header_env
                        .as_ref()
                        .map(|env| env.live(meta, move || facts.presentation()).into());
                    content::layout(header, terminal.node()).into()
                })
            };
            (pane, entry)
        })
        .collect();
    let working_width = state
        .layout()
        .active_workspace()
        .map_or(0.0, |ws| ws.scroll().area().size.w as f32);
    let pick = pick_marks(state);
    WorkspaceModel {
        pick,
        area,
        working_width,
        places: crate::app::places::open_places(state, origin),
        columns,
        floats,
        panes,
    }
}

/// What the open column pick is offering, as the workspace shows it. Nothing when no pick is open.
fn pick_marks(state: &AppState) -> Vec<PickMark> {
    use crate::app_state::ColumnPickTarget;
    let Some(candidates) = state.input_mode.col_candidates() else {
        return Vec::new();
    };
    candidates
        .iter()
        .filter_map(|(letter, target)| match *target {
            ColumnPickTarget::NewColumn { gap } => Some(PickMark::Gap {
                at: gap,
                letter: *letter,
            }),
            ColumnPickTarget::NewRow { col, row } => Some(PickMark::Row {
                col,
                row,
                letter: *letter,
            }),
            ColumnPickTarget::Existing { ws_idx, col_id, .. }
                if ws_idx == state.layout().active_workspace_idx() =>
            {
                Some(PickMark::Column(col_id))
            }
            ColumnPickTarget::Existing { .. } => None,
        })
        .collect()
}
