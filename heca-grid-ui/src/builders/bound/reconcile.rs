//! Keeping children and their values by key.

use super::presence::{Leaving, arriving};
use heca_reactive::{KeyedVec, Signal, SignalGet, SignalUpdate};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// **The key a shown child is kept by**: its item's key and which item with that key it is, so two
/// items sharing a key are two entries — each with a child of its own — never one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Shown<K> {
    key: K,
    nth: usize,
}

/// The key every item is shown by, in the items' order. **Two items sharing a key are said, never
/// silently merged** — as React warns: each still gets a child of its own, and which child an item
/// keeps after a change is then a matter of their order.
fn shown_keys<T, K: Clone + Eq + Hash>(items: &[T], key: &impl Fn(&T) -> K) -> Vec<Shown<K>> {
    let mut seen: HashMap<K, usize> = HashMap::with_capacity(items.len());
    let shown: Vec<Shown<K>> = items
        .iter()
        .map(|item| {
            let key = key(item);
            let count = seen.entry(key.clone()).or_default();
            let nth = *count;
            *count += 1;
            Shown { key, nth }
        })
        .collect();
    if shown.iter().any(|it| it.nth > 0) {
        eprintln!(
            "heca: two items of a keyed list share a key — each keeps a child of its own, but \
             which child an item keeps after a change follows their order; give each item its own key"
        );
    }
    shown
}

/// **Put a keyed range of children in step with `items`**, in one pass: a kept key keeps its child,
/// which follows its item's new data in place; a new key gets a child made in its own scope; a gone
/// key's child and values go. Returns whether anything was added, removed or moved.
pub(super) fn follow<T, K>(
    shown: &KeyedVec<Shown<K>, Signal<T>>,
    children: &mut Vec<crate::WidgetModel>,
    items: &[T],
    key: &impl Fn(&T) -> K,
    make: &impl Fn(T) -> (Signal<T>, crate::WidgetModel),
    leaving: &mut Leaving<Shown<K>>,
    arrivals: bool,
) -> bool
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + Hash + 'static,
{
    let wanted = shown_keys(items, key);
    // The keys shown in the range — not the ones whose child is on its way out, which the library
    // still holds (with their values) and which sit apart from the order.
    let playing = leaving.apart();
    let before: Vec<Shown<K>> = shown
        .keys_untracked()
        .into_iter()
        .filter(|key| !playing.contains(key))
        .collect();
    // The range holds one child per shown key, in the same order. If it ever does not, which child
    // is whose cannot be known: say so, and make every child afresh rather than guess.
    let in_step = before.len() == children.len();
    debug_assert!(in_step, "a keyed range holds one child per shown key");
    if !in_step {
        eprintln!(
            "heca: a keyed list held {} children for {} keys; every child is made again",
            children.len(),
            before.len()
        );
        children.clear();
        shown.retain(|_| false);
    }
    // Each shown child, by the key it was made for.
    let mut held: HashMap<Shown<K>, crate::WidgetModel> =
        before.iter().cloned().zip(children.drain(..)).collect();
    // A finished child has no node left to reuse, even if its key returns this frame.
    if !leaving.finished().is_empty() {
        shown.retain(|key| !leaving.finished().contains(key));
    }
    for key in &wanted {
        if let Some(child) = leaving.reclaim(key) {
            held.insert(key.clone(), child);
        }
    }
    // A key that left: its child goes first, then the values it read — a widget never outlives
    // what it reads.
    let wanted_set: HashSet<&Shown<K>> = wanted.iter().collect();
    let gone: Vec<Shown<K>> = held
        .keys()
        .filter(|shown| !wanted_set.contains(shown))
        .cloned()
        .collect();
    for shown_key in gone {
        if let Some(child) = held.remove(&shown_key) {
            let at = before.iter().position(|b| *b == shown_key).unwrap_or(0);
            leaving.hold(at, child, shown_key);
        }
    }
    // The values are kept by key in the library's one reconcile: a kept key's value follows its
    // item's new data in place, a new key's value — and its child — are made in its own scope.
    let mut made: HashMap<Shown<K>, crate::WidgetModel> = HashMap::new();
    // The keys still leaving stay, with the value their child reads, after the shown ones.
    let still_read: Vec<(Shown<K>, T)> = leaving
        .keys()
        .into_iter()
        .filter_map(|key| shown.get_untracked(&key).map(|v| (key, v.get_untracked())))
        .collect();
    let reconciled = shown.reconcile(
        wanted
            .iter()
            .cloned()
            .zip(wanted.iter().cloned().zip(items.iter().cloned()))
            .chain(
                still_read
                    .into_iter()
                    .map(|(key, item)| (key.clone(), (key, item))),
            ),
        |(shown_key, item)| {
            let (value, mut child) = make(item);
            child.base_mut().item_key = Some(crate::reconcile::ItemKey::new(shown_key.clone()));
            made.insert(shown_key, if arrivals { arriving(child) } else { child });
            value
        },
        |value, (_, item)| {
            if value.get_untracked() != item {
                value.set(item);
            }
        },
    );
    debug_assert!(reconciled.is_ok(), "shown keys are unique");
    if let Err(refused) = reconciled {
        eprintln!("heca: a keyed list fell out of step with its children: {refused}");
    }
    let mut order = Vec::with_capacity(wanted.len());
    for wanted in &wanted {
        if let Some(child) = held.remove(wanted).or_else(|| made.remove(wanted)) {
            children.push(child);
            order.push(wanted.clone());
        }
    }
    debug_assert_eq!(order.len(), wanted.len(), "every shown key has its child");
    !in_step || order != before
}
