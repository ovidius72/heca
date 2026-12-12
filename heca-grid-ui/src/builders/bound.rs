//! **Children that follow a value** — `.child(items.map(Row::new))`.
//!
//! A tree is built once and kept, so children made from data go stale when the data changes:
//! nothing builds them again. Handing `.child(..)` a list *mapped* to widgets, instead of the
//! widgets themselves, keeps them in step with the value: the container makes a child per item, and
//! when the value changes it keeps the children of the items still there — the same widgets, with
//! their focus, hover and state — makes the new ones, drops the gone ones and puts them in order.
//! It is the same door every child goes through, so the children sit directly in the container:
//! a `Flex` gap, a `Grid` track and a hint letter treat them like any other child.
//!
//! ```ignore
//! let rooms = signal(vec![Room::new("lobby")]);
//! Flex::column().gap(Spacing::S2).child(rooms.map(RoomRow::new))
//! ```
//!
//! **An item is its own identity** with `map`: an item equal to one already shown keeps that child
//! wherever it moved; an item whose data changed is a new item, and its child is made again. Items
//! are hashed, so they must be `Eq + Hash`; items that cannot be name a key with `keyed`.
//!
//! **With `keyed`, the item's key is its identity** — React's `key`, SwiftUI's `ForEach(id:)`,
//! Flutter's `Key`, SolidJS's `<For>`. A child is made once per key and handed its item as a value
//! that changes: when the item's data changes the same child stays — its focus, scroll, hover and
//! own state — and follows the new data in place. A new key mounts a child, a gone key unmounts its
//! child (`on_mount` / `on_unmount` fire), and the children are put in the list's order.
//!
//! **`make` binds to the value it is handed; it never reads it once.** A kept child is never made
//! again, so whatever `make` read with `get_untracked` stays as it was for the child's whole life:
//! `Label::new(move || column.get().title)` follows its item, `Label::new(column.get_untracked().title)`
//! shows the first title for ever.
//!
//! ```ignore
//! let columns = signal(vec![Column { id: 3, width: 0.5 }]);
//! Flex::row().child(columns.keyed(|c| c.id, |column| ColumnCard::new(column)))
//! // ColumnCard reads `column` (a Signal<Column>) through its builders: `.width(move || ..)`
//! ```

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use super::{IntoChildren, IntoComponent};
use crate::component::Base;
use heca_reactive::{KeyedVec, Signal, SignalGet, SignalUpdate, create_effect};

/// Puts a range of a container's children in step with the latest items; `None` when nothing
/// changed since the last call.
type Place = dyn FnMut(&mut Vec<crate::WidgetModel>) -> Option<bool>;

/// **A list of items and how one is shown** — what `.child(..)` keeps in step with the value. Made
/// by [`MapChildren::map`] on a signal holding a list, or by a value's own `map` (a service's
/// window-side value has one); [`new`](Self::new) is the general form those are built on.
pub struct BoundChildren {
    dirty: Rc<Cell<bool>>,
    place: Box<Place>,
    /// What the container does once this range's children have changed — see
    /// [`then_on_parent`](Self::then_on_parent).
    placed: Option<fn(&mut Base)>,
}

impl BoundChildren {
    /// **The children `make` builds from what `read` returns.** `read` is run again whenever a
    /// value it read changes, and the children follow in the next frame. Each item is its own key,
    /// so it must hash; items that cannot (a float inside) name a key with [`keyed`](Self::keyed).
    pub fn new<T, C>(read: impl Fn() -> Vec<T> + 'static, make: impl Fn(&T) -> C + 'static) -> Self
    where
        T: Clone + Eq + Hash + 'static,
        C: IntoComponent,
    {
        // An item is its own key: an equal item keeps its child, a changed one is a new key.
        Self::keyed(read, T::clone, move |value: Signal<T>| {
            // syntax-ok: the item is its own key, so a kept child's value never changes — read once
            // is the whole of it.
            make(&value.get_untracked())
        })
    }
}

impl BoundChildren {
    /// **A child per key, made once, following its item** — see the module docs. `read` is run
    /// again whenever a value it read changes; `key` names each item's identity; `make` builds the
    /// child for a new key from its item as a value that changes, which the library keeps set to
    /// the latest item for that key.
    pub fn keyed<T, K, C>(
        read: impl Fn() -> Vec<T> + 'static,
        key: impl Fn(&T) -> K + 'static,
        make: impl Fn(Signal<T>) -> C + 'static,
    ) -> Self
    where
        T: Clone + PartialEq + 'static,
        K: Clone + Eq + Hash + 'static,
        C: IntoComponent,
    {
        let latest: Rc<RefCell<Option<Vec<T>>>> = Rc::new(RefCell::new(None));
        let dirty = Rc::new(Cell::new(false));
        {
            let (latest, dirty) = (latest.clone(), dirty.clone());
            create_effect(move |_| {
                *latest.borrow_mut() = Some(read());
                dirty.set(true);
                crate::component::request_frame();
            });
        }
        // What is shown, in order: each child's key and the item value it follows, in a scope of
        // its own that is freed with its key — the library's one keyed list.
        let shown: KeyedVec<Shown<K>, Signal<T>> = KeyedVec::new();
        let place = move |children: &mut Vec<crate::WidgetModel>| {
            let items = latest.borrow_mut().take()?;
            Some(follow(&shown, children, &items, &key, &make))
        };
        Self {
            dirty,
            place: Box::new(place),
            placed: None,
        }
    }

    /// **Run `placed` on the container each time these children change** — once they sit among
    /// its children, so it can hand them what it held for them before they existed.
    pub(crate) fn then_on_parent(mut self, placed: fn(&mut Base)) -> Self {
        self.placed = Some(placed);
        self
    }
}

/// **The key a shown child is kept by**: its item's key and which item with that key it is, so two
/// items sharing a key are two entries — each with a child of its own — never one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Shown<K> {
    key: K,
    nth: usize,
}

/// The key every item is shown by, in the items' order. **Two items sharing a key are said, never
/// silently merged** — as React warns: each still gets a child of its own, and which child an item
/// keeps after a change is then a matter of their order.
fn shown_keys<T, K: Clone + Eq + Hash>(items: &[T], key: &impl Fn(&T) -> K) -> Vec<Shown<K>> {
    let mut seen: HashMap<K, usize> = HashMap::with_capacity(items.len());
    let shown: Vec<Shown<K>> = items
        .iter()
        .map(|item| {
            let key = key(item);
            let count = seen.entry(key.clone()).or_default();
            let nth = *count;
            *count += 1;
            Shown { key, nth }
        })
        .collect();
    if shown.iter().any(|it| it.nth > 0) {
        eprintln!(
            "heca: two items of a keyed list share a key — each keeps a child of its own, but \
             which child an item keeps after a change follows their order; give each item its own key"
        );
    }
    shown
}

/// **Put a keyed range of children in step with `items`**, in one pass: a kept key keeps its child,
/// which follows its item's new data in place; a new key gets a child made in its own scope; a gone
/// key's child and values go. Returns whether anything was added, removed or moved.
fn follow<T, K, C>(
    shown: &KeyedVec<Shown<K>, Signal<T>>,
    children: &mut Vec<crate::WidgetModel>,
    items: &[T],
    key: &impl Fn(&T) -> K,
    make: &impl Fn(Signal<T>) -> C,
) -> bool
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + Hash + 'static,
    C: IntoComponent,
{
    let wanted = shown_keys(items, key);
    let before = shown.keys_untracked();
    // The range holds one child per shown key, in the same order. If it ever does not, which child
    // is whose cannot be known: say so, and make every child afresh rather than guess.
    let in_step = before.len() == children.len();
    debug_assert!(in_step, "a keyed range holds one child per shown key");
    if !in_step {
        eprintln!(
            "heca: a keyed list held {} children for {} keys; every child is made again",
            children.len(),
            before.len()
        );
        children.clear();
        shown.retain(|_| false);
    }
    // Each shown child, by the key it was made for.
    let mut held: HashMap<Shown<K>, crate::WidgetModel> = shown
        .keys_untracked()
        .into_iter()
        .zip(children.drain(..))
        .collect();
    // A key that left: its child goes first, then the values it read — a widget never outlives
    // what it reads.
    let wanted_set: HashSet<&Shown<K>> = wanted.iter().collect();
    held.retain(|shown, _| wanted_set.contains(shown));
    // The values are kept by key in the library's one reconcile: a kept key's value follows its
    // item's new data in place, a new key's value — and its child — are made in its own scope.
    let mut made: HashMap<Shown<K>, crate::WidgetModel> = HashMap::new();
    let reconciled = shown.reconcile(
        wanted
            .iter()
            .cloned()
            .zip(wanted.iter().cloned().zip(items.iter().cloned())),
        |(shown_key, item)| {
            let value = heca_reactive::signal(item);
            made.insert(shown_key, make(value).into_component());
            value
        },
        |value, (_, item)| value.set(item),
    );
    debug_assert!(reconciled.is_ok(), "shown keys are unique");
    if let Err(refused) = reconciled {
        eprintln!("heca: a keyed list fell out of step with its children: {refused}");
    }
    let mut order = Vec::with_capacity(wanted.len());
    for wanted in &wanted {
        if let Some(child) = held.remove(wanted).or_else(|| made.remove(wanted)) {
            children.push(child);
            order.push(wanted.clone());
        }
    }
    debug_assert_eq!(order.len(), wanted.len(), "every shown key has its child");
    !in_step || order != before
}

impl IntoChildren for BoundChildren {
    /// What a builder that takes a fixed list gets: nothing yet. The children arrive when the list
    /// is handed to a container's `.child(..)`, which keeps them in step.
    fn into_children(self) -> Vec<crate::WidgetModel> {
        Vec::new()
    }

    fn attach(self, base: &mut Base) {
        let start = base.children.len();
        base.bound.push(Bound {
            start,
            len: 0,
            dirty: self.dirty,
            place: self.place,
            placed: self.placed,
        });
    }
}

impl IntoChildren for Option<BoundChildren> {
    /// **An optional live list** — `.child(report.map(|signal| signal.map(build_line)))`. `None`
    /// attaches nothing, the same rule as an optional widget, so a component with a list it may
    /// not have never keeps an always-present empty signal just to have something to hand over.
    fn into_children(self) -> Vec<crate::WidgetModel> {
        Vec::new()
    }

    fn attach(self, base: &mut Base) {
        if let Some(bound) = self {
            bound.attach(base);
        }
    }
}

/// **`.map(make)` on a signal holding a list** — the children `make` builds, kept in step with it.
pub trait MapChildren<T> {
    /// A child per item, made by `make`, following the list as it changes. Each item is its own
    /// key, so it must hash; items that cannot name a key with [`keyed`](Self::keyed).
    fn map<C: IntoComponent>(self, make: impl Fn(&T) -> C + 'static) -> BoundChildren
    where
        T: Eq + Hash;

    /// **A child per key, made once and kept while its key is there** — handed its item as a value
    /// that changes, so new data reaches the same child in place. See [`BoundChildren::keyed`].
    fn keyed<K: Clone + Eq + Hash + 'static, C: IntoComponent>(
        self,
        key: impl Fn(&T) -> K + 'static,
        make: impl Fn(Signal<T>) -> C + 'static,
    ) -> BoundChildren;
}

impl<T: Clone + PartialEq + 'static> MapChildren<T> for Signal<Vec<T>> {
    fn map<C: IntoComponent>(self, make: impl Fn(&T) -> C + 'static) -> BoundChildren
    where
        T: Eq + Hash,
    {
        BoundChildren::new(move || self.get(), make)
    }

    fn keyed<K: Clone + Eq + Hash + 'static, C: IntoComponent>(
        self,
        key: impl Fn(&T) -> K + 'static,
        make: impl Fn(Signal<T>) -> C + 'static,
    ) -> BoundChildren {
        BoundChildren::keyed(move || self.get(), key, make)
    }
}

/// One range of a container's children that follows a value. Held by the container's [`Base`].
pub(crate) struct Bound {
    /// Where the range begins among the container's children.
    start: usize,
    len: usize,
    dirty: Rc<Cell<bool>>,
    place: Box<Place>,
    placed: Option<fn(&mut Base)>,
}

impl Bound {
    /// Whether the value changed since the children were last put in step.
    pub(crate) fn is_dirty(&self) -> bool {
        self.dirty.get()
    }
}

/// **Put every range of `base`'s children in step with its value** — run by the layout pass on
/// every node before it reads its children, so the frame in which a value changed also lays out
/// and draws it. A range that grows or shrinks moves the ranges after it.
pub(crate) fn apply(base: &mut Base) {
    let mut shift: isize = 0;
    for i in 0..base.bound.len() {
        let start = base.bound[i].start.saturating_add_signed(shift);
        base.bound[i].start = start;
        if !base.bound[i].dirty.replace(false) {
            continue;
        }
        let len = base.bound[i].len;
        let end = (start + len).min(base.children.len());
        let mut range: Vec<crate::WidgetModel> = base.children.drain(start..end).collect();
        let changed = (base.bound[i].place)(&mut range).unwrap_or(false);
        let new_len = range.len();
        base.children.splice(start..start, range);
        base.bound[i].len = new_len;
        shift += new_len as isize - len as isize;
        if changed {
            // **New or gone children move what is around them**: the next frame lays the tree out
            // again, whoever put it in step — the layout pass, or a frame's tick between layouts.
            base.mark_needs_layout();
            base.mark_needs_paint();
            if let Some(placed) = base.bound[i].placed {
                placed(base);
            }
        }
    }
}

/// **Put every followed range in the whole tree in step** — what the router runs before it
/// delivers an event, so an event never arrives at a tree whose children are a frame behind their
/// values. A palette opened and typed into before the next frame has its field already; without
/// this the first letters went to a field that did not exist yet.
pub(crate) fn apply_tree(node: &mut dyn crate::component::Component) {
    apply(node.base_mut());
    for child in node.base_mut().children.iter_mut() {
        apply_tree(child.as_mut());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builders::{IdentityExt, Parent};
    use crate::component::Component;
    use crate::widgets::{Flex, Label};
    use crate::{LayoutEngine, Size};
    use heca_reactive::{SignalUpdate, signal};

    fn frame(root: &mut Flex) {
        LayoutEngine::new().compute(root, Size::new(300.0, 300.0));
    }

    fn keys(root: &Flex) -> Vec<String> {
        root.base()
            .children
            .iter()
            .map(|c| c.base().key.clone().unwrap_or_default())
            .collect()
    }

    fn mark_all(root: &mut Flex) {
        for child in root.base_mut().children.iter_mut() {
            child.base_mut().set_hidden(true);
        }
    }

    fn kept(root: &Flex, at: usize) -> bool {
        root.base().children[at].base().style.layout.hidden
    }

    fn items(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    fn row(name: &str) -> Label {
        Label::new(name).key(name)
    }

    /// **A list that changed asks for a layout** — put in step by a frame's tick, between two
    /// layouts, its new child has no box until the tree is laid out again.
    #[test]
    fn a_list_put_in_step_between_layouts_asks_for_a_layout() {
        use crate::FrameWalk as _;
        let source = signal(items(&["a"]));
        let mut root = Flex::column().child(source.map(|name: &String| row(name)));
        frame(&mut root);
        let _ = crate::component::take_needs_layout(&root);
        source.set(items(&["a", "b"]));
        root.tick(0.0);
        assert!(
            crate::component::take_needs_layout(&root),
            "the new child asks for its box"
        );
    }

    /// **The children follow the value**: added, removed and moved, with every unchanged one kept.
    #[test]
    fn the_children_follow_the_value_and_unchanged_ones_are_kept() {
        let source = signal(items(&["a", "b", "c"]));
        let mut root = Flex::column().child(source.map(|name: &String| row(name)));
        frame(&mut root);
        assert_eq!(keys(&root), ["a", "b", "c"]);
        mark_all(&mut root);

        source.set(items(&["c", "a", "d"]));
        frame(&mut root);
        assert_eq!(
            keys(&root),
            ["c", "a", "d"],
            "b removed, d added, c moved first"
        );
        assert!(
            kept(&root, 0) && kept(&root, 1),
            "c and a are the same widgets, moved"
        );
        assert!(!kept(&root, 2), "d is new");
    }

    /// **An optional live list**: `Some` follows its value like any bound list, `None` attaches
    /// nothing — and the children around it are untouched either way.
    #[test]
    fn an_optional_live_list_is_a_child_or_nothing() {
        let source = signal(items(&["a"]));
        let present: Option<Signal<Vec<String>>> = Some(source);
        let absent: Option<Signal<Vec<String>>> = None;
        let mut root = Flex::column()
            .child(Label::new("head").key("head"))
            .child(present.map(|list| list.map(|name: &String| row(name))))
            .child(absent.map(|list| list.map(|name: &String| row(name))))
            .child(Label::new("foot").key("foot"));
        frame(&mut root);
        assert_eq!(keys(&root), ["head", "a", "foot"]);
        source.set(items(&["a", "b"]));
        frame(&mut root);
        assert_eq!(
            keys(&root),
            ["head", "a", "b", "foot"],
            "the present one still follows its value"
        );
    }

    /// **An item whose data changed is a new item.**
    #[test]
    fn a_changed_item_is_made_again() {
        let source = signal(items(&["a", "b"]));
        let mut root = Flex::column().child(source.map(|name: &String| row(name)));
        frame(&mut root);
        mark_all(&mut root);
        source.set(items(&["a", "b2"]));
        frame(&mut root);
        assert!(kept(&root, 0));
        assert!(!kept(&root, 1), "b2 is not b");
    }

    /// **The value's children sit among the container's own** — in the place they were added, with
    /// the children written before and after them left alone.
    #[test]
    fn the_children_sit_between_the_ones_written_around_them() {
        let source = signal(items(&["a"]));
        let mut root = Flex::column()
            .child(Label::new("head").key("head"))
            .child(source.map(|name: &String| row(name)))
            .child(Label::new("foot").key("foot"));
        frame(&mut root);
        assert_eq!(keys(&root), ["head", "a", "foot"]);
        source.set(items(&["a", "b", "c"]));
        frame(&mut root);
        assert_eq!(keys(&root), ["head", "a", "b", "c", "foot"]);
        source.set(Vec::new());
        frame(&mut root);
        assert_eq!(keys(&root), ["head", "foot"]);
    }

    /// **The very next frame shows the change** — the container asks for a layout pass itself, so
    /// nothing else has to happen first (a second click once did).
    #[test]
    fn the_next_frame_asks_for_layout_and_shows_the_change() {
        let source = signal(items(&["a"]));
        let mut root = Flex::column().child(source.map(|name: &String| row(name)));
        frame(&mut root);
        assert!(!crate::component::take_needs_layout(&root));
        source.set(items(&["a", "b"]));
        assert!(
            crate::component::take_needs_layout(&root),
            "a changed value asks for a layout pass"
        );
        frame(&mut root);
        assert_eq!(keys(&root), ["a", "b"]);
    }

    /// **A keyed child is made once and follows its data in place** — a row whose data changes is
    /// the same widget (its state kept), a new key mounts a child and a gone key unmounts one, and
    /// the children follow the list's order.
    #[test]
    fn a_keyed_child_is_made_once_follows_its_data_and_mounts_and_unmounts_with_its_key() {
        use crate::builders::EventExt;
        #[derive(Clone, PartialEq)]
        struct Item {
            id: &'static str,
            text: &'static str,
        }
        let item = |id, text| Item { id, text };
        let source = signal(vec![item("a", "one"), item("b", "two")]);
        let made = Rc::new(Cell::new(0));
        let gone = Rc::new(RefCell::new(Vec::<&'static str>::new()));
        let mut root = Flex::column().child(source.keyed(|i: &Item| i.id, {
            let (made, gone) = (made.clone(), gone.clone());
            move |value: Signal<Item>| {
                made.set(made.get() + 1);
                let id = value.get_untracked().id;
                let gone = gone.clone();
                Label::new(move || value.get().text.to_string())
                    .key(id)
                    .on_unmount(move |_| gone.borrow_mut().push(id))
            }
        }));
        frame(&mut root);
        assert_eq!(keys(&root), ["a", "b"]);
        assert_eq!(made.get(), 2);
        mark_all(&mut root);

        source.set(vec![item("b", "TWO"), item("a", "one"), item("c", "three")]);
        frame(&mut root);
        assert_eq!(keys(&root), ["b", "a", "c"], "c added, b moved first");
        assert_eq!(
            made.get(),
            3,
            "only c is made; b changed its data and stayed"
        );
        assert!(
            kept(&root, 0) && kept(&root, 1),
            "b and a are the same widgets"
        );
        assert_eq!(
            root.base().children[0].text_summary().as_deref(),
            Some("TWO"),
            "b follows its new data in place"
        );

        source.set(vec![item("c", "three")]);
        frame(&mut root);
        assert_eq!(keys(&root), ["c"]);
        let mut unmounted = gone.borrow().clone();
        unmounted.sort();
        assert_eq!(unmounted, ["a", "b"], "the gone keys unmount");
    }

    /// **Two items sharing a key each get a child of their own** — never one child for both.
    #[test]
    fn two_items_sharing_a_key_each_get_their_own_child() {
        let source = signal(items(&["a", "a"]));
        let mut root = Flex::column().child(source.keyed(
            |name: &String| name.clone(),
            |value| Label::new(move || value.get()),
        ));
        frame(&mut root);
        assert_eq!(root.base().children.len(), 2, "one child per item");
    }

    /// **A key that leaves frees its values** — the item value and whatever its child made: a list
    /// that churns for hours does not grow the reactive runtime.
    #[test]
    fn a_key_that_leaves_frees_its_values() {
        let source = signal(items(&["a"]));
        let seen: Rc<RefCell<Vec<Signal<String>>>> = Rc::new(RefCell::new(Vec::new()));
        let mut root = Flex::column().child(source.keyed(|name: &String| name.clone(), {
            let seen = seen.clone();
            move |value: Signal<String>| {
                seen.borrow_mut().push(value);
                // Something the child makes of its own, in the key's scope too.
                seen.borrow_mut().push(signal(String::new()));
                Label::new(move || value.get())
            }
        }));
        frame(&mut root);
        for round in 0..50 {
            source.set(items(&[if round % 2 == 0 { "b" } else { "a" }]));
            frame(&mut root);
        }
        let seen = seen.borrow();
        let alive = seen
            .iter()
            .filter(|value| heca_reactive::SignalGet::try_get_untracked(*value).is_some())
            .count();
        assert_eq!(
            alive,
            2,
            "only the shown key's two values are alive, of {}",
            seen.len()
        );
    }
}
