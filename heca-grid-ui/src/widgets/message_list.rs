//! A growing list of composed entries. ScrollRegion owns the viewport and following the bottom.

use crate::builders::{Parent, PlaceExt};
use crate::{Base, Component, Label, LayoutExt, ScrollRegion};
use std::rc::Rc;

/// The list's scrolling part, found by name: it holds the entries.
const SCROLL_AREA: &str = "scroll";

/// A scrollable list of entries, initially following its bottom. Scrolling up pauses following.
/// Give the list a bounded height; each entry keeps its natural height.
///
/// ```ignore
/// // the entries are the caller's: a list that grows, one entry per item, kept as it grows
/// let lines = signal(vec![(0, "First entry".to_string())]);
/// MessageList::new()
///     .height(200.0)
///     .child(lines.keyed(|(i, _)| *i, |line| Label::new(move || line.get().1).wrap(true)))
/// // later: lines.update(|l| l.push((1, "Arrived later".into())));
/// ```
///
/// Its children are its entries, any composed content with its own events, in its scrolling part;
/// [`message`](Self::message) is the sugar for a wrapped `Label`. An entry already shown keeps its
/// widget and its state as the list grows. [`visible_lines`](Self::visible_lines) optionally sizes
/// the viewport from the font; an explicit layout height wins. Root gap defaults to `sm` and
/// applies between entries.
///
/// Descriptions use ordinary children as entries, or the `message` text prop for one initial entry
/// (before the children). There are no list-specific events. Controls in entries retain theirs.
///
/// ```ignore
/// use heca_view::{ViewNode, WidgetId, PropValue};
/// let messages = ViewNode::new(WidgetId::MessageList)
///     .prop("visible_lines", PropValue::Int(6))
///     .child(ViewNode::new(WidgetId::Label).text("First entry"));
/// ```
pub struct MessageList {
    base: Base,
    visible_lines: Option<usize>,
    /// The list's own gap (`.gap(..)` on the list), which the messages are spaced by: the scrolling
    /// part they sit in follows it.
    gap: Rc<std::cell::Cell<crate::style::Space>>,
}

#[heca_grid_ui_macros::props]
impl MessageList {
    /// Empty list. Its scrolling child fills whatever viewport the parent gives it.
    pub fn new() -> Self {
        // The list's own gap, said below; the scrolling part reads it from here.
        let gap = Rc::new(std::cell::Cell::new(crate::style::Space::default()));
        let spaced = gap.clone();
        // Its entries go in the scrolling part, whoever adds them: that part is its content.
        let base = Base::container()
            .child(crate::WidgetModel::new(
                ScrollRegion::new()
                    .follow_bottom(true)
                    .width(crate::Length::FULL)
                    .height(crate::Length::FULL)
                    .gap(move || spaced.get())
                    .area(SCROLL_AREA),
            ))
            .content_area(SCROLL_AREA);
        let list = Self {
            base,
            visible_lines: None,
            gap,
        }
        .gap(crate::style::Space::Step(crate::style::Spacing::S2));
        list.gap.set(list.base.style.layout.gap);
        list
    }
    /// Append a wrapped text entry (also the `message` property for a described list). The text is
    /// fixed or one that changes — the values [`Label::new`](crate::widgets::Label::new) takes.
    #[heca_grid_ui_macros::prop]
    pub fn message(self, text: impl crate::builders::IntoLive<String>) -> Self {
        self.child(Label::new(text).wrap(true))
    }

    /// Bound the viewport to this many text lines (at least one), instead of its parent height.
    /// Unset by default. This limits the viewport, not the size or number of entries.
    #[heca_grid_ui_macros::prop]
    pub fn visible_lines(mut self, lines: usize) -> Self {
        self.visible_lines = Some(lines.max(1));
        self
    }
}

impl Default for MessageList {
    fn default() -> Self {
        Self::new()
    }
}
impl Component for MessageList {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn taffy_style(&self) -> taffy::Style {
        let mut layout = self.base.style.layout;
        if let Some(lines) = self.visible_lines
            && layout.height == crate::Length::Auto
        {
            layout.height =
                crate::Length::Px(self.base.font * crate::font::MONO_LINE_RATIO * lines as f32);
        }
        layout.to_taffy(self.base.font)
    }
    fn remeasure(&mut self) {
        self.gap.set(self.base.style.layout.gap);
    }
}

/// Its children are its entries, in its scrolling part.
impl crate::builders::Parent for MessageList {}
