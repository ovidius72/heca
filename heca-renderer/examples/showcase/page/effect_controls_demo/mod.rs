use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct EffectControlsDemo {
    intensity: Signal<Intensity>,
    frame: Signal<FrameStyle>,
}

impl heca_grid_ui::component::View for EffectControlsDemo {
    fn render(&self) -> impl Component {
        Flex::row()
            .gap(Spacing::S4)
            .align("center")
            .child(Picker::new("INTENSITY", self.intensity, INTENSITY_OPTS))
            // The frame every OVERLAY panel draws (this Select's own dropdown
            // included, so the change is visible the moment you reopen it).
            // Mirrors `[appearance] overlay_border_style` in the real app.
            .child(Picker::new("OVERLAY FRAME", self.frame, OVERLAY_FRAME_OPTS))
    }
}
