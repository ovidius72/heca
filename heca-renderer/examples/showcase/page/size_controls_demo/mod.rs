use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct SizeControlsDemo {
    size: Signal<WidgetSize>,
    zoom: Signal<f32>,
}

impl heca_grid_ui::component::View for SizeControlsDemo {
    fn render(&self) -> impl Component {
        Flex::row()
            .gap(Spacing::S4)
            .align("center")
            .child(Picker::new("SIZE", self.size, SIZE_OPTS))
            .child(Picker::new(
                "ZOOM",
                self.zoom,
                [0.0, 1.0, 2.0, 3.0, 4.0, ZOOM_MAX],
            ))
    }
}
