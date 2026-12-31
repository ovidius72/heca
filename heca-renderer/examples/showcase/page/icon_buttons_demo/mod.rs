use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct IconButtonsDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for IconButtonsDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        Surface::new()
            .background(theme.colors.surface)
            .padding(Spacing::S1)
            .child(
                ButtonGroup::new()
                    .size(WidgetSize::Small)
                    .display_mode(heca_grid_ui::widgets::DisplayMode::IconOnly)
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
                        Button::from("Close")
                            .icon(Glyph::Minus)
                            .on_click(|_| println!("[showcase] close")),
                    ),
            )
    }
}
