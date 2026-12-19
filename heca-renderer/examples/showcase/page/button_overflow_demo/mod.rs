use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ButtonOverflowDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for ButtonOverflowDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        Surface::new()
            .background(theme.colors.surface)
            .padding(Spacing::S1)
            .width(Length::HALF)
            .child(
                ButtonGroup::new()
                    .size(WidgetSize::Small)
                    .gap(Spacing::S0_5)
                    .child(
                        Button::from("Split")
                            .icon(Glyph::Plus)
                            .on_click(|_| println!("[showcase] split")),
                    )
                    .child(
                        Button::from("Zoom")
                            .icon(Glyph::FrameCorners)
                            .on_click(|_| println!("[showcase] zoom")),
                    )
                    .child(
                        Button::from("Float")
                            .icon(Glyph::Sidebar)
                            .on_click(|_| println!("[showcase] float")),
                    )
                    .child(
                        Button::from("Close")
                            .icon(Glyph::Minus)
                            .on_click(|_| println!("[showcase] close")),
                    ),
            )
    }
}
