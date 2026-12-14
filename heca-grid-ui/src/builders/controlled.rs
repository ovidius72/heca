//! **A value the user changes, the way React has it** — controlled or uncontrolled, with one
//! `on_change`. Written once here; every widget whose value the user changes (`Select`, `Tabs`,
//! `Toggle`, `Checkbox`, `Input`, `ScrollBar`) holds one, so none answers these questions its own
//! way.
//!
//! | The caller writes | What the widget does on a user's change |
//! |---|---|
//! | `.value(signal)` | writes the caller's signal (shared both ways), then tells `on_change` |
//! | `.value(2)`, `.value(move \|\| ..)` | shows that value and only tells `on_change`: it changes when the caller changes it (React's `value`) |
//! | `.default_value(2)`, or nothing | starts there, keeps its own value from then on, and tells `on_change` (React's `defaultValue`) |
//!
//! `on_change` hears **the user's** changes only — a pick, a click, a keystroke, a drag — with the
//! new value, typed. A value the caller moves is shown and is not reported back to it.

use heca_reactive::{Signal, SignalGet, SignalUpdate};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::IntoLive;

/// What a widget is told to do when the user changes its value.
type Handler<T> = Rc<RefCell<Option<Box<dyn Fn(T)>>>>;

/// **The value a widget shows and the user changes** — see the [module](self).
pub(crate) struct Controlled<T: 'static> {
    /// What the widget shows.
    value: Signal<T>,
    /// Whether a user's change writes `value` — true unless the caller gave a fixed or derived
    /// value.
    writes: Rc<Cell<bool>>,
    on_change: Handler<T>,
}

impl<T: 'static> Clone for Controlled<T> {
    fn clone(&self) -> Self {
        Self {
            value: self.value,
            writes: self.writes.clone(),
            on_change: self.on_change.clone(),
        }
    }
}

impl<T: Clone + PartialEq + 'static> Controlled<T> {
    /// Uncontrolled, starting at `initial`.
    pub(crate) fn new(initial: T) -> Self {
        Self {
            value: heca_reactive::signal(initial),
            writes: Rc::new(Cell::new(true)),
            on_change: Rc::default(),
        }
    }

    /// What the widget shows now — read where the widget acts on it (an arrow key moving from it),
    /// never followed.
    pub(crate) fn current(&self) -> T {
        self.value.get_untracked()
    }

    /// What the widget shows now, as a signal it reads (never one a caller writes into).
    pub(crate) fn signal(&self) -> Signal<T> {
        self.value
    }

    /// **The caller's value** (React's `value`): a signal is shared both ways; a fixed or derived
    /// value is shown and a user's change only reaches `on_change`.
    pub(crate) fn control(&self, value: impl IntoLive<T>, base: &crate::component::Base) {
        let value = value.into_live();
        let shared = value.is_signal();
        self.writes.set(shared);
        if shared {
            value.bind(&self.value, base);
        } else {
            value.show_in(self.value, base);
        }
    }

    /// **Where an uncontrolled widget starts** (React's `defaultValue`): the widget keeps its own
    /// value from here.
    pub(crate) fn start_at(&self, initial: T, base: &crate::component::Base) {
        self.writes.set(true);
        super::LiveValue::fixed(initial).show_in(self.value, base);
    }

    /// **The value it shows is `new`, though nobody changed it** — written where the widget may
    /// write it, and not told to `on_change`: a `<select>` whose value names no option shows, and
    /// is, its first.
    pub(crate) fn settle(&self, new: T) {
        if self.writes.get() && self.value.get_untracked() != new {
            self.value.set(new);
        }
    }

    /// What to do when the user changes the value; given again, it replaces the last.
    pub(crate) fn on_change(&self, f: impl Fn(T) + 'static) {
        *self.on_change.borrow_mut() = Some(Box::new(f));
    }

    /// **The user changed it to `new`**: written where the widget may write it, then told to
    /// `on_change`. Nothing happens when it is what is shown already.
    pub(crate) fn user_changed(&self, new: T) {
        if self.value.get_untracked() == new {
            return;
        }
        if self.writes.get() {
            self.value.set(new.clone());
        }
        if let Some(f) = self.on_change.borrow().as_ref() {
            f(new);
        }
    }
}

impl Controlled<bool> {
    /// **The user flipped it** — a click on a toggle, a checkbox, a fold: the opposite of what is
    /// shown, as [`user_changed`](Self::user_changed). Returns the new value.
    pub(crate) fn flip(&self) -> bool {
        let now = !self.current();
        self.user_changed(now);
        now
    }
}
