//! A controller can outlive the particular subtree that presents it.

use super::intrinsic::{Definition, MountedHooks};
use crate::{WidgetModel, runtime::MountContext};
use std::{
    cell::{Cell, OnceCell},
    rc::{Rc, Weak},
};

/// One owned placement. Moving it keeps the mount; dropping it ends the mount even when
/// an old presentation still exists. The presentation never owns the controller.
pub struct RetainedOwner<T: Definition + 'static>(Rc<Instance<T>>);

struct Instance<T: Definition> {
    hooks: OnceCell<MountedHooks>,
    value: T,
    visible: Cell<bool>,
}

/// A window applies a group of placement edits before exposing the new tree. A controller
/// added and removed in that group never enters it, so it must not start work.
pub struct OwnerPlacements<C: MountContext> {
    context: C,
    pending: Vec<Weak<dyn Pending>>,
}

trait Pending {
    fn enter(&self, context: &dyn std::any::Any);
}

impl<T: Definition> Pending for Instance<T> {
    fn enter(&self, context: &dyn std::any::Any) {
        self.hooks
            .get_or_init(|| MountedHooks::start(self.value.intrinsic_hooks(), Some(context)));
    }
}

impl<C: MountContext> OwnerPlacements<C> {
    /// Use the same context for every controller seated in this window.
    pub fn new(context: C) -> Self {
        Self {
            context,
            pending: Vec::new(),
        }
    }

    /// Queue a new placement, returning the owner the host keeps or removes.
    pub fn place<T: Definition + 'static>(&mut self, value: T) -> RetainedOwner<T> {
        let instance = Rc::new(Instance {
            value,
            hooks: OnceCell::new(),
            visible: Cell::new(false),
        });
        let pending: Rc<dyn Pending> = instance.clone();
        self.pending.push(Rc::downgrade(&pending));
        RetainedOwner(instance)
    }

    /// Commit the surviving placements. Moving an existing placement adds no work here.
    pub fn commit(&mut self) {
        for owner in self.pending.drain(..).filter_map(|owner| owner.upgrade()) {
            owner.enter(&self.context);
        }
    }
}

impl<T: Definition + 'static> RetainedOwner<T> {
    /// The subtree which currently shows this placement. Visibility is decided by the same
    /// clipped paint pass as a widget's own visibility, not by building or dropping this subtree.
    pub fn present(&self, mut body: WidgetModel) -> WidgetModel {
        if self.0.hooks.get().is_some_and(|h| h.visibility) {
            let owner: Rc<dyn Presented> = self.0.clone();
            body.base_mut().presented_owners.push(Rc::downgrade(&owner));
        }
        body
    }
}

impl<T: Definition> std::ops::Deref for RetainedOwner<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0.value
    }
}

pub(crate) trait Presented {
    fn visible(&self, visible: bool);
}

impl<T: Definition> Presented for Instance<T> {
    fn visible(&self, visible: bool) {
        if self.visible.replace(visible) != visible {
            MountedHooks::visibility(self.value.intrinsic_hooks(), visible);
        }
    }
}

impl<T: Definition> Drop for Instance<T> {
    fn drop(&mut self) {
        self.visible(false);
        if self.hooks.get().is_some_and(|h| h.teardown) {
            MountedHooks::end(self.value.intrinsic_hooks());
        }
    }
}

/// Compare committed frames, not intermediate trees: replacing one visible presentation with
/// another in the same frame does not interrupt the owner's visible lifetime.
#[derive(Default)]
pub(crate) struct Presentations {
    last: Vec<Weak<dyn Presented>>,
    next: Vec<Weak<dyn Presented>>,
}

impl Presentations {
    pub(super) fn seen(&mut self, owners: &[Weak<dyn Presented>]) {
        for owner in owners {
            if !self.next.iter().any(|seen| seen.ptr_eq(owner)) {
                self.next.push(owner.clone());
            }
        }
    }

    pub(crate) fn finish(&mut self) {
        for gone in self
            .last
            .iter()
            .filter(|old| !self.next.iter().any(|new| new.ptr_eq(old)))
        {
            if let Some(owner) = gone.upgrade() {
                owner.visible(false);
            }
        }
        for new in &self.next {
            if let Some(owner) = new.upgrade() {
                owner.visible(true);
            }
        }
        self.last.clear();
        std::mem::swap(&mut self.last, &mut self.next);
    }
}
