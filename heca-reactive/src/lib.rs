//! # heca-reactive
//!
//! **heca's live values**: a value that tells whoever follows it when it changes. The same values
//! serve the widgets, the app's state in each window and the server's, so everything heca
//! shows and everything it keeps changes the same way. This crate depends on nothing else in heca,
//! so every heca crate can use it.
//!
//! - [`signal`] makes a value; [`SignalGet`] / [`SignalWith`] read it, and a read inside an effect,
//!   a memo or a widget's builder follows it; [`SignalUpdate`] writes it.
//! - [`Signal::read_only`] hands a reader a [`ReadSignal`]: the same value, which it can read and
//!   follow but never write.
//! - [`create_memo`] derives a value from others, recomputed only when one of them changes.
//! - [`create_effect`] runs code after a value it reads changes.
//! - [`batch`] makes several writes one change: followers run once, after the last one.
//! - [`Scope`] is where values are created and when they are freed: disposing a scope frees every
//!   value and effect made inside it.
//! - [`KeyedVec`] is an ordered list kept by key, each entry's values in a scope of their own that
//!   is freed when the key leaves — the one keyed list of heca.
//!
//! ```
//! use heca_reactive::{SignalGet, SignalUpdate, create_memo, signal};
//!
//! let count = signal(1);
//! let double = create_memo(move |_| count.get() * 2);
//! count.set(4);
//! assert_eq!(double.get(), 8);
//! ```
//!
//! The values belong to the thread that made them: another thread sends a message to that thread
//! instead of writing.
//!
//! The engine underneath is [`floem_reactive`]; no heca crate names it, so it can be replaced here
//! without touching any of them.

mod effect;
mod keyed_vec;
mod read;

pub use effect::{Initial, create_effect_with};
pub use keyed_vec::{
    KeyedVec, KeyedVecError, ReadKeyedVec, provisional_removals, restoring_removals,
};
pub use read::{
    Memo, RenderLocals, SignalGet, SignalWith, create_effect, create_memo, render_local, rendering,
    untrack,
};

pub use floem_reactive::{ReadSignal, Scope, batch, with_scope};

/// **Writing a signal** — and a write that changes nothing wakes nobody.
///
/// [`set`](Self::set) compares first: writing the value a signal already holds is not a change, so
/// nothing that listens to it runs. Without this, two parts that answer each other — a surface that
/// writes `open = false` when closed, and a host that closes the surface when `open` turns false —
/// pass the same message back and forth for ever; the compiler cannot see it, because every step is
/// correct. With it, the second write is a no-op and the exchange ends. It is the default of
/// SolidJS, Svelte and Leptos for the same reason.
///
/// [`update`](Self::update) changes the value in place and always tells the listeners — for a value
/// that cannot be compared, or a change made inside it.
pub trait SignalUpdate<T> {
    /// Write `value`; nobody is told unless it differs from what the signal holds.
    fn set(&self, value: T)
    where
        T: PartialEq + 'static;
    /// Change the value in place, and tell the listeners.
    fn update(&self, f: impl FnOnce(&mut T))
    where
        T: 'static;
    /// Change the value in place, tell the listeners, and return what `f` returned — `None` when
    /// the signal has been freed.
    fn try_update<O>(&self, f: impl FnOnce(&mut T) -> O) -> Option<O>
    where
        T: 'static;
}

impl<T> SignalUpdate<T> for Signal<T> {
    fn set(&self, value: T)
    where
        T: PartialEq + 'static,
    {
        if SignalWith::with_untracked(self, |now| *now != value) {
            floem_reactive::SignalUpdate::set(self, value);
        }
    }
    fn update(&self, f: impl FnOnce(&mut T))
    where
        T: 'static,
    {
        floem_reactive::SignalUpdate::update(self, f);
    }
    fn try_update<O>(&self, f: impl FnOnce(&mut T) -> O) -> Option<O>
    where
        T: 'static,
    {
        floem_reactive::SignalUpdate::try_update(self, f)
    }
}

/// **A live value you can read and write.** Cheap to copy and move into closures.
///
/// Whoever owns a value keeps its `Signal`; whoever only reads it gets
/// [`read_only`](floem_reactive::RwSignal::read_only), a [`ReadSignal`] that follows every write
/// and cannot make one:
///
/// ```compile_fail
/// use heca_reactive::{SignalUpdate, signal};
///
/// let owned = signal(1);
/// owned.read_only().set(2); // a reader cannot write
/// ```
pub type Signal<T> = floem_reactive::RwSignal<T>;

/// Make a live value holding `value`, in the current [`Scope`].
pub fn signal<T: 'static>(value: T) -> Signal<T> {
    let signal = Signal::new(value);
    read::created(signal);
    signal
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    /// Counts how many times an effect following `value` has run, its first run included.
    fn runs_of_an_effect_following(value: Signal<i32>) -> Rc<Cell<u32>> {
        let runs = Rc::new(Cell::new(0));
        let counted = runs.clone();
        create_effect(move |_| {
            value.get();
            counted.set(counted.get() + 1);
        });
        runs
    }

    #[test]
    fn writing_the_value_a_signal_holds_wakes_nobody() {
        let value = signal(3);
        let runs = runs_of_an_effect_following(value);
        value.set(3);
        assert_eq!(runs.get(), 1, "an equal write ran the effect again");
    }

    #[test]
    fn writing_a_new_value_wakes_its_followers() {
        let value = signal(3);
        let runs = runs_of_an_effect_following(value);
        value.set(4);
        assert_eq!(runs.get(), 2);
    }

    #[test]
    fn an_update_always_wakes_its_followers() {
        let value = signal(3);
        let runs = runs_of_an_effect_following(value);
        value.update(|_| {});
        assert_eq!(runs.get(), 2);
    }

    #[test]
    fn writes_in_a_batch_wake_a_follower_once() {
        let value = signal(0);
        let runs = runs_of_an_effect_following(value);
        batch(|| {
            value.set(1);
            value.set(2);
        });
        assert_eq!(
            runs.get(),
            2,
            "one run at creation, one for the whole batch"
        );
    }

    #[test]
    fn a_read_only_view_follows_the_writes_of_its_owner() {
        let owned = signal(1);
        let read = owned.read_only();
        owned.set(5);
        assert_eq!(read.get_untracked(), 5);
    }

    #[test]
    fn disposing_a_scope_frees_the_values_made_in_it() {
        let scope = Scope::new();
        let value = with_scope(scope, || signal(7));
        scope.dispose();
        assert_eq!(value.try_get_untracked(), None);
    }
}
