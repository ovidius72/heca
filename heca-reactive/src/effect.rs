use crate::{create_effect, untrack};

/// Whether observing a value also acts on its initial value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Initial {
    /// Deliver the first value, then distinct changes.
    Run,
    /// Learn the first value without delivering it.
    Skip,
}

/// A configured [`create_effect`]. Only reads in `source` are dependencies; `changed`
/// receives the previous and current samples, untracked, when they differ. The current
/// reactive scope owns the observer. Use [`crate::create_memo`] for a pure derived value.
pub fn create_effect_with<T: PartialEq + 'static>(
    initial: Initial,
    source: impl Fn() -> T + 'static,
    changed: impl Fn(Option<&T>, &T) + 'static,
) {
    create_effect(move |previous: Option<T>| {
        let current = source();
        if previous
            .as_ref()
            .map_or(initial == Initial::Run, |old| old != &current)
        {
            untrack(|| changed(previous.as_ref(), &current));
        }
        current
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Scope, SignalGet, SignalUpdate, signal, with_scope};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    #[test]
    fn only_the_selected_value_is_a_dependency_and_initial_delivery_is_optional() {
        let input = signal(0);
        let incidental = signal(0);
        let reads = Rc::new(Cell::new(0));
        let log = Rc::new(RefCell::new(Vec::new()));
        let owner = Scope::new();
        for policy in [Initial::Run, Initial::Skip] {
            let reads = reads.clone();
            let log = log.clone();
            with_scope(owner, || {
                create_effect_with(
                    policy,
                    move || {
                        reads.set(reads.get() + 1);
                        input.get() / 2
                    },
                    move |old, value| {
                        log.borrow_mut()
                            .push((policy, old.copied(), *value, incidental.get()))
                    },
                )
            });
        }
        assert_eq!(&*log.borrow(), &[(Initial::Run, None, 0, 0)]);
        incidental.set(5);
        assert_eq!(reads.get(), 2, "callback reads are not dependencies");
        input.set(1);
        assert_eq!(log.borrow().len(), 1);
        input.set(2);
        owner.dispose();
        input.set(4);
        let log = log.borrow();
        assert_eq!(log.len(), 3);
        for policy in [Initial::Run, Initial::Skip] {
            assert!(log.contains(&(policy, Some(0), 1, 5)));
        }
    }
}
