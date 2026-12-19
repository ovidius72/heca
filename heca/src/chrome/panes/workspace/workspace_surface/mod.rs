//! The retained workspace. Column membership, pane membership and placement are independent
//! inputs. A seat owns no pane state: it receives the existing pane on a transfer.

use super::{WORKSPACE_KEY, parts::Part, values::WorkspaceValues};
use heca_core::layout::{ColumnId, PaneId};
use heca_grid_ui::{
    Component, Flex, IdentityExt, LayoutExt, Parent, builders::BoundChildren, component::View,
};
use heca_reactive::SignalGet;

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

impl WorkspaceValues {
    pub(super) fn body(&self) -> Flex {
        let columns = self.roots();
        let floats = self.floating_ids();
        let parts = self.parts();
        let (columns_owner, parts_owner, floats_owner) = (self.clone(), self.clone(), self.clone());
        Flex::column()
            .key(WORKSPACE_KEY)
            .fill_parent()
            .overflow(heca_grid_ui::Overflow::Clip)
            .child(BoundChildren::new(
                move || columns.get(),
                move |&(id, pickable)| columns_owner.column_node(id, pickable),
            ))
            .child(BoundChildren::new(
                move || parts.get(),
                move |part: &Part| {
                    let (rect, line) = parts_owner.part_geometry(*part);
                    rect.place(part.build(parts_owner.working_width(), line))
                },
            ))
            .child(BoundChildren::new(
                move || floats.get(),
                move |id| floats_owner.pane_seat(*id),
            ))
    }

    fn column_node(&self, id: ColumnId, pickable: bool) -> Flex {
        let column = self.column(id).expect("visible column");
        let panes = column.pane_ids();
        let seats = self.clone();
        column.rect().place(
            crate::chrome::panes::column::ColumnShell {
                id,
                target: pickable.then(|| column.pick()),
            }
            .build(BoundChildren::new(
                move || panes.get(),
                move |id| seats.pane_seat(*id),
            )),
        )
    }

    fn pane_seat(&self, id: PaneId) -> Flex {
        let rect = self.pane_rect(id).expect("visible pane");
        rect.place(Flex::column().key(seat_key(id)))
    }
}

pub(super) fn seat_key(id: PaneId) -> String {
    format!("heca.seat.pane:{}", id.0)
}
