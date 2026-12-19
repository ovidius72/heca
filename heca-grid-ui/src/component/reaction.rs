//! **An action after a value changes** — private scheduling machinery for the widget that owns
//! the reaction. Not a builder for installing behaviour on a child (D23). The library runs it after
//! the value changed — in the next frame, or before the next event reaches the tree if that comes
//! first — and never otherwise. Nothing checks the value every frame.
//!
//! The next event is the browser's rule: an `input` listener has run before the next key arrives.
//! A palette that filters on its query has filtered before the arrow that moves through the result,
//! even when both came in one frame — and no widget keeps a flag to find that out.

use std::any::Any;
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

/// **A component seen as `Any`**, so a reaction a widget registered on itself can be handed that
/// widget back. Implemented once, here, for every component.
pub trait AsAny {
    /// This component, to be downcast to its own type.
    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// Exchange two definitions after matching their concrete type.
    #[doc(hidden)]
    fn exchange(&mut self, other: &mut dyn Any);
}

impl<T: Any> AsAny for T {
    fn exchange(&mut self, other: &mut dyn Any) {
        if let Some(other) = other.downcast_mut::<T>() {
            std::mem::swap(self, other);
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// The action a change left to run, on the widget handed back to it.
type DueAction = Box<dyn FnOnce(&mut dyn Any)>;

/// One wake flag for the widget, not a scan of all its bindings on idle input or frames.
#[derive(Default)]
pub(crate) struct Reactions {
    entries: Vec<Reaction>,
    pending: OnceCell<Rc<Cell<bool>>>,
}

impl Reactions {
    pub(crate) fn wake(&self) -> Rc<Cell<bool>> {
        self.pending.get_or_init(Default::default).clone()
    }

    pub(crate) fn remove_property(&mut self, field: crate::builders::live_option::Property) {
        self.entries.retain(|r| r.property != Some(field));
    }

    pub(crate) fn push(&mut self, reaction: Reaction) -> &mut Reaction {
        self.entries.push_mut(reaction)
    }
}

/// One `on_change`: the action waiting to run because the value changed.
///
/// It follows its value **from the moment it is declared**, not from the first layout as a shown
/// value does: a picker opened before it was ever laid out must still hand out its letters, and a
/// reaction that only started following at the first layout would learn "open" as where it began
/// and never act on it.
pub(crate) struct Reaction {
    /// The action for the change that happened, if one did since the last frame.
    due: Rc<RefCell<Option<DueAction>>>,
    before_measure: bool,
    pub(crate) property: Option<crate::builders::live_option::Property>,
}

impl Reaction {
    /// **Run `act` with the new value whenever `read` gives a different one** — on the widget of
    /// type `W` that holds it, which `act` receives back.
    pub(crate) fn new<W: 'static, T: Clone + PartialEq + 'static>(
        wake: Rc<Cell<bool>>,
        read: impl Fn() -> T + 'static,
        act: impl Fn(&mut W, T) + 'static,
    ) -> Self {
        let due: Rc<RefCell<Option<DueAction>>> = Rc::default();
        let act = Rc::new(act);
        let pending = due.clone();
        super::frame::observe_changes(
            heca_reactive::Initial::Skip,
            read,
            move |_, value, window| {
                let (act, changed) = (act.clone(), value.clone());
                *pending.borrow_mut() = Some(Box::new(move |widget: &mut dyn Any| {
                    if let Some(widget) = widget.downcast_mut::<W>() {
                        act(widget, changed);
                    }
                }));
                wake.set(true);
                window.request();
            },
        );
        Self {
            due,
            before_measure: false,
            property: None,
        }
    }

    /// Also settle this value before layout reads it (for example a text field's caret).
    /// Ordinary user actions still wait for input or a frame, not a measurement.
    pub(crate) fn before_measure(&mut self) {
        self.before_measure = true;
    }

    /// The action for a change since the last frame, taken so it runs once.
    pub(crate) fn take_due(&self) -> Option<DueAction> {
        self.due.borrow_mut().take()
    }
}

/// **Run every reaction due on `widget`** — the frame walk's, before it steps anything else and
/// again once the values it moves have stepped, so the frame a value changed in, from outside or
/// by a run, also shows what its action did.
pub(crate) fn run_due<C: super::Component + ?Sized>(widget: &mut C) {
    run_matching(widget, |_| true);
}

pub(crate) fn run_before_measure(widget: &mut dyn super::Component) {
    run_matching(widget, |reaction| reaction.before_measure);
}

fn run_matching<C: super::Component + ?Sized>(widget: &mut C, matches: impl Fn(&Reaction) -> bool) {
    let reactions = &widget.base().reactions;
    let Some(wake) = reactions.pending.get().filter(|wake| wake.get()) else {
        return;
    };
    wake.set(false);
    let due: Vec<_> = reactions
        .entries
        .iter()
        .filter_map(|r| {
            if matches(r) {
                r.take_due()
            } else {
                if r.due.borrow().is_some() {
                    wake.set(true);
                }
                None
            }
        })
        .collect();
    for act in due {
        act(widget.as_any_mut());
    }
}

/// **A value the frame walk acts on, its first one included** — what an open flag or a followed
/// focus signal says, kept in `due` for the next frame to take. Unlike a [`Reaction`], the value it
/// starts with counts: a flag already raised before the first layout is acted on, not learnt as
/// where it began. A later change asks for a frame; the first value is taken by the frame the
/// widget is first laid out in anyway.
pub(crate) fn keep_due<T: 'static>(due: Rc<Cell<Option<T>>>, read: impl Fn() -> T + 'static) {
    super::observe_frame(move |seen: Option<()>, window| {
        due.set(Some(read()));
        if seen.is_some() {
            window.request();
        }
    });
}

/// [`run_due`] on `node` and everything below it — what `dispatch` runs before an event goes in.
pub(crate) fn run_due_tree(node: &mut dyn super::Component) {
    run_due(node);
    for child in node.base_mut().children.iter_mut() {
        run_due_tree(child.as_mut());
    }
}
