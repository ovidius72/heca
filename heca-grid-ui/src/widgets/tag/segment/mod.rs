//! [`TagSegment`] — one segment of a [`Tag`](super::Tag): its words, and what leads them (an
//! icon), in a centred row whose parts are a theme gap apart, cut to its own box.

use crate::builders::{IntoComponent, LayoutExt as _, StyleExt};
use crate::component::{Base, Component};
use crate::style::Direction;

/// One segment of a [`Tag`](super::Tag) — written where the tag is written:
///
/// ```ignore
/// Tag::of(TagSegment::new(path).leading(Icon::new(Glyph::Folder)))
///     .segment(TagSegment::new(shell).leading(Icon::new(Glyph::Terminal)).shrink(0.0))
/// ```
///
/// A segment that must keep its natural width (a short name beside a long path) says so with
/// `.shrink(0.0)`, as any child does.
pub struct TagSegment {
    base: Base,
}

#[heca_grid_ui_macros::props]
impl TagSegment {
    /// A segment showing `content` — usually a [`Label`](crate::widgets::Label), so the segment's
    /// tooltip follows the label's whole text when it is cut.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn new(content: impl IntoComponent) -> Self {
        // Each segment is cut to its own box, so a leading slot and words that do not shrink stay
        // inside it in a very narrow chip. Cutting never changes a tooltip's value.
        Self {
            base: Base::new().child(content.into_component()),
        }
        .direction(Direction::Row)
        .align("center")
        .gap(crate::style::Space::theme(crate::measure!(
            widgets.tag.slot_gap
        )))
        .overflow(crate::Overflow::Clip)
    }

    /// What leads the words — typically an [`Icon`](crate::widgets::Icon). Before them whatever
    /// order the builders ran in.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn leading(mut self, c: impl IntoComponent) -> Self {
        self.base = self.base.child(c.into_component().order(-1));
        self
    }
}

impl Component for TagSegment {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl StyleExt for TagSegment {}
