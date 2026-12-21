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
//! The container starts following when `.child(..)` attaches the range. Dropping the container
//! ends that subscription after its children tear down, while their item values are still valid.
//!
//! **A child with an arrival and an exit of its own plays them** — React's `TransitionGroup`,
//! Flutter's `AnimatedList`, SwiftUI's `.transition`. One that arrives after the list was first
//! filled starts closed and opens; one whose key leaves closes where it stands, keeps its place and
//! the values it reads until its exit has played, and goes in the frame it ends — and asks for no
//! layout until then. The children the list is made with are simply there; a child with no
//! animation comes and goes at once, as it always did.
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
use std::hash::Hash;
use std::rc::Rc;

mod presence;
mod range;
mod reconcile;
#[cfg(test)]
mod tests;

use super::IntoComponent;
use crate::component::{Base, FollowerWindow, RenderScope};
use heca_reactive::{KeyedVec, Signal, SignalGet};
use presence::Leaving;
pub(crate) use range::{Bound, apply, apply_tree, settle_children};
use reconcile::{Shown, follow};

/// Puts a range of a container's children in step with the latest items; `None` when nothing
/// changed since the last call.
type Place = dyn FnMut(&mut Vec<crate::WidgetModel>, Option<&Rc<RenderScope>>) -> Option<bool>;

/// **A list of items and how one is shown** — what `.child(..)` keeps in step with the value. Made
/// by [`MapChildren::map`] on a signal holding a list, or by a value's own `map` (a service's
/// window-side value has one); [`new`](Self::new) is the general form those are built on.
pub struct BoundChildren {
    bind: Box<dyn FnOnce() -> Binding>,
    /// What the container does once these children have been placed.
    placed: Option<fn(&mut Base)>,
}

struct Binding {
    attached: Signal<bool>,
    dirty: Rc<Cell<bool>>,
    window: FollowerWindow,
    /// A child is playing its exit: looked at again each frame, to let it go once it has played —
    /// which asks for no layout until it does.
    exiting: Rc<Cell<bool>>,
    place: Box<Place>,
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
        Self {
            bind: Box::new(move || Binding::new(read, key, make)),
            placed: None,
        }
    }

    /// Run `placed` on the container after these children change.
    pub(crate) fn then_on_parent(mut self, placed: fn(&mut Base)) -> Self {
        self.placed = Some(placed);
        self
    }
}

impl Binding {
    fn new<T, K, C>(
        read: impl Fn() -> Vec<T> + 'static,
        key: impl Fn(&T) -> K + 'static,
        make: impl Fn(Signal<T>) -> C + 'static,
    ) -> Self
    where
        T: Clone + PartialEq + 'static,
        K: Clone + Eq + Hash + 'static,
        C: IntoComponent,
    {
        let attached = heca_reactive::signal(true);
        let latest: Rc<RefCell<Option<Vec<T>>>> = Rc::new(RefCell::new(None));
        let dirty = Rc::new(Cell::new(false));
        let window = FollowerWindow::current();
        {
            let (latest, dirty) = (latest.clone(), dirty.clone());
            let window = window.clone();
            heca_reactive::create_effect(move |_| {
                if !attached.get() {
                    return;
                }
                *latest.borrow_mut() = Some(read());
                dirty.set(true);
                window.wake().request();
            });
        }
        // What is shown, in order: each child's key and the item value it follows, in a scope of
        // its own that is freed with its key — the library's one keyed list.
        let shown: KeyedVec<Shown<K>, Signal<T>> = KeyedVec::new();
        // The children on their way out, playing their exit where they were; and the last items,
        // which the range is put in step with again while any of them is still leaving.
        let leaving: RefCell<Leaving<Shown<K>>> = RefCell::new(Leaving::default());
        let last: RefCell<Option<Vec<T>>> = RefCell::new(None);
        let exiting = Rc::new(Cell::new(false));
        let again = exiting.clone();
        // The first fill is what the list is made with: its children are simply there, as React's
        // `TransitionGroup` does without `appear`. Only those that arrive later play their arrival.
        let filled = Cell::new(false);
        let locals = heca_reactive::RenderLocals::current();
        let place = move |children: &mut Vec<crate::WidgetModel>,
                          owner: Option<&Rc<RenderScope>>| {
            let fresh = latest.borrow_mut().take();
            if fresh.is_none() && leaving.borrow().is_empty() {
                return None;
            }
            if let Some(items) = fresh {
                *last.borrow_mut() = Some(items);
            }
            let last = last.borrow();
            let items = last.as_deref()?;
            let mut leaving = leaving.borrow_mut();
            // Only a change to the physical order needs layout. An exiting
            // child keeps its slot until its final frame.
            let held: Vec<_> = children.iter().map(|c| c.base().focus_id()).collect();
            let mut live = leaving.take_out(children);
            let arrivals = filled.replace(true);
            follow(
                &shown,
                &mut live,
                items,
                &key,
                &|item| {
                    let build = || {
                        let value = heca_reactive::signal(item);
                        let build = || make(value).into_component();
                        let widget = match &locals {
                            Some(locals) => locals.during(build),
                            None => build(),
                        };
                        (value, widget)
                    };
                    // Outside a view the KeyedVec entry already owns the item's lifetime.
                    match owner {
                        Some(parent) => RenderScope::build(Some(parent.clone()), build),
                        None => build(),
                    }
                },
                &mut leaving,
                arrivals,
            );
            // Still playing an exit: looked at again next frame, to let it go once it has played.
            again.set(leaving.put_back(live, children));
            Some(
                held.into_iter()
                    .ne(children.iter().map(|c| c.base().focus_id())),
            )
        };
        Self {
            attached,
            dirty,
            window,
            exiting,
            place: Box::new(place),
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
