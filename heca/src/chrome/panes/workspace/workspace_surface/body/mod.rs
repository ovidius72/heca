mod pane_seat;
use super::super::{WORKSPACE_KEY, parts::Part, values::WorkspaceValues};
use super::seat_key;
use heca_core::layout::ColumnId;
use heca_grid_ui::{Flex, IdentityExt, LayoutExt, Parent, builders::BoundChildren};
use heca_reactive::SignalGet;

impl WorkspaceValues {
    pub(in super::super) fn body(&self) -> Flex {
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
}
