//! [`Checkbox`] — a boolean change widget: a bordered square that fills with a glowing accent
//! indicator (popping in from the centre) when checked, beside an optional label. Its state is
//! controlled or uncontrolled, as in React and as a [`Toggle`](super::Toggle)'s:
//! [`value`](Checkbox::value) takes the caller's value,
//! [`default_value`](Checkbox::default_value) where it starts on its own, and
//! [`on_change`](Checkbox::on_change) hears the user's flips.
//!
//! **HTML's `<label>` with its `<input type="checkbox">`.** The box is a part of its own — the
//! control: one Tab stop, one pick letter, flashed, dimmed and ringed by the library on the box
//! alone. The checkbox is a row of that box and a [`Label`], laid out by the library; a click on
//! the label (anywhere outside the box) clicks the box
//! ([`EventCx::click_part`](crate::event::EventCx::click_part)), as a `<label>` clicks its input —
//! and the checkbox's one pick letter is the row's, so picking it clicks the box the same way.
//! While disabled the box is dimmed and the label muted.
//!
//! ```ignore
//! Checkbox::new().value(settings.confirm_quit).label("Confirm quit")
//! ```

mod box_part;

use crate::builders::{EventExt, HintExt, LayoutExt, PlaceExt, PresenceExt, StyleExt};
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::style::{Align, Direction};
use crate::widgets::Label;
use box_part::CheckboxBox;
use heca_reactive::{Signal, SignalGet, SignalWith, signal};

/// The area the box sits in — the part a click on the label clicks.
const BOX_AREA: &str = "box";
/// The area the label sits in.
const LABEL_AREA: &str = "label";

/// Which side of the box the [`Checkbox`] label sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum LabelSide {
    /// Label to the right of the box (default).
    #[default]
    Right,
    /// Label to the left of the box.
    Left,
}

/// A boolean checkbox with an optional, clickable label, flipped by a click on the box or the
/// label, the `activate` keys or its pick letter.
pub struct Checkbox {
    base: Base,
    /// Checked or not — the caller's, or its own.
    checked: crate::builders::Controlled<bool>,
    /// The label's text; the label leaves the row while it is empty.
    label: Signal<String>,
}

#[heca_grid_ui_macros::props]
impl Checkbox {
    /// A new checkbox, unchecked and label-less by default.
    pub fn new() -> Self {
        let checked = crate::builders::Controlled::new(false);
        let text = signal(String::new());
        let base = Base::new();
        let disabled = base.disabled;
        // The box is the control and follows the checkbox's own `disabled` — the same value.
        let part = CheckboxBox::new(checked.clone())
            .area(BOX_AREA)
            .disabled(disabled)
            // The row holds the one pick letter, as a `<label>` is clickable.
            .hintable(false);
        // It grows from its text into the rest of the row (CSS `flex: 1 1 auto`), so a label on the
        // left starts at the row's start and the box ends it. Its font is the checkbox's.
        let label = Label::new(text)
            .grow(1.0)
            .area(LABEL_AREA)
            .hidden(move || text.with(String::is_empty));
        let base = base.child([
            crate::WidgetModel::new(part),
            crate::WidgetModel::new(label),
        ]);
        Self {
            base,
            checked,
            label: text,
        }
        .direction(Direction::Row)
        .align(Align::Center)
        .gap(crate::style::Space::theme(crate::measure!(
            widgets.checkbox.label_gap
        )))
        // The theme's text step for the checkbox, which its label inherits.
        .font_size(crate::style::TextToken::theme(crate::measure!(
            widgets.checkbox.label_font_size
        )))
        // Its one pick letter clicks it, and a click anywhere outside the box clicks the box.
        .on_click(|ev| ev.click_part(BOX_AREA))
    }

    /// **Whether it is checked — the caller's value** (React's controlled `checked`). A
    /// `Signal<bool>` is shared both ways: a flip writes it. A fixed or derived value is shown as
    /// it is: a flip only tells [`on_change`](Self::on_change). The mark fills or empties to each
    /// state.
    ///
    /// ```ignore
    /// Checkbox::new().value(settings.confirm_quit).label("Confirm quit")
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn value(self, checked: impl crate::builders::IntoLive<bool>) -> Self {
        self.checked.control(checked, &self.base);
        self
    }

    /// **Where it starts, then its own** (React's `defaultChecked`): the checkbox keeps its state
    /// from here, and [`on_change`](Self::on_change) hears each flip.
    #[heca_grid_ui_macros::prop]
    pub fn default_value(self, checked: bool) -> Self {
        self.checked.start_at(checked, &self.base);
        self
    }

    /// **The label beside the box** — fixed or live; clicking it flips the checkbox. Empty, the
    /// label leaves the row and the checkbox is the box alone.
    #[heca_grid_ui_macros::prop]
    pub fn label(self, label: impl crate::builders::IntoLive<String>) -> Self {
        label.into_live().bind(&self.label, &self.base);
        self
    }

    /// Which side the label sits on (default [`LabelSide::Right`]) — the row laid out from its end
    /// for a label on the left (CSS `row-reverse`), so the box stays the first Tab stop either way.
    #[heca_grid_ui_macros::prop]
    pub fn label_side(self, side: LabelSide) -> Self {
        self.direction(match side {
            LabelSide::Right => Direction::Row,
            LabelSide::Left => Direction::RowReverse,
        })
    }

    /// **What to do when the user flips it**, with the new state. Not told when the caller moves
    /// the value.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(self, f: impl Fn(bool) + 'static) -> Self {
        self.checked.on_change(f);
        self
    }
}

impl Component for Checkbox {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// **The colour its label inherits**: its own while enabled, the theme's `muted` at the
    /// controls' disabled share while disabled — the same faded content a disabled button shows.
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        if self.base.disabled.get_untracked() {
            let alpha = (metrics().control.disabled_content_alpha * 255.0).round() as u8;
            let muted = cx.theme().colors.muted.with_alpha(alpha);
            cx.with_content_color(muted, children);
        } else {
            children(cx);
        }
    }
}

impl Default for Checkbox {
    fn default() -> Self {
        Self::new()
    }
}

impl StyleExt for Checkbox {}

#[cfg(test)]
mod tests;
