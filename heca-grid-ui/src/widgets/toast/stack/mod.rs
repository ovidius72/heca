//! [`ToastStack`] — an overlay that arranges a host-supplied set of notifications
//! into a corner stack.
//!
//! **Presentation only**, like every grid-ui widget: it does *not* own the
//! notification queue, lifetimes, auto-dismiss timers, or dedup — that business
//! logic is the **host application's** job. The host owns a
//! [`Signal<Vec<ToastSpec>>`](heca_reactive::Signal) (its render list); the
//! stack reflects it, **reconciling its cards by id** (so each keeps its hover,
//! flash and focus state and is never rebuilt), and reports interactions back via
//! [`on_dismiss(id)`](ToastStack::on_dismiss) / [`on_action(id)`](ToastStack::on_action).
//! The host then removes the id from its list (which reflows the rest).
//!
//! # The cards are real children
//!
//! They live in the tree, and **the engine lays them out**: a column in a light layer placed in the
//! window's corner, whose `justify`/`align` come from that corner, with its gap between the cards
//! and its margin as padding. Nothing here measures, positions, hit-tests or routes.
//!
//! It once kept them outside the tree, in a private list positioned by hand, and three things
//! followed from that — none of them fixable inside the card:
//!
//! - **No pick letters, ever.** The picker walks the laid-out tree, so a card that was not in it
//!   could not be lettered, and a notification's action was reachable by mouse alone.
//! - **No hover inside a card.** The framework marks hover along the hit-test target's ancestor
//!   chain; a hand-delivered move marks nothing, so a stacked card's action and × stayed dark
//!   under the pointer while an inline card's lit correctly.
//! - **Every layout and occlusion rule was a second copy**, and one had already drifted: the
//!   stack wrote a rect straight into the card's bounds, which placed the card and nothing
//!   inside it.
//!
//! Input contract, unchanged: it reports [`overlay_active`](Component::overlay_active) while it
//! has cards, so a host routes to it first; it **claims** what lands on a card — a click or a
//! move, because a card occludes the points it covers — and passes everything else through
//! (`Handled::No`), so cards block only the strip of UI they actually cover.

mod cards;

use super::ToastClock;
use crate::builders::{BoundChildren, EventExt, LayoutExt, Parent, PlaceExt};
use crate::component::{Base, Component, Event, Handled};
use crate::style::SpaceExt as _;
use crate::style::{Align, Justify};
use crate::widgets::{ToastPosition, ToastSpec};
use cards::Cards;
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
use std::rc::Rc;

type CardItem = (ToastSpec, Option<ToastClock>);

/// Use server-synchronized clocks without changing `ToastSpec` or rebuilding a card on restart.
/// A `None` clock uses the card's local lifetime, just like [`ToastStack::new`].
///
/// ```
/// use heca_grid_ui::{ToastClock, ToastSpec, ToastStack};
/// use heca_reactive::signal;
/// use std::time::{Duration, Instant};
/// let spec = ToastSpec::new(1, "Saved").countdown(Duration::from_secs(10));
/// let clock = ToastClock::Running { sampled_at: Instant::now(), remaining: Duration::from_secs(2) };
/// let stack = ToastStack::from(signal(vec![(spec, Some(clock))]));
/// ```
impl From<Signal<Vec<(ToastSpec, Option<ToastClock>)>>> for ToastStack {
    fn from(items: Signal<Vec<CardItem>>) -> Self {
        Self::build(move || items.get())
    }
}

/// An overlay that stacks host-supplied toasts in a corner. Presentation only.
pub struct ToastStack {
    base: Base,
    position: Signal<ToastPosition>,
    gap: Signal<crate::style::Space>,
    margin: Signal<crate::style::Space>,
    /// What each card is built with — written by the builders, read as each card is made.
    cards: Rc<Cards>,
    /// **How many cards fit** — see [`room`](Self::room).
    room: Option<Signal<usize>>,
    /// **Whether there is a card on screen**, arriving, shown or leaving — what keeps the layer
    /// open. An empty stack is a closed layer, so it stands between the pointer and nothing.
    showing: Signal<bool>,
}

#[heca_grid_ui_macros::props]
impl ToastStack {
    /// A new stack bound to the host's `items` signal (the render list it owns).
    pub fn new(items: Signal<Vec<ToastSpec>>) -> Self {
        Self::build(move || items.get().into_iter().map(|spec| (spec, None)).collect())
    }

    fn build(items: impl Fn() -> Vec<CardItem> + 'static) -> Self {
        // **The stack is the size of its cards, not the size of the window** — its box is left
        // `Auto`, as every box starts.
        //
        // It used to fill the viewport and shift itself into the corner, which made its box a
        // window-sized rectangle sitting in front of the whole app. Everything downstream of a box
        // then inherited that lie: it is what the pointer meets, what a wrapper hugs, and what a
        // parent reserves. The consequence was total and silent — every press anywhere in the app
        // hit-tested to an empty notification stack and the chrome beneath it stopped answering
        // the mouse. Fixing the stack's own input surface was not enough, because the
        // `KeyHintGroup` wrapped around it hugs the child and inherited the same window-sized box;
        // the only fix that ends the family is for the box to be honest.
        //
        // Anchoring does not need the box: the cards are shown in a light layer that places its
        // column in the window's corner itself. It does not take the keyboard or block the page,
        // and draws no frame of its own: each card is its own surface. Which end the cards pile
        // against and which side they hug follow the corner, so the engine arranges them.
        let position = signal(ToastPosition::default());
        let gap = signal(crate::style::Space::theme(crate::measure!(
            widgets.toast.default_gap
        )));
        let margin = signal(crate::style::Space::theme(crate::measure!(
            widgets.toast.default_margin
        )));
        let showing = signal(false);
        // The cards are the column's children, one per spec in the host's list, kept by id: a card
        // still listed keeps its hover, flash and focus; a new one plays its arrival, a gone one
        // its exit where it stood — the library's keyed list does all three.
        let cards = Rc::new(Cards::default());
        let made = cards.clone();
        let column = crate::widgets::Flex::column()
            // Between the cards, the page still answers the pointer.
            .pass_through(true)
            .child(BoundChildren::keyed(
                items,
                |(spec, _)| spec.id,
                move |item| made.card(item),
            ))
            .gap(move || gap.get())
            .padding(move || margin.get())
            .justify(move || match position.get().is_top() {
                true => Justify::Start,
                false => Justify::End,
            })
            .align(move || {
                let at = position.get();
                if at.is_centered() {
                    Align::Center
                } else if at.is_right() {
                    Align::End
                } else {
                    Align::Start
                }
            });
        let layer = crate::widgets::Overlay::new()
            .blocking(false)
            .keyboard(false)
            .decorated(false)
            .corner(position)
            .open(move || showing.get())
            // The panel is named by the layer, so the column it holds carries the stack's own name.
            .panel(
                crate::widgets::Flex::column()
                    .pass_through(true)
                    .child(column.area(Self::CARDS)),
            );
        let mut base = Base::container();
        base.children_input(Self::CARDS);
        Self {
            base: base.child(layer),
            position,
            gap,
            margin,
            cards,
            room: None,
            showing,
        }
    }

    /// Where in the window the stack sits (default [`ToastPosition::TopRight`]).
    ///
    /// **One vocabulary for the card and the stack** — `ToastPosition` is the same enum a single
    /// [`Toast`](super::Toast) places itself with, so "top right" means the same thing said either way. It
    /// replaced a separate four-member `ToastCorner`, which said the same thing in a second
    /// spelling and could not express the centre positions the card already had.
    #[heca_grid_ui_macros::prop]
    pub fn position(self, position: impl crate::builders::IntoLive<ToastPosition>) -> Self {
        position.into_live().show_in(self.position, &self.base);
        self
    }

    /// Gap between stacked toasts — pixels or a step, or one that changes.
    #[heca_grid_ui_macros::prop]
    pub fn gap(self, gap: impl crate::builders::IntoLive<crate::style::Space>) -> Self {
        gap.into_live().show_in(self.gap, &self.base);
        self
    }

    /// Inset from the viewport edges — pixels or a step, or one that changes.
    #[heca_grid_ui_macros::prop]
    pub fn margin(self, margin: impl crate::builders::IntoLive<crate::style::Space>) -> Self {
        margin.into_live().show_in(self.margin, &self.base);
        self
    }

    /// Called with the toast's id when its × is clicked. The host removes the id
    /// from its list (the stack reflows the rest).
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_dismiss(self, f: impl Fn(u64) + 'static) -> Self {
        *self.cards.on_dismiss.borrow_mut() = Some(Rc::new(f));
        self
    }

    /// Called with the toast's id **and the pressed action's key** when one of its actions is
    /// clicked. The key is the caller's own name for the act, straight from the spec — a card may
    /// offer several, so "which card" alone would not say what to do.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_action(self, f: impl Fn(u64, &str) + 'static) -> Self {
        *self.cards.on_action.borrow_mut() = Some(Rc::new(f));
        self
    }

    /// **Report whether the pointer is resting on a card**, into a signal the host owns.
    ///
    /// A stack is a place people *read* things and then reach for a button, so whoever owns the
    /// cards' lifetime usually wants to hold it still while the pointer is on one — otherwise a
    /// card can retire out from under the click that was aimed at it, which is exactly what a close
    /// button on a timed card invites.
    ///
    /// It is a **signal rather than a callback** because it is a state, not an act: the answer is
    /// true for as long as the pointer stays, whoever asks. The same shape
    /// [`open`](crate::widgets::KeyHintGroup::open) reads, in the other direction.
    ///
    /// The stack does not decide what pausing means — it has no clock and no idea what a card's
    /// lifetime is. It reports the fact; the owner of the lifetime acts on it.
    ///
    /// **Hover is asked of the framework, never re-derived**: it is marked along the hit-test
    /// target's ancestor chain before a move is delivered, so this accounts for which card is on
    /// top and what is clipped away — neither of which a private `bounds.contains(pos)` could know.
    #[heca_grid_ui_macros::host_only("reports native pointer state to a host signal")]
    pub fn hovered(self, hovered: Signal<bool>) -> Self {
        self.cards.hovered.set(Some(hovered));
        self
    }

    /// **Report how many cards fit the window's height** into a signal the host owns: the cards
    /// laid out tell how tall one is, and the window how tall the column may be. The host decides
    /// what to show with it — the stack only shows what it is given.
    #[heca_grid_ui_macros::host_only("reports native layout state to a host signal")]
    pub fn room(mut self, room: Signal<usize>) -> Self {
        self.room = Some(room);
        self
    }

    /// **The most lines a card's title and body may each take** — a count, or a value that
    /// changes (a config value the host owns), followed by every card, the ones already up
    /// included. Without one, a card takes as many lines as its text needs.
    ///
    /// The stack holds no number of its own: how much of a message is too much is the user's to
    /// say, so it comes in rather than being chosen here.
    #[heca_grid_ui_macros::prop]
    pub fn max_lines(self, max_lines: impl crate::builders::IntoLive<usize>) -> Self {
        *self.cards.max_lines.borrow_mut() = Some(max_lines.into_live());
        self
    }

    /// The name the column of cards carries — what finds it inside a tree.
    pub const CARDS: &'static str = "cards";

    /// **The cards, in the order they are shown** — empty before the first layout.
    pub fn cards(&self) -> &[crate::WidgetModel] {
        self.base.input_children()
    }

    /// Publish the hover state, **only when it changes**.
    ///
    /// Writing every move would wake whatever reads the signal on every pixel of pointer travel,
    /// for an answer that is the same as it was.
    fn report_hover(&self, on_a_card: bool) {
        let Some(hovered) = self.cards.hovered.get() else {
            return;
        };
        if hovered
            .try_get_untracked()
            .is_some_and(|was| was != on_a_card)
        {
            hovered.set(on_a_card);
        }
    }
}

impl ToastStack {
    /// Tell the [`room`](Self::room) how many cards of the tallest one's height fit
    /// in `height`, with the margin around the column and the gap between cards.
    fn report_room(&self, height: f64) {
        let Some(room) = self.room else {
            return;
        };
        let tallest = self
            .cards()
            .iter()
            .map(|c| c.base().bounds.size.h)
            .fold(0.0_f64, f64::max);
        if tallest <= 0.0 {
            return;
        }
        let font = self.base.font;
        let (gap, margin) = (
            f64::from(self.gap.get_untracked().resolve(font)),
            f64::from(self.margin.get_untracked().resolve(font)),
        );
        let fits = ((height - 2.0 * margin + gap) / (tallest + gap))
            .floor()
            .max(1.0) as usize;
        if room.get_untracked() != fits {
            room.set(fits);
        }
    }
}

#[crate::lifecycle]
impl ToastStack {
    fn on_mount(&self) {
        crate::component::reaction::follow_before_measure(
            self,
            |stack| {
                // A pass-through column is hovered only over a card.
                let hovered = stack.cards.hovered.get().and_then(|_| {
                    stack
                        .base
                        .input_panel()
                        .map(|column| column.base().pointer.hovered)
                });
                move || hovered.is_some_and(|value| value.get())
            },
            |stack, on| stack.report_hover(on),
        );
    }

    fn on_unmount(&self) {
        self.report_hover(false);
    }
}

#[crate::widget]
impl Component for ToastStack {
    fn hand_to(&mut self, kept: &mut dyn Component) {
        if let Some(old) = kept.as_any_mut().downcast_ref::<Self>()
            && old.cards.hovered.get() != self.cards.hovered.get()
        {
            old.report_hover(false);
        }
        crate::reconcile::refresh_native(self, kept);
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// The layer places the column in the window's corner; the stack only says how many cards
    /// fit the window.
    fn on_layout(&mut self) {
        // The layer stays open while a card is on screen — arriving, shown or leaving.
        let any = self.overlay_active();
        if self.showing.get_untracked() != any {
            self.showing.set(any);
        }
        let vp = self.base.viewport;
        if vp.h.is_finite() && any {
            self.report_room(vp.h);
        }
    }

    /// **A card claims the pointer over it, and the stack claims nothing else.**
    ///
    /// The cards are children, so the framework hit-tests them, hovers them and delivers to them.
    /// What is left for the stack is the one thing only it knows: that a point over a card belongs
    /// to the card and must not also reach the page behind. A move or a press that missed every
    /// card bubbles out unclaimed, which is how the UI underneath keeps working.
    fn on_event(&mut self, ev: &Event) -> Handled {
        match ev {
            Event::PointerMove(_) | Event::PointerDown(_) | Event::Click(_) => {
                match self
                    .base
                    .input_panel()
                    .is_some_and(|column| column.base().hovered())
                {
                    true => Handled::Yes,
                    false => Handled::No,
                }
            }
            _ => Handled::No,
        }
    }
}
