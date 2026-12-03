//! [`Choice`] — a **selectable container that carries a value and composes arbitrary content**.
//!
//! It is the option primitive: one `Choice` = one alternative the user can pick.
//! [`Select`](crate::widgets::Select) mounts them as its dropdown rows and [`Tabs`](crate::widgets::Tabs) as
//! its segments (and, later, `ContextMenu` / `CommandPalette` as their entries) — so the *look* of an option
//! is written once, here, and its *content* is whatever the caller composes.
//!
//! # `Choice` vs a list [`Row`](super::Row)
//! Both are selectable, both compose their content, both are a single Tab stop. They differ in
//! shape and purpose:
//!
//! | | [`Row`](super::Row) (`RowVariant::List`) | [`Choice`] |
//! |---|---|---|
//! | Shape | a **row** of its own children | **any content**, hugging it |
//! | Carries | a label | a **value** — the thing chosen |
//! | Use for | sidebar / menu lists that look like rows | choosing among **alternatives** (`Select`, `Tabs`) |
//!
//! Rule of thumb: if you're building a list of rows, use a list `Row`; if the user is **picking one of
//! several**, use `Choice`.
//!
//! # Content is children
//! `Choice` paints only its own chrome — the selected pill, the hover tint, the press flash, the
//! focus ring, all from the [`Theme`](crate::theme::Theme) — and lets the layout engine place its
//! children, which paint themselves. It publishes its **state color** via
//! [`PaintCx::with_content_color`], so an unstyled [`Label`]/[`Icon`](super::Icon)
//! inside tints with the selection and hover automatically, while a child with its own color (a
//! `Badge::danger`) keeps it.

use crate::builders::{LayoutExt, Parent};
use crate::component::{Base, Component, PaintCx};
use crate::style::{Align, Direction, Justify, Space};
use crate::widgets::Label;
use heca_reactive::{Signal, SignalGet, signal};

/// A selectable option: **a value plus composed content**.
///
/// Construct it with a value and give it content; the widget owns selection chrome and input
/// (click / `Enter` / `Space`), the caller owns what it looks like inside.
///
/// ```ignore
/// // Sugar: a plain text option.
/// Choice::labeled("high", "HIGH")
///
/// // Composed: any tree, any depth. The Icon + Label inherit the option's state color.
/// Choice::new("high")
///     .child(Flex::row().gap(6.0)
///         .child(Icon::new(Glyph::Warning))
///         .child(Label::new("HIGH")))
///     .selected(true)
/// ```
///
/// The **value** is what the choice *means* (`"high"`), independent of what it *shows* (an icon and
/// the word `HIGH`). Its consumers report the chosen option by index; the host maps that index back
/// to this value — which is what lets a declarative author receive `{"value": "high"}` instead of an
/// opaque `1`.
pub struct Choice {
    base: Base,
    /// The value this option stands for. A plain `String` on purpose: `heca-grid-ui` never depends
    /// on the app (or its `PropValue`), so the widget stores the value in the one shape both sides
    /// can speak. The host converts to/from richer types at its boundary.
    value: String,
    /// Selected (chosen) — a tinted pill + accent content.
    selected: Signal<bool>,
    /// **The list's keyboard cursor is on this option** — set by the list that holds it (a
    /// `Select`), which moves one cursor over many options. The option draws it, so it is clipped
    /// and scrolled with the option, and asks an enclosing scroll region to keep it in view.
    cursor: Signal<bool>,
    /// Whether the cursor here should be brought into view: `true` while the keyboard moved it,
    /// `false` while the pointer did — what you point at is already visible, and scrolling it would
    /// move it out from under the mouse (the same rule as [`Row::reveal_when`](super::Row)).
    reveal: Signal<bool>,
}

#[heca_grid_ui_macros::props]
impl Choice {
    /// A new option standing for `value`, with **no content** — compose it with
    /// [`child`](Parent::child).
    pub fn new(value: impl Into<String>) -> Self {
        let mut base = Base::new()
            .radius(heca_theme::RadiusToken::CONTROL)
            .dims_when_disabled(true);
        // One option = one Tab stop: focus never descends into the composed content.
        base.focus_barrier = true;
        // Content is laid out as a centered row. Padding and gap are the theme's, read at the
        // option's own size and font at every layout; the size cascades to the content.
        Self {
            base,
            value: value.into(),
            selected: signal(false),
            cursor: signal(false),
            reveal: signal(true),
        }
        .direction(Direction::Row)
        .align(Align::Center)
        .justify(Justify::Start)
        .padding(Space::Theme(crate::measure!(widgets.choice.base_padding)))
        .gap(Space::Theme(crate::measure!(widgets.choice.gap)))
    }

    /// Sugar for the common case: an option standing for `value`, showing `label`.
    ///
    /// Builds exactly the child a caller would compose by hand (`Choice::new(v).child(Label::new(l))`)
    /// — there is one content model, not a "simple mode".
    /// The text is fixed or one that changes — the values [`Label::new`](crate::widgets::Label::new) takes.
    pub fn labeled(
        value: impl Into<String>,
        label: impl crate::builders::IntoLive<String>,
    ) -> Self {
        Self::new(value).child(Label::new(label))
    }

    /// The value this option stands for.
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Set the selected (chosen) state.
    ///
    /// HTML `<option selected>`.
    #[heca_grid_ui_macros::prop]
    pub fn selected(mut self, selected: impl crate::builders::IntoLive<bool>) -> Self {
        selected.into_live().paint_in(self.selected, &mut self.base);
        self
    }

    /// The selected-state signal — bind it so a container can flip the selection **in place**,
    /// without rebuilding the tree.
    pub fn state(&self) -> Signal<bool> {
        self.selected
    }

    /// The hover-state signal.
    pub fn hovered(&self) -> Signal<bool> {
        self.base.pointer.hovered
    }
}

/// What the list holding an option drives: its keyboard cursor.
impl Choice {
    /// The cursor-state signal — the list holding this option sets it to show its keyboard cursor
    /// here.
    pub(crate) fn cursor_state(&self) -> Signal<bool> {
        self.cursor
    }

    /// Bring the cursor into view only while `allowed` is `true` (see the field).
    pub(crate) fn reveal_when(mut self, allowed: Signal<bool>) -> Self {
        self.reveal = allowed;
        self
    }
}

impl Component for Choice {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        let selected = self.selected.get_untracked();
        let radius = self.base.corner(cx.theme());
        let (accent, foreground, ia) = {
            let t = cx.theme();
            (cx.accent(), t.colors.foreground, t.colors.interaction)
        };
        let b = self.base.bounds;

        // The list's cursor, under the option's own state: the container's chrome, drawn by the
        // option so it is clipped and scrolled with it.
        if self.cursor.get_untracked() {
            cx.rect(b, accent.with_alpha(ia.hilite), None, radius, None);
        }
        // Chrome: a tinted pill when chosen, a faint one on hover. Same interaction tokens as
        // a list `Row`, so an option and a list row read as the same family.
        if selected {
            cx.rect(b, accent.with_alpha(ia.row_active_fill), None, radius, None);
        } else if self.base.hovered() {
            cx.rect(
                b,
                foreground.with_alpha(ia.row_hover_fill),
                None,
                radius,
                None,
            );
        }
    }

    /// The composed content paints itself, under the option's state color: chosen → accent,
    /// otherwise the foreground. Unstyled `Label`/`Icon` children inherit it (a child with its own
    /// color keeps that), which is what makes an icon+label option tint as one thing.
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        let content_color = if self.selected.get_untracked() {
            cx.accent()
        } else {
            cx.theme().colors.foreground
        };
        cx.with_content_color(content_color, children);
    }

    fn is_control(&self) -> bool {
        true
    }

    /// The list's cursor is here: an enclosing scroll region keeps it in view — unless the pointer
    /// put it here.
    fn wants_visible(&self) -> bool {
        let cursor = self.cursor.get_untracked() || self.base.focused_by_keyboard();
        cursor && self.reveal.get_untracked()
    }
}

impl LayoutExt for Choice {}
/// Content is children: `.child(..)` appends any component (the [`labeled`](Choice::labeled) sugar
/// builds the same child).
impl Parent for Choice {}
