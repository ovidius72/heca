//! Value changes belonging to a mount. Only weak delivery tickets leave the owner's scope.

use super::{frame::observe_changes, intrinsic::Definition};
use crate::builders::{IntoLive, LiveValue};
pub use heca_reactive::Initial;
use heca_reactive::{SignalUpdate, SignalWith, signal};
use std::{
    any::{Any, TypeId},
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

trait Deliver {
    fn deliver(&self) -> bool;
}

#[derive(Default)]
struct Pending {
    tickets: RefCell<Vec<Weak<dyn Deliver>>>,
    delivering: Cell<bool>,
}

#[derive(Clone, Default)]
pub(crate) struct EffectQueue(Rc<Pending>);

impl EffectQueue {
    pub(crate) fn flush(&self) -> bool {
        if self.0.delivering.get() || !self.pending() {
            return false;
        }
        struct Delivery<'a>(&'a Cell<bool>);
        impl Drop for Delivery<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        self.0.delivering.set(true);
        let _delivery = Delivery(&self.0.delivering);
        let tickets = self.0.tickets.take();
        let mut delivered = false;
        for ticket in tickets {
            if let Some(job) = ticket.upgrade() {
                delivered |= job.deliver();
            }
        }
        delivered
    }

    pub(crate) fn pending(&self) -> bool {
        !self.0.tickets.borrow().is_empty()
    }
}

struct Job<T, F> {
    pending: RefCell<Option<(Option<T>, T)>>,
    action: RefCell<F>,
}

impl<T: PartialEq, F: FnMut(T)> Deliver for Job<T, F> {
    fn deliver(&self) -> bool {
        let change = self.pending.take();
        if let Some((before, now)) = change
            && before.as_ref() != Some(&now)
        {
            heca_reactive::untrack(|| (self.action.borrow_mut())(now));
            return true;
        }
        false
    }
}

type Switch = Box<dyn Fn(&dyn Any)>;
#[derive(Default)]
pub(super) struct Fields(Vec<(&'static str, Switch)>);

impl Fields {
    pub(super) fn retarget(&self, next: &(impl Definition + 'static)) {
        heca_reactive::batch(|| {
            next.visit_effect_fields(&mut |name, source| {
                for (_, switch) in self.0.iter().filter(|(field, _)| *field == name) {
                    switch(source);
                }
            })
        });
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The effect capability lent to a native component in its own `on_mount`. With no host
/// services needed, a grid-ui hook can borrow `&MountEffects` directly; in heca use
/// `&heca::MountCx`. Neither a child at its use site nor `render()` receives this capability.
pub struct MountEffects {
    // Addresses are compared only during the hook, while all original fields are borrowed.
    // Retargeting later uses the declared field name, never an address or a signal's value.
    names: Vec<(TypeId, *const (), &'static str)>,
    fields: Rc<RefCell<Fields>>,
}

impl MountEffects {
    pub(super) fn new(owner: &(impl Definition + 'static), fields: Rc<RefCell<Fields>>) -> Self {
        let mut names = Vec::new();
        owner.visit_effect_fields(&mut |name, field| {
            names.push((field.type_id(), std::ptr::from_ref(field).cast(), name));
        });
        Self { names, fields }
    }

    pub(crate) fn borrowed<T, S>(&self, field: &S) -> LiveValue<T>
    where
        T: Clone + PartialEq + 'static,
        S: IntoLive<T> + Clone + 'static,
    {
        let source = field.clone().into_live();
        let Some(&(_, _, name)) = self.names.iter().find(|(ty, addr, _)| {
            *ty == TypeId::of::<S>() && *addr == std::ptr::from_ref(field).cast()
        }) else {
            return source;
        };
        let slot = signal(source);
        self.fields.borrow_mut().0.push((
            name,
            Box::new(move |new| {
                let new = new
                    .downcast_ref::<S>()
                    .expect("a view field retains its declared type");
                let source = new.clone().into_live();
                if slot.with_untracked(|current| *current != source) {
                    slot.set(source);
                }
            }),
        ));
        LiveValue::live(move || slot.with(LiveValue::now))
    }

    /// Act on the latest distinct source value at the window's next input/frame boundary.
    /// Only the source is tracked. `Initial::Run` includes its initial value; `Skip` does not.
    /// Borrow a view prop to follow its replacement source without remounting. An owned
    /// signal, memo or selector follows the handles supplied to it. Hiding keeps the effect;
    /// removal releases the observer and cancels outstanding delivery, not already-started work.
    pub fn effect<T: Clone + PartialEq + 'static>(
        &self,
        source: impl IntoLive<T>,
        initial: Initial,
        action: impl FnMut(T) + 'static,
    ) {
        let source = source.mount_source(self);
        let queue = Rc::downgrade(&super::intrinsic::context().effects.0);
        let job = Rc::new(Job::<T, _> {
            pending: RefCell::new(None),
            action: RefCell::new(action),
        });
        observe_changes(
            initial,
            move || source.now(),
            move |old, value, window| {
                let mut pending = job.pending.borrow_mut();
                if let Some((_, latest)) = pending.as_mut() {
                    latest.clone_from(value);
                } else if let Some(queue) = queue.upgrade() {
                    *pending = Some((old.cloned(), value.clone()));
                    let ticket: Rc<dyn Deliver> = job.clone();
                    queue.tickets.borrow_mut().push(Rc::downgrade(&ticket));
                    drop(pending);
                    window.request();
                }
            },
        );
    }
}
