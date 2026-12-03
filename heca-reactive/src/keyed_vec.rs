//! [`KeyedVec`] — **an ordered list of entries kept by key**, each entry's values living in a
//! [`Scope`] of its own that is freed when its key leaves.
//!
//! It is the one keyed list of heca: a State's workspaces, columns and panes are `KeyedVec`s, and
//! the live children a container keeps by key are kept in one. React keeps a list's children by
//! `key`, SwiftUI's `ForEach(id:)` and SolidJS's `<For>` the same way; here the entry itself is
//! kept, so whatever follows one of its values keeps following it while the list around it changes.
//!
//! ```
//! use heca_reactive::{KeyedVec, Signal, SignalGet, SignalUpdate, signal};
//!
//! let columns: KeyedVec<u32, Signal<f32>> = KeyedVec::new();
//! columns.push(1, || signal(0.5)).unwrap();               // last
//! columns.insert(None, 2, || signal(0.5)).unwrap();       // first
//! columns.get(&2).unwrap().set(0.25);                     // the entry's own value changes in place
//! columns.remove(&1).unwrap();                            // 1's values are freed with it
//! assert_eq!(columns.keys(), vec![2]);
//! ```
//!
//! **Places are said by a neighbour's key, never by a position**: `insert(after, ..)` and
//! `move_after(.., after)` take the key the entry goes after (`None`: first), and `push` puts it
//! last. A position is wrong as soon as something is inserted before it; a key stays right.
//!
//! **Keys are hashed**, so finding an entry costs the same in a list of ten or of ten thousand, and
//! putting a whole list in a new order ([`reorder`](KeyedVec::reorder)) or dropping many entries at
//! once ([`retain`](KeyedVec::retain)) is one pass.
//!
//! **Who reads, follows.** [`keys`](ReadKeyedVec::keys), [`get`](ReadKeyedVec::get),
//! [`entries`](ReadKeyedVec::entries), [`contains`](ReadKeyedVec::contains) and
//! [`len`](ReadKeyedVec::len) read the list's order, so an effect, a memo or a widget's builder that
//! calls them runs again when an entry is added, removed or moved. An entry's own values are followed
//! by reading them. A reader that must not write is handed [`read_only`](KeyedVec::read_only).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::Hash;
use std::ops::Deref;
use std::rc::Rc;

use crate::{Scope, Signal, SignalUpdate, SignalWith, signal, with_scope};

/// **Why a change to a [`KeyedVec`] was refused** — it changed nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyedVecError {
    /// The key is already in the list.
    KeyTaken,
    /// No entry has the key.
    NoSuchKey,
    /// No entry has the key the entry was to go after.
    NoSuchNeighbour,
    /// An entry cannot go after itself.
    AfterItself,
    /// A new order must name every key of the list, each once.
    NotTheSameKeys,
}

impl fmt::Display for KeyedVecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::KeyTaken => "the key is already in the list",
            Self::NoSuchKey => "no entry has that key",
            Self::NoSuchNeighbour => "no entry has the key it was to go after",
            Self::AfterItself => "an entry cannot go after itself",
            Self::NotTheSameKeys => "a new order must name every key of the list, each once",
        })
    }
}

impl std::error::Error for KeyedVecError {}

/// One entry: its key, its value, and the scope that value's live parts were made in.
struct Entry<K, V> {
    key: K,
    value: V,
    scope: Scope,
}

/// The entries in order, and where each key sits among them.
struct Store<K, V> {
    entries: Vec<Entry<K, V>>,
    at: HashMap<K, usize>,
}

impl<K: Clone + Eq + Hash, V> Store<K, V> {
    /// Where each entry from `from` on sits, after the entries before it changed.
    fn place_from(&mut self, from: usize) {
        for (at, entry) in self.entries.iter().enumerate().skip(from) {
            self.at.insert(entry.key.clone(), at);
        }
    }

    /// **The entries and the map agree** — as many keys in the map as entries, and every entry
    /// from `from` on (the part a change moved) where the map says. Checked after every change in
    /// debug builds and tests, so a change that let them drift fails where it happened instead of
    /// answering wrong later; checking only what moved keeps a change as cheap as it was.
    fn debug_check(&self, from: usize) {
        debug_assert_eq!(
            self.entries.len(),
            self.at.len(),
            "a key is in the map twice or not at all"
        );
        debug_assert!(
            self.entries
                .iter()
                .enumerate()
                .skip(from)
                .all(|(at, entry)| self.at.get(&entry.key) == Some(&at)),
            "an entry is not where the map says"
        );
    }

    fn key_at(&self, at: Option<usize>) -> Option<K> {
        at.and_then(|at| self.entries.get(at))
            .map(|entry| entry.key.clone())
    }

    /// Where an entry goes to sit after `after`: just past it, or first.
    fn place_after(&self, after: Option<&K>) -> Result<usize, KeyedVecError> {
        match after {
            None => Ok(0),
            Some(after) => self
                .at
                .get(after)
                .map(|at| at + 1)
                .ok_or(KeyedVecError::NoSuchNeighbour),
        }
    }
}

/// Where a new entry goes.
enum Place<'a, K> {
    /// After the entry with this key; `None`: first.
    After(Option<&'a K>),
    /// After the last entry.
    Last,
}

// By hand: a derive would ask `K: Copy`, but a place only borrows its key.
impl<K> Clone for Place<'_, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Place<'_, K> {}

impl<K: Clone + Eq + Hash, V> Store<K, V> {
    /// Where an entry for `key` goes at `place` — refused when the key is taken or the neighbour
    /// is gone.
    fn place(&self, key: &K, place: Place<'_, K>) -> Result<usize, KeyedVecError> {
        if self.at.contains_key(key) {
            return Err(KeyedVecError::KeyTaken);
        }
        match place {
            Place::After(after) => self.place_after(after),
            Place::Last => Ok(self.entries.len()),
        }
    }
}

/// What a [`KeyedVec`] and its read-only views share.
struct Shared<K: 'static, V> {
    store: RefCell<Store<K, V>>,
    /// Told whenever the order changes, so a reader of the order follows it.
    order: Signal<()>,
    /// Where each entry's scope is made: the scope the list was made in.
    owner: Scope,
}

impl<K: 'static, V> Drop for Shared<K, V> {
    /// The last handle gone: nothing can read an entry any more, so their values go now rather
    /// than with the scope the list was made in. Disposing a scope twice is harmless, so this and
    /// the owner's own disposal never clash.
    fn drop(&mut self) {
        for entry in self.store.get_mut().entries.drain(..) {
            entry.scope.dispose();
        }
    }
}

/// **The reading half of a [`KeyedVec`]** — every read, no write. Cheap to clone; every clone reads
/// the same list.
pub struct ReadKeyedVec<K: 'static, V> {
    shared: Rc<Shared<K, V>>,
}

impl<K: 'static, V> Clone for ReadKeyedVec<K, V> {
    fn clone(&self) -> Self {
        Self {
            shared: self.shared.clone(),
        }
    }
}

impl<K: Clone + Eq + Hash + 'static, V: Clone + 'static> ReadKeyedVec<K, V> {
    /// The keys, in order. Followed.
    pub fn keys(&self) -> Vec<K> {
        self.track();
        self.keys_untracked()
    }

    /// The keys, in order, now — without following them.
    pub fn keys_untracked(&self) -> Vec<K> {
        self.shared
            .store
            .borrow()
            .entries
            .iter()
            .map(|entry| entry.key.clone())
            .collect()
    }

    /// The value of `key`, `None` when no entry has it. Follows the order, so a reader learns when
    /// the entry comes or goes.
    pub fn get(&self, key: &K) -> Option<V> {
        self.track();
        self.get_untracked(key)
    }

    /// The value of `key` now — without following the order.
    pub fn get_untracked(&self, key: &K) -> Option<V> {
        let store = self.shared.store.borrow();
        store.at.get(key).map(|&at| store.entries[at].value.clone())
    }

    /// The entries, in order, as key and value. Followed.
    pub fn entries(&self) -> Vec<(K, V)> {
        self.track();
        self.shared
            .store
            .borrow()
            .entries
            .iter()
            .map(|entry| (entry.key.clone(), entry.value.clone()))
            .collect()
    }

    /// Whether an entry has `key`. Followed.
    pub fn contains(&self, key: &K) -> bool {
        self.track();
        self.contains_untracked(key)
    }

    /// Whether an entry has `key` now — without following the order.
    pub fn contains_untracked(&self, key: &K) -> bool {
        self.shared.store.borrow().at.contains_key(key)
    }

    /// How many entries there are. Followed.
    pub fn len(&self) -> usize {
        self.track();
        self.shared.store.borrow().entries.len()
    }

    /// Whether there is no entry. Followed.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The key of the entry just before `key` — where it would go back to — `None` when it is
    /// first. `Err` when no entry has `key`.
    pub fn neighbour_before(&self, key: &K) -> Result<Option<K>, KeyedVecError> {
        let store = self.shared.store.borrow();
        let at = *store.at.get(key).ok_or(KeyedVecError::NoSuchKey)?;
        Ok(store.key_at(at.checked_sub(1)))
    }

    /// Follow the order: whoever is running now runs again when it changes.
    fn track(&self) {
        self.shared.order.with(|_| ());
    }
}

/// **An ordered list of entries kept by key**, each entry's values freed when its key leaves. It reads like its
/// [`ReadKeyedVec`] and can also be changed; it is not `Clone`, so there is one writer, and readers
/// are handed [`read_only`](Self::read_only).
pub struct KeyedVec<K: 'static, V> {
    read: ReadKeyedVec<K, V>,
}

impl<K: 'static, V> Deref for KeyedVec<K, V> {
    type Target = ReadKeyedVec<K, V>;

    fn deref(&self) -> &Self::Target {
        &self.read
    }
}

impl<K: Clone + Eq + Hash + 'static, V: Clone + 'static> Default for KeyedVec<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Clone + Eq + Hash + 'static, V: Clone + 'static> KeyedVec<K, V> {
    /// An empty list. Its entries' scopes are made in the current scope, so they go when it does
    /// even if they were never removed.
    pub fn new() -> Self {
        Self {
            read: ReadKeyedVec {
                shared: Rc::new(Shared {
                    store: RefCell::new(Store {
                        entries: Vec::new(),
                        at: HashMap::new(),
                    }),
                    order: signal(()),
                    owner: Scope::current(),
                }),
            },
        }
    }

    /// A view that reads this list and cannot change it.
    pub fn read_only(&self) -> ReadKeyedVec<K, V> {
        self.read.clone()
    }

    /// **Add an entry for `key` after the entry `after`** (`None`: first). `make` builds its value
    /// inside the entry's own scope, so every live value it makes — and anything made from them —
    /// is freed when the key leaves. Refused, with nothing changed and `make` not run, when the key
    /// is taken or `after` is not in the list.
    pub fn insert(
        &self,
        after: Option<&K>,
        key: K,
        make: impl FnOnce() -> V,
    ) -> Result<(), KeyedVecError> {
        self.add(Place::After(after), key, make)
    }

    /// **Add an entry for `key` last** — [`insert`](Self::insert) after the last entry, refused only
    /// when the key is taken.
    pub fn push(&self, key: K, make: impl FnOnce() -> V) -> Result<(), KeyedVecError> {
        self.add(Place::Last, key, make)
    }

    /// Add an entry at `place`. Checked before `make` runs, so a refused add runs nothing — and
    /// checked again after, because `make` is the caller's code and may have changed the list: the
    /// place is worked out afresh, and a key or neighbour that changed meanwhile refuses the add and
    /// frees what `make` made.
    fn add(
        &self,
        place: Place<'_, K>,
        key: K,
        make: impl FnOnce() -> V,
    ) -> Result<(), KeyedVecError> {
        self.shared.store.borrow().place(&key, place)?;
        let entry = self.make_entry(key, make);
        let mut store = self.shared.store.borrow_mut();
        let at = match store.place(&entry.key, place) {
            Ok(at) => at,
            Err(refused) => {
                drop(store);
                entry.scope.dispose();
                return Err(refused);
            }
        };
        store.entries.insert(at, entry);
        store.place_from(at);
        store.debug_check(at);
        drop(store);
        self.order_changed();
        Ok(())
    }

    /// **Remove the entry for `key`**, freeing every value made in its scope. Returns the key it
    /// came after (`None`: it was first), so the removal can be undone in place.
    pub fn remove(&self, key: &K) -> Result<Option<K>, KeyedVecError> {
        let (before, gone) = {
            let mut store = self.shared.store.borrow_mut();
            let at = store.at.remove(key).ok_or(KeyedVecError::NoSuchKey)?;
            let before = store.key_at(at.checked_sub(1));
            let gone = store.entries.remove(at);
            store.place_from(at);
            store.debug_check(at);
            (before, gone)
        };
        // Disposing runs cleanups, which may read the list: it is not borrowed now.
        gone.scope.dispose();
        self.order_changed();
        Ok(before)
    }

    /// **Keep only the entries whose key `keep` accepts**, in one pass, freeing the values of the
    /// others. Returns the keys removed, in the order they were in.
    pub fn retain(&self, mut keep: impl FnMut(&K) -> bool) -> Vec<K> {
        // `keep` is asked with the list unborrowed, so it may read it — or even change it: what it
        // turned down is held by key, never by position, so it still names the right entries.
        let dropped: HashSet<K> = self
            .keys_untracked()
            .into_iter()
            .filter(|key| !keep(key))
            .collect();
        let gone: Vec<Entry<K, V>> = {
            let mut store = self.shared.store.borrow_mut();
            let (kept, gone) = store
                .entries
                .drain(..)
                .partition(|entry| !dropped.contains(&entry.key));
            store.entries = kept;
            store.at.clear();
            store.place_from(0);
            store.debug_check(0);
            gone
        };
        if gone.is_empty() {
            return Vec::new();
        }
        let keys = gone.iter().map(|entry| entry.key.clone()).collect();
        for entry in gone {
            entry.scope.dispose();
        }
        self.order_changed();
        keys
    }

    /// **Move the entry for `key` after the entry `after`** (`None`: first); its values stay as they
    /// are. Returns the key it came after before the move, so the move can be undone. Refused, with
    /// nothing changed, when either key is not in the list or `after` is `key` itself.
    pub fn move_after(&self, key: &K, after: Option<&K>) -> Result<Option<K>, KeyedVecError> {
        if after == Some(key) {
            return Err(KeyedVecError::AfterItself);
        }
        let mut store = self.shared.store.borrow_mut();
        let from = *store.at.get(key).ok_or(KeyedVecError::NoSuchKey)?;
        if after.is_some_and(|after| !store.at.contains_key(after)) {
            return Err(KeyedVecError::NoSuchNeighbour);
        }
        let before = store.key_at(from.checked_sub(1));
        if before.as_ref() == after {
            return Ok(before);
        }
        // Where it lands, worked out before anything changes so nothing after can fail: just past
        // `after`, one nearer when the entry leaves from before that place.
        let past_after = store.place_after(after)?;
        let to = if from < past_after {
            past_after - 1
        } else {
            past_after
        };
        let entry = store.entries.remove(from);
        store.entries.insert(to, entry);
        store.place_from(from.min(to));
        store.debug_check(from.min(to));
        drop(store);
        self.order_changed();
        Ok(before)
    }

    /// **Put the entries in the order `keys` names**, in one pass; their values stay as they are.
    /// Returns the order they were in, so the change can be undone. Refused, with nothing changed,
    /// unless `keys` names every key of the list, each once.
    pub fn reorder(&self, keys: &[K]) -> Result<Vec<K>, KeyedVecError> {
        let mut store = self.shared.store.borrow_mut();
        if keys.len() != store.entries.len() {
            return Err(KeyedVecError::NotTheSameKeys);
        }
        let mut taken = vec![false; keys.len()];
        let mut from = Vec::with_capacity(keys.len());
        for key in keys {
            let at = *store.at.get(key).ok_or(KeyedVecError::NotTheSameKeys)?;
            if std::mem::replace(&mut taken[at], true) {
                return Err(KeyedVecError::NotTheSameKeys);
            }
            from.push(at);
        }
        let was: Vec<K> = store.entries.iter().map(|e| e.key.clone()).collect();
        if from.iter().enumerate().all(|(to, &at)| to == at) {
            return Ok(was);
        }
        let mut held: Vec<Option<Entry<K, V>>> = store.entries.drain(..).map(Some).collect();
        store.entries = from.into_iter().filter_map(|at| held[at].take()).collect();
        store.place_from(0);
        store.debug_check(0);
        drop(store);
        self.order_changed();
        Ok(was)
    }

    /// **Make the list hold `wanted`, in its order, keeping every entry it already has by key** —
    /// how a saved or resent snapshot comes back without anything being rebuilt. An entry whose key
    /// is wanted stays, with its scope and whoever follows its values, and `update` gives it the
    /// wanted data (a [`Signal::set`](crate::SignalUpdate::set) to the same value wakes nobody); an
    /// entry whose key is not wanted is removed and its values freed; a wanted key the list lacks gets
    /// a new entry made by `make` in a scope of its own; then the entries are put in the wanted order.
    /// The order wakes its followers only when it changed, so a snapshot of what the list already
    /// holds wakes nobody. Refused, with nothing changed, when `wanted` names a key twice.
    ///
    /// ```
    /// use heca_reactive::{KeyedVec, Signal, SignalGet, SignalUpdate, signal};
    ///
    /// let items: KeyedVec<u32, Signal<&str>> = KeyedVec::new();
    /// items.push(1, || signal("one")).unwrap();
    /// items.push(2, || signal("two")).unwrap();
    /// let kept = items.get(&2).unwrap();
    /// items
    ///     .reconcile([(2, "deux"), (3, "trois")], signal, |value, title| value.set(title))
    ///     .unwrap();
    /// assert_eq!(items.keys(), vec![2, 3]);
    /// assert_eq!(kept.get(), "deux"); // the same entry, its value changed in place
    /// ```
    pub fn reconcile<T>(
        &self,
        wanted: impl IntoIterator<Item = (K, T)>,
        mut make: impl FnMut(T) -> V,
        mut update: impl FnMut(&V, T),
    ) -> Result<(), KeyedVecError> {
        let wanted: Vec<(K, T)> = wanted.into_iter().collect();
        let mut keys: HashSet<&K> = HashSet::with_capacity(wanted.len());
        if !wanted.iter().all(|(key, _)| keys.insert(key)) {
            return Err(KeyedVecError::KeyTaken);
        }
        self.retain(|key| keys.contains(key));
        let order: Vec<K> = wanted.iter().map(|(key, _)| key.clone()).collect();
        for (key, data) in wanted {
            match self.get_untracked(&key) {
                Some(value) => update(&value, data),
                None => self.push(key, || make(data))?,
            }
        }
        // Every key now in the list is wanted and every wanted key is in it, unless `make` or
        // `update` — the caller's code — changed the list meanwhile; then the order is refused
        // rather than guessed.
        self.reorder(&order).map(|_| ())
    }

    /// An entry for `key`, its value made by `make` inside a new scope of its own.
    fn make_entry(&self, key: K, make: impl FnOnce() -> V) -> Entry<K, V> {
        let scope = self.shared.owner.create_child();
        let value = with_scope(scope, make);
        Entry { key, value, scope }
    }

    fn order_changed(&self) {
        self.shared.order.update(|_| ());
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::{SignalGet, create_effect};

    fn list(keys: &[u32]) -> KeyedVec<u32, Signal<u32>> {
        let list = KeyedVec::new();
        for &key in keys {
            list.push(key, || signal(key * 10)).unwrap();
        }
        list
    }

    /// Counts the runs of an effect following the list's order and every entry's value.
    fn runs_following(list: &KeyedVec<u32, Signal<u32>>) -> Rc<Cell<u32>> {
        let runs = Rc::new(Cell::new(0));
        let counted = runs.clone();
        let read = list.read_only();
        create_effect(move |_| {
            for (_, value) in read.entries() {
                value.get();
            }
            counted.set(counted.get() + 1);
        });
        runs
    }

    fn reconciled(list: &KeyedVec<u32, Signal<u32>>, wanted: &[(u32, u32)]) {
        list.reconcile(wanted.iter().copied(), signal, |value, data| {
            value.set(data)
        })
        .unwrap();
    }

    #[test]
    fn reconciling_with_what_the_list_holds_wakes_nobody() {
        let list = list(&[1, 2, 3]);
        let runs = runs_following(&list);
        reconciled(&list, &[(1, 10), (2, 20), (3, 30)]);
        assert_eq!(runs.get(), 1);
    }

    #[test]
    fn reconciling_keeps_the_entries_it_already_has() {
        let list = list(&[1, 2]);
        let kept = list.get(&2).unwrap();
        reconciled(&list, &[(2, 21), (3, 30)]);
        assert_eq!(list.keys(), vec![2, 3]);
        assert_eq!(
            kept.get(),
            21,
            "the entry kept is the same one, changed in place"
        );
    }

    #[test]
    fn reconciling_frees_the_entries_it_drops() {
        let list = list(&[1, 2]);
        let dropped = list.get(&1).unwrap();
        reconciled(&list, &[(2, 20)]);
        assert!(
            dropped.try_get_untracked().is_none(),
            "the dropped entry's value was freed"
        );
    }

    #[test]
    fn reconciling_puts_the_entries_in_the_wanted_order() {
        let list = list(&[1, 2, 3]);
        reconciled(&list, &[(3, 30), (4, 40), (1, 10)]);
        assert_eq!(list.keys(), vec![3, 4, 1]);
    }

    #[test]
    fn reconciling_with_a_key_named_twice_changes_nothing() {
        let list = list(&[1, 2]);
        let refused = list.reconcile([(1, 5), (1, 6)], signal, |value, data| value.set(data));
        assert_eq!(refused, Err(KeyedVecError::KeyTaken));
        assert_eq!(
            list.entries()
                .iter()
                .map(|(k, v)| (*k, v.get()))
                .collect::<Vec<_>>(),
            [(1, 10), (2, 20)]
        );
    }

    #[test]
    fn an_entry_goes_after_the_key_it_is_given() {
        let list = list(&[1, 3]);
        list.insert(Some(&1), 2, || signal(20)).unwrap();
        assert_eq!(list.keys(), vec![1, 2, 3]);
    }

    #[test]
    fn an_entry_with_no_neighbour_goes_first() {
        let list = list(&[1, 2]);
        list.insert(None, 0, || signal(0)).unwrap();
        assert_eq!(list.keys(), vec![0, 1, 2]);
    }

    #[test]
    fn a_pushed_entry_goes_last() {
        let list = list(&[1, 2]);
        list.push(3, || signal(30)).unwrap();
        assert_eq!(list.keys(), vec![1, 2, 3]);
    }

    #[test]
    fn a_taken_key_is_refused_without_running_make() {
        let list = list(&[1]);
        let ran = Cell::new(false);
        let refused = list.push(1, || {
            ran.set(true);
            signal(0)
        });
        assert_eq!((refused, ran.get()), (Err(KeyedVecError::KeyTaken), false));
    }

    #[test]
    fn a_key_taken_while_make_ran_is_refused_and_its_values_freed() {
        let list = Rc::new(list(&[1]));
        let made = Rc::new(Cell::new(None));
        let (inner, seen) = (list.clone(), made.clone());
        let refused = list.push(2, move || {
            inner.push(2, || signal(0)).unwrap();
            let value = signal(20);
            seen.set(Some(value));
            value
        });
        let freed = made.get().map(|value| value.try_get_untracked());
        assert_eq!(
            (refused, list.keys(), freed),
            (Err(KeyedVecError::KeyTaken), vec![1, 2], Some(None))
        );
    }

    #[test]
    fn an_entry_goes_after_its_neighbour_even_when_make_moved_it() {
        let list = Rc::new(list(&[1, 2]));
        let inner = list.clone();
        list.insert(Some(&1), 3, move || {
            inner.insert(None, 0, || signal(0)).unwrap();
            signal(30)
        })
        .unwrap();
        assert_eq!(list.keys(), vec![0, 1, 3, 2]);
    }

    #[test]
    fn retain_drops_the_turned_down_keys_even_when_keep_changed_the_list() {
        let list = Rc::new(list(&[1, 2, 3]));
        let inner = list.clone();
        list.retain(move |key| {
            if *key == 1 {
                inner.insert(None, 0, || signal(0)).unwrap();
            }
            *key != 2
        });
        assert_eq!(list.keys(), vec![0, 1, 3]);
    }

    #[test]
    fn an_unknown_neighbour_is_refused_and_changes_nothing() {
        let list = list(&[1]);
        assert_eq!(
            list.insert(Some(&9), 2, || signal(0)),
            Err(KeyedVecError::NoSuchNeighbour)
        );
        assert_eq!(list.keys(), vec![1]);
    }

    #[test]
    fn an_entry_is_found_after_the_entries_before_it_moved() {
        let list = list(&[1, 2, 3]);
        list.insert(None, 0, || signal(0)).unwrap();
        list.remove(&1).unwrap();
        assert_eq!(list.get(&3).map(|value| value.get()), Some(30));
    }

    #[test]
    fn removing_an_entry_frees_every_value_made_for_it() {
        let list: KeyedVec<u32, (Signal<u32>, Signal<u32>)> = KeyedVec::new();
        list.push(1, || (signal(1), signal(2))).unwrap();
        let (value, made_alongside) = list.get(&1).unwrap();
        list.remove(&1).unwrap();
        assert_eq!(
            (
                value.try_get_untracked(),
                made_alongside.try_get_untracked()
            ),
            (None, None)
        );
    }

    #[test]
    fn removing_an_entry_says_the_key_it_came_after() {
        let list = list(&[1, 2, 3]);
        assert_eq!(list.remove(&2), Ok(Some(1)));
    }

    #[test]
    fn retain_keeps_the_accepted_entries_and_frees_the_rest() {
        let list = list(&[1, 2, 3, 4]);
        let gone_value = list.get(&2).unwrap();
        let gone = list.retain(|key| key % 2 == 1);
        assert_eq!(
            (list.keys(), gone, gone_value.try_get_untracked()),
            (vec![1, 3], vec![2, 4], None)
        );
    }

    #[test]
    fn a_moved_entry_keeps_its_value() {
        let list = list(&[1, 2, 3]);
        let value = list.get(&3).unwrap();
        list.move_after(&3, None).unwrap();
        assert_eq!(
            (list.keys(), list.get(&3) == Some(value)),
            (vec![3, 1, 2], true)
        );
    }

    #[test]
    fn a_move_says_the_key_it_came_after_so_it_can_be_undone() {
        let list = list(&[1, 2, 3]);
        let before = list.move_after(&3, None).unwrap();
        list.move_after(&3, before.as_ref()).unwrap();
        assert_eq!(list.keys(), vec![1, 2, 3]);
    }

    #[test]
    fn an_entry_cannot_go_after_itself() {
        let list = list(&[1, 2]);
        assert_eq!(
            list.move_after(&1, Some(&1)),
            Err(KeyedVecError::AfterItself)
        );
    }

    #[test]
    fn a_reorder_says_the_old_order_so_it_can_be_undone() {
        let list = list(&[1, 2, 3]);
        let was = list.reorder(&[3, 1, 2]).unwrap();
        list.reorder(&was).unwrap();
        assert_eq!(list.keys(), vec![1, 2, 3]);
    }

    #[test]
    fn a_reorder_that_repeats_a_key_is_refused() {
        let list = list(&[1, 2]);
        assert_eq!(list.reorder(&[1, 1]), Err(KeyedVecError::NotTheSameKeys));
    }

    #[test]
    fn a_reader_of_the_order_follows_an_insert() {
        let list = list(&[1]);
        let seen = Rc::new(Cell::new(0));
        let read = list.read_only();
        let counted = seen.clone();
        create_effect(move |_| counted.set(read.len()));
        list.insert(Some(&1), 2, || signal(20)).unwrap();
        assert_eq!(seen.get(), 2);
    }

    #[test]
    fn a_change_to_an_entrys_value_does_not_wake_a_reader_of_the_order() {
        let list = list(&[1]);
        let runs = Rc::new(Cell::new(0));
        let read = list.read_only();
        let counted = runs.clone();
        create_effect(move |_| {
            read.keys();
            counted.set(counted.get() + 1);
        });
        list.get(&1).unwrap().set(99);
        assert_eq!(runs.get(), 1, "only the first run");
    }

    #[test]
    fn dropping_the_list_frees_its_entries() {
        let list = list(&[1]);
        let value = list.get_untracked(&1).unwrap();
        drop(list);
        assert_eq!(value.try_get_untracked(), None);
    }

    #[test]
    fn the_list_can_be_dropped_after_its_owner_scope_freed_its_entries() {
        let owner = Scope::new();
        let list = with_scope(owner, || list(&[1, 2]));
        let value = list.get_untracked(&1).unwrap();
        owner.dispose();
        let freed_by_the_owner = value.try_get_untracked().is_none();
        drop(list);
        let other = signal(5);
        assert_eq!(
            (freed_by_the_owner, other.get_untracked()),
            (true, 5),
            "the second disposal is harmless and frees nothing else"
        );
    }

    /// One full change of a list of `size` entries: built, reversed, half removed, every key looked
    /// up — the best of three runs.
    fn churn(size: u32) -> Duration {
        (0..3)
            .map(|_| {
                let started = Instant::now();
                let list: KeyedVec<u32, u32> = KeyedVec::new();
                for key in 0..size {
                    list.push(key, || key).unwrap();
                }
                let reversed: Vec<u32> = (0..size).rev().collect();
                list.reorder(&reversed).unwrap();
                list.retain(|key| key % 2 == 0);
                let found = (0..size).filter(|key| list.contains(key)).count();
                assert_eq!(found as u32, size.div_ceil(2));
                started.elapsed()
            })
            .min()
            .unwrap_or_default()
    }

    #[test]
    fn a_list_ten_times_longer_takes_about_ten_times_as_long_to_change() {
        let small = churn(2_000);
        let large = churn(20_000);
        // Linear work grows ten times; work that scans the list for each entry grows a hundred
        // times. The margin keeps a noisy machine from failing a linear list.
        let growth = large.as_secs_f64() / small.as_secs_f64().max(f64::EPSILON);
        assert!(
            growth < 40.0,
            "ten times the entries took {growth:.0} times as long ({small:?} → {large:?})"
        );
    }
}
