//! **What every test of the registry uses** — a sink that records the events, and a registry of
//! shelves.

use std::cell::RefCell;
use std::rc::Rc;

use heca_state::{EventSink, Name, Registry, State, StateEvent};

use super::shelf::Shelf;

/// Every event raised, in order.
#[derive(Clone, Default)]
pub struct Recorded(Rc<RefCell<Vec<StateEvent>>>);

impl EventSink for Recorded {
    fn raise(&mut self, event: &StateEvent) {
        self.0.borrow_mut().push(event.clone());
    }
}

impl Recorded {
    /// The events raised since the last call, in order.
    pub fn taken(&self) -> Vec<StateEvent> {
        self.0.take()
    }

    /// The events raised since the last call, as (their State, the item they are about).
    pub fn taken_about(&self) -> Vec<(String, u64)> {
        self.taken()
            .iter()
            .map(|event| {
                (
                    event.state().map(Name::to_string).unwrap_or_default(),
                    event.payload()["id"].as_u64().unwrap_or_default(),
                )
            })
            .collect()
    }
}

/// A registry holding `shelves`, registered in order, and what it raises.
pub fn registry_of(shelves: Vec<Shelf>) -> (Registry, Recorded) {
    let recorded = Recorded::default();
    let mut registry = Registry::new(recorded.clone());
    for shelf in shelves {
        let key = Shelf::key(&shelf.name().to_string());
        if let Err(refused) = registry.register(&key, shelf) {
            panic!("a test shelf was refused: {refused}");
        }
    }
    (registry, recorded)
}

/// The ids the shelf `shelf` holds, in order.
pub fn ids(registry: &Registry, shelf: &str) -> Vec<u32> {
    registry
        .get(&Shelf::key(shelf))
        .map(|shelf| shelf.titles().into_iter().map(|(id, _)| id).collect())
        .unwrap_or_default()
}

/// Require the operation to report the expected defect even in debug mode.
/// An unrelated panic must fail the test.
pub(super) fn assert_rollback(
    expected: &str,
    index: usize,
    run: impl FnOnce() -> Option<heca_state::TransactionError>,
) {
    let said = heca_defect::defects(|| {
        let error = run();
        assert!(
            matches!(&error, Some(heca_state::TransactionError::Defect {
            state, at, undone: true, ..
        }) if state == expected && *at == index),
            "{error:?}"
        );
    });
    assert_eq!(said.len(), 1, "{said:?}");
}
