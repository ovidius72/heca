use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct SeparatorDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for SeparatorDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        Flex::row()
            .gap(Spacing::S3)
            .align("center")
            .child(Label::new("full height").color(theme.colors.muted))
            .child(Separator::vertical())
            .child(Label::new("length(24)").color(theme.colors.muted))
            .child(Separator::vertical().length(24.0))
            .child(Label::new("end").color(theme.colors.muted))
    }
}
