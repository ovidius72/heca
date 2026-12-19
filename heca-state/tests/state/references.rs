//! **Data about another State's parts kept in step** — a State declares which States it holds data
//! about; removing one of their parts clears that data in the same transaction, or is refused
//! while it is there. Tried on shelves whose items are about other shelves' items.

use std::cell::Cell;
use std::rc::Rc;

use super::shelf::{Shelf, ShelfOp, follow_all};
use super::support::{Recorded, ids, registry_of};
use heca_reactive::create_effect;
use heca_state::{Name, OnRemove, RegisterError, Registry, TransactionError, UnregisterError};

fn removed(id: u32) -> ShelfOp {
    ShelfOp::Removed { id }
}

fn item(id: u32) -> (u32, &'static str) {
    (id, "item")
}

/// A ← B ← C: B's items are about A's, C's about B's — each clearing when its target's goes.
fn chain(c_on_remove: OnRemove) -> Vec<Shelf> {
    vec![
        Shelf::new("a", &[item(1), item(2)]),
        Shelf::new("b", &[item(10), item(11)])
            .referring("a", OnRemove::Clear)
            .about(10, "a", 1)
            .about(11, "a", 2),
        Shelf::new("c", &[item(100), item(101)])
            .referring("b", c_on_remove)
            .about(100, "b", 10)
            .about(101, "b", 11),
    ]
}

#[test]
fn a_removal_clears_the_data_about_it_down_a_chain_of_three() {
    let (mut registry, recorded) = registry_of(chain(OnRemove::Clear));
    let applied = registry
        .transact(&Shelf::key("a"), &[removed(1)])
        .unwrap_or_else(|refused| panic!("{refused}"));
    assert_eq!(
        [
            ids(&registry, "a"),
            ids(&registry, "b"),
            ids(&registry, "c")
        ],
        [vec![2], vec![11], vec![101]]
    );
    let order = |names: &[&str]| {
        names
            .iter()
            .map(|n| Name::from((*n).to_owned()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        applied.cleared().cloned().collect::<Vec<_>>(),
        order(&["b", "c"])
    );
    assert_eq!(
        recorded.taken_about(),
        vec![("a".into(), 1), ("b".into(), 10), ("c".into(), 100)],
        "the events come from every State, each after the State it holds data about"
    );
}

#[test]
fn the_whole_transaction_is_undone_state_by_state() {
    let (mut registry, _) = registry_of(chain(OnRemove::Clear));
    let applied = registry
        .transact(&Shelf::key("a"), &[removed(1)])
        .unwrap_or_else(|refused| panic!("{refused}"));
    let mut undo = |key: &str, ops: Option<&[ShelfOp]>| {
        let ops = ops.unwrap_or_else(|| panic!("{key} was cleared"));
        if let Err(refused) = registry.transact(&Shelf::key(key), ops) {
            panic!("the undo of {key}: {refused}");
        }
    };
    undo("a", Some(applied.undo()));
    undo("b", applied.undo_of(&Shelf::key("b")));
    undo("c", applied.undo_of(&Shelf::key("c")));
    assert_eq!(
        [
            ids(&registry, "a"),
            ids(&registry, "b"),
            ids(&registry, "c")
        ],
        [vec![1, 2], vec![10, 11], vec![100, 101]]
    );
}

#[test]
fn a_state_reached_from_two_sides_is_cleared_once_with_both() {
    let (mut registry, recorded) = registry_of(vec![
        Shelf::new("a", &[item(1)]),
        Shelf::new("b", &[item(10)])
            .referring("a", OnRemove::Clear)
            .about(10, "a", 1),
        Shelf::new("c", &[item(20)])
            .referring("a", OnRemove::Clear)
            .about(20, "a", 1),
        Shelf::new("d", &[item(100), item(200), item(300)])
            .referring("b", OnRemove::Clear)
            .referring("c", OnRemove::Clear)
            .about(100, "b", 10)
            .about(200, "c", 20)
            .about(300, "b", 99),
    ]);
    let applied = registry
        .transact(&Shelf::key("a"), &[removed(1)])
        .unwrap_or_else(|refused| panic!("{refused}"));
    assert_eq!(ids(&registry, "d"), vec![300]);
    let cleared: Vec<String> = applied.cleared().map(Name::to_string).collect();
    assert_eq!(cleared, ["b", "c", "d"], "d is in the transaction once");
    assert_eq!(
        recorded.taken_about(),
        vec![
            ("a".into(), 1),
            ("b".into(), 10),
            ("c".into(), 20),
            ("d".into(), 100),
            ("d".into(), 200),
        ]
    );
}

#[test]
fn a_refusal_anywhere_down_the_chain_refuses_the_whole_transaction() {
    let (mut registry, recorded) = registry_of(chain(OnRemove::Refuse));
    let runs = Rc::new(Cell::new(0));
    let counted = runs.clone();
    let followed: Vec<_> = ["a", "b", "c"]
        .iter()
        .filter_map(|name| registry.get(&Shelf::key(name)).map(Shelf::items))
        .collect();
    create_effect(move |_| {
        followed.iter().for_each(follow_all);
        counted.set(counted.get() + 1);
    });
    let result = registry.transact(&Shelf::key("a"), &[removed(1)]);
    assert_eq!(
        result.err(),
        Some(TransactionError::Referenced {
            state: Name::of("c"),
            target: Name::of("b"),
            id: serde_json::json!(10),
        })
    );
    assert_eq!(
        [
            ids(&registry, "a"),
            ids(&registry, "b"),
            ids(&registry, "c")
        ],
        [vec![1, 2], vec![10, 11], vec![100, 101]],
        "nothing changed in any State"
    );
    assert_eq!(runs.get(), 1, "nobody following any State was woken");
    assert!(recorded.taken_about().is_empty(), "no event was raised");
}

#[test]
fn a_refusing_state_with_nothing_about_the_part_lets_it_go() {
    let (mut registry, _) = registry_of(chain(OnRemove::Refuse));
    let result = registry.transact(&Shelf::key("c"), &[removed(100)]);
    assert!(result.is_ok(), "{:?}", result.err());
    let result = registry.transact(&Shelf::key("a"), &[removed(1)]);
    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(ids(&registry, "b"), vec![11]);
}

#[test]
fn a_part_removed_and_brought_back_in_one_transaction_keeps_the_data_about_it() {
    let (mut registry, recorded) = registry_of(chain(OnRemove::Clear));
    let ops = [
        removed(1),
        ShelfOp::Added {
            after: None,
            id: 1,
            title: "back".into(),
        },
    ];
    let applied = registry
        .transact(&Shelf::key("a"), &ops)
        .unwrap_or_else(|refused| panic!("{refused}"));
    assert_eq!(applied.cleared().count(), 0);
    assert_eq!(ids(&registry, "b"), vec![10, 11]);
    assert_eq!(recorded.taken_about().len(), 2, "only a's own two events");
    let shelf = registry.get(&Shelf::key("a")).unwrap();
    assert_eq!(shelf.titles().first(), Some(&(1, "back".to_owned())));
}

#[test]
fn the_data_about_several_removed_parts_is_cleared_in_the_order_they_were_removed() {
    let order = [4, 2, 6, 1, 5];
    for _ in 0..32 {
        let a_items: Vec<_> = (1..=6).map(item).collect();
        let b_items: Vec<_> = (1..=6).map(|id| item(10 + id)).collect();
        let mut b = Shelf::new("b", &b_items).referring("a", OnRemove::Clear);
        for id in 1..=6 {
            b = b.about(10 + id, "a", id);
        }
        let (mut registry, recorded) = registry_of(vec![Shelf::new("a", &a_items), b]);
        let ops: Vec<_> = order.iter().map(|id| removed(*id)).collect();
        if let Err(refused) = registry.transact(&Shelf::key("a"), &ops) {
            panic!("{refused}");
        }
        let b_events: Vec<u64> = recorded
            .taken_about()
            .into_iter()
            .filter(|(state, _)| state == "b")
            .map(|(_, id)| id)
            .collect();
        assert_eq!(b_events, [14, 12, 16, 11, 15]);
    }
}

#[test]
fn a_defect_while_clearing_undoes_every_state() {
    let (mut registry, recorded) = registry_of(vec![
        Shelf::new("a", &[item(1), item(2)]),
        Shelf::new("b", &[item(10)])
            .referring("a", OnRemove::Clear)
            .about(10, "a", 1)
            .defective_removals(),
    ]);
    let items = registry.get(&Shelf::key("a")).unwrap().items();
    let original = items.get_untracked(&1).unwrap();
    super::support::assert_rollback("b", 0, || {
        registry.transact(&Shelf::key("a"), &[removed(1)]).err()
    });
    assert_eq!(items.get_untracked(&1), Some(original));
    assert_eq!(
        [ids(&registry, "a"), ids(&registry, "b")],
        [vec![1, 2], vec![10]]
    );
    assert!(recorded.taken_about().is_empty());
}

#[test]
fn a_state_naming_itself_is_refused_with_where_such_ties_belong() {
    let recorded = Recorded::default();
    let mut registry = Registry::new(recorded);
    let result = registry.register(
        &Shelf::key("a"),
        Shelf::new("a", &[]).referring("a", OnRemove::Clear),
    );
    assert_eq!(
        result,
        Err(RegisterError::ReferenceCycle {
            state: Name::of("a")
        })
    );
    let said = result
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(said.contains("its own apply"), "{said}");
}

#[test]
fn a_state_is_registered_after_the_states_it_holds_data_about() {
    let recorded = Recorded::default();
    let mut registry = Registry::new(recorded);
    let result = registry.register(
        &Shelf::key("b"),
        Shelf::new("b", &[]).referring("a", OnRemove::Clear),
    );
    assert_eq!(
        result,
        Err(RegisterError::MissingTarget {
            state: Name::of("b"),
            target: Name::of("a"),
        })
    );
    let said = result
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(said.contains("registered after"), "{said}");
}

#[test]
fn a_state_others_hold_data_about_is_unregistered_only_after_them() {
    let (mut registry, _) = registry_of(chain(OnRemove::Clear));
    assert!(matches!(
        registry.unregister(&Shelf::key("a")),
        Err(UnregisterError::StillReferenced { ref target, ref by }) if target == "a" && by == "b"
    ));
    assert!(
        registry.get(&Shelf::key("a")).is_some(),
        "a refused unregistering keeps it"
    );
    for name in ["c", "b", "a"] {
        let back = registry
            .unregister(&Shelf::key(name))
            .map(|shelf| shelf.titles().len());
        assert_eq!(back, Ok(2), "{name}");
    }
    assert_eq!(
        registry.unregister(&Shelf::key("a")).err(),
        Some(UnregisterError::NotRegistered(Name::of("a")))
    );
}

#[test]
fn one_record_about_two_removed_parts_is_cleared_once() {
    let (mut registry, recorded) = registry_of(vec![
        Shelf::new("a", &[item(1), item(2)]),
        Shelf::new("b", &[item(10)])
            .referring("a", OnRemove::Clear)
            .about(10, "a", 1)
            .about(10, "a", 2),
    ]);
    registry
        .transact(&Shelf::key("a"), &[removed(1), removed(2)])
        .unwrap();
    assert!(ids(&registry, "b").is_empty());
    assert_eq!(
        recorded.taken_about(),
        vec![("a".into(), 1), ("a".into(), 2), ("b".into(), 10)]
    );
}
