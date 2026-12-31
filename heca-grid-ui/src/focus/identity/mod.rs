//! **The keyboard by widget identity** — the browser's `document.activeElement` and
//! `element.focus()`, for a host that remembers a widget by its focus identity
//! ([`Base::focus_id`](crate::component::Base::focus_id)) rather than by a path a rebuild moves.

use super::at;
use super::settle::{holder_path, settle};
use super::within::keyboard_within;
use crate::component::Component;

/// **Which widget holds the keyboard**: its focus identity, or `None` when nobody holds it.
pub fn keyboard_holder(root: &dyn Component) -> Option<u64> {
    let path = holder_path(root)?;
    Some(at(root, &path).base().focus_id())
}

/// **Give the keyboard to the widget whose focus identity is `id`**, whoever holds it now — the way
/// a click on it would. Settled at once, so a read straight after it is already true. Returns
/// whether a shown widget has that identity; one hidden, or no longer in the tree, takes nothing.
pub fn focus_widget_by_id(root: &mut dyn Component, id: u64) -> bool {
    settle(root);
    let Some(path) = path_with_focus_id(root, id) else {
        return false;
    };
    at(root, &path).base().focus(false);
    settle(root);
    true
}

/// Give a component the keyboard, honoring its declared keyboard destination: where it says the
/// keyboard goes inside it. Already there ⇒ nothing changes.
pub fn focus_component_by_id(root: &mut dyn Component, id: u64) -> bool {
    settle(root);
    let Some(target) = path_with_focus_id(root, id).and_then(|place| keyboard_within(root, &place))
    else {
        return false;
    };
    let target = at(root, &target).base();
    if !target.is_focused() {
        target.focus(false);
        settle(root);
    }
    true
}

/// **The path to the shown widget whose focus identity
/// ([`focus_id`](crate::component::Base::focus_id)) is `id`** — the one search by that identity.
pub(crate) fn path_with_focus_id(root: &dyn Component, id: u64) -> Option<Vec<usize>> {
    crate::component::shown_path_where(root, &|base| base.focus_door.id.get() == id)
}

#[cfg(test)]
mod tests;
