//! One column of the workspace and the panes it holds.

use super::{WorkspaceModel, WorkspaceSeams, content_of};
use crate::chrome::panes::column::{ColumnShell, ColumnShellModel};

/// One column and the panes it holds.
pub(super) fn build_column(
    seams: &WorkspaceSeams,
    model: &WorkspaceModel,
    column: &ColumnShellModel,
) -> heca_grid_ui::WidgetModel {
    let contents = column
        .panes
        .iter()
        .filter_map(|p| content_of(seams, model, p.pane_id).map(|content| (p.pane_id, content)))
        .collect();
    heca_grid_ui::WidgetModel::new(
        ColumnShell {
            model: column,
            cb: &seams.column,
            pane_cb: &seams.pane,
            contents,
        }
        .build(),
    )
}
