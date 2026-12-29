//! [`Choice`] — a **selectable container that carries a value and composes arbitrary content**.
//!
//! It is the option primitive: one `Choice` = one alternative the user can pick.
//! [`Select`](crate::widgets::Select) mounts them as its dropdown rows and
//! [`Tabs`](crate::widgets::Tabs) as its segments (and, later, `ContextMenu` / `CommandPalette` as
//! their entries) — so the *look* of an option is written once, here, and its *content* is whatever
//! the caller composes.
//!
//! # `Choice` vs a list [`Row`](super::Row)
//! Both are selectable, both compose their content, both are a single Tab stop. They differ in
//! shape and purpose:
//!
//! | | [`Row`](super::Row) (`RowVariant::List`) | [`Choice`] |
//! |---|---|---|
//! | Shape | a **row** of its own children | **any content**, hugging it |
//! | Carries | a label | a **value** — the thing chosen |
//! | Use for | sidebar / menu lists that look like rows | choosing among **alternatives**
//! (`Select`, `Tabs`) |
//!
//! Rule of thumb: if you're building a list of rows, use a list `Row`; if the user is **picking one
//! of several**, use `Choice`.
//!
//! # Content is children
//! `Choice` paints only its own chrome — the selected pill, the hover tint, the press flash, the
//! focus ring, all from the [`Theme`](crate::theme::Theme) — and lets the layout engine place its
//! children, which paint themselves. It publishes its **state color** via
//! [`PaintCx::with_content_color`], so an unstyled [`Label`]/[`Icon`](super::Icon)
//! inside tints with the selection and hover automatically, while a child with its own color (a
//! `Badge::danger`) keeps it.

use crate::builders::{LayoutExt, LiveValue, Parent, ToneExt};
use crate::component::{Base, Component, PaintCx};
use crate::style::{Align, Direction, Justify, Space};
use crate::widgets::Label;
use crate::widgets::options::{OptionGroup, OptionLook};
use heca_reactive::{Signal, SignalGet, SignalUpdate as _, signal};

use std::rc::{Rc, Weak};

#[derive(Clone)]
struct ChoiceParent {
    group: Weak<OptionGroup>,
    node: u64,
    container: u64,
}

impl PartialEq for ChoiceParent {
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node
            && self.container == other.container
            && Weak::ptr_eq(&self.group, &other.group)
    }
}

impl ChoiceParent {
    fn belongs_to(&self, layout_parent: Option<u64>) -> bool {
        layout_parent == Some(self.container) && self.group.strong_count() > 0
    }

    fn current(&self, layout_parent: Option<u64>) -> Option<(Rc<OptionGroup>, u64)> {
        self.group
            .upgrade()
            .filter(|group| layout_parent == Some(self.container) && group.contains(self.node))
            .map(|group| (group, self.node))
    }
}

struct ParentClick;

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
/// to this value — which is what lets a declarative author receive `{"value": "high"}` instead of
/// an opaque `1`.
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
    authored_selected: Signal<bool>,
    authored_cursor: Signal<bool>,
    parent: Signal<Option<ChoiceParent>>,
    layout_parent: Signal<Option<u64>>,
    /// The standalone event flags restored when the parent's click listener leaves.
    standalone_click: Option<(bool, bool)>,
}

#[heca_grid_ui_macros::props]
impl Choice {
    /// A new option standing for `value`, with **no content** — compose it with
    /// [`child`](Parent::child).
    pub fn new(value: impl Into<String>) -> Self {
        let cursor = signal(false);
        let selected = signal(false);
        let authored_selected = signal(false);
        let authored_cursor = signal(false);
        let parent = signal(None::<ChoiceParent>);
        let layout_parent = signal(None);
        let value = value.into();
        let selection = value.clone();
        let mut base = Base::new()
            .control(true)
            .reveal_while(cursor)
            .radius(heca_theme::RadiusToken::CONTROL)
            .dims_when_disabled(true);
        // One option = one Tab stop: focus never descends into the composed content.
        base.focus_barrier = true;
        base.layout_parent = Some(layout_parent);
        let disabled = base.disabled;
        base.relayout_on(move || {
            if parent.get().is_some() {
                let _ = disabled.get();
            }
        });
        LiveValue::live(move || {
            parent
                .get()
                .and_then(|parent| parent.current(layout_parent.get()))
                .map_or_else(
                    || authored_selected.get(),
                    |(group, _)| (group.chosen)(&selection),
                )
        })
        .paint_in(selected, &mut base);
        LiveValue::live(move || {
            parent
                .get()
                .and_then(|parent| parent.current(layout_parent.get()))
                .and_then(|(group, node)| group.cursor.as_ref().map(|cursor| cursor(node)))
                .unwrap_or_else(|| authored_cursor.get())
        })
        .paint_in(cursor, &mut base);
        let look = move || {
            parent
                .get()
                .and_then(|parent| parent.group.upgrade())
                .map_or(OptionLook::Own, |group| group.look)
        };
        // Content is laid out as a centered row. Padding and gap are the theme's, read at the
        // option's own size and font at every layout; the size cascades to the content.
        Self {
            base,
            value,
            selected,
            cursor,
            authored_selected,
            authored_cursor,
            parent,
            layout_parent,
            standalone_click: None,
        }
        .direction(Direction::Row)
        .content_style(move |_, cx| {
            crate::component::ContentStyle::new().color(if selected.get_untracked() {
                cx.accent()
            } else {
                cx.theme().colors.foreground
            })
        })
        .align(Align::Center)
        .justify(Justify::Start)
        .padding(Space::Theme(crate::measure!(widgets.choice.base_padding)))
        // A row of a dropdown list starts its content on the trigger's inset and stops short of the
        // chevron and the scrollbar lane; any other option keeps its own padding.
        .padding_left(move || match look() {
            OptionLook::Own => Space::Theme(crate::measure!(widgets.choice.base_padding)),
            OptionLook::ListRow => Space::theme(crate::measure!(widgets.select.padding_x)),
        })
        .padding_right(move || match look() {
            OptionLook::Own => Space::Theme(crate::measure!(widgets.choice.base_padding)),
            OptionLook::ListRow => Space::Calc(heca_theme::Calc::add(
                heca_theme::Term::Theme(crate::measure!(widgets.select.gutter)),
                heca_theme::Term::Theme(crate::measure!(widgets.choice.base_padding)),
            )),
        })
        .gap(Space::Theme(crate::measure!(widgets.choice.gap)))
    }

    /// Sugar for the common case: an option standing for `value`, showing `label`.
    ///
    /// Builds exactly the child a caller would compose by hand
    /// (`Choice::new(v).child(Label::new(l))`) — there is one content model, not a "simple mode".
    /// The text is fixed or one that changes — the values
    /// [`Label::new`](crate::widgets::Label::new) takes.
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
    pub fn selected(self, selected: impl crate::builders::IntoLive<bool>) -> Self {
        selected
            .into_live()
            .show_in(self.authored_selected, &self.base);
        self
    }

    /// **The keyboard's cursor is on this option** — a list whose cursor moves hands each option
    /// `move || cursor.get() == index`, and the option draws the cursor and asks to be kept in
    /// view. The same builder a [`Row`](super::Row) takes.
    #[heca_grid_ui_macros::prop]
    pub fn nav_selected(self, on: impl crate::builders::IntoLive<bool>) -> Self {
        on.into_live().show_in(self.authored_cursor, &self.base);
        self
    }

    /// Follow the current option set. A transfer changes the source and replaces only the
    /// parent's delegated listener; the choice's own declarations stay with it.
    pub(crate) fn join(&mut self, group: &Rc<OptionGroup>, container: u64) {
        let node = self.base.focus_id();
        let parent = ChoiceParent {
            group: Rc::downgrade(group),
            node,
            container,
        };
        if self.parent.get_untracked().as_ref() == Some(&parent) {
            return;
        }
        self.parent.set(Some(parent.clone()));
        self.release_parent_click();
        if group.pick.is_some() {
            self.standalone_click = Some((self.base.activatable, self.base.focusable));
            let layout_parent = self.layout_parent;
            crate::builders::listen_owned::<ParentClick>(
                self,
                crate::event::EventKind::Click,
                move |_| {
                    if let Some((group, node)) = parent.current(layout_parent.get_untracked())
                        && let Some(pick) = &group.pick
                    {
                        pick(node);
                    }
                },
            );
        }
    }

    fn release_parent_click(&mut self) {
        if let Some((activatable, focusable)) = self.standalone_click.take() {
            crate::builders::release_owned::<ParentClick>(&mut self.base, activatable, focusable);
        }
    }

    /// Whether it shows itself chosen — what a test of the strip or list holding it reads.
    #[cfg(test)]
    pub(crate) fn state(&self) -> Signal<bool> {
        self.selected
    }

    /// The hover-state signal.
    pub fn hovered(&self) -> Signal<bool> {
        self.base.pointer.hovered
    }
}

#[crate::lifecycle]
impl Choice {
    fn on_mount(&self) {
        crate::component::reaction::when_before_measure(
            self,
            |choice| {
                let (parent, layout_parent) = (choice.parent, choice.layout_parent);
                move || {
                    let container = layout_parent.get();
                    parent
                        .get()
                        .is_some_and(|parent| !parent.belongs_to(container))
                }
            },
            |choice| {
                choice.parent.set(None);
                choice.release_parent_click();
            },
        );
    }
}

#[crate::widget]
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
}

/// Content is children: `.child(..)` appends any component (the [`labeled`](Choice::labeled) sugar
/// builds the same child).
impl Parent for Choice {}

#[test]
fn a_departure_queued_before_removal_cannot_run_on_a_detached_choice() {
    let mut choice = Choice::new("one");
    let mut layout = crate::LayoutEngine::new();
    let size = crate::Size::new(200., 100.);
    layout.compute(&mut choice, size);
    choice.parent.set(Some(ChoiceParent {
        group: Weak::new(),
        node: choice.base.focus_id(),
        container: choice.base.focus_id(),
    }));
    crate::component::lifecycle::unmount_tree(&mut choice);
    crate::component::reaction::run_due(&mut choice);
    assert!(choice.parent.get_untracked().is_some());
    layout.compute(&mut choice, size);
    assert!(choice.parent.get_untracked().is_none());
}
