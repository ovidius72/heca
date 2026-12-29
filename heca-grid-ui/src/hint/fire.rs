//! **The pick itself** — delivered as an event on the walk every other event uses.

use super::collect::{is_addressable, shown_at, unseen};
use crate::component::Component;

/// **Pick the widget at `path`.** `false` when the path no longer leads to a target — a tree rebuilt
/// under the letters, which is not an error.
///
/// **The pick is an event**: it is delivered as
/// [`Event::Hint`](crate::event::Event::Hint) on the walk every other event uses — capture down the
/// picked widget's ancestor chain, the target, then back up, with `stop_propagation` ending it.
/// There is no second dispatch path for picks, which is what makes a container able to watch, and
/// take, picks from its children with nothing new to learn.
///
/// What happens *at the target* is [`run_pick`](crate::component) — the declaration if there is one,
/// the widget's own click if there is not. It runs in the target phase only, so a pickable container
/// holding pickable rows never answers for a row.
///
/// It takes `&mut` because handlers are `FnMut`, so delivering anything needs the tree mutably.
pub fn fire_hint(root: &mut dyn Component, path: &[usize]) -> bool {
    deliver_hint(root, path, true)
}

pub(crate) fn deliver_hint(root: &mut dyn Component, path: &[usize], focus: bool) -> bool {
    crate::component::new_click();
    let Some((node, clip)) = shown_at(root, path) else {
        return false;
    };
    // **Running a pick names the target outright** — the letter was already given to it by the
    // picker that collected it, with whatever scope that picker had — so the question is only
    // whether a letter could land here at all, never which set it belongs to (`is_addressable`).
    // Asking for the default scope instead refused every target of a scoped picker: the links
    // `prefix+Shift+o` letters were offered and then could not be picked.
    if !is_addressable(node) || unseen(node, clip) {
        return false;
    }
    let ev = crate::event::Event::Hint(crate::event::HintEvent {
        key: node.base().identity().map(str::to_string),
        bounds: node.base().bounds,
    });
    // App picking takes focus like a press. A scoped picker has already managed its own
    // temporary keyboard ownership.
    if focus {
        crate::focus::focus_on_press(root, path);
        crate::component::deliver_to_root_path(root, path, &ev);
    } else {
        crate::component::deliver_to_path(root, path, &ev);
    }
    true
}

/// **What a pick of the target at `path` would do**, when its declaration said so — `None` when the
/// path leads nowhere, or when the declaration is a closure with nothing to say about itself.
///
/// The whole of the library's part in candidate filtering: it hands back the declaration and takes
/// no view. Which candidates are excluded is the host's judgement,
/// and in heca that is `chrome::active_hint_targets` asking `route_interaction` about each one.
pub fn hint_intent(root: &dyn Component, path: &[usize]) -> Option<heca_view::Intent> {
    crate::node_at(root, path)?
        .base()
        .hint
        .as_ref()?
        .intent
        .clone()
}
