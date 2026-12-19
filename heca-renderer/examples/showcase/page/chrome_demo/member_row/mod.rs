use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct MemberRow {
    name: &'static str,
}

impl heca_grid_ui::component::View for MemberRow {
    fn render(&self) -> impl Component {
        Row::new()
            .variant(RowVariant::List)
            .child(Label::new(self.name).grow(1.0))
    }
}
