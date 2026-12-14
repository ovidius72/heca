//! **An action after a value changes** — the one mechanism behind `on_change(value, ..)` (D23):
//! SwiftUI's `.onChange(of:perform:)`, React's `useEffect(fn, [deps])`, Flutter's
//! `didUpdateWidget`. A widget says what it follows and what to do; the library runs it once, after
//! the value changed — in the next frame, or before the next event reaches the tree if that comes
//! first — and never otherwise. Nothing checks the value every frame.
//!
//! The next event is the browser's rule: an `input` listener has run before the next key arrives.
//! A palette that filters on its query has filtered before the arrow that moves through the result,
//! even when both came in one frame — and no widget keeps a flag to find that out.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// **A component seen as `Any`**, so a reaction a widget registered on itself can be handed that
/// widget back. Implemented once, here, for every component.
pub trait AsAny {
    /// This component, to be downcast to its own type.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Any> AsAny for T {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// The action a change left to run, on the widget handed back to it.
type DueAction = Box<dyn FnOnce(&mut dyn Any)>;

/// One `on_change`: the action waiting to run because the value changed.
///
/// It follows its value **from the moment it is declared**, not from the first layout as a shown
/// value does: a picker opened before it was ever laid out must still hand out its letters, and a
/// reaction that only started following at the first layout would learn "open" as where it began
/// and never act on it.
pub(crate) struct Reaction {
    /// The action for the change that happened, if one did since the last frame.
    due: Rc<RefCell<Option<DueAction>>>,
}

impl Reaction {
    /// **Run `act` with the new value whenever `read` gives a different one** — on the widget of
    /// type `W` that holds it, which `act` receives back.
    pub(crate) fn new<W: 'static, T: Clone + PartialEq + 'static>(
        read: impl Fn() -> T + 'static,
        act: impl Fn(&mut W, T) + 'static,
    ) -> Self {
        let due: Rc<RefCell<Option<DueAction>>> = Rc::default();
        let act = Rc::new(act);
        let pending = due.clone();
        heca_reactive::create_effect(move |seen: Option<T>| {
            let value = read();
            // The first run only learns the value: a reaction is to a change.
            if seen.as_ref().is_some_and(|seen| *seen != value) {
                let (act, changed) = (act.clone(), value.clone());
                *pending.borrow_mut() = Some(Box::new(move |widget: &mut dyn Any| {
                    if let Some(widget) = widget.downcast_mut::<W>() {
                        act(widget, changed);
                    }
                }));
                crate::component::request_frame();
            }
            value
        });
        Self { due }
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
    let due: Vec<_> = widget
        .base()
        .reactions
        .iter()
        .filter_map(Reaction::take_due)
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
    heca_reactive::create_effect(move |seen: Option<()>| {
        due.set(Some(read()));
        if seen.is_some() {
            crate::component::request_frame();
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
