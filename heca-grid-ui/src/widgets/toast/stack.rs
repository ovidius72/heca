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

use super::ToastClock;
use crate::builders::{BoundChildren, EventExt, LayoutExt, LiveValue, Parent, PlaceExt};
use crate::component::{Base, Component, Event, Handled};
use crate::style::SpaceExt as _;
use crate::style::{Align, Justify};
use crate::widgets::{Button, Toast, ToastPosition, ToastSpec};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, SignalWith, signal};
use std::cell::{Cell, RefCell};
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

/// Whether a card is still on screen — open, or dismissed and still leaving.
///
/// Asked of the component, not of a `Toast`: the answer lives in the [`Presence`] every animated
/// surface carries, so this works for whatever a future builder puts in the stack.
///
/// [`Presence`]: crate::animation::Presence
fn showing(card: &dyn Component) -> bool {
    card.presence()
        .map(|p| p.is_open() || p.is_leaving())
        .unwrap_or(true)
}

/// **What a card's action button reports** — which toast, and which of its actions by name.
///
/// Named because the shape is what a reader trips over, not the callback: `Rc<dyn Fn(u64, &str)>`
/// says nothing about which number is the toast and which string is the action.
type OnToastAction = Rc<dyn Fn(u64, &str)>;

/// **What a card's × reports** — which toast was dismissed.
type OnToastDismiss = Rc<dyn Fn(u64)>;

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

/// The layer's name among the stack's parts.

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
        // **Whether the pointer rests on a card is the column's hover**: the framework marks it
        // along the hit-test target's chain, and the column lets the pointer through between the
        // cards — so it is exactly "on a card", reported when it changes and only then.
        let on_a_card = column.base().pointer.hovered;
        let layer = crate::widgets::Overlay::new()
            .blocking(false)
            .keyboard(false)
            .decorated(false)
            .corner(position)
            .open(move || showing.get())
            // The panel is named by the layer, so the column it holds carries the stack's own name.
            .panel(crate::widgets::Flex::column().child(column.area(Self::CARDS)));
        let mut base = Base::new();
        base.on_change(
            move || on_a_card.get(),
            |stack: &mut Self, on| stack.report_hover(on),
        );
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
    /// [`Toast`] places itself with, so "top right" means the same thing said either way. It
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
        crate::component::area(self, Self::CARDS)
            .map_or(&[], |column| column.base().children.as_slice())
    }

    /// Did the pointer land on one of the cards?
    ///
    /// **Asked of the framework, not re-derived.** Hover is marked along the target's ancestor
    /// chain before the move is delivered, so a card that answers `hovered` is the card the
    /// pointer is on — including which one is on top and what is clipped away, neither of which a
    /// private `bounds.contains(pos)` could know.
    fn on_a_card(&self) -> bool {
        self.cards().iter().any(|c| c.base().hovered())
    }

    /// **The area the cards actually occupy** — the one definition of where this stack is, read by
    /// both [`hit_bounds`](Component::hit_bounds) and
    /// [`overlay_occludes`](Component::overlay_occludes) so they can never give different answers.
    ///
    /// `None` when nothing is showing: an empty stack is not on screen, so it must not stand
    /// between the pointer and the page.
    fn cards_rect(&self) -> Option<Rectangle> {
        self.cards()
            .iter()
            .filter(|c| showing(c.as_ref()))
            .map(|c| c.base().bounds)
            .reduce(|a, b| {
                let x0 = a.loc.x.min(b.loc.x);
                let y0 = a.loc.y.min(b.loc.y);
                let x1 = (a.loc.x + a.size.w).max(b.loc.x + b.size.w);
                let y1 = (a.loc.y + a.size.h).max(b.loc.y + b.size.h);
                Rectangle::new(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0))
            })
    }

    /// Publish the hover state, **only when it changes**.
    ///
    /// Writing every move would wake whatever reads the signal on every pixel of pointer travel,
    /// for an answer that is the same as it was.
    fn report_hover(&self, on_a_card: bool) {
        let Some(hovered) = self.cards.hovered.get() else {
            return;
        };
        if hovered.get_untracked() != on_a_card {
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

impl Component for ToastStack {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// Overlay-active while it has cards, so a host gives it input first — and passes everything
    /// through that misses them.
    fn overlay_active(&self) -> bool {
        !self.cards().is_empty()
    }

    /// The layer places the column in the window's corner; the stack only says how many cards
    /// fit the window.
    fn on_layout(&mut self) {
        // The layer stays open while a card is on screen — arriving, shown or leaving.
        let any = !self.cards().is_empty();
        if self.showing.get_untracked() != any {
            self.showing.set(any);
        }
        let vp = self.base.viewport;
        if vp.h.is_finite() && !self.cards().is_empty() {
            self.report_room(vp.h);
        }
    }

    /// A **card** occludes the points it covers (the stack draws above the page), even though the
    /// stack as a whole does not grab input: a host must not synthesize a page-level action (a
    /// context menu) under one. Points between and outside the cards are not occluded.
    ///
    /// It is the cards' own laid-out bounds, not a private layout pass — the engine placed them,
    /// and this reads where they landed. Same source as [`hit_bounds`](Component::hit_bounds), so
    /// the two answers cannot drift apart.
    fn overlay_occludes(&self, pos: Point) -> bool {
        self.cards_rect().is_some_and(|r| {
            r.contains(pos)
                && self
                    .cards()
                    .iter()
                    .any(|c| showing(c.as_ref()) && c.base().bounds.contains(pos))
        })
    }

    /// **The stack is a frame for placing cards, not a thing you can click.**
    ///
    /// Its cards sit in a layer in the window's corner, outside the stack's own box, so the box is
    /// the wrong answer to *where can this be clicked*. When the box once spanned the window,
    /// **every press anywhere in the app landed on the stack** and the chrome beneath it — sidebar
    /// rows included — stopped answering the mouse entirely, with nothing failing anywhere.
    ///
    /// So the input surface is the cards, and nothing when there are none. A widget whose box is
    /// bigger than what it draws owns this answer itself; `Overlay` states the same thing for its
    /// scrim and panel.
    fn hit_bounds(&self) -> Option<Rectangle> {
        self.cards_rect()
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
                match self.on_a_card() {
                    true => Handled::Yes,
                    false => Handled::No,
                }
            }
            _ => Handled::No,
        }
    }
}

/// **What a card is built with** — the stack's callbacks and the signals it shares with the host,
/// written by the builders in any order and read as each card is made.
#[derive(Default)]
struct Cards {
    max_lines: RefCell<Option<crate::builders::LiveValue<usize>>>,
    on_action: RefCell<Option<OnToastAction>>,
    on_dismiss: RefCell<Option<OnToastDismiss>>,
    hovered: Cell<Option<Signal<bool>>>,
}

impl Cards {
    /// Build a [`Toast`] from a spec, wiring its action/dismiss to the stack's
    /// id-tagged callbacks.
    ///
    /// **The stack does not choose how the action looks.** The spec carries the variant, so the
    /// developer raising a notification decides whether its action reads as primary, secondary or
    /// ghost — and one hardcoded face here cannot be wrong for every caller at once.
    fn card(&self, item: Signal<CardItem>) -> Toast {
        // The words, the hue, the icon, the body and the × follow the host's spec, so a card already
        // up shows what its spec says now.
        let action_cb = self.on_action.borrow().clone();
        let id = item.with_untracked(|(s, _)| s.id);
        let mut t = Toast::new(move || item.with(|(s, _)| s.title.clone()))
            .severity(move || item.with(|(s, _)| s.severity))
            .icon(move || item.with(|(s, _)| s.icon))
            .dismissible(move || item.with(|(s, _)| s.dismissible))
            .body_text(move || item.with(|(s, _)| s.body.clone().unwrap_or_default()))
            .follow_countdown(LiveValue::live(move || {
                item.with(|(s, clock)| s.countdown.map(|total| (total, *clock)))
            }))
            .progress(true)
            .action(crate::BoundChildren::keyed(
                move || item.with(|(s, _)| s.actions.clone()),
                |action| action.key.clone(),
                move |action| {
                    let cb = action_cb.clone();
                    Button::from(move || action.with(|a| a.label.clone()))
                        .variant(move || action.with(|a| a.variant))
                        .on_click(move |_| {
                            if let Some(cb) = &cb {
                                // syntax-ok: read on click, not at build; release the borrow before the host callback.
                                let key = action.with_untracked(|a| a.key.clone());
                                cb(id, &key);
                            }
                        })
                },
            ));
        if let Some(max_lines) = &*self.max_lines.borrow() {
            t = t.max_lines(max_lines.clone());
        }
        // A timed toast shows a countdown bar; a sticky one (no `countdown`) shows none. The stack
        // turns the library prop on and hands the bar the stack's hold-still signal, so it freezes
        // with the deadline while the pointer rests on a card.
        if let Some(hovered) = self.hovered.get() {
            t = t.countdown_paused(hovered);
        }
        {
            let cb = self.on_dismiss.borrow().clone();
            t = t.on_dismiss(move || {
                if let Some(f) = &cb {
                    f(id);
                }
            });
        }
        t
    }
}
