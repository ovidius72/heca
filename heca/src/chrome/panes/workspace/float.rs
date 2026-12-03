//! One floating pane of the workspace.

use super::{WorkspaceModel, WorkspaceSeams, content_of};
use crate::chrome::panes::pane::{PaneShell, PaneShellModel};

/// One floating pane.
pub(super) fn build_float(
    seams: &WorkspaceSeams,
    model: &WorkspaceModel,
    pane: &PaneShellModel,
) -> heca_grid_ui::WidgetModel {
    heca_grid_ui::WidgetModel::new(
        PaneShell {
            model: pane,
            cb: &seams.pane,
            content: content_of(seams, model, pane.pane_id),
        }
        .build(),
    )
}
