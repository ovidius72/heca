use super::Base;
use std::rc::Rc;

/// A read-only description of one widget, not a path through its ancestors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentInstance {
    /// Opaque instance identity, stable across moves. Not a persistent settings key.
    pub id: u64,
    /// The widget's declared key or scope name, if any.
    pub name: Option<String>,
}

impl ComponentInstance {
    pub(super) fn of(base: &Base) -> Self {
        Self {
            id: base.focus_id(),
            name: base.identity().map(str::to_owned),
        }
    }
}

/// Facts published by a committed window tree. These are not lifecycle hooks or input gestures.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TreeEvent {
    /// The same mounted instance now has a different direct parent. A reorder is not a change.
    ParentChanged {
        /// The widget that moved; not the descendants it brought along.
        component: ComponentInstance,
        /// Its parent before the transfer.
        previous_parent: ComponentInstance,
        /// Its parent after the transfer.
        current_parent: ComponentInstance,
    },
}

impl TreeEvent {
    /// The stable subscription name used by window event listeners.
    pub fn name(&self) -> &'static str {
        match self {
            Self::ParentChanged { .. } => "component.parent.changed",
        }
    }
}

/// Siblings share the parent's description. Layout may settle several times; only the
/// parent in the finished window frame counts, never a preliminary layout of a subtree.
#[derive(Default)]
pub(super) struct ParentLink {
    committed: Option<Rc<ComponentInstance>>,
    pending: Option<Rc<ComponentInstance>>,
}

impl ParentLink {
    pub(super) fn place(&mut self, parent: &Rc<ComponentInstance>) {
        if self
            .committed
            .as_ref()
            .is_some_and(|old| old.id == parent.id)
        {
            self.committed = Some(parent.clone());
            self.pending = None;
        } else {
            self.pending = Some(parent.clone());
        }
    }

    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn commit(&mut self) -> Option<(Rc<ComponentInstance>, Rc<ComponentInstance>)> {
        let current = self.pending.take()?;
        let previous = self.committed.replace(current.clone())?;
        Some((previous, current))
    }
}
