use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::*;
use crate::{SignalGet, create_effect};

fn list(keys: &[u32]) -> KeyedVec<u32, Signal<u32>> {
    let list = KeyedVec::new();
    for &key in keys {
        list.push(key, || signal(key * 10)).unwrap();
    }
    list
}

/// Counts the runs of an effect following the list's order and every entry's value.
fn runs_following(list: &KeyedVec<u32, Signal<u32>>) -> Rc<Cell<u32>> {
    let runs = Rc::new(Cell::new(0));
    let counted = runs.clone();
    let read = list.read_only();
    create_effect(move |_| {
        for (_, value) in read.entries() {
            value.get();
        }
        counted.set(counted.get() + 1);
    });
    runs
}

fn reconciled(list: &KeyedVec<u32, Signal<u32>>, wanted: &[(u32, u32)]) {
    list.reconcile(wanted.iter().copied(), signal, |value, data| {
        value.set(data)
    })
    .unwrap();
}

#[test]
fn reconciling_with_what_the_list_holds_wakes_nobody() {
    let list = list(&[1, 2, 3]);
    let runs = runs_following(&list);
    reconciled(&list, &[(1, 10), (2, 20), (3, 30)]);
    assert_eq!(runs.get(), 1);
}

#[test]
fn reconciling_keeps_the_entries_it_already_has() {
    let list = list(&[1, 2]);
    let kept = list.get(&2).unwrap();
    reconciled(&list, &[(2, 21), (3, 30)]);
    assert_eq!(list.keys(), vec![2, 3]);
    assert_eq!(
        kept.get(),
        21,
        "the entry kept is the same one, changed in place"
    );
}

#[test]
fn reconciling_frees_the_entries_it_drops() {
    let list = list(&[1, 2]);
    let dropped = list.get(&1).unwrap();
    reconciled(&list, &[(2, 20)]);
    assert!(
        dropped.try_get_untracked().is_none(),
        "the dropped entry's value was freed"
    );
}

#[test]
fn reconciling_puts_the_entries_in_the_wanted_order() {
    let list = list(&[1, 2, 3]);
    reconciled(&list, &[(3, 30), (4, 40), (1, 10)]);
    assert_eq!(list.keys(), vec![3, 4, 1]);
}

#[test]
fn reconciling_with_a_key_named_twice_changes_nothing() {
    let list = list(&[1, 2]);
    let refused = list.reconcile([(1, 5), (1, 6)], signal, |value, data| value.set(data));
    assert_eq!(refused, Err(KeyedVecError::KeyTaken));
    assert_eq!(
        list.entries()
            .iter()
            .map(|(k, v)| (*k, v.get()))
            .collect::<Vec<_>>(),
        [(1, 10), (2, 20)]
    );
}

#[test]
fn an_entry_goes_after_the_key_it_is_given() {
    let list = list(&[1, 3]);
    list.insert(Some(&1), 2, || signal(20)).unwrap();
    assert_eq!(list.keys(), vec![1, 2, 3]);
}

#[test]
fn an_entry_with_no_neighbour_goes_first() {
    let list = list(&[1, 2]);
    list.insert(None, 0, || signal(0)).unwrap();
    assert_eq!(list.keys(), vec![0, 1, 2]);
}

#[test]
fn a_pushed_entry_goes_last() {
    let list = list(&[1, 2]);
    list.push(3, || signal(30)).unwrap();
    assert_eq!(list.keys(), vec![1, 2, 3]);
}

#[test]
fn a_taken_key_is_refused_without_running_make() {
    let list = list(&[1]);
    let ran = Cell::new(false);
    let refused = list.push(1, || {
        ran.set(true);
        signal(0)
    });
    assert_eq!((refused, ran.get()), (Err(KeyedVecError::KeyTaken), false));
}

#[test]
fn a_key_taken_while_make_ran_is_refused_and_its_values_freed() {
    let list = Rc::new(list(&[1]));
    let made = Rc::new(Cell::new(None));
    let (inner, seen) = (list.clone(), made.clone());
    let refused = list.push(2, move || {
        inner.push(2, || signal(0)).unwrap();
        let value = signal(20);
        seen.set(Some(value));
        value
    });
    let freed = made.get().map(|value| value.try_get_untracked());
    assert_eq!(
        (refused, list.keys(), freed),
        (Err(KeyedVecError::KeyTaken), vec![1, 2], Some(None))
    );
}

#[test]
fn an_entry_goes_after_its_neighbour_even_when_make_moved_it() {
    let list = Rc::new(list(&[1, 2]));
    let inner = list.clone();
    list.insert(Some(&1), 3, move || {
        inner.insert(None, 0, || signal(0)).unwrap();
        signal(30)
    })
    .unwrap();
    assert_eq!(list.keys(), vec![0, 1, 3, 2]);
}

#[test]
fn retain_drops_the_turned_down_keys_even_when_keep_changed_the_list() {
    let list = Rc::new(list(&[1, 2, 3]));
    let inner = list.clone();
    list.retain(move |key| {
        if *key == 1 {
            inner.insert(None, 0, || signal(0)).unwrap();
        }
        *key != 2
    });
    assert_eq!(list.keys(), vec![0, 1, 3]);
}

#[test]
fn an_unknown_neighbour_is_refused_and_changes_nothing() {
    let list = list(&[1]);
    assert_eq!(
        list.insert(Some(&9), 2, || signal(0)),
        Err(KeyedVecError::NoSuchNeighbour)
    );
    assert_eq!(list.keys(), vec![1]);
}

#[test]
fn an_entry_is_found_after_the_entries_before_it_moved() {
    let list = list(&[1, 2, 3]);
    list.insert(None, 0, || signal(0)).unwrap();
    list.remove(&1).unwrap();
    assert_eq!(list.get(&3).map(|value| value.get()), Some(30));
}

#[test]
fn removing_an_entry_frees_every_value_made_for_it() {
    let list: KeyedVec<u32, (Signal<u32>, Signal<u32>)> = KeyedVec::new();
    list.push(1, || (signal(1), signal(2))).unwrap();
    let (value, made_alongside) = list.get(&1).unwrap();
    list.remove(&1).unwrap();
    assert_eq!(
        (
            value.try_get_untracked(),
            made_alongside.try_get_untracked()
        ),
        (None, None)
    );
}

#[test]
fn removing_an_entry_says_the_key_it_came_after() {
    let list = list(&[1, 2, 3]);
    assert_eq!(list.remove(&2), Ok(Some(1)));
}

#[test]
fn retain_keeps_the_accepted_entries_and_frees_the_rest() {
    let list = list(&[1, 2, 3, 4]);
    let gone_value = list.get(&2).unwrap();
    let gone = list.retain(|key| key % 2 == 1);
    assert_eq!(
        (list.keys(), gone, gone_value.try_get_untracked()),
        (vec![1, 3], vec![2, 4], None)
    );
}

#[test]
fn a_moved_entry_keeps_its_value() {
    let list = list(&[1, 2, 3]);
    let value = list.get(&3).unwrap();
    list.move_after(&3, None).unwrap();
    assert_eq!(
        (list.keys(), list.get(&3) == Some(value)),
        (vec![3, 1, 2], true)
    );
}

#[test]
fn a_move_says_the_key_it_came_after_so_it_can_be_undone() {
    let list = list(&[1, 2, 3]);
    let before = list.move_after(&3, None).unwrap();
    list.move_after(&3, before.as_ref()).unwrap();
    assert_eq!(list.keys(), vec![1, 2, 3]);
}

#[test]
fn an_entry_cannot_go_after_itself() {
    let list = list(&[1, 2]);
    assert_eq!(
        list.move_after(&1, Some(&1)),
        Err(KeyedVecError::AfterItself)
    );
}

#[test]
fn a_reorder_says_the_old_order_so_it_can_be_undone() {
    let list = list(&[1, 2, 3]);
    let was = list.reorder(&[3, 1, 2]).unwrap();
    list.reorder(&was).unwrap();
    assert_eq!(list.keys(), vec![1, 2, 3]);
}

#[test]
fn a_reorder_that_repeats_a_key_is_refused() {
    let list = list(&[1, 2]);
    assert_eq!(list.reorder(&[1, 1]), Err(KeyedVecError::NotTheSameKeys));
}

#[test]
fn a_reader_of_the_order_follows_an_insert() {
    let list = list(&[1]);
    let seen = Rc::new(Cell::new(0));
    let read = list.read_only();
    let counted = seen.clone();
    create_effect(move |_| counted.set(read.len()));
    list.insert(Some(&1), 2, || signal(20)).unwrap();
    assert_eq!(seen.get(), 2);
}

#[test]
fn a_change_to_an_entrys_value_does_not_wake_a_reader_of_the_order() {
    let list = list(&[1]);
    let runs = Rc::new(Cell::new(0));
    let read = list.read_only();
    let counted = runs.clone();
    create_effect(move |_| {
        read.keys();
        counted.set(counted.get() + 1);
    });
    list.get(&1).unwrap().set(99);
    assert_eq!(runs.get(), 1, "only the first run");
}

#[test]
fn dropping_the_list_frees_its_entries() {
    let list = list(&[1]);
    let value = list.get_untracked(&1).unwrap();
    drop(list);
    assert_eq!(value.try_get_untracked(), None);
}

#[test]
fn the_list_can_be_dropped_after_its_owner_scope_freed_its_entries() {
    let owner = Scope::new();
    let list = with_scope(owner, || list(&[1, 2]));
    let value = list.get_untracked(&1).unwrap();
    owner.dispose();
    let freed_by_the_owner = value.try_get_untracked().is_none();
    drop(list);
    let other = signal(5);
    assert_eq!(
        (freed_by_the_owner, other.get_untracked()),
        (true, 5),
        "the second disposal is harmless and frees nothing else"
    );
}

/// One full change of a list of `size` entries: built, reversed, half removed, every key looked
/// up — the best of three runs.
fn churn(size: u32) -> Duration {
    (0..3)
        .map(|_| {
            let started = Instant::now();
            let list: KeyedVec<u32, u32> = KeyedVec::new();
            for key in 0..size {
                list.push(key, || key).unwrap();
            }
            let reversed: Vec<u32> = (0..size).rev().collect();
            list.reorder(&reversed).unwrap();
            list.retain(|key| key % 2 == 0);
            let found = (0..size).filter(|key| list.contains(key)).count();
            assert_eq!(found as u32, size.div_ceil(2));
            started.elapsed()
        })
        .min()
        .unwrap_or_default()
}

#[test]
fn a_list_ten_times_longer_takes_about_ten_times_as_long_to_change() {
    let small = churn(2_000);
    let large = churn(20_000);
    // Linear work grows ten times; work that scans the list for each entry grows a hundred
    // times. The margin keeps a noisy machine from failing a linear list.
    let growth = large.as_secs_f64() / small.as_secs_f64().max(f64::EPSILON);
    assert!(
        growth < 40.0,
        "ten times the entries took {growth:.0} times as long ({small:?} → {large:?})"
    );
}

#[test]
fn provisional_reconciliation_restores_the_handle_with_the_requested_value() {
    let list = list(&[1, 2]);
    let first = list.get_untracked(&1).unwrap();
    let second = list.get_untracked(&2).unwrap();
    provisional_removals(|| {
        list.retain(|_| false);
        assert_eq!(first.try_get_untracked(), Some(10));
        list.reconcile([(1, 30)], signal, |value, new| value.set(new))
            .unwrap();
    });
    assert_eq!(list.get_untracked(&1), Some(first));
    assert_eq!(first.get_untracked(), 30);
    assert_eq!(second.try_get_untracked(), None);
}
