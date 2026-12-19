//! Removed entries stay available for the inverse operations of one transaction.
//! Forward insertions always build their requested values. Only an inverse may
//! restore a removed entry without running its constructor.

use super::{Entry, Shared};
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::{Rc, Weak};

type Lists = HashMap<*const (), Box<dyn Any>>;
thread_local! {
    static LOAD: RefCell<Option<Lists>> = const { RefCell::new(None) };
    static UNDO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn in_direction<R>(undo: bool, run: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            UNDO.set(self.0);
        }
    }
    let _direction = Restore(UNDO.replace(undo));
    run()
}

/// Apply inverses inside [`provisional_removals`]. An inverse insertion
/// reclaims the original entry together with all its live readers.
pub fn restoring_removals<R>(undo: impl FnOnce() -> R) -> R {
    in_direction(true, undo)
}

pub(super) fn restoring() -> bool {
    UNDO.get()
}

/// Keep removed keyed entries alive across a transaction and its inverses. Entries
/// still absent at commit are disposed before batched readers are released.
pub fn provisional_removals<R>(load: impl FnOnce() -> R) -> R {
    struct Guard(Option<Lists>);
    impl Drop for Guard {
        fn drop(&mut self) {
            let removed = LOAD.with(|slot| slot.replace(self.0.take()));
            drop(removed);
        }
    }
    let _guard = Guard(LOAD.with(|slot| slot.replace(Some(Lists::new()))));
    in_direction(false, load)
}

struct Removed<K: 'static, V> {
    // Prevent address reuse while an entry can still be reclaimed.
    _list: Weak<Shared<K, V>>,
    // A transaction can replace and then remove the same key more than once.
    entries: HashMap<K, Vec<Entry<K, V>>>,
}

impl<K, V> Drop for Removed<K, V> {
    fn drop(&mut self) {
        for entry in self.entries.values().flatten() {
            entry.scope.dispose();
        }
    }
}

pub(super) fn retire<K: Clone + Eq + Hash + 'static, V: 'static>(
    list: &Rc<Shared<K, V>>,
    entry: Entry<K, V>,
) {
    let dispose = LOAD.with(|slot| {
        if restoring() {
            return Some(entry);
        }
        let mut slot = slot.borrow_mut();
        let Some(lists) = slot.as_mut() else {
            return Some(entry);
        };
        let removed = lists
            .entry(Rc::as_ptr(list).cast())
            .or_insert_with(|| {
                Box::new(Removed {
                    _list: Rc::downgrade(list),
                    entries: HashMap::new(),
                })
            })
            .downcast_mut::<Removed<K, V>>()
            .expect("a list keeps its entry type");
        removed
            .entries
            .entry(entry.key.clone())
            .or_default()
            .push(entry);
        None
    });
    if let Some(entry) = dispose {
        entry.scope.dispose();
    }
}

pub(super) fn reclaim<K: Eq + Hash + 'static, V: 'static>(
    list: &Rc<Shared<K, V>>,
    key: &K,
) -> Option<Entry<K, V>> {
    LOAD.with(|slot| {
        slot.borrow_mut()
            .as_mut()?
            .get_mut(&Rc::as_ptr(list).cast())?
            .downcast_mut::<Removed<K, V>>()?
            .entries
            .get_mut(key)?
            .pop()
    })
}
