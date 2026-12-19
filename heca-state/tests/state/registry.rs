//! **The registry** — ids checked in one place, a transaction the whole change or nothing, undo,
//! and events only after a commit — tried on a shelf of titled items.

use std::cell::Cell;
use std::rc::Rc;

use super::shelf::{Shelf, ShelfOp, follow_all, main_key};
use super::support::{Recorded, registry_of};
use heca_reactive::create_effect;
use heca_state::{ApplyError, Name, RegisterError, Registry, StateEvent, TransactionError};

/// A registry holding the shelf "shelf" with items 1 "a", 2 "b", 3 "c", and what it raised.
fn a_shelf() -> (Registry, Recorded) {
    a_shelf_of(Shelf::new("shelf", &[(1, "a"), (2, "b"), (3, "c")]))
}

fn a_shelf_of(shelf: Shelf) -> (Registry, Recorded) {
    registry_of(vec![shelf])
}

fn titles(registry: &Registry) -> Vec<(u32, String)> {
    registry
        .get(&main_key())
        .map(Shelf::titles)
        .unwrap_or_default()
}

fn owned(items: &[(u32, &str)]) -> Vec<(u32, String)> {
    items.iter().map(|(id, t)| (*id, (*t).to_owned())).collect()
}

/// How many times an effect following the whole shelf has run, its first run included.
fn runs_following(registry: &Registry) -> Rc<Cell<u32>> {
    let runs = Rc::new(Cell::new(0));
    let counted = runs.clone();
    let items = registry
        .get(&main_key())
        .map(Shelf::items)
        .unwrap_or_else(|| panic!("the shelf is registered"));
    create_effect(move |_| {
        follow_all(&items);
        counted.set(counted.get() + 1);
    });
    runs
}

fn added(after: Option<u32>, id: u32, title: &str) -> ShelfOp {
    ShelfOp::Added {
        after,
        id,
        title: title.to_owned(),
    }
}

fn renamed(id: u32, title: &str) -> ShelfOp {
    ShelfOp::Renamed {
        id,
        title: title.to_owned(),
    }
}

#[test]
fn the_same_operations_give_the_same_value_on_two_copies() {
    let ops = [
        added(Some(1), 4, "d"),
        ShelfOp::Moved { id: 3, after: None },
        renamed(2, "bee"),
        ShelfOp::Removed { id: 1 },
    ];
    let (mut server, _) = a_shelf();
    let (mut window, _) = a_shelf();
    for registry in [&mut server, &mut window] {
        if let Err(refused) = registry.transact(&main_key(), &ops) {
            panic!("{refused}");
        }
    }
    assert_eq!(titles(&server), titles(&window));
    assert_eq!(titles(&server), owned(&[(3, "c"), (4, "d"), (2, "bee")]));
}

#[test]
fn every_operation_followed_by_its_undo_gives_back_the_start() {
    let start = owned(&[(1, "a"), (2, "b"), (3, "c")]);
    for op in [
        added(Some(2), 4, "d"),
        added(None, 4, "d"),
        ShelfOp::Removed { id: 2 },
        ShelfOp::Removed { id: 1 },
        renamed(3, "sea"),
        ShelfOp::Moved {
            id: 1,
            after: Some(3),
        },
        ShelfOp::Moved { id: 3, after: None },
    ] {
        let (mut registry, _) = a_shelf();
        let applied = registry
            .transact(&main_key(), std::slice::from_ref(&op))
            .unwrap_or_else(|refused| panic!("{op:?}: {refused}"));
        assert_ne!(titles(&registry), start, "{op:?} changed the shelf");
        if let Err(refused) = registry.transact(&main_key(), applied.undo()) {
            panic!("the undo of {op:?}: {refused}");
        }
        assert_eq!(titles(&registry), start, "{op:?} then its undo");
    }
}

#[test]
fn a_transaction_is_undone_by_its_undo_as_a_whole() {
    let (mut registry, _) = a_shelf();
    let applied = registry
        .transact(
            &main_key(),
            &[
                added(Some(3), 4, "d"),
                ShelfOp::Removed { id: 1 },
                renamed(4, "dee"),
            ],
        )
        .unwrap_or_else(|refused| panic!("{refused}"));
    if let Err(refused) = registry.transact(&main_key(), applied.undo()) {
        panic!("{refused}");
    }
    assert_eq!(titles(&registry), owned(&[(1, "a"), (2, "b"), (3, "c")]));
}

/// A refused transaction is refused at the operation that broke it, before anything was written:
/// the shelf is as it was, nobody following it ran, and no event was raised.
fn refused_with_nothing_changed(ops: &[ShelfOp], at: usize, error: ApplyError) {
    let (mut registry, recorded) = a_shelf();
    let runs = runs_following(&registry);
    let result = registry.transact(&main_key(), ops);
    assert_eq!(
        result.err(),
        Some(TransactionError::Refused {
            state: Name::of("shelf"),
            at,
            error
        }),
        "{ops:?}"
    );
    assert_eq!(
        titles(&registry),
        owned(&[(1, "a"), (2, "b"), (3, "c")]),
        "{ops:?}"
    );
    assert_eq!(
        runs.get(),
        1,
        "{ops:?}: whoever follows the shelf was woken"
    );
    assert!(recorded.taken().is_empty(), "{ops:?}: an event was raised");
}

#[test]
fn an_operation_naming_a_missing_id_refuses_the_whole_transaction() {
    refused_with_nothing_changed(
        &[renamed(1, "ay"), ShelfOp::Removed { id: 9 }],
        1,
        ApplyError::MissingId("9".into()),
    );
}

#[test]
fn an_id_brought_in_twice_in_one_transaction_is_refused() {
    refused_with_nothing_changed(
        &[added(None, 5, "e"), added(Some(1), 5, "e again")],
        1,
        ApplyError::IdTaken("5".into()),
    );
}

#[test]
fn an_id_taken_away_earlier_in_the_transaction_is_missing_after() {
    refused_with_nothing_changed(
        &[ShelfOp::Removed { id: 2 }, renamed(2, "bee")],
        1,
        ApplyError::MissingId("2".into()),
    );
}

#[test]
fn a_rule_of_the_state_refuses_the_whole_transaction() {
    refused_with_nothing_changed(
        &[
            renamed(1, "ay"),
            ShelfOp::Moved {
                id: 2,
                after: Some(2),
            },
        ],
        1,
        ApplyError::Refused("an item cannot go after itself".into()),
    );
}

#[test]
fn an_operation_valid_only_after_the_one_before_it_passes() {
    let (mut registry, _) = a_shelf();
    let result = registry.transact(
        &main_key(),
        &[
            added(Some(3), 4, "d"),
            ShelfOp::Moved {
                id: 1,
                after: Some(4),
            },
        ],
    );
    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(
        titles(&registry),
        owned(&[(2, "b"), (3, "c"), (4, "d"), (1, "a")])
    );
}

#[test]
fn a_committed_transaction_wakes_whoever_follows_the_state_once() {
    let (mut registry, _) = a_shelf();
    let runs = runs_following(&registry);
    let result = registry.transact(
        &main_key(),
        &[
            renamed(1, "ay"),
            renamed(2, "bee"),
            ShelfOp::Moved { id: 3, after: None },
        ],
    );
    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(
        runs.get(),
        2,
        "one run at the start, one for the whole transaction"
    );
}

#[test]
fn an_operation_that_fails_after_its_checks_is_undone_with_the_ones_before_it() {
    let (mut registry, recorded) =
        a_shelf_of(Shelf::new("shelf", &[(1, "a"), (2, "b"), (3, "c")]).defective());
    let ops = [
        ShelfOp::Moved {
            id: 1,
            after: Some(3),
        },
        added(None, 4, "d"),
        renamed(2, "bee"),
    ];
    super::support::assert_rollback("shelf", 2, || registry.transact(&main_key(), &ops).err());
    assert_eq!(titles(&registry), owned(&[(1, "a"), (2, "b"), (3, "c")]));
    assert!(
        recorded.taken().is_empty(),
        "an undone transaction raised an event"
    );

    // The live values are not left mid-batch: a follower made now runs at the next change, not
    // at the end of a batch that never ends.
    let runs = runs_following(&registry);
    let result = registry.transact(&main_key(), &[ShelfOp::Moved { id: 3, after: None }]);
    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(
        runs.get(),
        2,
        "the change after a defect woke whoever follows the shelf"
    );
}

#[test]
fn a_committed_transaction_raises_its_events_in_order_from_its_state() {
    let (mut registry, recorded) = a_shelf();
    let result = registry.transact(&main_key(), &[added(None, 4, "d"), renamed(4, "dee")]);
    assert!(result.is_ok(), "{:?}", result.err());
    let events = recorded.taken();
    let seen: Vec<_> = events
        .iter()
        .map(|e| {
            (
                e.state().map(Name::to_string),
                e.name().to_string(),
                e.kind_of().map(Name::to_string),
            )
        })
        .collect();
    let from_shelf = |kind: &str| {
        (
            Some("shelf".to_owned()),
            "shelf.changed".to_owned(),
            Some(kind.to_owned()),
        )
    };
    assert_eq!(seen, vec![from_shelf("added"), from_shelf("renamed")]);
}

#[test]
fn a_removal_tells_what_it_removed() {
    let (mut registry, recorded) = a_shelf();
    let result = registry.transact(&main_key(), &[ShelfOp::Removed { id: 2 }]);
    assert!(result.is_ok(), "{:?}", result.err());
    let events = recorded.taken();
    assert_eq!(
        events.first().map(StateEvent::payload),
        Some(&serde_json::json!({ "id": 2, "title": "b" }))
    );
}

#[test]
fn one_type_can_be_two_states_under_two_names() {
    let recorded = Recorded::default();
    let mut registry = Registry::new(recorded.clone());
    let (left, right) = (Shelf::key("shelf.left"), Shelf::key("shelf.right"));
    let both = [
        registry.register(&left, Shelf::new("shelf.left", &[(1, "a")])),
        registry.register(&right, Shelf::new("shelf.right", &[(1, "z")])),
    ];
    assert_eq!(both, [Ok(()), Ok(())]);
    let result = registry.transact(&left, &[renamed(1, "ay")]);
    assert!(result.is_ok(), "{:?}", result.err());
    let read = |key| registry.get(key).map(Shelf::titles);
    assert_eq!(read(&left), Some(owned(&[(1, "ay")])));
    assert_eq!(
        read(&right),
        Some(owned(&[(1, "z")])),
        "the other shelf did not change"
    );
    assert_eq!(
        recorded.taken().first().map(|e| e.name().to_string()),
        Some("shelf.left.changed".to_owned())
    );
}

#[test]
fn a_state_is_registered_only_under_a_good_new_name_of_its_own() {
    let (mut registry, _) = a_shelf();
    let registered = |registry: &mut Registry, key: &str, shelf: Shelf| {
        registry.register(&Shelf::key(key), shelf)
    };
    assert_eq!(
        registered(&mut registry, "shelf", Shelf::new("shelf", &[])),
        Err(RegisterError::Taken(Name::of("shelf")))
    );
    assert_eq!(
        registered(&mut registry, "Shelf", Shelf::new("Shelf", &[])),
        Err(RegisterError::BadName(Name::of("Shelf")))
    );
    assert_eq!(
        registered(&mut registry, "other", Shelf::new("books", &[])),
        Err(RegisterError::NotItsKey {
            key: Name::of("other"),
            state: Name::of("books"),
        })
    );
    assert_eq!(
        registered(
            &mut registry,
            "books",
            Shelf::new("books", &[]).declaring(Name::of("Books Changed"))
        ),
        Err(RegisterError::BadEventName {
            state: Name::of("books"),
            event: Name::of("Books Changed"),
        })
    );
    assert!(
        registry.get(&Shelf::key("books")).is_none(),
        "a refused State is not kept"
    );
}

#[test]
fn a_transaction_on_a_state_not_registered_is_refused() {
    let (mut registry, _) = a_shelf();
    let result = registry.transact(&Shelf::key("absent"), &[renamed(1, "ay")]);
    assert_eq!(
        result.err(),
        Some(TransactionError::NotRegistered(Name::of("absent")))
    );
}

#[test]
fn rollback_after_replacing_a_key_twice_restores_its_original_reader() {
    let (mut registry, recorded) =
        a_shelf_of(Shelf::new("shelf", &[(1, "first"), (2, "other")]).defective());
    let items = registry.get(&main_key()).unwrap().items();
    let original = items.get_untracked(&1).unwrap();
    let ops = [
        ShelfOp::Removed { id: 1 },
        added(None, 1, "second"),
        ShelfOp::Removed { id: 1 },
        added(None, 1, "third"),
        renamed(2, "refused"),
    ];
    super::support::assert_rollback("shelf", 4, || registry.transact(&main_key(), &ops).err());
    assert_eq!(items.get_untracked(&1), Some(original));
    assert_eq!(titles(&registry), owned(&[(1, "first"), (2, "other")]));
    assert!(recorded.taken().is_empty());
}

#[test]
fn one_operation_cannot_create_or_remove_the_same_id_twice() {
    refused_with_nothing_changed(
        &[ShelfOp::Twice {
            id: 5,
            remove: false,
        }],
        0,
        ApplyError::IdTaken("5".into()),
    );
    refused_with_nothing_changed(
        &[ShelfOp::Twice {
            id: 1,
            remove: true,
        }],
        0,
        ApplyError::MissingId("1".into()),
    );
}
