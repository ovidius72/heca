//! Drop-target / drag-source resolution over a laid-out component tree.
//!
//! These are the geometry layer of the drag framework: pure bounds walks over the
//! **retained widget tree** (whose `Base.bounds` are filled in by layout each
//! frame). They replace hand-computed, per-surface hit-testing — any widget marked
//! via [`DragExt`](crate::builders::DragExt) participates automatically.
//!
//! Domain-neutral: a result is the widget's **identity** — the name it declared with
//! [`key`](crate::component::BaseFields::key), or one derived from its content when it declared none
//! ([`nav::identity_of`](crate::nav::identity_of)). The same string the keyboard cursor, the
//! right-click target and a remembered hint letter use, so all four agree about what they are
//! pointing at. No app types, no GPU, no per-surface special-casing, and nothing handed out by a
//! host, so a plugin's row drags on the same terms as ours — and `.draggable()` on its own is
//! enough, with no name to invent.

use crate::component::Component;
use heca_core::layout::{Point, Rectangle};
use heca_reactive::SignalGet as _;

mod flow;
pub use flow::Flow;

/// **What a drop does** — the drag API's own answer, so nobody works it out twice.
///
/// A drag has always had two meanings: put this *where* I am pointing, or *exchange* it with what
/// is there. Which one it is comes from the modifiers, and the rule was written in two places at
/// once — the framework painted a swap outline on Shift, and the host separately read Shift off the
/// drop to decide what to do. Two copies of one convention, free to disagree, and they did: the
/// outline promised a swap while the drop performed a move.
///
/// So the rule lives here, where the gesture already lives. Ask [`DropAction::held`] or read it off
/// the [`Dropped`](crate::drag::Dropped) — never re-derive it from a modifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropAction {
    /// Put the dragged thing at the drop position, taking it out of where it was.
    Move,
    /// Exchange the dragged thing with what it landed on; both keep a place.
    Swap,
}

type SwapRule = Box<dyn Fn(crate::event::Modifiers) -> bool>;

thread_local! {
    /// How the host spells "swap". `None` until it says, and Shift until then.
    static SWAP_RULE: std::cell::RefCell<Option<SwapRule>> =
        const { std::cell::RefCell::new(None) };
}

/// **Say which modifier means swap.** Call once at startup, like the sinks beside it.
///
/// A modifier is a *binding*, and a binding is data a user sets — so it cannot be a constant
/// compiled into a widget library. Shift is only the default, and a host whose own drag gesture
/// already claims Shift needs to be able to say so rather than live with two meanings on one key.
///
/// ```ignore
/// heca_grid_ui::drag::set_swap_rule(|m| m.alt);
/// ```
pub fn set_swap_rule(rule: impl Fn(crate::event::Modifiers) -> bool + 'static) {
    SWAP_RULE.with(|r| *r.borrow_mut() = Some(Box::new(rule)));
}

impl DropAction {
    /// What the modifiers currently held mean for a drop — **the one place that is decided**, for
    /// the framework's own drag feedback and for whatever the host does with the drop.
    pub fn held() -> Self {
        let swap = SWAP_RULE.with(|r| match r.borrow().as_ref() {
            Some(rule) => rule(crate::event::modifiers()),
            None => crate::event::modifiers().shift,
        });
        match swap {
            true => Self::Swap,
            false => Self::Move,
        }
    }

    /// Whether this is a swap, for a caller that wants a bool.
    pub fn is_swap(self) -> bool {
        matches!(self, Self::Swap)
    }
}

/// Where, relative to a drop target, a drop would land. The app decides what each
/// means (insert before/after a sibling, or drop *onto* a container).
///
/// **Before and after are list order, not screen directions.** In a column they are above and
/// below; in a row, left and right — whichever way the list the target sits in runs
/// ([`Flow`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropSide {
    /// Before the target in its list — the half (or third) nearer the item that comes before it.
    Before,
    /// Onto the target itself (its middle band) — e.g. drop into a container.
    Onto,
    /// After the target in its list.
    After,
}

/// A resolved drop position: which target, its laid-out bounds, and the side the
/// cursor is over (for an insertion indicator).
#[derive(Clone, Debug, PartialEq)]
pub struct DropHit {
    /// The target's own name — what it declared with
    /// [`IdentityExt::key`](crate::builders::IdentityExt::key), or one derived from its content.
    /// This is what a **host** reads: it says *what* was landed on, and a pane is the same pane
    /// whichever seating you dragged it in.
    pub key: String,
    /// **Which node it is** — the path the walk found it at.
    ///
    /// Carried because the walk already knows, and searching for it again by name is wrong: the
    /// same container seated twice gives two rows the same name, so the search finds whichever
    /// comes first and lights up the wrong sidebar. *What* was landed on and *which node* it is are
    /// two questions; one string cannot answer both.
    pub path: Vec<usize>,
    /// The target's laid-out bounds (logical px) — paint the indicator against these.
    pub bounds: Rectangle,
    /// Which side of the target the cursor is over.
    pub side: DropSide,
    /// Which way the target's list runs — where *before* is, and which edge a line is drawn on.
    pub flow: Flow,
}

/// Classify `point` against `bounds` into a [`DropSide`], along the way the target's list runs:
/// thirds for a target with a real middle, halves for a sibling.
fn side_for(bounds: Rectangle, point: Point, onto: bool, flow: Flow) -> DropSide {
    let (offset, length) = match flow.is_horizontal() {
        true => (point.x - bounds.loc.x, bounds.size.w),
        false => (point.y - bounds.loc.y, bounds.size.h),
    };
    // Measured from the edge the list starts at, so the near part is always *before*.
    let offset = match flow.is_reversed() {
        true => length - offset,
        false => offset,
    };
    if !onto {
        // A sibling in an ordered list: two halves, and the line flips at the midpoint. There is no
        // third band, because "onto" would have to silently mean one of the other two.
        return match offset < length / 2.0 {
            true => DropSide::Before,
            false => DropSide::After,
        };
    }
    let third = length / 3.0;
    if offset < third {
        DropSide::Before
    } else if offset > length - third {
        DropSide::After
    } else {
        DropSide::Onto
    }
}

/// Should this subtree be considered for hit-testing? Hidden widgets have stale
/// bounds and never receive input, so they're skipped (matching paint/event).
fn skip(c: &dyn Component) -> bool {
    !c.is_shown()
}

/// Find the **topmost, deepest** drop target whose bounds contain `point`.
///
/// Walks children last-added-first (top z-order wins, like event routing) and
/// descends before testing the parent, so the most specific target under the
/// cursor is returned. `None` if no drop target is hit.
pub fn resolve_at(root: &dyn Component, point: Point) -> Option<DropHit> {
    resolve_at_filtered(root, point, &|_| true)
}

/// [`resolve_at`], for a drag that says **what it is** — a target that does not
/// [`accept`](crate::builders::DragExt::accepts) that word is skipped and the walk keeps
/// going outward, so the drop lands on the nearest thing that would actually take it and nothing
/// else is ever drawn on.
pub fn resolve_at_for(root: &dyn Component, point: Point, kind: Option<&str>) -> Option<DropHit> {
    resolve_at_carrying(root, point, kind, None)
}

/// [`resolve_at_for`], knowing **which** widget is carried too (its identity), so a target that
/// takes only some sources ([`accepts_when`](crate::builders::DragExt::accepts_when)) is asked —
/// what the gesture itself resolves with.
pub fn resolve_at_carrying(
    root: &dyn Component,
    point: Point,
    kind: Option<&str>,
    source: Option<&str>,
) -> Option<DropHit> {
    let mut path = Vec::new();
    let carried = Carried { kind, source };
    drop_at(root, None, root, point, &|_| true, carried, &mut path)
}

/// What a drag carries, as a target is asked whether it takes it.
#[derive(Clone, Copy)]
struct Carried<'a> {
    kind: Option<&'a str>,
    source: Option<&'a str>,
}

/// Like [`resolve_at`], but only considers drop targets whose id satisfies
/// `accept`. A rejected target is skipped *and the walk continues outward*, so the
/// deepest **accepted** target under the cursor wins — e.g. while dragging a
/// container you can accept only container-level targets and have a nested
/// leaf target fall through to its accepted ancestor. Domain-neutral: the app
/// decides acceptance from the target's own name.
pub fn resolve_at_filtered(
    root: &dyn Component,
    point: Point,
    accept: &dyn Fn(&str) -> bool,
) -> Option<DropHit> {
    let mut path = Vec::new();
    let carried = Carried {
        kind: None,
        source: None,
    };
    drop_at(root, None, root, point, accept, carried, &mut path)
}

/// The recursive half of [`resolve_at_filtered`], carrying the path so a hit can be named by
/// [`identity_of`](crate::nav::identity_of) — which needs the whole chain from the root to derive a
/// name for a widget that declared none.
#[allow(
    clippy::too_many_arguments,
    reason = "a recursive walk: the parent and the path ride along so a hit can be read in place"
)]
fn drop_at(
    root: &dyn Component,
    parent: Option<&dyn Component>,
    node: &dyn Component,
    point: Point,
    accept: &dyn Fn(&str) -> bool,
    carried: Carried<'_>,
    path: &mut Vec<usize>,
) -> Option<DropHit> {
    let kind = carried.kind;
    // **What is being carried is not somewhere to put it.** Dropping a thing on itself — or on
    // anything inside it — can only mean nothing happens, and a target that will do nothing must
    // not light up as though it will. Skipping the whole subtree is deliberate: a column dropped on
    // one of its own panes is the same no-op.
    if skip(node) || node.base().pointer.is_dragging() {
        return None;
    }
    for (i, child) in crate::component::stacking_order(&node.base().children).rev() {
        path.push(i);
        if let Some(hit) = drop_at(
            root,
            Some(node),
            child.as_ref(),
            point,
            accept,
            carried,
            path,
        ) {
            return Some(hit);
        }
        path.pop();
    }
    if node.is_drop_target()
        && node.accepts_drag(kind)
        && carried.source.is_none_or(|source| {
            node.base()
                .accepts_from
                .as_ref()
                .is_none_or(|rule| rule(source))
        })
        && let Some(key) = drag_identity(root, node, path)
        && accept(&key)
    {
        // A widget that reacts over more (or less) than it is drawn over says so, as in a click.
        let bounds = node.hit_bounds().unwrap_or(node.base().bounds);
        if bounds.contains(point) {
            let flow = match (parent, path.last()) {
                (Some(parent), Some(&index)) => Flow::of(parent, index),
                _ => Flow::default(),
            };
            return Some(DropHit {
                key,
                path: path.clone(),
                bounds,
                side: side_for(bounds, point, node.lands_onto(kind), flow),
                flow,
            });
        }
    }
    None
}

/// Find the drag source a press at `point` would pick up — the same answer the gesture gives
/// (`source_on`), so the grab cursor never promises a drag a press would not start. `None` if
/// nothing there can be picked up.
pub fn source_at(root: &dyn Component, point: Point) -> Option<String> {
    source_on(root, &path_at(root, point)).map(|(_, id)| id)
}

/// The path to the topmost, deepest shown widget under `point`.
fn path_at(root: &dyn Component, point: Point) -> Vec<usize> {
    let mut path = Vec::new();
    let mut node = root;
    'down: loop {
        for (i, child) in crate::component::stacking_order(&node.base().children).rev() {
            if !skip(child.as_ref()) && child.base().bounds.contains(point) {
                path.push(i);
                node = child.as_ref();
                continue 'down;
            }
        }
        return path;
    }
}

/// **What a press on the widget at `press` picks up**, and its path — the one rule, for the gesture
/// and for the cursor.
///
/// Of the widgets from the root down to the pressed one: one whose key is held
/// ([`draggable_when`](crate::builders::DragExt::draggable_when)) wins, because holding the key is a
/// deliberate request; otherwise the innermost that may start. A source starts by its handle
/// ([`drag_by_handle`](crate::builders::DragExt::drag_by_handle) — a press through a handle of its
/// own, with no nearer handle-only widget in between, and no key needed), by its key held (from
/// anywhere in it), or, when it declares neither, from any press.
pub(crate) fn source_on(root: &dyn Component, press: &[usize]) -> Option<(Vec<usize>, String)> {
    let mut chain = vec![root];
    let mut node = root;
    for i in press {
        let Some(child) = node.base().child_on_path(*i) else {
            break;
        };
        node = child.as_ref();
        chain.push(node);
    }
    let held = |at: usize| {
        chain[at]
            .base()
            .drag_gate
            .as_ref()
            .is_some_and(|rule| rule(crate::event::modifiers()))
    };
    let through_own_handle = |at: usize| {
        chain[at].base().drag_by_handle.get_untracked()
            && chain[at + 1..]
                .iter()
                .take_while(|below| !below.base().drag_by_handle.get_untracked())
                .any(|below| below.base().drag_handle)
    };
    let startable = |at: usize| {
        let b = chain[at].base();
        chain[at].is_drag_source()
            && (through_own_handle(at)
                || held(at)
                || (b.drag_gate.is_none() && !b.drag_by_handle.get_untracked()))
    };
    let at = (0..chain.len())
        .rev()
        .find(|&at| held(at) && startable(at))
        .or_else(|| (0..chain.len()).rev().find(|&at| startable(at)))?;
    let path = &press[..at];
    let id = drag_identity(root, chain[at], path)?;
    Some((path.to_vec(), id))
}

/// **What a dragged widget is called** — the name it declared, and a derived one when it declared
/// none.
///
/// Two readers have to agree and they want it spelled slightly differently, so this is the one
/// place that decides. A widget that named itself answers with **that name, unscoped**, because a
/// right-click and a drag must point at the same thing and
/// [`key_at`](crate::nav::key_at) answers a right-click with the row's own name. A widget that named
/// nothing answers with the identity derived from its content
/// ([`identity_of`](crate::nav::identity_of)) — which is what keeps `.draggable()` working on its
/// own, with no name for an author to invent and no internal rule to learn first.
pub(crate) fn drag_identity(
    root: &dyn Component,
    node: &dyn Component,
    path: &[usize],
) -> Option<String> {
    // The name it gave itself — a row's `key`, or the `scope_key` a dock or panel names itself
    // with — and only when it gave none, the identity derived from its content.
    node.base()
        .identity()
        .map(str::to_owned)
        .or_else(|| crate::nav::identity_of(root, path))
}

#[cfg(test)]
mod tests;
