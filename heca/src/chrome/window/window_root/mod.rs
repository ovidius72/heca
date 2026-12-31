//! **The window root** — the chrome and every surface placed beside it, as children of one tree.

use super::empty_seat::empty_seat;
use crate::chrome::LayerId;
use crate::chrome::panes::workspace;
use heca_grid_ui::Component;
use heca_grid_ui::builders::{IdentityExt, LayoutExt, Parent as _};
use heca_grid_ui::style::Length;
use heca_grid_ui::widgets::Flex;

/// **A fresh, empty window root** — what [`AppState::window_root`](crate::app_state::AppState)
/// starts as, before any chrome has been built or any surface placed.
///
/// It fills the window and imposes nothing else: the chrome subtree sizes itself in real pixels and
/// a surface placed beside it takes itself out of the flow, so this level changes no geometry. It
/// exists to **outlive** the chrome, not to lay anything out.
///
/// **It is born with a seat for the workspace and one for the chrome, in that order** — empty,
/// taking no room — so each is put in its own seat, never inserted at a place worked out: the
/// workspace first, the chrome over it, and every surface placed beside them over both.
pub(crate) fn new_window_root() -> Flex {
    Flex::column()
        .width(Length::FULL)
        .height(Length::FULL)
        .child([
            empty_seat(workspace::WORKSPACE_SEAT),
            empty_seat(CHROME_KEY),
        ])
}

/// **Put `new` in the seat named one of `names`** — the one way the window root's seats change, so
/// the dock that held the keyboard takes it back in the new tree ([`heca_grid_ui::replace_child`]).
pub(crate) fn seat_in_window(root: &mut Flex, names: &[&str], new: heca_grid_ui::WidgetModel) {
    let at = root.base().children.iter().position(|c| {
        c.base()
            .key
            .as_deref()
            .is_some_and(|key| names.contains(&key))
    });
    match at {
        Some(at) => heca_grid_ui::replace_child(root, at, new),
        None => debug_assert!(false, "the window root has no seat named {names:?}"),
    }
}

/// **The chrome subtree's identity in the window root.** Its slot is found by this, never by
/// position — a surface may be placed before the first chrome is ever built (the toast stack is,
/// at startup), and a positional "child 0" would then seat the chrome *over* it.
pub(crate) const CHROME_KEY: &str = "heca.chrome";

/// **Seat a freshly built chrome subtree in the window root**, keeping every surface beside it.
///
/// Doing it this way rather than replacing the retained tree is the whole point of the extra level.
/// The chrome is rebuilt on a resize, a sidebar toggle and a theme reload — and dropped outright by
/// `reload_config` — all of which happen while an overlay is open. None of them may take it with
/// them.
///
/// It goes **right after the workspace**, so it is drawn over the panes, and every surface placed
/// beside it paints and hit-tests above it: child order is z-order in one tree, which is what
/// replaces the layer stack's separate sort.
///
/// **The keyboard stays in the dock that had it.** A rebuild — a workspace switch from the dock's
/// own `j`/`k` among them — makes every dock anew, and the one holding the keyboard takes it back
/// in the new tree ([`heca_grid_ui::replace_child`]), so no dock and no action has to put it back.
pub(crate) fn seat_chrome(root: &mut Flex, chrome: impl Component) {
    seat_in_window(
        root,
        &[CHROME_KEY],
        heca_grid_ui::WidgetModel::new(chrome.key(CHROME_KEY)),
    );
}

/// **A registry-owned surface's key in the window root.**
///
/// One scheme, derived from the id the registry already allocates, so the tree and the registry
/// cannot disagree about which node is which layer. A surface that has left the registry entirely
/// (the toast stack) declares its own name instead.
pub(crate) fn surface_slot(id: LayerId) -> String {
    format!("surface:{}", id.raw())
}

/// The live tree of a registry-owned surface, if it is placed.
pub(crate) fn surface_node(root: &Flex, id: LayerId) -> Option<&dyn Component> {
    let key = surface_slot(id);
    root.base()
        .children
        .iter()
        .find(|c| c.base().surface_seat() == Some(key.as_str()))
        .map(|c| c.as_ref())
}

/// The same, mutably — for a caller that must drive the surface (open it, tick it, fire a pick in
/// it) rather than only read it.
pub(crate) fn surface_node_mut(
    root: &mut Flex,
    id: LayerId,
) -> Option<&mut heca_grid_ui::WidgetModel> {
    let key = surface_slot(id);
    root.base_mut()
        .children
        .iter_mut()
        .find(|c| c.base().surface_seat() == Some(key.as_str()))
}

/// **Take a surface out of the window root.** The counterpart of [`place_surface`]; an unknown key
/// is a no-op, so removing twice is safe.
pub(crate) fn remove_surface(root: &mut Flex, key: &str) {
    while let Some(index) = root
        .base()
        .children
        .iter()
        .position(|c| c.base().surface_seat() == Some(key))
    {
        let _ = heca_grid_ui::unmount_child(root, index);
    }
}

/// **Place a surface in the window root** — the whole of "how do I put something on screen".
///
/// It is a child, like any widget: the one walk lays it out, paints it, delivers its pointer events
/// and collects its hint letters, with nothing registered and no dispatch function added for it.
///
/// Positioned out of the flow at the full viewport, so it takes no space from the chrome beside it
/// and places its own content within itself — which is what `at_rect` means and why layers needed
/// no new layout capability to become children.
///
/// Re-placing under the same `key` **replaces** that surface, so a rebuild is a swap rather than a
/// second copy accumulating behind the first.
pub(crate) fn place_surface(root: &mut Flex, key: &str, surface: heca_grid_ui::WidgetModel) {
    // The seat is the library's (`Base::seat_surface`): the slot, not the author's `key`, so a
    // surface that named itself (`.key("confirm.close")`) can still be pointed at on screen.
    root.base_mut().seat_surface(key, surface);
}

#[cfg(test)]
mod tests {
    use super::*;
    use heca_grid_ui::builders::Parent;
    use heca_grid_ui::widgets::{Button, FocusScope};

    /// A chrome with one dock that keeps the keyboard, as heca builds a navigable dock.
    fn chrome() -> Flex {
        Flex::row().child(
            FocusScope::new()
                .child(Button::from("row"))
                .scope_key("rooms")
                .keeps_keyboard(true),
        )
    }

    /// The bug this guards: a workspace switch from a dock's own keys rebuilt the chrome, the new
    /// dock was born without the keyboard, and the next key went to the terminal instead.
    #[test]
    fn a_rebuilt_chrome_keeps_the_keyboard_in_the_dock_that_had_it() {
        let mut root = new_window_root();
        seat_chrome(&mut root, chrome());
        assert!(heca_grid_ui::focus_scope(&mut root, "rooms"));
        seat_chrome(&mut root, chrome());
        assert_eq!(heca_grid_ui::page_scope(&root).as_deref(), Some("rooms"));
    }

    /// **Whatever is seated first, the workspace is under the chrome and both are under every
    /// surface** — a surface placed at startup (the toasts) before any chrome is built included.
    #[test]
    fn the_workspace_then_the_chrome_then_the_surfaces_whatever_comes_first() {
        let mut root = new_window_root();
        place_surface(
            &mut root,
            "toasts",
            heca_grid_ui::WidgetModel::new(Flex::row().key("toasts")),
        );
        seat_chrome(&mut root, chrome());
        seat_in_window(
            &mut root,
            &[workspace::WORKSPACE_SEAT],
            heca_grid_ui::WidgetModel::new(Flex::row().key(workspace::WORKSPACE_KEY)),
        );
        let keys: Vec<_> = root
            .base()
            .children
            .iter()
            .filter_map(|c| c.base().key.clone())
            .collect();
        assert_eq!(keys, [workspace::WORKSPACE_KEY, CHROME_KEY, "toasts"]);
    }
}
