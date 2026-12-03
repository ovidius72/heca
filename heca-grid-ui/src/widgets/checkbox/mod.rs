//! [`Checkbox`] — a boolean change widget: a bordered square that fills with a glowing accent
//! indicator (popping in from the centre) when checked, beside an optional label. Shares the
//! change-widget pattern with [`Toggle`](super::Toggle): flipping it emits
//! `Action::value("checkbox-change", SignalData::Bool(new))` to an
//! [`on_change`](Checkbox::on_change) handler.
//!
//! **HTML's `<label>` with its `<input type="checkbox">`.** The box is a part of its own — the
//! control: one Tab stop, one pick letter, flashed, dimmed and ringed by the library on the box
//! alone. The checkbox is a row of that box and a [`Label`], laid out by the library; a click on the
//! label (anywhere outside the box) clicks the box ([`EventCx::click_part`](crate::event::EventCx::click_part)),
//! as a `<label>` clicks its input — and the checkbox's one pick letter is the row's, so picking it
//! clicks the box the same way. While disabled the box is dimmed and the label muted.
//!
//! ```ignore
//! Checkbox::new().checked(settings.confirm_quit).label("Confirm quit")
//! ```

mod box_part;

use crate::action::{Action, SignalData};
use crate::builders::{EventExt, HintExt, LayoutExt, PlaceExt, PresenceExt, StyleExt};
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::style::{Align, Direction};
use crate::widgets::Label;
use box_part::CheckboxBox;
use heca_reactive::{Signal, SignalGet, SignalUpdate, SignalWith, signal};
use std::cell::RefCell;
use std::rc::Rc;

/// The area the box sits in — the part a click on the label clicks.
const BOX_AREA: &str = "box";
/// The area the label sits in.
const LABEL_AREA: &str = "label";

/// What a flip tells: the handler [`on_change`](Checkbox::on_change) set, shared with the box that
/// flips, so setting it again replaces it.
type ChangeHandler = Rc<RefCell<Option<Box<dyn Fn(Action)>>>>;

/// **The input's activation behaviour**: flip the state (the mark follows it) and tell the handler.
fn flip(checked: Signal<bool>, on_change: &ChangeHandler) {
    let new = !checked.get_untracked();
    checked.set(new);
    if let Some(f) = on_change.borrow().as_ref() {
        f(Action::value("checkbox-change", SignalData::Bool(new)));
    }
}

/// Which side of the box the [`Checkbox`] label sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum LabelSide {
    /// Label to the right of the box (default).
    #[default]
    Right,
    /// Label to the left of the box.
    Left,
}

/// A boolean checkbox with an optional, clickable label. Emits `checkbox-change` with the new
/// [`bool`] when it flips (a click on the box or the label, the `activate` keys or its pick letter).
pub struct Checkbox {
    base: Base,
    /// Checked state, exposed reactively via [`state`](Checkbox::state).
    checked: Signal<bool>,
    /// The label's text; the label leaves the row while it is empty.
    label: Signal<String>,
    on_change: ChangeHandler,
}

#[heca_grid_ui_macros::props]
impl Checkbox {
    /// A new checkbox, unchecked and label-less by default.
    pub fn new() -> Self {
        let checked = signal(false);
        let text = signal(String::new());
        let on_change: ChangeHandler = Rc::default();
        let base = Base::new();
        let disabled = base.disabled;
        // The box is the control and follows the checkbox's own `disabled` — the same value.
        let part = CheckboxBox::new(checked, Rc::clone(&on_change))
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
            on_change,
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

    /// **Whether it is checked** — fixed, or the caller's own state: a `Signal<bool>` is kept equal
    /// both ways, so setting it checks the box and a click writes it (a controlled input). Before the
    /// checkbox is first laid out the mark starts where the state is; after, it fills or empties.
    ///
    /// ```ignore
    /// Checkbox::new().checked(settings.confirm_quit).label("Confirm quit")
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn checked(self, checked: impl crate::builders::IntoLive<bool>) -> Self {
        checked.into_live().bind(&self.checked, &self.base);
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

    /// Set the change handler. Receives `Action::value("checkbox-change",
    /// SignalData::Bool(new_state))` each time the box is toggled.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(self, f: impl Fn(Action) + 'static) -> Self {
        *self.on_change.borrow_mut() = Some(Box::new(f));
        self
    }

    /// The checked-state signal — bind UI to it reactively.
    pub fn state(&self) -> Signal<bool> {
        self.checked
    }

    /// Current checked state (untracked read).
    pub fn is_checked(&self) -> bool {
        self.checked.get_untracked()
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

impl LayoutExt for Checkbox {}
impl StyleExt for Checkbox {}

#[cfg(test)]
mod tests;
