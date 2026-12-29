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

use crate::builders::live_option::Property;
use heca_reactive::Initial;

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
type Applied<T> = Rc<RefCell<Option<T>>>;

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

    pub(crate) fn remove_property(&mut self, field: Property) -> Option<Rc<dyn Any>> {
        let index = self
            .entries
            .iter()
            .position(|r| r.property == Some(field))?;
        self.entries.remove(index).applied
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
    property: Option<Property>,
    applied: Option<Rc<dyn Any>>,
}

impl Reaction {
    /// **Run `act` with the new value whenever `read` gives a different one** — on the widget of
    /// type `W` that holds it, which `act` receives back.
    pub(crate) fn new<W: 'static, T: Clone + PartialEq + 'static>(
        wake: Rc<Cell<bool>>,
        read: impl Fn() -> T + 'static,
        act: impl Fn(&mut W, T) + 'static,
    ) -> Self {
        Self::observe(wake, read, act, Initial::Skip, None)
    }

    /// A replacement keeps the last delivered value as its baseline. The closure waiting on the
    /// previous source is discarded along with that source's subscription.
    pub(crate) fn for_property<W: 'static, T: Clone + PartialEq + 'static>(
        field: Property,
        prior: Option<Rc<dyn Any>>,
        wake: Rc<Cell<bool>>,
        read: impl Fn() -> T + 'static,
        act: impl Fn(&mut W, T) + 'static,
    ) -> Self {
        let applied = prior
            .and_then(|prior| prior.downcast::<RefCell<Option<T>>>().ok())
            .unwrap_or_default();
        let mut reaction = Self::observe(wake, read, act, Initial::Run, Some(applied.clone()));
        reaction.property = Some(field);
        reaction.applied = Some(applied);
        reaction
    }

    fn observe<W: 'static, T: Clone + PartialEq + 'static>(
        wake: Rc<Cell<bool>>,
        read: impl Fn() -> T + 'static,
        act: impl Fn(&mut W, T) + 'static,
        initial: Initial,
        applied: Option<Applied<T>>,
    ) -> Self {
        let due: Rc<RefCell<Option<DueAction>>> = Rc::default();
        let act = Rc::new(act);
        let pending = due.clone();
        super::frame::observe_changes(initial, read, move |old, value, window| {
            if let Some(applied) = &applied {
                let mut applied = applied.borrow_mut();
                match applied.as_ref() {
                    Some(previous) if previous == value => {
                        pending.borrow_mut().take();
                        return;
                    }
                    None => {
                        *applied = Some(value.clone());
                        return;
                    }
                    Some(_) => {}
                }
            }
            let (act, changed, applied) = (act.clone(), value.clone(), applied.clone());
            *pending.borrow_mut() = Some(Box::new(move |widget: &mut dyn Any| {
                if let Some(widget) = widget.downcast_mut::<W>() {
                    if let Some(applied) = applied {
                        applied.replace(Some(changed.clone()));
                    }
                    act(widget, changed);
                }
            }));
            wake.set(true);
            if old.is_some() {
                window.request();
            }
        });
        Self {
            due,
            before_measure: false,
            property: None,
            applied: None,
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

/// A reaction follows the current declaration of a mounted widget. A keyed refresh
/// replaces its subscription and queued work without calling lifecycle hooks again.
pub(super) struct MountedReaction {
    reactions: Vec<Reaction>,
    _scope: super::intrinsic::MountScope,
    rebind: DueAction,
}

pub(crate) fn rebind(widget: &mut dyn super::Component) {
    if let Some(binding) = widget.base_mut().lifetime.before_measure.take() {
        let MountedReaction { rebind, .. } = *binding;
        rebind(widget.as_any_mut());
    }
}

/// Declared once in the widget's own on_mount. Read handles from the receiving widget,
/// never from a captured declaration that may have left the tree.
pub(crate) fn follow_before_measure<
    W: super::Component,
    T: Clone + PartialEq + 'static,
    R: Fn() -> T + 'static,
>(
    owner: &W,
    source: fn(&W) -> R,
    act: impl Fn(&mut W, T) + Copy + 'static,
) {
    on_mount_before_measure(owner, move |widget, bindings| {
        bindings.follow(Initial::Run, source(widget), act);
    });
}

/// Independent sources share one mount scope. A cursor movement must not
/// re-read an expensive source such as the list of commands.
pub(crate) struct Bindings<'a, W> {
    owner: &'a W,
    entries: Vec<Reaction>,
}

impl<W: super::Component> Bindings<'_, W> {
    pub(crate) fn follow<T: Clone + PartialEq + 'static>(
        &mut self,
        initial: Initial,
        read: impl Fn() -> T + 'static,
        act: impl Fn(&mut W, T) + 'static,
    ) {
        let mut reaction =
            Reaction::observe(self.owner.base().reactions.wake(), read, act, initial, None);
        reaction.before_measure();
        self.entries.push(reaction);
    }
}

pub(crate) fn on_mount_before_measure<W: super::Component>(
    owner: &W,
    declare: impl Fn(&W, &mut Bindings<'_, W>) + Copy + 'static,
) {
    let base = owner.base();
    let (reactions, scope) = base.scoped(|| {
        super::intrinsic::MountScope::run(|| {
            let mut bindings = Bindings {
                owner,
                entries: Vec::new(),
            };
            declare(owner, &mut bindings);
            bindings.entries
        })
    });
    let binding = MountedReaction {
        reactions,
        _scope: scope,
        rebind: Box::new(move |next| {
            let owner = next
                .downcast_ref::<W>()
                .expect("a retained widget keeps its type");
            on_mount_before_measure(owner, declare);
        }),
    };
    assert!(
        base.lifetime.before_measure.set(Box::new(binding)).is_ok(),
        "duplicate mount reaction"
    );
}

pub(crate) fn when_before_measure<W: super::Component, R: Fn() -> bool + 'static>(
    owner: &W,
    source: fn(&W) -> R,
    act: fn(&mut W),
) {
    follow_before_measure(owner, source, move |widget, active| {
        if active {
            act(widget);
        }
    });
}

impl crate::Base {
    fn all_reactions(&self) -> impl Iterator<Item = &Reaction> {
        self.reactions.entries.iter().chain(
            self.lifetime
                .before_measure
                .get()
                .into_iter()
                .flat_map(|binding| &binding.reactions),
        )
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

/// Detached subtrees, such as a tooltip bubble, can have a layout reaction due before they are
/// stepped or measured by another tree. A retained measurement must not skip that reaction.
pub(crate) fn has_before_measure_work(widget: &dyn super::Component) -> bool {
    let base = widget.base();
    let reactions = &base.reactions;
    (reactions.pending.get().is_some_and(|pending| pending.get())
        && base
            .all_reactions()
            .any(|reaction| reaction.before_measure && reaction.due.borrow().is_some()))
        || base
            .children
            .iter()
            .any(|child| has_before_measure_work(child.as_ref()))
}

fn run_matching<C: super::Component + ?Sized>(widget: &mut C, matches: impl Fn(&Reaction) -> bool) {
    let reactions = &widget.base().reactions;
    let Some(wake) = reactions.pending.get().filter(|wake| wake.get()) else {
        return;
    };
    wake.set(false);
    let due: Vec<_> = widget
        .base()
        .all_reactions()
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
