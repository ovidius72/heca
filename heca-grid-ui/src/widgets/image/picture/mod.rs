//! The picture of an [`Image`](super::Image): the replaced leaf that measures and paints it.

use super::ImageFit;
use crate::builders::LayoutExt;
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
        // It takes the room the image is given, and may be narrower and shorter than its pixels:
        // the fit scales it into whatever box it gets.
        Self {
            base: Base::new(),
            image,
            fit,
            color,
        }
        .grow(1.0)
        .min_width(Length::ZERO)
        .min_height(Length::ZERO)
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

impl LayoutExt for Picture {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builders::{IdentityExt as _, Parent as _};
    use crate::widgets::Flex;
    use crate::{LayoutEngine, Size};
    use heca_reactive::signal;

    /// **The picture takes the room its image is given** — the fit scales the pixels into that box,
    /// so the box is the holder's, not the pixels'.
    #[test]
    fn the_picture_takes_the_room_it_is_given() {
        let picture = Picture::new(signal(None), signal(ImageFit::Contain), signal(None)).key("p");
        let mut root = crate::WidgetModel::new(Flex::row().width(Length::FULL).child(picture));
        LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 100.0));
        let path = crate::component::path_where(root.as_ref(), &|base: &Base| {
            base.key.as_deref() == Some("p")
        })
        .expect("the picture is in the tree");
        let width = crate::component::node_at(root.as_ref(), &path)
            .expect("the picture is in the tree")
            .base()
            .bounds
            .size
            .w;
        assert_eq!(width, 300.0);
    }
}
