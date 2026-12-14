//! **An animated surface** — the same `Overlay` every layer is, declaring how it arrives and
//! leaves in one builder, which is the whole capability. Opening zooms it in and dissolving rides
//! the shrink on the way out, the exposé's own gesture; the surface stays on screen, inert, until
//! that gesture has played out. Click the scrim to dismiss it.
//!
//! Drive it to see the three things tests cannot check: that the movement reads as one gesture,
//! that nothing flashes at the end of the exit, and that the surface is gone the frame it finishes
//! rather than lingering faintly.

use super::super::*;
use heca_grid_ui::component::View;

/// The surface, open while `open` is; its Close button and a click outside clear it.
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(crate) struct AnimatedSurface {
    open: Signal<bool>,
}

impl View for AnimatedSurface {
    fn render(&self) -> impl Component + 'static {
        let open = self.open;
        Overlay::new()
            .animation(Animation::ZoomFade)
            .open(open)
            .panel(
                Flex::column()
                    .gap(Spacing::S3)
                    .padding(Spacing::S4)
                    .child(Label::new("ANIMATED SURFACE"))
                    .child(Label::new(
                        "Zoom in; on the way out the dissolve rides the shrink.",
                    ))
                    .child(Button::secondary("CLOSE").on_click(move |_| open.set(false))),
            )
            .on_outside_click(move || open.set(false))
    }
}
