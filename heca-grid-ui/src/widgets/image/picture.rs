//! The picture of an [`Image`](super::Image): the replaced leaf that measures and paints it.

use super::ImageFit;
use crate::image::ImageData;
use crate::style::Length;
use crate::{Base, Color, Component, PaintCx};
use heca_reactive::{Signal, SignalGet as _};
use std::sync::Arc;

/// The replaced picture is a real leaf; loading/error views are siblings above it. This keeps
/// intrinsic measurement reachable even when Image has composed placeholders.
pub(super) struct Picture {
    base: Base,
    image: Signal<Option<Arc<ImageData>>>,
    fit: Signal<ImageFit>,
    color: Signal<Option<Color>>,
}
impl Picture {
    pub(super) fn new(
        image: Signal<Option<Arc<ImageData>>>,
        fit: Signal<ImageFit>,
        color: Signal<Option<Color>>,
    ) -> Self {
        let mut base = Base::new();
        base.style.layout.flex_grow = 1.0;
        base.style.layout.min_width = Some(Length::Px(0.0));
        base.style.layout.min_height = Some(Length::Px(0.0));
        Self {
            base,
            image,
            fit,
            color,
        }
    }
}
impl Component for Picture {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn intrinsic_size(&self) -> Option<heca_core::layout::Size> {
        self.image.get_untracked().map(|image| {
            heca_core::layout::Size::new(f64::from(image.width), f64::from(image.height))
        })
    }
    fn paint(&self, cx: &mut PaintCx) {
        if let Some(image) = self.image.get_untracked() {
            let color = self
                .color
                .get_untracked()
                .or_else(|| cx.content_color())
                .unwrap_or(cx.theme().colors.foreground);
            cx.image(self.base.bounds, image, self.fit.get_untracked(), color);
        }
    }
}
