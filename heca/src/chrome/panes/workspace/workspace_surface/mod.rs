//! The retained workspace. Column membership, pane membership and placement are independent
//! inputs. A seat owns no pane state: it receives the existing pane on a transfer.

mod body;

use super::values::WorkspaceValues;
use heca_core::layout::PaneId;
use heca_grid_ui::{Component, component::View};

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(crate) struct WorkspaceSurface {
    values: WorkspaceValues,
}

impl View for WorkspaceSurface {
    fn render(&self) -> impl Component {
        self.values.body()
    }
}

pub(super) fn seat_key(id: PaneId) -> String {
    format!("heca.seat.pane:{}", id.0)
}
