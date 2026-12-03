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
//! They live in `base.children`, and **the engine lays them out**: the stack is a
//! viewport-sized box whose `justify`/`align` come from its corner, with its gap between the
//! cards and its margin as padding. Nothing here measures, positions, hit-tests or routes.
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

use crate::builders::IntoChildren as _;
use crate::builders::{EventExt, LayoutExt, Parent, PlaceExt};
use crate::component::{Base, Component, Event, Handled};
use crate::style::SpaceExt as _;
use crate::style::{Align, Justify, Length};
use crate::widgets::{Button, Toast, ToastPosition, ToastSpec};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate};
use std::rc::Rc;

/// One card's bookkeeping — its identity, and whether it is on its way out.
///
/// Parallel to `base.children` by index. It is two facts and not a widget handle: the card itself
/// is in the tree, where the engine, the pointer and the picker can all reach it.
struct Slot {
    id: u64,
    /// Its id has gone from the host's list and its exit is playing. It keeps its place until the
    /// gesture has finished, which is what gives the exit something to play over.
    leaving: bool,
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

/// An overlay that stacks host-supplied toasts in a corner. Presentation only.
pub struct ToastStack {
    base: Base,
    items: Signal<Vec<ToastSpec>>,
    position: ToastPosition,
    gap: crate::style::Space,
    margin: crate::style::Space,
    on_dismiss: Option<Rc<dyn Fn(u64)>>,
    on_action: Option<OnToastAction>,
    /// **Is the pointer resting on one of the cards** — see [`hovered_signal`](Self::hovered_signal).
    hovered: Option<Signal<bool>>,
    /// The line cap every card is built with — see [`max_lines_signal`](Self::max_lines_signal).
    max_lines: Option<Signal<usize>>,
    /// **How many cards fit** — see [`room_signal`](Self::room_signal).
    room: Option<Signal<usize>>,
    /// One per card, same index — see [`Slot`].
    slots: Vec<Slot>,
    /// **Whether there is a card on screen**, arriving, shown or leaving — what keeps the layer
    /// open. An empty stack is a closed layer, so it stands between the pointer and nothing.
    showing: Signal<bool>,
}

/// The layer's name among the stack's parts.
const LAYER_AREA: &str = "layer";

#[heca_grid_ui_macros::props]
impl ToastStack {
    /// A new stack bound to the host's `items` signal (the render list it owns).
    pub fn new(items: Signal<Vec<ToastSpec>>) -> Self {
        let mut base = Base::new();
        // **The stack is the size of its cards, not the size of the window.**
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
        // Anchoring does not need the box: the cards are shown in a light layer
        // (`ensure_layer`) that places its column in the window's corner itself.
        base.style.layout.width = Length::Auto;
        base.style.layout.height = Length::Auto;
        Self {
            base,
            items,
            position: ToastPosition::default(),
            gap: crate::style::Space::theme(crate::measure!(widgets.toast.default_gap)),
            margin: crate::style::Space::theme(crate::measure!(widgets.toast.default_margin)),
            on_dismiss: None,
            on_action: None,
            hovered: None,
            max_lines: None,
            room: None,
            slots: Vec::new(),
            showing: heca_reactive::signal(false),
        }
    }

    /// Where in the window the stack sits (default [`ToastPosition::TopRight`]).
    ///
    /// **One vocabulary for the card and the stack** — `ToastPosition` is the same enum a single
    /// [`Toast`] places itself with, so "top right" means the same thing said either way. It
    /// replaced a separate four-member `ToastCorner`, which said the same thing in a second
    /// spelling and could not express the centre positions the card already had.
    #[heca_grid_ui_macros::prop]
    pub fn position(mut self, position: ToastPosition) -> Self {
        self.position = position;
        self
    }

    /// Gap between stacked toasts (logical px).
    #[heca_grid_ui_macros::prop]
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.into();
        self
    }

    /// Inset from the viewport edges (logical px).
    #[heca_grid_ui_macros::prop]
    pub fn margin(mut self, margin: f32) -> Self {
        self.margin = margin.into();
        self
    }

    /// Called with the toast's id when its × is clicked. The host removes the id
    /// from its list (the stack reflows the rest).
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_dismiss(mut self, f: impl Fn(u64) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Called with the toast's id **and the pressed action's key** when one of its actions is
    /// clicked. The key is the caller's own name for the act, straight from the spec — a card may
    /// offer several, so "which card" alone would not say what to do.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_action(mut self, f: impl Fn(u64, &str) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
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
    pub fn hovered_signal(mut self, hovered: Signal<bool>) -> Self {
        self.hovered = Some(hovered);
        self
    }

    /// **Report how many cards fit the window's height** into a signal the host owns: the cards
    /// laid out tell how tall one is, and the window how tall the column may be. The host decides
    /// what to show with it — the stack only shows what it is given.
    #[heca_grid_ui_macros::host_only("reports native layout state to a host signal")]
    pub fn room_signal(mut self, room: Signal<usize>) -> Self {
        self.room = Some(room);
        self
    }

    /// **The most lines a card's title and body may each take**, read from a signal the host owns
    /// (a config value) at the moment each card is built. Without one, a card takes as many lines
    /// as its text needs.
    ///
    /// The stack holds no number of its own: how much of a message is too much is the user's to
    /// say, so it comes in, like [`hovered_signal`](Self::hovered_signal), rather than being chosen
    /// here. A card that is already up keeps the cap it was built with.
    #[heca_grid_ui_macros::host_only("bound to a live host signal, which static data cannot drive")]
    pub fn max_lines_signal(mut self, max_lines: Signal<usize>) -> Self {
        self.max_lines = Some(max_lines);
        self
    }

    /// **The layer the cards are shown in** — an [`Overlay`](crate::widgets::Overlay) in the
    /// window's corner, built once, when the builders have all run. It does not take the keyboard
    /// or block the page, and draws no frame of its own: each card is its own surface. Its panel
    /// is the column of cards — which end they pile against and which side they hug follow the
    /// corner, so the engine arranges them and there is no arithmetic here.
    fn ensure_layer(&mut self) {
        if self.base.child_area(LAYER_AREA).is_some() {
            return;
        }
        let column = crate::widgets::Flex::column()
            .gap(self.gap)
            .padding(self.margin)
            .justify(match self.position.is_top() {
                true => Justify::Start,
                false => Justify::End,
            })
            .align(if self.position.is_centered() {
                Align::Center
            } else if self.position.is_right() {
                Align::End
            } else {
                Align::Start
            });
        let showing = self.showing;
        let layer = crate::widgets::Overlay::new()
            .blocking(false)
            .keyboard(false)
            .decorated(false)
            .corner(self.position)
            .open(move || showing.get())
            // The panel is named by the layer, so the column it holds carries the stack's own name.
            .panel(crate::widgets::Flex::column().child(column.area(Self::CARDS)))
            .area(LAYER_AREA);
        crate::WidgetModel::new(layer).attach(&mut self.base);
    }

    /// The name the column of cards carries — what finds it inside a tree.
    pub const CARDS: &'static str = "cards";

    /// **The cards, in the order they are shown** — empty before the first layout.
    pub fn cards(&self) -> &[crate::WidgetModel] {
        crate::component::area(self, Self::CARDS)
            .map_or(&[], |column| column.base().children.as_slice())
    }

    fn cards_mut(&mut self) -> Option<&mut Vec<crate::WidgetModel>> {
        self.ensure_layer();
        crate::component::area_slot(&mut self.base, Self::CARDS)
            .map(|column| &mut column.base_mut().children)
    }

    /// Keep the layer open while any card is on screen.
    fn sync_showing(&self) {
        let any = !self.cards().is_empty();
        if self.showing.get_untracked() != any {
            self.showing.set(any);
        }
    }

    /// Build a [`Toast`] from a spec, wiring its action/dismiss to the stack's
    /// id-tagged callbacks.
    ///
    /// **The stack does not choose how the action looks.** The spec carries the variant, so the
    /// developer raising a notification decides whether its action reads as primary, secondary or
    /// ghost — and one hardcoded face here cannot be wrong for every caller at once.
    fn build(&self, spec: &ToastSpec) -> Toast {
        let mut t = Toast::new(spec.title.clone()).severity(spec.severity);
        if let Some(max_lines) = self.max_lines {
            t = t.max_lines(max_lines.get_untracked());
        }
        if let Some(g) = spec.icon {
            t = t.icon(g);
        }
        if let Some(b) = &spec.body {
            t = t.body_text(b.clone());
        }
        for action in &spec.actions {
            let cb = self.on_action.clone();
            let id = spec.id;
            let key = action.key.clone();
            t = t.action(
                Button::new(action.label.clone())
                    .variant(action.variant)
                    .on_click(move |_| {
                        if let Some(f) = &cb {
                            f(id, &key);
                        }
                    }),
            );
        }
        t = t.dismissible(spec.dismissible);
        // A timed toast shows a countdown bar; a sticky one (no `countdown`) shows none. The stack
        // turns the library prop on and hands the bar the stack's hold-still signal, so it freezes
        // with the deadline while the pointer rests on a card.
        if let Some(lifetime) = spec.countdown {
            t = t.countdown(lifetime).progress(true);
            if let Some(hovered) = self.hovered {
                t = t.countdown_paused(hovered);
            }
        }
        if spec.dismissible {
            let cb = self.on_dismiss.clone();
            let id = spec.id;
            t = t.on_dismiss(move || {
                if let Some(f) = &cb {
                    f(id);
                }
            });
        }
        t
    }

    /// Reconcile the children against the host's list: ask a card whose id has gone to **leave**,
    /// drop it once its exit has played, build one for a spec that has none yet, and put the live
    /// cards back in the host's order.
    ///
    /// **A leaving card keeps its slot.** It is no longer in the host's list, so it has no place
    /// in that order — and moving it while it plays its exit would slide it sideways on the way
    /// out.
    fn reconcile(&mut self) {
        let specs = self.items.get_untracked();
        let Some(_) = self.cards_mut() else {
            return;
        };

        // 1. A card the host has dropped is asked to leave. Once, on the frame its id goes.
        let slots = &mut self.slots;
        let cards = cards_of(&mut self.base);
        for (slot, card) in slots.iter_mut().zip(cards.iter_mut()) {
            if !slot.leaving && !specs.iter().any(|s| s.id == slot.id) {
                card.close();
                slot.leaving = true;
            }
        }

        // 2. A card that has finished leaving is gone.
        self.drop_finished();

        // 3. A spec with no card yet gets one, closed, so its arrival plays.
        for spec in &specs {
            if !self.slots.iter().any(|s| s.id == spec.id) {
                let card = self.build(spec).default_open(false);
                self.slots.push(Slot {
                    id: spec.id,
                    leaving: false,
                });
                cards_of(&mut self.base).push(crate::WidgetModel::new(card));
                // A new card has to be measured and placed before it can arrive.
                self.base.mark_needs_layout();
            }
        }

        // 4. The live cards take the host's order; the leaving ones hold the slots they are in.
        let mut order: Vec<usize> = (0..self.slots.len()).collect();
        let live: Vec<usize> = order
            .iter()
            .copied()
            .filter(|&i| !self.slots[i].leaving)
            .collect();
        let mut wanted: Vec<usize> = live.clone();
        wanted.sort_by_key(|&i| {
            specs
                .iter()
                .position(|s| s.id == self.slots[i].id)
                .unwrap_or(usize::MAX)
        });
        for (at, from) in live.iter().zip(wanted) {
            order[*at] = from;
        }
        if order.iter().enumerate().any(|(at, from)| at != *from) {
            let mut slots: Vec<Option<Slot>> = self.slots.drain(..).map(Some).collect();
            let mut cards: Vec<Option<crate::WidgetModel>> =
                cards_of(&mut self.base).drain(..).map(Some).collect();
            for from in order {
                self.slots
                    .push(slots[from].take().expect("each index is used once"));
                cards_of(&mut self.base).push(cards[from].take().expect("each index is used once"));
            }
        }

        // 5. Everything in the list is on screen. A card built closed opens on its first
        //    reconcile, which is what plays its arrival rather than cutting it in.
        let slots = &mut self.slots;
        for (slot, card) in slots.iter_mut().zip(cards_of(&mut self.base).iter_mut()) {
            if !slot.leaving && !showing(card.as_ref()) {
                card.show();
            }
        }
        self.sync_showing();
    }

    /// Drop the cards whose exit has played out.
    ///
    /// Called on both sides of the tick — before, so a card the host dropped on an earlier frame
    /// is gone, and after, so one whose gesture ended on *this* tick goes with it rather than
    /// lingering a frame.
    fn drop_finished(&mut self) {
        let mut i = 0;
        while i < self.slots.len() {
            if self.slots[i].leaving && !showing(self.cards()[i].as_ref()) {
                self.slots.remove(i);
                cards_of(&mut self.base).remove(i);
                // **The tree just changed shape, so the cards below must move up.** A repaint
                // cannot do it — they are still laid out around the card that has gone.
                self.base.mark_needs_layout();
            } else {
                i += 1;
            }
        }
        self.sync_showing();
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
    /// between the pointer and the page — its box still spans the window, because that is what
    /// anchors a card to a corner.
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
        let Some(hovered) = self.hovered else { return };
        if hovered.get_untracked() != on_a_card {
            hovered.set(on_a_card);
        }
    }
}

impl ToastStack {
    /// Tell the [`room_signal`](Self::room_signal) how many cards of the tallest one's height fit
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
            f64::from(self.gap.resolve(font)),
            f64::from(self.margin.resolve(font)),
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

    fn remeasure(&mut self) {
        self.ensure_layer();
        self.reconcile();
    }

    /// Overlay-active while it has cards, so a host gives it input first — and passes everything
    /// through that misses them.
    fn overlay_active(&self) -> bool {
        !self.cards().is_empty()
    }

    /// The layer places the column in the window's corner; the stack only says how many cards
    /// fit the window.
    fn on_layout(&mut self) {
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
    /// Its box is the whole window on purpose — that is how "top right" means the *screen's* top
    /// right rather than whatever slot a parent handed it (see [`on_layout`](Component::on_layout)).
    /// The box is therefore the wrong answer to *where can this be clicked*: taking the default put
    /// a window-sized target above the page, so **every press anywhere in the app landed on the
    /// stack** and the chrome beneath it — sidebar rows included — stopped answering the mouse
    /// entirely, with nothing failing anywhere.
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
                let on_a_card = self.on_a_card();
                self.report_hover(on_a_card);
                match on_a_card {
                    true => Handled::Yes,
                    false => Handled::No,
                }
            }
            // **The pointer leaving is a hover ending, and no move reports it.** Moving off a card
            // onto empty space is covered above — `on_a_card` simply goes false — but the pointer
            // leaving the window *over* a card sends no further moves at all. Without this the
            // stack stays hovered for good, and whatever holds still for it never resumes.
            Event::PointerLeave(_) => {
                self.report_hover(self.on_a_card());
                Handled::No
            }
            _ => Handled::No,
        }
    }

    // syntax-ok: kept until this widget follows its values through the library
    fn advance(&mut self, _dt: f32) -> bool {
        self.reconcile();
        // **Publish hover from the framework's own state, every frame — not only on a move the
        // stack happens to receive.** A move that leaves a card for the content below is delivered
        // to that content and its ancestors, never to the stack, so `on_event` would never see the
        // pointer go. But the framework has already cleared the card's `hovered` along the way, so
        // reading it here is always current. Without this the stack stayed hovered for good once the
        // pointer left a card downward, and a held countdown never resumed. A card reads it on its
        // next frame.
        self.report_hover(self.on_a_card());
        // The cards are in its subtree and the library's walk has just moved them; a card whose exit
        // ended this frame is dropped now.
        self.drop_finished();
        false
    }
}

impl LayoutExt for ToastStack {}

/// The cards inside `base`'s layer — a free function, so a caller can hold the stack's other fields
/// while it walks them.
fn cards_of(base: &mut Base) -> &mut Vec<crate::WidgetModel> {
    let column = crate::component::area_slot(base, ToastStack::CARDS)
        .expect("the layer is built before any card");
    &mut column.base_mut().children
}
