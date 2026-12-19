//! A small caption aligned with a quiet horizontal rule.

use crate::style::Spacing;
use crate::widgets::{Label, Separator};
use crate::{Base, Component, LayoutExt, PresenceExt as _, Tone, ToneExt, WidgetModel, WidgetSize};
use heca_reactive::{Signal, SignalUpdate, SignalWith as _, signal};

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
    base: Base,
    text: Signal<String>,
}

#[heca_grid_ui_macros::props]
impl Caption {
    /// A small, muted caption — fixed text or text that changes (a `Signal<String>`, a
    /// `Memo<String>`, a function reading signals), the values [`Label::new`] takes. The line
    /// follows the theme's border colour.
    pub fn new(text: impl crate::builders::IntoLive<String>) -> Self {
        let shown = signal(String::new());
        // A row of its words and a rule, out of the layout while the words are blank — the
        // library follows them, and an author's own `.hidden(..)` given after wins.
        let caption = Self {
            base: Base::container().child(parts(shown)),
            text: shown,
        }
        .direction(crate::style::Direction::Row)
        .width(crate::style::Length::FULL)
        .size(WidgetSize::Small)
        .content_tone(Tone::Muted)
        .align("center")
        .gap(Spacing::S0_5)
        .padding_x(Spacing::S0_5);
        // The words first, so it is born shown or not by what it says.
        text.into_live().bind(&shown, &caption.base);
        caption.hidden(move || shown.with(|text| text.trim().is_empty()))
    }

    /// **What it says** — a fixed text or one that changes (a `Signal<String>`, a `Memo<String>`,
    /// a function reading signals). Blank text collapses it.
    #[heca_grid_ui_macros::prop]
    pub fn text(self, text: impl crate::builders::IntoLive<String>) -> Self {
        // The label reads this signal: binding it is the whole change.
        text.into_live().bind(&self.text, &self.base);
        self
    }
}

fn parts(text: Signal<String>) -> [WidgetModel; 2] {
    [
        WidgetModel::new(Label::new(text)),
        WidgetModel::new(Separator::horizontal().align_self("center").grow(1.0)),
    ]
}

impl Component for Caption {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn set_text(&self, text: String) -> bool {
        self.text.set(text);
        true
    }

    fn text_summary(&self) -> Option<String> {
        self.text
            .with_untracked(|text| (!text.trim().is_empty()).then(|| text.clone()))
    }
}

#[cfg(test)]
mod tests;
