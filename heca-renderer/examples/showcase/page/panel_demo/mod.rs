use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct PanelDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for PanelDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        Flex::row()
            .gap(Spacing::S4)
            .align("start")
            .child(
                Panel::titled("Containers")
                    .background(theme.colors.surface)
                    .radius(theme.control_radius())
                    .child(Label::new("nginx").color(theme.colors.muted))
                    .child(Label::new("postgres").color(theme.colors.muted)),
            )
            .child(
                Panel::new()
                    .background(theme.colors.surface)
                    .radius(theme.control_radius())
                    .child(Label::new("untitled — no header row").color(theme.colors.muted)),
            )
    }
}
