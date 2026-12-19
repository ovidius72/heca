//! **Reading a live value** — [`SignalGet`] and [`SignalWith`], heca's own, and the one rule they
//! keep: a component's `render()` hands values to builders and never reads one itself.
//!
//! `render()` runs once, when its node is built. A value it read there would be shown as it was at
//! that moment for ever, because nothing runs `render()` again when the value changes. So while a
//! `render()` runs ([`rendering`]), a read that follows the value — `get`, `with`, `try_get`,
//! `try_with` — is an error in debug builds and tests, said at the read itself:
//!
//! ```text
//! PaneTitle::render() read a live value at heca/src/…/pane_title.rs:31 — pass it to a builder
//! ```
//!
//! A read that follows nothing (`get_untracked`, `with_untracked`) is allowed, and so is every read
//! inside an effect, a memo or [`untrack`]: those are the builders' own code, run by
//! the library, following the value as they should. Release builds check nothing.

use std::cell::{Cell, RefCell};
use std::panic::Location;

use floem_reactive::{ReadSignal, RwSignal};

#[derive(Default)]
struct Render {
    component: &'static str,
    locals: RenderLocals,
}

/// The handles declared by a render. A live list built by that render can
/// recognize them even when its rows are materialized during layout.
#[derive(Clone, Default)]
pub struct RenderLocals(std::rc::Rc<RefCell<LocalHandles>>);
type LocalHandles = std::collections::HashMap<std::any::TypeId, Box<dyn std::any::Any>>;

impl RenderLocals {
    pub fn current() -> Option<Self> {
        RENDERING
            .with_borrow(|stack| stack.last().map(|r| r.locals.clone()))
            .or_else(|| DEFERRED.with_borrow(Clone::clone))
    }
    pub fn during<R>(&self, build: impl FnOnce() -> R) -> R {
        struct Reset(Option<RenderLocals>);
        impl Drop for Reset {
            fn drop(&mut self) {
                DEFERRED.replace(self.0.take());
            }
        }
        let _reset = Reset(DEFERRED.replace(Some(self.clone())));
        build()
    }
}

/// Remember handles only while their declaration is being built, never across frames.
pub(crate) fn created<T: 'static>(signal: RwSignal<T>) {
    RENDERING.with(|stack| {
        if let Some(render) = stack.borrow_mut().last_mut() {
            let mut locals = render.locals.0.borrow_mut();
            let values = locals
                .entry(std::any::TypeId::of::<T>())
                .or_insert_with(|| Box::new(Vec::<RwSignal<T>>::new()));
            if let Some(values) = values.downcast_mut::<Vec<RwSignal<T>>>() {
                values.push(signal);
            }
        }
    });
}

/// Whether a two-way binding was created by this render itself (D15), as
/// opposed to a caller's signal passed in through the view's properties.
pub fn render_local<T: 'static>(signal: RwSignal<T>) -> bool {
    RenderLocals::current().is_some_and(|locals| {
        locals
            .0
            .borrow()
            .get(&std::any::TypeId::of::<T>())
            .and_then(|values| values.downcast_ref::<Vec<RwSignal<T>>>())
            .is_some_and(|values| values.contains(&signal))
    })
}

thread_local! {
    static DEFERRED: RefCell<Option<RenderLocals>> = const { RefCell::new(None) };
    /// The components whose `render()` is running on this thread, innermost last.
    static RENDERING: RefCell<Vec<Render>> = const { RefCell::new(Vec::new()) };
    /// How many effects, memos or untracked blocks are running inside the innermost `render()`:
    /// their reads are the library's, not the render's.
    static SUSPENDED: Cell<u32> = const { Cell::new(0) };
}

/// **Run `render` as `component`'s render** — a followed read inside it is an error, named after
/// the component and the line of the read. What the library calls a component's `render()` with;
/// nothing else needs it.
pub fn rendering<R>(component: &'static str, render: impl FnOnce() -> R) -> R {
    /// Takes the component off the stack however `render` ends, a panic included.
    struct Leave(u32);
    impl Drop for Leave {
        fn drop(&mut self) {
            RENDERING.with(|stack| stack.borrow_mut().pop());
            SUSPENDED.with(|suspended| suspended.set(self.0));
        }
    }
    RENDERING.with(|stack| {
        stack.borrow_mut().push(Render {
            component,
            ..Default::default()
        })
    });
    let _leave = Leave(SUSPENDED.with(|suspended| suspended.replace(0)));
    render()
}

/// **Run `f` as the library's own code**, whose reads follow their values by design: an effect, a
/// memo, an untracked block.
pub(crate) fn as_library<R>(f: impl FnOnce() -> R) -> R {
    struct Resume;
    impl Drop for Resume {
        fn drop(&mut self) {
            SUSPENDED.with(|suspended| suspended.set(suspended.get() - 1));
        }
    }
    SUSPENDED.with(|suspended| suspended.set(suspended.get() + 1));
    let _resume = Resume;
    f()
}

/// A followed read, at `at`: an error while a `render()` runs and no effect of the library does.
#[track_caller]
fn followed() {
    if !cfg!(debug_assertions) || SUSPENDED.with(Cell::get) > 0 {
        return;
    }
    if let Some(component) = RENDERING.with(|stack| stack.borrow().last().map(|r| r.component)) {
        panic!(
            "{component}::render() read a live value at {} — pass it to a builder",
            Location::caller()
        );
    }
}

/// **Read a live value by copy.** A read with `get` follows the value — inside an effect, a memo or
/// a builder's function, that code runs again when it changes; `get_untracked` reads it once.
pub trait SignalGet<T: Clone> {
    /// The value now, followed.
    #[track_caller]
    fn get(&self) -> T
    where
        T: 'static;
    /// The value now, not followed.
    fn get_untracked(&self) -> T
    where
        T: 'static;
    /// The value now, followed — `None` once the value has been freed.
    #[track_caller]
    fn try_get(&self) -> Option<T>
    where
        T: 'static;
    /// The value now, not followed — `None` once the value has been freed.
    fn try_get_untracked(&self) -> Option<T>
    where
        T: 'static;
}

/// **Read a live value in place**, without copying it. `with` follows the value; `with_untracked`
/// reads it once.
pub trait SignalWith<T> {
    /// `f` of the value now, followed.
    #[track_caller]
    fn with<O>(&self, f: impl FnOnce(&T) -> O) -> O
    where
        T: 'static;
    /// `f` of the value now, not followed.
    fn with_untracked<O>(&self, f: impl FnOnce(&T) -> O) -> O
    where
        T: 'static;
    /// `f` of the value now, followed — `None` once the value has been freed.
    #[track_caller]
    fn try_with<O>(&self, f: impl FnOnce(Option<&T>) -> O) -> O
    where
        T: 'static;
    /// `f` of the value now, not followed — `None` once the value has been freed.
    fn try_with_untracked<O>(&self, f: impl FnOnce(Option<&T>) -> O) -> O
    where
        T: 'static;
}

/// **A value derived from others** ([`create_memo`]), recomputed only when one of them changes.
/// Two are equal when they are the same value — the same identity, as two signals are — so a
/// component holding one compares its properties with nothing written by hand.
pub struct Memo<T>(floem_reactive::Memo<T>);

impl<T> Clone for Memo<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Memo<T> {}

impl<T> PartialEq for Memo<T> {
    fn eq(&self, other: &Self) -> bool {
        floem_reactive::SignalWith::id(&self.0) == floem_reactive::SignalWith::id(&other.0)
    }
}

impl<T> Eq for Memo<T> {}

impl<T> std::fmt::Debug for Memo<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Memo")
            .field(&floem_reactive::SignalWith::id(&self.0))
            .finish()
    }
}

/// The two traits for each kind of live value the engine has, every read checked the same way.
/// `Memo .0` reads the engine's value inside heca's own.
macro_rules! reads {
    ($($value:ident $(. $field:tt)?),*) => {$(
        impl<T: Clone> SignalGet<T> for $value<T> {
            #[track_caller]
            fn get(&self) -> T
            where
                T: 'static,
            {
                followed();
                floem_reactive::SignalGet::get(&(*self) $(. $field)?)
            }
            fn get_untracked(&self) -> T
            where
                T: 'static,
            {
                floem_reactive::SignalGet::get_untracked(&(*self) $(. $field)?)
            }
            #[track_caller]
            fn try_get(&self) -> Option<T>
            where
                T: 'static,
            {
                followed();
                floem_reactive::SignalGet::try_get(&(*self) $(. $field)?)
            }
            fn try_get_untracked(&self) -> Option<T>
            where
                T: 'static,
            {
                floem_reactive::SignalGet::try_get_untracked(&(*self) $(. $field)?)
            }
        }

        impl<T> SignalWith<T> for $value<T> {
            #[track_caller]
            fn with<O>(&self, f: impl FnOnce(&T) -> O) -> O
            where
                T: 'static,
            {
                followed();
                floem_reactive::SignalWith::with(&(*self) $(. $field)?, f)
            }
            fn with_untracked<O>(&self, f: impl FnOnce(&T) -> O) -> O
            where
                T: 'static,
            {
                floem_reactive::SignalWith::with_untracked(&(*self) $(. $field)?, f)
            }
            #[track_caller]
            fn try_with<O>(&self, f: impl FnOnce(Option<&T>) -> O) -> O
            where
                T: 'static,
            {
                followed();
                floem_reactive::SignalWith::try_with(&(*self) $(. $field)?, f)
            }
            fn try_with_untracked<O>(&self, f: impl FnOnce(Option<&T>) -> O) -> O
            where
                T: 'static,
            {
                floem_reactive::SignalWith::try_with_untracked(&(*self) $(. $field)?, f)
            }
        }
    )*};
}

reads!(RwSignal, ReadSignal, Memo.0);

/// **Code that runs after a value it reads changes** — run once now, and again on each change.
pub fn create_effect<T: 'static>(f: impl Fn(Option<T>) -> T + 'static) {
    // syntax-ok: the library's own effect, which every builder that follows a value runs on.
    floem_reactive::create_effect(move |previous| as_library(|| f(previous)));
}

/// **A value derived from others**, recomputed only when one of them changes.
pub fn create_memo<T: PartialEq + 'static>(f: impl Fn(Option<&T>) -> T + 'static) -> Memo<T> {
    Memo(floem_reactive::create_memo(move |previous| {
        as_library(|| f(previous))
    }))
}

/// **Read without following**: reads inside `f` subscribe to nothing.
pub fn untrack<T>(f: impl FnOnce() -> T) -> T {
    floem_reactive::untrack(|| as_library(f))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal;

    #[test]
    fn a_followed_read_in_a_render_is_an_error_at_the_read() {
        let panic = std::panic::catch_unwind(|| {
            let value = signal(1);
            rendering("Card", || value.get());
        })
        .expect_err("render must reject a followed read");
        let message = panic.downcast::<String>().expect("render diagnostic");
        let prefix = concat!("Card::render() read a live value at ", file!(), ":");
        assert!(message.starts_with(prefix), "{message}");
    }

    #[test]
    #[should_panic(expected = "Card::render() read a live value")]
    fn a_followed_read_in_place_is_an_error_too() {
        let value = signal(1);
        rendering("Card", || value.with(|v| *v));
    }

    #[test]
    fn a_read_that_follows_nothing_is_allowed_in_a_render() {
        let value = signal(1);
        assert_eq!(rendering("Card", || value.get_untracked()), 1);
    }

    #[test]
    fn an_effect_made_in_a_render_follows_its_values() {
        let value = signal(1);
        let seen = signal(0);
        rendering("Card", || {
            create_effect(move |_| crate::SignalUpdate::set(&seen, value.get()))
        });
        crate::SignalUpdate::set(&value, 2);
        assert_eq!(seen.get_untracked(), 2);
    }

    #[test]
    fn a_read_after_the_render_is_not_the_renders() {
        let value = signal(1);
        rendering("Card", || ());
        assert_eq!(value.get(), 1);
    }

    #[test]
    fn a_memo_equals_itself_and_no_other_memo_of_the_same_value() {
        let value = signal(1);
        let one = create_memo(move |_| value.get());
        let other = create_memo(move |_| value.get());
        let copy = one;
        assert_eq!(one, copy, "the same memo");
        assert_ne!(one, other, "another memo, whatever it holds");
    }

    #[test]
    fn a_render_that_panicked_leaves_nothing_behind() {
        let value = signal(1);
        let _ = std::panic::catch_unwind(|| rendering("Card", || panic!("inside")));
        assert_eq!(value.get(), 1);
    }
}
