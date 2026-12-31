//! **Where the keyboard goes inside a place** — the one answer for a host that names a place
//! rather than a widget: giving a component the keyboard by its identity, and opening the menu of
//! what the keyboard is on. Both ask it here, so the widget a host focuses and the menu its key
//! opens are always found the same way.

use super::at;
use super::settle::holder_path;
use crate::component::Component;

#[cfg(test)]
mod tests;

/// The path to where the keyboard is, or would go, inside the place at `place`.
///
/// - `None` when the place, or anything on the way to it, is hidden: nothing there can hold it.
/// - The widget that holds the keyboard, when it is the place or inside it: the keyboard is
///   already there and stays where it is.
/// - Otherwise where the place [hands its keyboard](crate::builders::PresenceExt::keyboard_to) —
///   a pane to the terminal it holds — or the place itself, stopping at a region inside the place
///   that [keeps the keyboard](crate::component::BaseFields::keeps_keyboard), the way a press
///   there would.
pub(crate) fn keyboard_within(root: &dyn Component, place: &[usize]) -> Option<Vec<usize>> {
    if !shown_on_path(root, place) {
        return None;
    }
    if let Some(holder) = holder_path(root).filter(|holder| holder.starts_with(place)) {
        return Some(holder);
    }
    let mut target = place.to_vec();
    if let Some(part) = super::handed_to(at(root, place)) {
        target.extend(part);
    }
    let kept = kept_by(root, &target, place.len()).len();
    target.truncate(kept);
    Some(target)
}

/// **The place called `key` nearest the keyboard**: inside the widget that holds the keyboard, or
/// the nearest of its ancestors that has one, else anywhere in the tree. Shown places only.
///
/// A name is not unique on screen — a sidebar row and the pane it lists both answer to the pane's
/// key — so the first match from the root is the wrong one whenever the keyboard is in the
/// sidebar: it is the pane in the workspace, which comes first.
pub(crate) fn place_near_keyboard(root: &dyn Component, key: &str) -> Option<Vec<usize>> {
    let holder = holder_path(root).unwrap_or_default();
    (0..=holder.len()).rev().find_map(|depth| {
        let scope = &holder[..depth];
        let mut path =
            crate::component::shown_path_where(at(root, scope), &|base| base.answers_to(key))?;
        path.splice(0..0, scope.iter().copied());
        Some(path)
    })
}

/// The region that keeps the keyboard in place of the widget at `target`: the deepest node on its
/// path, at depth `from` or below and above `target` itself, that
/// [keeps the keyboard](crate::component::BaseFields::keeps_keyboard) — else `target`.
pub(super) fn kept_by<'a>(root: &dyn Component, target: &'a [usize], from: usize) -> &'a [usize] {
    (from..target.len())
        .rev()
        .map(|depth| &target[..depth])
        .find(|path| at(root, path).base().keeps_keyboard)
        .unwrap_or(target)
}

/// Whether every node on `path` below `root` is there and shown.
fn shown_on_path(root: &dyn Component, path: &[usize]) -> bool {
    let mut node = root;
    path.iter()
        .all(|&step| match node.base().child_on_path(step) {
            Some(child) => {
                node = child.as_ref();
                node.is_shown()
            }
            None => false,
        })
}
