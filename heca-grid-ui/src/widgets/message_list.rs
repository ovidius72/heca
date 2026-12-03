//! A growing list of composed entries. ScrollRegion owns the viewport and following the bottom.

use crate::builders::{IntoComponent, PlaceExt};
use crate::{Base, Component, Label, LayoutExt, ScrollRegion};
use std::{cell::RefCell, rc::Rc};

/// A producer for a mounted message list. Retain it before moving the list into a tree.
#[derive(Clone)]
pub struct MessageFeed(Rc<RefCell<Vec<crate::WidgetModel>>>);

impl MessageFeed {
    /// Append arbitrary content. Existing entries and their local state are preserved.
    pub fn append(&self, entry: impl IntoComponent) {
        self.0.borrow_mut().push(entry.into_component());
        crate::component::request_frame();
    }
    /// Append plain text, wrapped by Label at the available width.
    /// The text is fixed or one that changes — the values [`Label::new`](crate::widgets::Label::new) takes.
    pub fn message(&self, text: impl crate::builders::IntoLive<String>) {
        self.append(Label::new(text).wrap(true));
    }
}

/// The list's scrolling part, found by name: it holds the entries.
const SCROLL_AREA: &str = "scroll";

/// A scrollable list of entries, initially following its bottom. Scrolling up pauses following.
/// Give the list a bounded height; each entry keeps its natural height.
///
/// ```
/// use heca_grid_ui::{MessageList, LayoutExt};
/// let list = MessageList::new().height(200.0).message("First entry");
/// let feed = list.feed();
/// feed.message("Arrived later");
/// ```
///
/// [`message`](Self::message) appends wrapped Label text; [`entry`](Self::entry) and
/// [`MessageFeed::append`] accept arbitrary composed content with its own events. Existing entries
/// keep their widget state. [`visible_lines`](Self::visible_lines) optionally sizes the viewport
/// from the font; an explicit layout height wins. Root gap defaults to `sm` and applies between
/// entries. New arrivals request a frame and layout automatically. The feed is UI-thread local.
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
    feed: MessageFeed,
    visible_lines: Option<usize>,
    /// The list's own gap (`.gap(..)` on the list), which the messages are spaced by: the scrolling
    /// part they sit in follows it.
    gap: Rc<std::cell::Cell<crate::style::Space>>,
}

#[heca_grid_ui_macros::props]
impl MessageList {
    /// Empty list. Its scrolling child fills whatever viewport the parent gives it.
    pub fn new() -> Self {
        let mut base = Base::container();
        base.style.layout.gap = crate::style::Space::Step(crate::style::Spacing::S2);
        let gap = Rc::new(std::cell::Cell::new(base.style.layout.gap));
        let spaced = gap.clone();
        let base = base.child(crate::WidgetModel::new(
            ScrollRegion::new()
                .follow_bottom(true)
                .width(crate::Length::FULL)
                .height(crate::Length::FULL)
                .gap(move || spaced.get())
                .area(SCROLL_AREA),
        ));
        Self {
            base,
            feed: MessageFeed(Rc::default()),
            visible_lines: None,
            gap,
        }
    }
    /// Append a wrapped text entry (also the `message` property for a described list).
    /// The text is fixed or one that changes — the values [`Label::new`](crate::widgets::Label::new) takes.
    #[heca_grid_ui_macros::prop]
    pub fn message(self, text: impl crate::builders::IntoLive<String>) -> Self {
        self.feed.message(text);
        self
    }
    /// Append arbitrary composed content. Descriptions use ordinary children.
    #[heca_grid_ui_macros::host_only("composed content crosses as children")]
    pub fn entry(self, entry: impl IntoComponent) -> Self {
        self.feed.append(entry);
        self
    }
    /// Bound the viewport to this many text lines (at least one), instead of its parent height.
    /// Unset by default. This limits the viewport, not the size or number of entries.
    #[heca_grid_ui_macros::prop]
    pub fn visible_lines(mut self, lines: usize) -> Self {
        self.visible_lines = Some(lines.max(1));
        self
    }

    /// A cloneable producer; appending schedules a frame and keeps existing entry widgets alive.
    pub fn feed(&self) -> MessageFeed {
        self.feed.clone()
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
        self.append_pending();
    }
    // syntax-ok: kept until this widget follows its values through the library
    fn advance(&mut self, _dt: f32) -> bool {
        self.append_pending();
        false
    }
}
impl MessageList {
    fn append_pending(&mut self) {
        let entries: Vec<_> = self.feed.0.borrow_mut().drain(..).collect();
        if entries.is_empty() {
            return;
        }
        if let Some(scroll) = self.base.child_in_area(SCROLL_AREA) {
            scroll.base_mut().children.extend(entries);
        }
        self.base.mark_needs_layout();
    }
}
impl LayoutExt for MessageList {}
