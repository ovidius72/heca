//! **Saving and loading** — each persisted State's content saved with its version, loaded back into
//! the registered State by id, older versions migrated, and every entry nobody can use kept and
//! written back — tried on shelves.

use std::cell::Cell;
use std::rc::Rc;

use heca_reactive::create_effect;
use heca_state::{LoadProblem, Name, OnRemove, RegisterError, Registry, Saved, SavedState, State};

use super::shelf::{ItemId, Shelf, follow_all};
use super::support::{Recorded, ids, registry_of};

fn shelf(name: &str, items: &[(ItemId, &str)]) -> Shelf {
    Shelf::new(name, items).saved(1, &[])
}

/// What the shelf `shelf` holds, as (id, title).
fn titles(registry: &Registry, shelf: &str) -> Vec<(ItemId, String)> {
    registry
        .get(&Shelf::key(shelf))
        .map(Shelf::titles)
        .unwrap_or_default()
}

/// A saved form holding `entries`, each (State, version, content).
fn saved_of(entries: &[(&str, u32, serde_json::Value)]) -> Saved {
    let mut saved = Saved::default();
    for (name, version, content) in entries {
        let entry = SavedState {
            version: *version,
            content: content.clone(),
        };
        saved.states.insert((*name).to_owned(), entry);
    }
    saved
}

/// A shelf's content written as data.
fn content(name: &str, items: &[(ItemId, &str)]) -> serde_json::Value {
    serde_json::json!({ "name": name, "items": items })
}

/// The names of the events raised, in order.
fn event_names(recorded: &Recorded) -> Vec<String> {
    recorded
        .taken()
        .iter()
        .map(|event| event.name().to_string())
        .collect()
}

/// Count the runs of an effect following every item of the shelf `shelf`.
fn runs_following(registry: &Registry, shelf: &str) -> Rc<Cell<u32>> {
    let runs = Rc::new(Cell::new(0));
    let counted = runs.clone();
    let items = registry.get(&Shelf::key(shelf)).map(Shelf::items);
    create_effect(move |_| {
        if let Some(items) = &items {
            follow_all(items);
        }
        counted.set(counted.get() + 1);
    });
    runs
}

#[test]
fn a_saved_shelf_comes_back_into_a_new_registry() {
    let (from, _) = registry_of(vec![shelf("a", &[(1, "one"), (2, "two")])]);
    let (saved, problems) = from.save();
    assert!(problems.is_empty(), "{problems:?}");
    let (mut to, recorded) = registry_of(vec![shelf("a", &[])]);
    let problems = to.load(saved);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(titles(&to, "a"), titles(&from, "a"));
    assert_eq!(event_names(&recorded), ["a.restored"]);
}

#[test]
fn a_shelf_that_is_not_saved_is_left_out() {
    let (registry, _) = registry_of(vec![Shelf::new("a", &[(1, "one")])]);
    let (saved, _) = registry.save();
    assert!(saved.states.is_empty());
}

#[test]
fn loading_what_the_shelf_already_holds_wakes_nobody() {
    let (mut registry, _) = registry_of(vec![shelf("a", &[(1, "one"), (2, "two")])]);
    let runs = runs_following(&registry, "a");
    let (saved, _) = registry.save();
    let problems = registry.load(saved);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(runs.get(), 1);
}

#[test]
fn a_load_keeps_the_items_it_already_has() {
    let (mut registry, _) = registry_of(vec![shelf("a", &[(1, "one"), (2, "two")])]);
    let kept = registry
        .get(&Shelf::key("a"))
        .and_then(|shelf| shelf.items().get_untracked(&2));
    registry.load(saved_of(&[(
        "a",
        1,
        content("a", &[(2, "deux"), (3, "trois")]),
    )]));
    assert_eq!(ids(&registry, "a"), [2, 3]);
    let now = registry
        .get(&Shelf::key("a"))
        .and_then(|shelf| shelf.items().get_untracked(&2));
    assert!(
        kept.is_some() && kept == now,
        "item 2 is the same live value"
    );
}

#[test]
fn an_older_entry_is_migrated_one_version_at_a_time() {
    let (mut registry, _) = registry_of(vec![Shelf::new("a", &[]).saved(3, &[1, 2])]);
    let problems = registry.load(saved_of(&[("a", 1, content("a", &[(1, "one")]))]));
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(titles(&registry, "a"), [(1, "one v2 v3".to_owned())]);
}

#[test]
fn a_newer_entry_is_kept_and_written_back() {
    let (mut registry, recorded) = registry_of(vec![shelf("a", &[(1, "one")])]);
    let newer = content("a", &[(9, "from the future")]);
    let problems = registry.load(saved_of(&[("a", 5, newer.clone())]));
    assert!(
        matches!(
            &problems[..],
            [LoadProblem::Newer {
                version: 5,
                reads: 1,
                ..
            }]
        ),
        "{problems:?}"
    );
    assert_eq!(titles(&registry, "a"), [(1, "one".to_owned())]);
    assert!(event_names(&recorded).is_empty(), "nothing was restored");
    let (saved, _) = registry.save();
    let kept = saved
        .kept
        .get("a")
        .map(|kept| (kept.version, kept.content.clone()));
    assert_eq!(kept, Some((5, newer)));
}

#[test]
fn an_entry_nobody_registered_is_kept_until_its_state_is() {
    let (mut without, _) = registry_of(vec![shelf("a", &[])]);
    let theirs = content("chat", &[(7, "general")]);
    let problems = without.load(saved_of(&[("chat", 1, theirs)]));
    assert!(
        matches!(&problems[..], [LoadProblem::Unknown { state }] if state == "chat"),
        "{problems:?}"
    );
    let (saved, _) = without.save();
    let (mut with, _) = registry_of(vec![shelf("a", &[]), shelf("chat", &[])]);
    let problems = with.load(saved);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(ids(&with, "chat"), [7]);
    assert!(with.save().0.kept.is_empty(), "used, so no longer kept");
}

#[test]
fn a_broken_entry_is_kept_and_its_shelf_stays_as_it_was() {
    let (mut registry, _) = registry_of(vec![shelf("a", &[(1, "one")])]);
    let broken = serde_json::json!({ "not": "a shelf" });
    let problems = registry.load(saved_of(&[("a", 1, broken.clone())]));
    assert!(
        matches!(&problems[..], [LoadProblem::Broken { kept: true, .. }]),
        "{problems:?}"
    );
    assert_eq!(titles(&registry, "a"), [(1, "one".to_owned())]);
    assert_eq!(
        registry.save().0.kept.get("a").map(|k| k.content.clone()),
        Some(broken)
    );
}

#[test]
fn a_refused_restore_touches_nothing() {
    let (mut registry, _) = registry_of(vec![shelf("a", &[(1, "one"), (2, "two")])]);
    let live = |registry: &Registry| {
        let items = registry.get(&Shelf::key("a")).map(Shelf::items);
        [1, 2].map(|id| items.as_ref().and_then(|items| items.get_untracked(&id)))
    };
    let before = live(&registry);
    let runs = runs_following(&registry, "a");
    // Item 1 twice: the restore refuses before it writes anything.
    let twice = content("a", &[(1, "uno"), (1, "eins"), (3, "drei")]);
    let problems = registry.load(saved_of(&[("a", 1, twice)]));
    assert!(
        matches!(&problems[..], [LoadProblem::Broken { kept: true, .. }]),
        "{problems:?}"
    );
    assert!(before.iter().all(Option::is_some));
    assert_eq!(
        live(&registry),
        before,
        "items 1 and 2 are the same live values"
    );
    assert_eq!(
        titles(&registry, "a"),
        [(1, "one".to_owned()), (2, "two".to_owned())]
    );
    assert_eq!(runs.get(), 1, "nobody following the shelf was woken");
}

#[test]
fn a_defective_restore_is_put_back_to_its_own_content() {
    let start = [(1, "one"), (2, "two")];
    let (mut registry, _) = registry_of(vec![shelf("a", &start).failing_restore()]);
    let problems = registry.load(saved_of(&[(
        "a",
        1,
        content("a", &[(2, "deux"), (3, "trois")]),
    )]));
    assert!(
        matches!(&problems[..], [LoadProblem::Broken { kept: true, .. }]),
        "{problems:?}"
    );
    let expected: Vec<_> = start.iter().map(|(id, t)| (*id, (*t).to_owned())).collect();
    assert_eq!(
        titles(&registry, "a"),
        expected,
        "exactly as it was: the same items, in order"
    );
    let kept = registry
        .get(&Shelf::key("a"))
        .and_then(|shelf| shelf.items().get_untracked(&1));
    assert!(kept.is_some(), "item 1, removed by the restore, is back");
}

/// Shelf "a", and shelf "b" whose item 10 is about a's item 1.
fn target_and_pins(on_remove: OnRemove, b_items: &[(ItemId, &str)]) -> Vec<Shelf> {
    vec![
        shelf("a", &[]),
        shelf("b", b_items)
            .referring("a", on_remove)
            .about(10, "a", 1),
    ]
}

#[test]
fn data_about_a_part_a_broken_target_lacks_is_cleared_after_the_load() {
    let (mut registry, _) = registry_of(target_and_pins(OnRemove::Clear, &[]));
    let problems = registry.load(saved_of(&[
        ("a", 1, serde_json::json!("broken")),
        ("b", 1, content("b", &[(10, "pin"), (11, "other")])),
    ]));
    assert!(
        matches!(&problems[..], [LoadProblem::Broken { state, .. }] if state == "a"),
        "{problems:?}"
    );
    assert_eq!(ids(&registry, "b"), [11]);
}

#[test]
fn a_state_refusing_to_lose_its_data_goes_back_as_it_was() {
    let (mut registry, _) = registry_of(target_and_pins(OnRemove::Refuse, &[(20, "start")]));
    let problems = registry.load(saved_of(&[
        ("a", 1, serde_json::json!("broken")),
        ("b", 1, content("b", &[(10, "pin")])),
    ]));
    assert!(
        problems.iter().any(|problem| matches!(
            problem,
            LoadProblem::Dangling { state, kept: true, .. } if state == "b"
        )),
        "{problems:?}"
    );
    assert_eq!(ids(&registry, "b"), [20]);
    assert!(
        registry.save().0.kept.contains_key("b"),
        "its entry is kept"
    );
}

#[test]
fn a_shelf_not_in_the_file_but_cleared_by_the_load_is_heard() {
    let (mut registry, recorded) = registry_of(vec![
        shelf("a", &[(1, "one")]),
        shelf("b", &[(10, "pin")])
            .referring("a", OnRemove::Clear)
            .about(10, "a", 1),
    ]);
    let problems = registry.load(saved_of(&[("a", 1, content("a", &[(2, "two")]))]));
    assert!(problems.is_empty(), "{problems:?}");
    assert!(ids(&registry, "b").is_empty());
    let heard: Vec<(String, u64)> = recorded.taken_about();
    assert!(heard.contains(&("b".to_owned(), 10)), "{heard:?}");
}

#[test]
fn a_kept_entry_goes_only_when_forgotten() {
    let (mut registry, _) = registry_of(vec![shelf("a", &[])]);
    registry.load(saved_of(&[("chat", 1, content("chat", &[]))]));
    assert!(registry.forget("chat"));
    assert!(registry.save().0.kept.is_empty());
    assert!(!registry.forget("chat"));
}

#[test]
fn a_saved_state_declares_the_restored_event() {
    let (registry, _) = registry_of(vec![shelf("a", &[]), Shelf::new("b", &[])]);
    let declared = |name| {
        registry
            .events_of(&Name::of(name))
            .map(|events| events.iter().map(Name::to_string).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    assert!(declared("a").contains(&"a.restored".to_owned()));
    assert!(!declared("b").contains(&"b.restored".to_owned()));
}

fn refused(shelf: Shelf) -> Option<RegisterError> {
    let mut registry = Registry::new(Recorded::default());
    let key = Shelf::key(&shelf.name().to_string());
    registry.register(&key, shelf).err()
}

#[test]
fn a_saved_state_missing_a_migration_is_refused() {
    assert_eq!(
        refused(Shelf::new("a", &[]).saved(3, &[1])),
        Some(RegisterError::MigrationMissing {
            state: Name::of("a"),
            from: 2
        })
    );
}

#[test]
fn a_saved_state_repeating_a_migration_is_refused() {
    assert_eq!(
        refused(Shelf::new("a", &[]).saved(2, &[1, 1])),
        Some(RegisterError::MigrationRepeated {
            state: Name::of("a"),
            from: 1
        })
    );
}

#[test]
fn a_migration_from_the_current_version_is_refused() {
    assert_eq!(
        refused(Shelf::new("a", &[]).saved(2, &[1, 2])),
        Some(RegisterError::MigrationNotOlder {
            state: Name::of("a"),
            from: 2
        })
    );
}

#[test]
fn a_schema_version_of_zero_is_refused() {
    assert_eq!(
        refused(Shelf::new("a", &[]).saved(0, &[])),
        Some(RegisterError::BadSchemaVersion {
            state: Name::of("a")
        })
    );
}
