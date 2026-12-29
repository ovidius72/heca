//! The movable seat shared by floating panes and tiled columns.
use super::{WorkspaceValues, seat_key};
use heca_core::layout::PaneId;
use heca_grid_ui::{Flex, IdentityExt};
impl WorkspaceValues {
    pub(super) fn pane_seat(&self, id: PaneId) -> Flex {
        let rect = self.pane_rect(id).expect("visible pane");
        rect.place(Flex::column().key(seat_key(id)))
    }
}
