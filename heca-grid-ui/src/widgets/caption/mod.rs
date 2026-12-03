//! A small caption aligned with a quiet horizontal rule.

use crate::builders::Parent as _;
use crate::style::Spacing;
use crate::widgets::{Flex, Label, Separator};
use crate::{Base, Component, LayoutExt, PaintCx, Tone, ToneExt, WidgetModel, WidgetSize};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

/// A theme-sized label and rule, composed from ordinary widgets.
///
/// Empty or whitespace-only text removes the whole caption from layout. Text changes update
/// the same label, and the normal layout builders control its size, gap and padding.
/// It adds no enclosing frame, body, focus target or terminal-specific behaviour.
///
/// ```
/// use heca_grid_ui::{Caption, LayoutExt, Tone, ToneExt, WidgetSize};
/// let caption = Caption::new("Build output")
///     .text("Release output")
///     .size(WidgetSize::Normal)
///     .content_tone(Tone::Accent)
///     .gap("2");
/// ```
pub struct Caption {
    row: Flex,
    text: Signal<String>,
}

#[heca_grid_ui_macros::props]
impl Caption {
    /// Shown, and laid out at a size that holds something.
    fn has_room(&self) -> bool {
        let size = self.row.base().bounds.size;
        self.is_shown() && size.w > 0.0 && size.h > 0.0
    }

    /// A small, muted caption. The line follows the theme's border colour.
    pub fn new(text: impl Into<String>) -> Self {
        let text = signal(text.into());
        let mut row = Flex::row()
            .width(crate::style::Length::FULL)
            .size(WidgetSize::Small)
            .content_tone(Tone::Muted)
            .align("center")
            .gap(Spacing::S0_5)
            .padding_x(Spacing::S0_5)
            .child(parts(text));
        // An empty caption takes no room (`taffy_style`): its text is measured again when it
        // changes, so the caption appears or goes with it (the library follows it).
        row.base_mut().relayout_on(text);
        Self { row, text }
    }

    /// Set the caption text without replacing its label or rule.
    /// **What it says** — a fixed text or one that changes (a `Signal<String>`, a `Memo<String>`,
    /// a function reading signals). Blank text collapses automatically.
    #[heca_grid_ui_macros::prop]
    pub fn text(self, text: impl crate::builders::IntoLive<String>) -> Self {
        // The label reads this signal: binding it is the whole change.
        text.into_live().bind(&self.text, self.row.base());
        self.row.base().mark_needs_layout();
        self
    }

    /// Update a mounted caption through the same signal its label reads.
    pub fn text_signal(&self) -> Signal<String> {
        self.text
    }
}

fn parts(text: Signal<String>) -> [WidgetModel; 2] {
    [
        WidgetModel::new(Label::new(text)),
        WidgetModel::new(Separator::horizontal().align_self("center").grow(1.0)),
    ]
}

impl Caption {
    fn is_empty(&self) -> bool {
        self.text.get_untracked().trim().is_empty()
    }
}

impl Component for Caption {
    fn base(&self) -> &Base {
        self.row.base()
    }
    fn base_mut(&mut self) -> &mut Base {
        self.row.base_mut()
    }

    fn set_text(&self, text: String) -> bool {
        self.text.set(text);
        true
    }

    fn text_summary(&self) -> Option<String> {
        (!self.is_empty()).then(|| self.text.get_untracked())
    }

    fn taffy_style(&self) -> taffy::Style {
        let mut style = self.row.taffy_style();
        // Content presence must not overwrite an author's own `.hidden(true)` setting.
        if self.is_empty() {
            style.display = taffy::Display::None;
        }
        style
    }

    fn is_shown(&self) -> bool {
        !self.is_empty() && self.row.is_shown()
    }

    /// The row's own paint; its parts are drawn by the walk, through
    /// [`around_children`](Component::around_children).
    fn paint(&self, cx: &mut PaintCx) {
        if self.has_room() {
            self.row.paint(cx);
        }
    }

    /// Nothing of it until a layout has given it room — a caption revealed after being collapsed
    /// waits for its new layout instead of stamping its parts at a stale size.
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        if self.has_room() {
            self.row.around_children(cx, children);
        }
    }

    fn paint_over(&self, cx: &mut PaintCx) {
        if self.has_room() {
            self.row.paint_over(cx);
        }
    }

    fn on_layout(&mut self) {
        self.row.on_layout();
    }
}

impl LayoutExt for Caption {}

#[cfg(test)]
mod tests;
