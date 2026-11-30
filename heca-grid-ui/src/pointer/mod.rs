//! **The pointer stream, resolved once.**
//!
//! A host reports device facts: the pointer is here, a button went down, the wheel turned. Widgets
//! need something else entirely — *this widget was clicked*, *the pointer just left me*, *that was
//! the second click*, *a drag is passing over me*. Everything in between is this module.
//!
//! ```text
//! Event::Raw(RawPointer)
//!        │
//!        ├─ hit_test ─────────► the target, and the path of ancestors above it
//!        ├─ hover diff ───────► PointerEnter / PointerLeave
//!        ├─ press/release pair ► PointerDown / PointerUp / Click / DoubleClick / RightClick …
//!        ├─ drag threshold ───► DragStart / Drag / DragEnter / DragOver / DragLeave / Drop / DragEnd
//!        └─ delivery ─────────► capture down the path, then bubble back up
//! ```
//!
//! # Why the framework owns it
//!
//! It used to be every widget's job, so every widget did a piece of it, and each piece was a
//! private copy of the same four lines. Six widgets tested `bounds.contains(pos)` to know whether
//! they were hovered. [`Input`](crate::widgets::Input) kept its own clock to count clicks. A
//! scrollbar thumb tracked its own grab so a move outside its bounds still reached it. And nothing
//! could receive a right-click at all, because a press carried no button.
//!
//! None of that is a widget's business, and each copy is a place the rule can be wrong. It is one
//! rule; it lives here.
//!
//! # Where the state lives
//!
//! In the widgets, in [`PointerState`] on their [`Base`](crate::component::Base) — not in a router
//! object the host has to own and thread through. That is deliberate:
//!
//! - a host calls [`dispatch`](crate::component::dispatch) exactly as before, with no new type to
//!   create, hold, or hand around;
//! - **several trees never interfere** — heca mounts the chrome, every pane header, each viewport's
//!   widgets and every open layer as separate trees, and each carries its own hover and capture;
//! - a widget removed mid-gesture takes its own state with it, so a press whose widget is gone
//!   strands nothing.
//!
//! # Capture
//!
//! A widget that consumes a [`PointerDown`](Event::PointerDown) **captures the pointer**: every
//! move, and the release, come to it wherever the cursor goes, until the button is up. That is what
//! a scrollbar thumb, a slider and a rubber-band selection need, and it is why gating a release on
//! position welds a thumb to the cursor. The rule is here, once, instead of in each of them.
//!
//! # How the module is laid out
//!
//! This file is the router: the raw stream turned into gestures ([`route`] and its per-kind arms),
//! hit-testing, the hover walk, and the per-node state the gestures read and write. How a resolved
//! event actually reaches a widget — capture in, target, bubble out — is `deliver`, and the drag
//! half of the gesture is `drag`.

use crate::component::Component;
use crate::drag::DropSide;
use crate::event::{
    DragEvent, Event, EventKind, Handled, PointerButton, PointerEvent, RawPointer, RawPointerKind,
};
use crate::reactive::{Signal, SignalGet, SignalUpdate, signal};
use heca_core::layout::Point;
use std::cell::Cell;
use std::time::Instant;

mod deliver;
mod drag;

use deliver::{broadcast_outside, deliver_path, deliver_self, deliver_targeted, delivering};
use drag::{announce, clear_drag_over, drag_identity, dragging_path, drive_drag, finish_drag};
pub use drag::{dragged_kind, dragging};

/// Longest gap between two presses still counted as one click run (seconds).
///
/// The platform value on macOS and Windows alike is around 400–500 ms; the library picks one
/// rather than asking the host, because a double click that means different things in two trees of
/// the same app is not a setting anyone wants.
const MULTI_CLICK_SECS: f32 = 0.4;

/// How far the pointer may move between two presses and still continue a click run (logical px).
/// Past it the user is pointing at something else, however fast they were.
const MULTI_CLICK_SLOP: f64 = 4.0;

/// How far the pointer must travel while held before a press becomes a drag (logical px).
///
/// Same 8 px the app's own sidebar drag used, kept so a drag begins at the same distance wherever
/// it starts.
const DRAG_THRESHOLD: f64 = 8.0;

/// The pointer state the router keeps **on each widget**: hover, capture, the live press and its
/// click run, and whether a drag is in flight.
///
/// Every field is interior-mutable so the router can update it while it holds the tree immutably
/// for hit-testing. A widget reads [`hovered`](Self::hovered); the rest is the framework's.
#[derive(Debug)]
pub struct PointerState {
    /// `true` while the pointer is over this widget **or a descendant** — the CSS `:hover` rule,
    /// so a control is hovered when the label inside it is.
    ///
    /// A signal, not a flag, because widgets bind it: a
    /// [`Row`](crate::widgets::Row) hands it to a list's cursor, a
    /// [`Button`](crate::widgets::Button) eases its fill toward it.
    pub hovered: Signal<bool>,
    /// **When the pointer arrived**, or `None` while it is elsewhere. Stamped on the same
    /// transition that sets [`hovered`](Self::hovered), so the two cannot disagree.
    ///
    /// It exists because "how long has this been hovered" is not a question any one widget should
    /// answer for itself — a tooltip's reveal delay reads it, and before this the tooltip wrapper
    /// kept a private clock started from its own capture handler, which is the same shape as the
    /// six widgets that each tested `bounds.contains(pos)` before this module existed.
    hovered_since: Cell<Option<Instant>>,
    /// Set on the widget that consumed a [`PointerDown`](Event::PointerDown): moves and the
    /// release route here until the button comes up.
    capture: Cell<bool>,
    /// Where the pointer last was while this widget held it — what
    /// [`edge_scroll`] measures against the widget's bounds every frame, when no move arrives.
    held_at: Cell<Option<RawPointer>>,
    /// The live press this widget is the target of: where it landed, and with which button.
    press: Cell<Option<(Point, PointerButton)>>,
    container_menu_press: Cell<Option<u64>>,
    /// The click run: when the last press landed and how many it made. Kept **after** the release,
    /// which is what makes the next press a double click.
    run: Cell<Option<(Instant, u32)>>,
    /// `true` while this widget is the source of a drag in flight.
    dragging: Cell<bool>,
    /// `true` while a drag in flight is over this drop target.
    drag_over: Cell<bool>,
    /// Where in this target the drag currently sits — before it, onto it, or after it — so the
    /// widget can draw the insertion line without measuring anything.
    drag_side: Cell<DropSide>,
    /// Which way the target's list runs, so the line is drawn on the right edge.
    drag_flow: Cell<crate::drag::Flow>,
    /// **Where the pointer is, while this widget is the source of a drag.** The one thing the
    /// picture that follows the cursor needs and layout cannot give: the source is still laid out
    /// where it was, and what follows the cursor is drawn somewhere else entirely.
    drag_pos: Cell<Point>,
    /// **Where the press that became this drag began** — the point of the widget that was grabbed.
    /// What a picture of the carried widget keeps under the pointer.
    drag_origin: Cell<Point>,
}

impl PointerState {
    /// Fresh state: not hovered, not captured, no press, no drag.
    pub fn new() -> Self {
        Self {
            hovered: signal(false),
            hovered_since: Cell::new(None),
            capture: Cell::new(false),
            held_at: Cell::new(None),
            press: Cell::new(None),
            container_menu_press: Cell::new(None),
            run: Cell::new(None),
            dragging: Cell::new(false),
            drag_over: Cell::new(false),
            drag_side: Cell::new(DropSide::Onto),
            drag_flow: Cell::new(crate::drag::Flow::Down),
            drag_pos: Cell::new(Point::new(0.0, 0.0)),
            drag_origin: Cell::new(Point::new(0.0, 0.0)),
        }
    }

    /// Whether the pointer is over this widget or a descendant.
    pub fn is_hovered(&self) -> bool {
        self.hovered.get_untracked()
    }

    /// **How long the pointer has rested here**, in seconds, or `None` if it is not hovering.
    ///
    /// The one clock, read by anything whose behaviour is "after the pointer has been still for a
    /// while" — the tooltip reveal today.
    pub fn hovered_for(&self) -> Option<f32> {
        self.hovered_since
            .get()
            .map(|since| crate::clock::since(since).as_secs_f32())
    }

    /// Start or clear the hover clock. Called by the hover walk on the same transition that sets
    /// [`hovered`](Self::hovered) — never by a widget.
    pub(crate) fn set_hovered_since(&self, now: Option<Instant>) {
        self.hovered_since.set(now);
    }

    /// Whether this widget is dragging (it is the source of a drag in flight).
    pub fn is_dragging(&self) -> bool {
        self.dragging.get()
    }

    /// Whether a drag in flight is currently over this drop target.
    pub fn is_drag_over(&self) -> bool {
        self.drag_over.get()
    }

    /// Where in this target the drag sits — meaningful only while
    /// [`is_drag_over`](Self::is_drag_over).
    pub fn drag_side(&self) -> DropSide {
        self.drag_side.get()
    }

    /// Which way this target's list runs — meaningful only while
    /// [`is_drag_over`](Self::is_drag_over).
    pub fn drag_flow(&self) -> crate::drag::Flow {
        self.drag_flow.get()
    }

    /// Where the pointer is — meaningful only while [`is_dragging`](Self::is_dragging).
    pub fn drag_pos(&self) -> Point {
        self.drag_pos.get()
    }

    /// Where the press that started the drag landed — meaningful only while
    /// [`is_dragging`](Self::is_dragging).
    pub fn drag_origin(&self) -> Point {
        self.drag_origin.get()
    }
}

impl Default for PointerState {
    fn default() -> Self {
        Self::new()
    }
}

/// A path from a root to one node: the index of the child to take at each level. `[]` is the root
/// itself.
type Path = Vec<usize>;

/// Resolve `raw` against `root` and deliver whatever it means. The entry point
/// [`dispatch`](crate::component::dispatch) calls for every [`Event::Raw`].
///
/// Returns [`Handled::Yes`] if any widget consumed any of the events it produced — which is what a
/// host reads to decide whether the input also belongs to whatever sits behind the tree (in heca,
/// the terminal).
pub fn route(root: &mut dyn Component, raw: &RawPointer) -> Handled {
    // **The framework fills in what is held down; the caller never does.** Modifiers are device
    // state, not a property of this event, and a host has more than one place it feeds a tree from
    // — so "attach the modifiers here" is a rule some call site always forgets, silently, because
    // "nothing held" is indistinguishable from "nobody asked". Read from the one place that is
    // told.
    let raw = &RawPointer {
        modifiers: crate::event::modifiers(),
        ..*raw
    };
    match raw.kind {
        RawPointerKind::Moved => route_move(root, raw),
        RawPointerKind::Recheck => {
            let _ = retarget_hover(root, raw);
            Handled::No
        }
        RawPointerKind::Pressed => route_press(root, raw),
        RawPointerKind::Released => route_release(root, raw),
        RawPointerKind::Wheel => route_wheel(root, raw),
        RawPointerKind::Cancelled => {
            cancel(root, raw);
            Handled::No
        }
    }
}

/// Refresh hover after either device movement or a change beneath a stationary pointer.
fn retarget_hover(root: &mut dyn Component, raw: &RawPointer) -> Option<Path> {
    let target = hit_test(root, raw.pos);
    // **A drag owns the pointer, so nothing hovers under it.** Hover says "the pointer is on you
    // and a click would land here", which is false mid-drag: what a release will do is decided by
    // the drop rules, not by what happens to be beneath the cursor. Leaving it on lit a pane card
    // as a column was dragged across it, which reads as "you may drop here" — and the drop then
    // went somewhere else entirely. Passing `None` also clears whatever was lit when the drag
    // began. The drop mark stays: that one is drawn from the resolved target and is the only
    // truthful feedback while a drag is in flight.
    let hover = match dragging_path(root).is_some() {
        true => None,
        false => target.as_deref(),
    };
    update_hover(root, hover, raw);
    target
}

/// Actual device movement also reaches captured controls and drives drag gestures.
fn route_move(root: &mut dyn Component, raw: &RawPointer) -> Handled {
    let target = retarget_hover(root, raw);
    let capture = capture_path(root);
    if let Some(path) = &capture {
        node_at(root, path).base().pointer.held_at.set(Some(*raw));
    }
    let mut handled = Handled::No;
    // A gesture in flight owns the pointer: it hears the move wherever the cursor went. Otherwise
    // the move belongs to whatever is under it now.
    if let Some(path) = capture.as_ref().or(target.as_ref()) {
        handled = deliver_targeted(root, path, Event::PointerMove(pointer_event(raw, 0)));
    }
    // A drag is driven from the widget the button went down on, **whether or not anything
    // consumed that press**: a draggable row that ignores presses is still draggable, and a
    // control that took the press can still be the thing being dragged.
    if let Some(path) = capture.or_else(|| press_path(root)) {
        handled = or(handled, drive_drag(root, &path, raw));
    }
    // And again after, because the move that *starts* a drag arrives while nothing is dragging yet:
    // the check above cannot know, so the row under the cursor would stay lit until the next move.
    if dragging_path(root).is_some() {
        update_hover(root, None, raw);
    }
    handled
}

/// A button went down: everything *not* under it hears that first (a popup closes itself on it),
/// then the target and its ancestors get the press.
fn route_press(root: &mut dyn Component, raw: &RawPointer) -> Handled {
    let target = hit_test(root, raw.pos);
    update_hover(root, target.as_deref(), raw);

    let outside = Event::PointerDownOutside(pointer_event(raw, 0));
    broadcast_outside(root, target.as_deref(), &outside);

    let Some(path) = target else {
        return Handled::No;
    };

    // Focus is decided before the tree is told of the press, so a widget that consumes it is still
    // the widget that holds the keyboard.
    crate::focus::focus_on_press(root, &path);

    if raw.button == PointerButton::Right
        && raw.modifiers.shift
        && let Some(depth) = crate::menu::container_path(root, &path)
    {
        let pane = node_at(root, &path[..depth]).base().focus_id();
        root.base().pointer.container_menu_press.set(Some(pane));
        return Handled::Yes;
    }

    // The click run belongs to the widget the press landed on, so two presses on two widgets are
    // never a double click however quickly they follow each other.
    let count =
        {
            let node = node_at(root, &path);
            let base = node.base();
            let now = crate::clock::now();
            let continues =
                base.pointer.run.get().is_some_and(|(at, _)| {
                    now.duration_since(at).as_secs_f32() <= MULTI_CLICK_SECS
                }) && base
                    .pointer
                    .press
                    .get()
                    .map(|(p, _)| near(p, raw.pos))
                    .unwrap_or(true);
            let count = if continues {
                base.pointer.run.get().map_or(1, |(_, c)| c + 1)
            } else {
                1
            };
            base.pointer.run.set(Some((now, count)));
            base.pointer.press.set(Some((raw.pos, raw.button)));
            count
        };

    let handled = deliver_targeted(root, &path, Event::PointerDown(pointer_event(raw, count)));
    if handled == Handled::Yes {
        // Whoever took the press owns the rest of the gesture.
        set_capture(root, &path);
    }
    // Taken, or held without taking it (`EventCx::capture_pointer`): remember where it began.
    if let Some(held) = capture_path(root) {
        node_at(root, &held).base().pointer.held_at.set(Some(*raw));
    }
    handled
}

/// The button came up: end the gesture, then — if the press and the release belong to the same
/// widget — say what the pair of them was.
fn route_release(root: &mut dyn Component, raw: &RawPointer) -> Handled {
    let target = hit_test(root, raw.pos);
    if raw.button == PointerButton::Right
        && let Some(pressed) = root.base().pointer.container_menu_press.take()
    {
        if let Some(path) = target.as_deref()
            && let Some(depth) = crate::menu::container_path(root, path)
            && node_at(root, &path[..depth]).base().focus_id() == pressed
        {
            let path = &path[..depth];
            deliver_targeted(root, path, Event::RightClick(pointer_event(raw, 1)));
            crate::menu::open_container_menu(
                node_at(root, path),
                crate::widgets::MenuAnchor::At(raw.pos),
            );
        }
        return Handled::Yes;
    }
    let up = Event::PointerUp(pointer_event(raw, 0));

    let capture = capture_path(root);
    let mut handled = match (&capture, &target) {
        (Some(path), _) => deliver_targeted(root, path, up),
        (None, Some(path)) => deliver_targeted(root, path, up),
        (None, None) => Handled::No,
    };

    if dragging_path(root).is_some() {
        handled = or(handled, finish_drag(root, raw));
    } else if let Some(path) = press_path(root) {
        // A click is a press and a release on the same widget — and it is delivered to **whoever
        // took the press**, not to the deepest widget under the cursor. A control that composes
        // its content (a button holding an icon and a label) consumes the press so its content
        // cannot; the click that press turns into is the control's for the same reason, and it
        // stops being something each control has to arrange by taking events away from itself.
        let same = target.as_ref() == Some(&path);
        let path = capture.clone().unwrap_or(path);
        let count = node_at(root, &path)
            .base()
            .pointer
            .run
            .get()
            .map_or(1, |(_, c)| c);
        if same && let Some(kind) = raw.button.click_kind() {
            let e = pointer_event(raw, count);
            // **Every click is a click.** The run only adds to it: the second click of a pair
            // arrives as a `Click` *and* a `DoubleClick`, in that order, the way the web does it.
            // Nothing is ever held back waiting to see whether another is coming — a button that
            // understands only single clicks must still fire on the second, and a widget waiting
            // on a maybe-double is a widget that responds late.
            let base = match kind {
                EventKind::RightClick => Event::RightClick(e),
                EventKind::MiddleClick => Event::MiddleClick(e),
                _ => Event::Click(e),
            };
            let (delivered, default_prevented) = delivering(|| deliver_targeted(root, &path, base));
            handled = or(handled, delivered);
            // **A declared menu opens because it was declared** — resolved by walking outwards
            // from the widget that was clicked to the nearest one carrying one.
            //
            // A widget that wants to answer the right-click *and* show something else says
            // `prevent_default`, the way a browser does. It used to be cancelled by
            // `stop_propagation` instead, which is a different question — that one is about who
            // *else* sees the event — so a widget that stopped the walk for an unrelated reason
            // silently lost its own menu, with nothing failing and no warning.
            if kind == EventKind::RightClick
                && !default_prevented
                && crate::menu::open_declared_at(root, &path, raw.pos)
            {
                handled = Handled::Yes;
            }
            if kind == EventKind::Click && count >= 2 {
                let extra = if count == 2 {
                    Event::DoubleClick(e)
                } else {
                    Event::TripleClick(e)
                };
                handled = or(handled, deliver_path(root, &path, &extra));
            }
        }
    }

    clear_press(root);
    clear_capture(root);
    // Hover is re-derived from where the release left the pointer: a widget that opened or closed
    // something under the cursor must not stay lit because nothing moved afterwards.
    update_hover(root, target.as_deref(), raw);
    handled
}

/// The wheel turned: routed by position like every other pointer event, so a region that is not
/// under the cursor never scrolls, and a nested one that cannot scroll the axis asked for lets the
/// event bubble to the one outside it.
fn route_wheel(root: &mut dyn Component, raw: &RawPointer) -> Handled {
    let Some(path) = hit_test(root, raw.pos) else {
        return Handled::No;
    };
    deliver_targeted(root, &path, Event::Scroll(pointer_event(raw, 0)))
}

/// The pointer left the window, or the host is cancelling: nothing may stay hovered, captured,
/// pressed or dragging behind it — and the widget holding the pointer hears its gesture end, as a
/// [`PointerUp`](Event::PointerUp), so a drag it keeps itself cannot outlive it.
fn cancel(root: &mut dyn Component, raw: &RawPointer) {
    root.base().pointer.container_menu_press.set(None);
    update_hover(root, None, raw);
    if let Some(path) = capture_path(root) {
        let _ = deliver_targeted(root, &path, Event::PointerUp(pointer_event(raw, 0)));
    }
    if let Some(path) = dragging_path(root) {
        let item = drag_identity(root, &path);
        clear_drag_over(root);
        if let Some(item) = &item {
            announce(
                root,
                &path,
                &Event::DragSettled(DragEvent {
                    item: item.clone(),
                    pos: raw.pos,
                    modifiers: raw.modifiers,
                    side: DropSide::Onto,
                }),
            );
        }
        if let Some(item) = item {
            let ev = Event::DragEnd(DragEvent {
                item,
                pos: raw.pos,
                modifiers: raw.modifiers,
                side: DropSide::Onto,
            });
            let _ = deliver_path(root, &path, &ev);
        }
        node_at(root, &path).base().pointer.dragging.set(false);
    }
    clear_press(root);
    clear_capture(root);
}

// ─────────────────────────────── edge scroll ───────────────────────────────

/// **How fast a drag past a widget's edge scrolls it** — the host's setting (`[settings]
/// edge_scroll_distance` / `edge_scroll_speed`), handed to [`edge_scroll`] each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeScroll {
    /// How far outside the widget, in logical pixels, the pointer must be for full speed. Nearer, it
    /// scrolls proportionally slower.
    pub distance: f32,
    /// Full speed, in logical pixels per second.
    pub speed: f32,
}

/// **Whether a widget is holding the pointer** — a press it took, or kept with
/// [`EventCx::capture_pointer`](crate::event::EventCx::capture_pointer), whose button is not up yet.
/// A host asks this before cancelling the gesture when the pointer leaves the window: the system
/// keeps sending a held drag's moves and release from outside it, so a selection dragged past the
/// window's edge keeps growing instead of being dropped.
pub fn pointer_held(root: &dyn Component) -> bool {
    capture_path(root).is_some()
}

/// **Run once a frame by the host**: if a widget holds the pointer and the pointer is outside it,
/// that widget hears [`Event::EdgeScroll`] with how far to scroll this frame — nothing has to move
/// the mouse for a selection to keep growing. Returns whether it is still scrolling, so the host
/// keeps asking for frames while the pointer stays outside.
pub fn edge_scroll(root: &mut dyn Component, dt: f32, setting: EdgeScroll) -> bool {
    let Some(path) = capture_path(root) else {
        return false;
    };
    let node = node_at(root, &path);
    let Some(raw) = node.base().pointer.held_at.get() else {
        return false;
    };
    let bounds = node.base().bounds;
    let past = |at: f64, start: f64, size: f64| -> f32 {
        if at < start {
            (at - start) as f32
        } else if at > start + size {
            (at - start - size) as f32
        } else {
            0.0
        }
    };
    let over_x = past(raw.pos.x, bounds.loc.x, bounds.size.w);
    let over_y = past(raw.pos.y, bounds.loc.y, bounds.size.h);
    if over_x == 0.0 && over_y == 0.0 {
        return false;
    }
    let step = |over: f32| -> f32 {
        let share = if setting.distance > 0.0 {
            (over.abs() / setting.distance).min(1.0)
        } else {
            1.0
        };
        over.signum() * share * setting.speed * dt
    };
    let mut ev = pointer_event(&raw, 0);
    ev.delta_x = 0.0;
    ev.delta_y = 0.0;
    ev.delta_pixels = Some((
        if over_x == 0.0 { 0.0 } else { step(over_x) },
        if over_y == 0.0 { 0.0 } else { step(over_y) },
    ));
    let _ = deliver_targeted(root, &path, Event::EdgeScroll(ev));
    true
}

// ─────────────────────────────── hit-testing ───────────────────────────────

/// The path to the **topmost, deepest** widget under `pos` — the pointer's target.
///
/// Three rules, and they are the same ones paint follows:
///
/// - **children before the parent**, last-added first, so what is drawn on top is what is hit;
/// - **an overlay wins over its siblings' order**: a dropdown panel drawn above a row that comes
///   after it in the child list still takes the click, because
///   [`overlay_occludes`](Component::overlay_occludes) says the panel owns that point;
/// - **a clipping widget's children are unreachable outside it** — content scrolled out of sight
///   stops being clickable, which is what [`clips_children`](Component::clips_children) means —
///   **except an overlay**, which is drawn over the page out of the cut and stays clickable where it
///   is drawn.
///
/// A widget's own bounds are tested **after** its children, and descent does not require the
/// parent to contain the point: a [`Select`](crate::widgets::Select)'s option list is a child
/// placed outside the trigger it belongs to, and it is still the thing under the cursor.
pub fn hit_test(root: &dyn Component, pos: Point) -> Option<Path> {
    if skip(root) {
        return None;
    }
    let Some(rect) = root.hit_bounds() else {
        // The widget declares it takes no input at all — a closed overlay, say. Its children are
        // laid out and would hit-test perfectly well, which is exactly the problem.
        return None;
    };
    let children = &root.base().children;
    // Pass 1: a subtree whose overlay covers this point, whatever its place in the child order —
    // **and wherever the point is**. An overlay is drawn over the page, out of its holder's cut, so
    // a select's list hanging below a scrolling dock's edge is still what is under the pointer
    // there. Asked before the cut below, which would otherwise make it unreachable.
    for (i, child) in children.iter().enumerate().rev() {
        if crate::component::overlay_occluded_at(child.as_ref(), pos)
            && let Some(mut sub) = hit_test(child.as_ref(), pos)
        {
            sub.insert(0, i);
            return Some(sub);
        }
    }
    // Everything else inside a clipping widget is cut at its edge.
    if root.clips_children() && !rect.contains(pos) {
        return None;
    }
    for (i, child) in children.iter().enumerate().rev() {
        if let Some(mut sub) = hit_test(child.as_ref(), pos) {
            sub.insert(0, i);
            return Some(sub);
        }
    }
    // **A surface passes the pointer through where it covers nothing** — the browser's
    // `pointer-events: none` on a positioned wrapper, and the reason an author seats a surface and
    // writes nothing else. Its children have already had their turn above and keep everything that
    // lands on them; what is left is the surface's own box, and a surface's box is routinely much
    // bigger than what it draws (a notification stack spans the window so a corner means the
    // *screen's* corner). Claiming that box is how an empty, invisible surface came to swallow
    // every press in the app with nothing failing anywhere. A surface that means to swallow says so
    // in `overlay_occludes` — which is what `Overlay::blocking(true)` answers for the whole
    // viewport, so a modal is unaffected.
    if root.base().surface {
        return root.overlay_occludes(pos).then(Path::new);
    }
    (rect.contains(pos) && root.claims_pointer()).then(Path::new)
}

/// Hidden and invisible subtrees have stale bounds and take no input — the same filter paint,
/// focus and drag resolution use.
fn skip(c: &dyn Component) -> bool {
    !c.is_shown()
        // Decoration the pointer passes through — see `Base::pointer_transparent`.
        || c.base().pointer_transparent
}

// ─────────────────────────────── hover ───────────────────────────────

/// Set [`PointerState::hovered`] on the target's whole ancestor chain and clear it everywhere
/// else, emitting [`PointerEnter`](Event::PointerEnter) / [`PointerLeave`](Event::PointerLeave) on
/// the transitions.
///
/// **Leaving is never vetoed.** Enter and leave are announcements, not offers: a widget cannot
/// consume its neighbour's leave, so the walk delivers both to everything that changed and takes
/// no answer.
fn update_hover(root: &mut dyn Component, target: Option<&[usize]>, raw: &RawPointer) {
    let e = pointer_event(raw, 0);
    hover_walk(root, target, &e);
}

fn hover_walk(node: &mut dyn Component, target: Option<&[usize]>, e: &PointerEvent) {
    let on_path = target.is_some();
    let was = node.base().pointer.hovered.get_untracked();
    if was != on_path {
        node.base().pointer.hovered.set(on_path);
        // The clock starts and stops with the hover itself, so nothing downstream has to observe
        // enter/leave to keep its own copy in step.
        node.base()
            .pointer
            .set_hovered_since(on_path.then(crate::clock::now));
        node.base().mark_needs_paint();
        let ev = if on_path {
            Event::PointerEnter(*e)
        } else {
            Event::PointerLeave(*e)
        };
        deliver_self(node, &ev);
    }
    let next = target.and_then(|p| p.split_first());
    let n = node.base().children.len();
    for i in 0..n {
        let sub = match next {
            Some((head, rest)) if *head == i => Some(rest),
            _ => None,
        };
        let child = &mut node.base_mut().children[i];
        hover_walk(child.as_mut(), sub, e);
    }
}

/// Clear every widget's hover in `root` — what a host calls when the pointer leaves its window and
/// no further move is coming. Equivalent to routing [`Event::pointer_cancelled`].
pub fn clear_hover(root: &mut dyn Component) {
    let raw = RawPointer::new(RawPointerKind::Cancelled, Point::new(f64::MIN, f64::MIN));
    update_hover(root, None, &raw);
}

// ─────────────────────────────── per-node state ───────────────────────────────

/// The path to the widget holding pointer capture, if any.
fn capture_path(root: &dyn Component) -> Option<Path> {
    find(root, &|c| c.base().pointer.capture.get())
}

/// The path to the widget a live press landed on, if any.
fn press_path(root: &dyn Component) -> Option<Path> {
    find(root, &|c| c.base().pointer.press.get().is_some())
}

/// Depth-first search for the first node satisfying `f`, returning its path.
fn find(node: &dyn Component, f: &dyn Fn(&dyn Component) -> bool) -> Option<Path> {
    if f(node) {
        return Some(Path::new());
    }
    for (i, child) in node.base().children.iter().enumerate() {
        if let Some(mut sub) = find(child.as_ref(), f) {
            sub.insert(0, i);
            return Some(sub);
        }
    }
    None
}

/// The node `path` leads to. The path came from a walk of this same tree, so a missing step can
/// only mean the tree changed underneath it — in which case the nearest node standing is the
/// honest answer.
fn node_at<'a>(root: &'a dyn Component, path: &[usize]) -> &'a dyn Component {
    let mut node = root;
    for i in path {
        match node.base().children.get(*i) {
            Some(child) => node = child.as_ref(),
            None => break,
        }
    }
    node
}

fn set_capture(root: &dyn Component, path: &[usize]) {
    node_at(root, path).base().pointer.capture.set(true);
}

fn clear_capture(root: &dyn Component) {
    walk(root, &|c| {
        c.base().pointer.capture.set(false);
        c.base().pointer.held_at.set(None);
    });
}

fn clear_press(root: &dyn Component) {
    walk(root, &|c| c.base().pointer.press.set(None));
}

fn walk(node: &dyn Component, f: &dyn Fn(&dyn Component)) {
    f(node);
    for child in &node.base().children {
        walk(child.as_ref(), f);
    }
}

// ─────────────────────────────── small helpers ───────────────────────────────

fn pointer_event(raw: &RawPointer, click_count: u32) -> PointerEvent {
    PointerEvent {
        pos: raw.pos,
        button: raw.button,
        modifiers: raw.modifiers,
        click_count,
        delta_x: raw.delta_x,
        delta_y: raw.delta_y,
        delta_pixels: raw.delta_pixels,
        // Filled in by `deliver_targeted` on the way down — the router knows the target, the
        // constructor does not.
        target_bounds: None,
    }
}

fn near(a: Point, b: Point) -> bool {
    dist(a, b) <= MULTI_CLICK_SLOP
}

fn dist(a: Point, b: Point) -> f64 {
    let (dx, dy) = (a.x - b.x, a.y - b.y);
    (dx * dx + dy * dy).sqrt()
}

fn or(a: Handled, b: Handled) -> Handled {
    if a == Handled::Yes || b == Handled::Yes {
        Handled::Yes
    } else {
        Handled::No
    }
}

/// Fire [`Event::Mount`] on every widget in `root` that has not had one yet, and mark it mounted.
/// Called by the layout pass, which is the first moment a tree is live and laid out.
pub(crate) fn fire_mounts(node: &mut dyn Component) {
    // The root keeps the route it already had: a tree laid out on its own is still inside
    // whatever routed it when the whole window was laid out.
    let held = node.base().dispatch_to.clone();
    mount_walk(node, held);
}

/// Fire mounts and hand each widget its intent route: its own, else the one above it.
fn mount_walk(node: &mut dyn Component, above: Option<crate::intent::DispatchHandler>) {
    let route = node.base().dispatch_handler.clone().or(above);
    node.base_mut().dispatch_to = route.clone();
    if !node.base().mounted.get() {
        node.base().mounted.set(true);
        let ev = Event::Mount;
        let _ = node.base_mut().run_handlers(&ev);
        let _ = crate::component::own_event(node, &ev);
    }
    let n = node.base().children.len();
    for i in 0..n {
        let child = &mut node.base_mut().children[i];
        mount_walk(child.as_mut(), route.clone());
    }
}
