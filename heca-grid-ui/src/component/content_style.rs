use super::{Base, PaintCx};
use crate::{Color, scene::Glow};

/// What a widget's children inherit for this paint. Unspecified channels keep their
/// enclosing values. Nothing here paints a child or scales a widget's chosen halo.
#[derive(Default)]
pub struct ContentStyle {
    color: Option<Color>,
    accent: Option<Color>,
    glow: Option<Option<Glow>>,
}

impl ContentStyle {
    /// Inherit all three channels from the enclosing subtree.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ink for text and glyphs without an explicit colour.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Control accent within this subtree.
    pub fn accent(mut self, accent: Color) -> Self {
        self.accent = Some(accent);
        self
    }

    /// The widget's unscaled halo. `None` suppresses an inherited halo for these children.
    pub fn glow(mut self, glow: Option<Glow>) -> Self {
        self.glow = Some(glow);
        self
    }

    pub(super) fn apply<'a>(self, cx: &mut PaintCx<'a>, children: impl FnOnce(&mut PaintCx<'a>)) {
        let outer = (cx.content_color, cx.published_accent, cx.content_glow);
        cx.content_color = self.color.or(outer.0);
        cx.published_accent = self.accent.or(outer.1);
        cx.content_glow = self.glow.unwrap_or(outer.2);
        children(cx);
        (cx.content_color, cx.published_accent, cx.content_glow) = outer;
    }
}

pub(super) type Resolve = Box<dyn Fn(&Base, &PaintCx) -> ContentStyle>;

impl Base {
    /// Declare the children's style from the widget's state and the current paint context.
    /// The paint walk restores the enclosing style before painting a sibling.
    pub fn declare_content_style(
        &mut self,
        style: impl Fn(&Base, &PaintCx) -> ContentStyle + 'static,
    ) {
        self.content_style = Some(Box::new(style));
    }
}
