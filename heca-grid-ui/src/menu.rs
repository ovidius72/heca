//! **A context menu is declared on the widget it belongs to.**
//!
//! ```
//! use heca_grid_ui::prelude::*;
//! use heca_grid_ui::widgets::{ContextMenu, Menu, MenuItem};
//!
//! let save = Button::new("Save").context_menu(
//!     ContextMenu::new("save-menu").child(
//!         Menu::new("Save", "Ways to save this file")
//!             .child(MenuItem::new().label("Save as…").on_click(|| {}))
//!             .child(MenuItem::new().label("Revert").enabled(false).on_click(|| {})),
//!     ),
//! );
//! ```
//!
//! That is the whole of it: no row identity to declare, no path string, no menu id, no registry of
//! builders, no host hit-test, no keyboard-menu-key handling. **Any** widget can carry one — an `Icon`, a
//! `Label`, a plugin's own type — because the declaration lives on [`Base`](crate::component::Base)
//! like every other universal slot.
//!
//! # What it replaces
//!
//! Getting a menu onto a row used to take **four** things, three of them invisible:
//!
//! 1. implement `context_path(key, ctx)` mapping a row key to a menu-id string;
//! 2. register a builder for that id;
//! 3. build the items;
//! 4. declare `.key(..)` on the row — because the host resolved "what did you right-click"
//!    from a *position*, and read the answer off `Base::key`.
//!
//! Step 4 is the one nobody would think of, and it is the one that was missing: a workspace header
//! pushed its key into a signal and never called `.key(..)`, so right-clicking a workspace
//! opened **nothing** while panes and columns worked. No error, no failing test. The design was the
//! bug — and its root cause was that a press carried no button, so a right-click could not reach a
//! widget at all and the app had to reconstruct the target from geometry.
//!
//! # A value or a closure — realized at trigger time either way
//!
//! The slot is `Fn() -> ContextMenu`, and
//! [`IntoContextMenu`](crate::builders::IntoContextMenu) lets you fill it with a menu value or a
//! closure. It runs **at trigger time**, which is what makes two things work: rows reflect live
//! state ("Use default name" greys out exactly when the row has a custom one), and a row composed
//! of widgets can be built again for the second right-click, since a widget subtree is owned and
//! can only be handed over once. Building menus lazily was the only reason a host-owned builder
//! registry existed.
//!
//! # Two triggers, one rule
//!
//! | Trigger | Target | Anchor |
//! |---|---|---|
//! | [`Event::RightClick`](crate::event::Event::RightClick) | the widget under the pointer | the pointer |
//! | the host's `open_content_context_menu` action (heca's `prefix+F10`, or any key a host binds to it) | the focused widget | the widget's bounds |
//!
//! Both **bubble to the nearest ancestor that declares a menu**: you right-click the `Label` inside
//! a row, not the row; focus sits on a cell, and the menu belongs to the row. Bubbling stops at the
//! first declaring ancestor — menus are never merged. Nothing in the chain declares one ⇒ nothing
//! opens, with no hidden fallback. (A host that wants "right-click empty space" puts a menu on the
//! **root**, which needs no empty-space hit-test.)
//!
//! # The one host dependency
//!
//! A menu opens above everything, which is a *layer*, and a widget cannot reach one. So the host
//! installs a sink once at startup — the same shape as
//! [`install_frame_request`](crate::component::install_frame_request) — and every `show*` posts to
//! it. No `AppState`, no host type, in any closure a widget holds.

use crate::component::Component;
use crate::widgets::{ContextMenu, Menu, MenuAnchor};
use heca_core::layout::{Point, Rectangle};
use std::cell::RefCell;

/// The host's presenter: given a built, anchored menu, put it on screen.
pub(crate) type MenuSink = std::rc::Rc<dyn Fn(ContextMenu, MenuAnchor, Option<String>)>;

thread_local! {
    /// Host-installed sink every [`ContextMenu::show_at`] posts to. Thread-local because the UI
    /// runs single-threaded, exactly like the frame-request hook beside it.
    static MENU_SINK: RefCell<Option<MenuSink>> = const { RefCell::new(None) };
}

/// Install the callback that **presents** a menu — the host's one job in this.
///
/// The widget layer builds the menu value and says where it goes; only the host can put it in a
/// layer above everything, so that step, and only that step, crosses back. Call once at startup.
///
/// ```ignore
/// heca_grid_ui::menu::install_menu_sink(move |menu| {
///     // The menu arrives already anchored and open — mount it as a layer.
///     layers.insert_menu(menu);
/// });
/// ```
pub fn install_menu_sink(f: impl Fn(ContextMenu, MenuAnchor, Option<String>) + 'static) {
    MENU_SINK.with(|c| *c.borrow_mut() = Some(std::rc::Rc::new(f)));
}

/// The sink installed now, and putting one back — what a [`WindowContext`](crate::WindowContext)
/// keeps for its window.
pub(crate) fn menu_sink() -> Option<MenuSink> {
    MENU_SINK.with(|c| c.borrow().clone())
}
pub(crate) fn set_menu_sink(sink: Option<MenuSink>) {
    MENU_SINK.with(|c| *c.borrow_mut() = sink);
}

/// **Show a menu at an anchor you chose yourself** — the low road, for a host or a trigger with no
/// event behind it.
///
/// Prefer [`ContextMenu::show`](crate::widgets::ContextMenu::show), which reads the anchor out of
/// the event that asked for the menu; this exists for the caller that genuinely has a position and
/// no event, and it is the same door — every road ends here.
pub fn show(menu: ContextMenu, anchor: MenuAnchor) {
    present(menu, anchor, None);
}

/// Hand a built, anchored menu to the host. A no-op until a sink is installed, so widget
/// code and headless tests can always call it.
pub(crate) fn present(menu: ContextMenu, anchor: MenuAnchor, subject: Option<String>) {
    MENU_SINK.with(|c| {
        if let Some(f) = c.borrow().as_ref() {
            f(menu, anchor, subject);
        }
    });
}

/// Whether a sink is installed — what a host-less test asserts against, and what lets a caller
/// tell "nothing opened because nothing declared a menu" from "nothing opened because there is no
/// host".
pub fn has_menu_sink() -> bool {
    MENU_SINK.with(|c| c.borrow().is_some())
}

/// Open the menu declared **nearest** to the widget at `path`, walking outwards, anchored at
/// `at`. Returns whether anything declared one.
///
/// The pointer trigger. The framework calls it when a [`RightClick`](crate::event::Event::RightClick)
/// reaches the end of its walk unclaimed — so a widget that answers its own right-click still wins,
/// and a declared menu is simply what happens when nothing does.
pub(crate) fn open_declared_at(root: &dyn Component, path: &[usize], at: Point) -> bool {
    if let Some(owner) = menu_owner(root, path).filter(|owner| owner.base().container_menu) {
        return open_container_menu(owner, MenuAnchor::At(at));
    }
    match menu_on(root, path, at) {
        Some((menu, subject, _bounds)) => {
            present(menu, MenuAnchor::At(at), subject);
            true
        }
        None => false,
    }
}

/// **The keyboard trigger** — open the menu declared nearest to wherever the keyboard is, anchored
/// on the component that declares it. Returns whether anything declared one. Called by the host's
/// `open_content_context_menu` action; nothing there ⇒ `false`, and the host does whatever it does with an
/// action that found no target.
///
/// **"Where the keyboard is" has two spellings and this is the one place that knows both.**
/// [`Base::focused`](crate::Base::focused) is real keyboard focus — a text field has it, a list row
/// does not — while a container tracks *its* cursor as the `key` of the row it sits on, the
/// same declaration [`key_at`](crate::nav::key_at) reads for the mouse. Asking only about
/// `focused` found nothing in a chrome tree and `prefix+F10` opened nothing at all; asking only about
/// the cursor would miss a genuinely focused widget (a plugin's input). So `cursor` is tried first
/// and focus second — and a caller passes what it knows rather than writing the fallback again.
///
/// It was two exported functions with three identical lines each, and the host wrote the "try both,
/// in this order" rule beside them. Two spellings of one question, in two places.
pub fn open_for_keyboard(root: &dyn Component, cursor: Option<&str>) -> bool {
    let Some(path) = keyboard_path(root, cursor) else {
        return false;
    };
    if container_path(root, &path) == Some(path.len()) {
        return false;
    }
    let bounds = node_bounds(root, &path);
    // **A keyboard-opened menu is asked about the widget, not a point**, so it is handed the
    // widget's own origin — the nearest thing to "where this was opened" when no pointer was
    // involved. A builder that varies by point (a terminal's *Open link*) therefore offers nothing
    // extra here, which is right: there is no cell under a keystroke.
    match menu_on(root, &path, bounds.loc) {
        Some((menu, subject, bounds)) => {
            present(menu, MenuAnchor::Center(bounds), subject);
            true
        }
        None => false,
    }
}

/// Resolve a keyboard anchor without building a menu, for host-provided entries.
/// Uses the declaring component, or the focused target when it declares no menu.
pub fn keyboard_anchor(root: &dyn Component, cursor: Option<&str>) -> Option<MenuAnchor> {
    let path = keyboard_path(root, cursor)?;
    let bounds =
        menu_owner(root, &path).map_or_else(|| node_bounds(root, &path), |node| node.base().bounds);
    Some(MenuAnchor::Center(bounds))
}

fn keyboard_path(root: &dyn Component, cursor: Option<&str>) -> Option<Vec<usize>> {
    cursor
        .and_then(|key| crate::nav::path_with_key(root, key))
        .or_else(|| focused_path(root).map(|path| active_item(root, path)))
}

/// **The item the focused widget says the keyboard acts on**, when it or one of its ancestors
/// names one ([`Base::active_descendant`](crate::component::Base::active_descendant)) — else the
/// focused widget itself. Nearest declaration wins, as for the menu.
fn active_item(root: &dyn Component, focused: Vec<usize>) -> Vec<usize> {
    let mut chain = vec![root];
    let mut node = root;
    for i in &focused {
        let Some(child) = node.base().children.get(*i) else {
            break;
        };
        node = child.as_ref();
        chain.push(node);
    }
    for node in chain.iter().rev() {
        if let Some(item) = &node.base().active_descendant {
            return item()
                .and_then(|id| path_with_identity(root, id))
                .unwrap_or(focused);
        }
    }
    focused
}

/// Build the menu declared by the innermost widget at or above `path`.
///
/// **Nearest wins, and it stops there.** Two ancestors declaring menus do not produce a merged one:
/// a menu is a statement about one thing, and stitching two together would make the entries mean
/// different targets in the same list.
fn menu_on(
    root: &dyn Component,
    path: &[usize],
    at: Point,
) -> Option<(ContextMenu, Option<String>, Rectangle)> {
    let owner = menu_owner(root, path)?;
    let base = owner.base();
    let menu = base.context_menu.as_deref()?(at);
    Some((menu, base.key.clone(), base.bounds))
}

/// The nearest declaring ancestor, shared by menu building and anchor discovery.
fn menu_owner<'a>(root: &'a dyn Component, path: &[usize]) -> Option<&'a dyn Component> {
    let mut node = root;
    let mut best = None;
    for depth in 0..=path.len() {
        let base = node.base();
        if base.container_menu {
            best = (depth == path.len()).then_some(node);
        } else if base.context_menu.is_some() {
            best = Some(node);
        }
        let Some(child) = path.get(depth).and_then(|i| base.children.get(*i)) else {
            break;
        };
        node = child.as_ref();
    }
    best
}

/// Find the nearest enclosing container that declares its own menu.
pub(crate) fn container_path(root: &dyn Component, path: &[usize]) -> Option<usize> {
    let mut node = root;
    let mut owner = root.base().container_menu.then_some(0);
    for (depth, index) in path.iter().enumerate() {
        node = node.base().children.get(*index)?.as_ref();
        if node.base().container_menu {
            owner = Some(depth + 1);
        }
    }
    owner
}

/// Open the specified container's menu, including its children's primary actions.
pub fn open_container_menu(node: &dyn Component, anchor: MenuAnchor) -> bool {
    fn contribute(node: &dyn Component, menu: Menu) -> Menu {
        let menu = node
            .base()
            .container_actions
            .iter()
            .cloned()
            .fold(menu, Menu::child);
        node.base()
            .children
            .iter()
            .filter(|child| child.is_shown() && !child.base().container_menu)
            .fold(menu, |menu, child| contribute(child.as_ref(), menu))
    }

    let base = node.base();
    let Some(build) = base.context_menu.as_ref().filter(|_| base.container_menu) else {
        return false;
    };
    let point = match anchor {
        MenuAnchor::At(at) => at,
        MenuAnchor::Center(bounds) | MenuAnchor::Under(bounds) => bounds.loc,
    };
    let mut panel = build(point);
    panel.set_menu(contribute(node, panel.menu().clone()));
    present(panel, anchor, base.key.clone());
    true
}

/// The path to the widget whose identity ([`focus_id`](crate::component::Base::focus_id)) is `id`.
fn path_with_identity(root: &dyn Component, id: u64) -> Option<Vec<usize>> {
    fn walk(node: &dyn Component, id: u64, at: &mut Vec<usize>) -> bool {
        if node.base().focus_id() == id {
            return true;
        }
        for (i, child) in node.base().children.iter().enumerate() {
            at.push(i);
            if walk(child.as_ref(), id, at) {
                return true;
            }
            at.pop();
        }
        false
    }
    let mut path = Vec::new();
    walk(root, id, &mut path).then_some(path)
}

/// The path to the focused widget, if one holds the keyboard.
fn focused_path(root: &dyn Component) -> Option<Vec<usize>> {
    fn walk(node: &dyn Component, at: &mut Vec<usize>) -> bool {
        if node.base().is_focused() {
            return true;
        }
        for (i, child) in node.base().children.iter().enumerate() {
            at.push(i);
            if walk(child.as_ref(), at) {
                return true;
            }
            at.pop();
        }
        false
    }
    let mut path = Vec::new();
    walk(root, &mut path).then_some(path)
}

/// The laid-out bounds of the node `path` leads to.
fn node_bounds(root: &dyn Component, path: &[usize]) -> Rectangle {
    let mut node = root;
    for i in path {
        match node.base().children.get(*i) {
            Some(child) => node = child.as_ref(),
            None => break,
        }
    }
    node.base().bounds
}
