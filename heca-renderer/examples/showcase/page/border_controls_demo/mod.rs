use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct BorderControlsDemo {
    glow: Signal<GlowLevel>,
    radius: Signal<f32>,
    border: Signal<f32>,
}

impl heca_grid_ui::component::View for BorderControlsDemo {
    fn render(&self) -> impl Component {
        Flex::row()
            .gap(Spacing::S4)
            .align("center")
            .child(Picker::new("GLOW", self.glow, GlowLevel::ALL))
            .child(Picker::new("RADIUS", self.radius, [0.0, 4.0, 8.0, 16.0]))
            .child(Picker::new("BORDER", self.border, [0.0, 1.0, 2.0, 3.0]))
    }
}
