//! **The one place the workspace's model is read from the app.**
//!
//! Everything below it takes plain data; this takes `AppState`, once a frame, and says what the
//! columns, the floats and the panes in them are. Nothing here places anything.

use std::collections::{HashMap, HashSet};

use heca_core::layout::PaneId;

use super::{PaneEntry, PickMark, WorkspaceModel};
use crate::app_state::AppState;
use crate::chrome::panes::column::{ColumnShellModel, focus_pane_of};
use crate::chrome::panes::pane::{PaneShellModel, pane_models};
use crate::chrome::panes::pane_header::PaneHeaderInput;

/// What the workspace is this frame. `headers` is what each pane's header shows, when the info bar
/// is on; each is handed to the pane it is about.
pub(crate) fn gather(
    state: &mut AppState,
    mut headers: Option<HashMap<PaneId, PaneHeaderInput>>,
) -> WorkspaceModel {
    let area = crate::chrome::ChromeConfig::of(state).content_rect();
    let models = pane_models(state);
    let tiled: HashSet<PaneId> = state
        .layout()
        .active_workspace()
        .map(|ws| {
            ws.scroll()
                .panes_with_positions()
                .into_iter()
                .map(|(id, _)| id)
                .collect()
        })
        .unwrap_or_default();

    let columns: Vec<ColumnShellModel> = crate::app::terminal_host::column_frames(state)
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
                .filter_map(|p| models.iter().find(|m| m.pane_id == p.id).cloned())
                .collect(),
        })
        .collect();
    let floats: Vec<PaneShellModel> = models
        .iter()
        .filter(|m| !tiled.contains(&m.pane_id))
        .cloned()
        .collect();

    // Project the server's descriptions after gathering layout. Existing terminals still use their
    // established server process and kept visual handle.
    let widgets = state.client.widgets.clone();
    let panes = models
        .iter()
        .map(|m| {
            let pane = m.pane_id;
            let entry = if widgets.contains_key(&pane) {
                let widgets = widgets.clone();
                PaneEntry::new(move |seams| (seams.registered)(&widgets[&pane]))
            } else {
                PaneEntry::terminal(
                    crate::chrome::panes::terminal::view_of(state, pane),
                    headers.as_mut().and_then(|h| h.remove(&pane)),
                )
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
        places: crate::app::places::open_places(state),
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

impl PaneEntry {
    pub(super) fn terminal(
        terminal: crate::chrome::panes::terminal::TerminalRef,
        header: Option<PaneHeaderInput>,
    ) -> Self {
        use crate::chrome::panes::terminal::content;
        let entry = Self::new(move |seams| {
            heca_grid_ui::WidgetModel::new(content::compose(
                seams.header_env.clone().map(crate::chrome::PaneHeader::new),
                terminal.node(),
            ))
        });
        match header {
            Some(header) => entry.on_refresh(move |pane| content::give_facts(pane, &header)),
            None => entry,
        }
    }
}
