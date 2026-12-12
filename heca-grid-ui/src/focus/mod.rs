//! Keyboard focus for a component tree: who holds it, how it moves, and the one door it goes through.
//!
//! **There is one meaning of `focused`**, the browser's: the widget the keyboard is aimed at, and at
//! most one per tree. It is written in exactly one place (`door`) and made single by `settle`.
//! Everything that moves focus goes through them: Tab ([`FocusManager::advance`]), a press
//! (`focus_on_press`, run by the pointer router for every tree), a surface opening
//! (`FocusDoor::follow_focus`) and a host asking for a named control
//! ([`FocusManager::focus_named`]).
//!
//! A widget does not ask for a press to be wired: put a focusable widget anywhere and clicking it
//! focuses it, the way clicking an `<input>` does. Each component's focus state lives in
//! `Base.focused`, so widgets can render a focus ring reactively.

mod door;
mod fallback;
mod handed;
mod identity;
mod moved;
mod scope;
mod settle;

pub(crate) use door::FocusDoor;
pub(crate) use handed::handed_to;
pub use identity::{focus_component_by_id, focus_widget_by_id, keyboard_holder};
pub use moved::keyboard_moved;
pub use scope::{
    KeyboardArea, contains_keyboard, focus_scope, keyboard_area, page_scope, release_scope,
    replace_child,
};
pub(crate) use settle::{focus_on_press, holder_path, settle};

/// **Make a tree's keyboard owner single, now.** Run by the router before it delivers a key or a
/// press, so an event never sees a stale answer; a host also calls it once a frame, after the tree
/// has ticked, so what it reads between events (which surface holds the keyboard, which ring to
/// draw) is current too. Idempotent, and cheap when nothing is pending.
pub fn settle_focus(root: &mut dyn Component) {
    // Children that follow a value are put in step first, as the layout pass and the router do, so
    // a surface whose panel is built on its first use holds the keyboard from the moment it is up.
    crate::builders::apply_bound_tree(root);
    settle(root);
}

/// Who owns the keyboard in a tree, as far as a host cares: where, which named region it is in, and
/// whether it is in a surface placed above the page.
pub struct KeyboardOwner {
    /// The path to the widget that holds it.
    pub path: Vec<usize>,
    /// The nearest enclosing region that named itself with
    /// [`scope_key`](crate::builders::IdentityExt::scope_key) — a dock, say — or `None` when the
    /// owner is in no named region.
    pub scope: Option<String>,
    /// Whether the owner is inside a surface placed in the window root (a dialog, a menu, the
    /// exposé) rather than in the page itself.
    pub in_surface: bool,
}

/// **Where the keyboard is**, read off the tree — the host's one question, so it asks the tree
/// rather than keeping a second record that can disagree with it.
pub fn keyboard_owner(root: &dyn Component) -> Option<KeyboardOwner> {
    let path = holder_path(root)?;
    let mut scope = None;
    let mut in_surface = false;
    for node in crate::nodes_on_path(root, &path) {
        scope = node.base().scope_key.clone().or(scope);
        in_surface |= node.base().surface_seat().is_some();
    }
    Some(KeyboardOwner {
        path,
        scope,
        in_surface,
    })
}

use crate::component::{Component, Event, GridKey, Handled};
use heca_reactive::SignalGet;

/// The node `path` leads to — a path the focus walk took from this same tree, so it is there.
fn at<'a>(root: &'a dyn Component, path: &[usize]) -> &'a dyn Component {
    crate::node_at(root, path).expect("a focus path leads into the tree it was taken from")
}

/// [`at`], to change the node.
fn at_mut<'a>(root: &'a mut dyn Component, path: &[usize]) -> &'a mut dyn Component {
    crate::node_at_mut(root, path).expect("a focus path leads into the tree it was taken from")
}

/// Give `c` the keyboard: its hook runs first, then the [`Event::Focus`] reaches the widget and its
/// handlers. There was a `focused` signal and no event, so nothing could act on the moment focus
/// arrived — select the text on focus, say. Delivered to the widget alone: focus did not happen *at*
/// a place, so there is nothing for it to bubble through.
fn focus_widget(c: &mut dyn Component, visible: bool) {
    c.on_focus(visible);
    fire(c, &Event::Focus);
}

/// Take the keyboard from `c`: its hook, then [`Event::Blur`] — commit an edit, close a dropdown.
fn blur_widget(c: &mut dyn Component) {
    c.on_blur();
    fire(c, &Event::Blur);
}

/// Visit every focusable component depth-first, calling `f(index, component)`.
///
/// A subtree hidden via `style.hidden` (taffy `display: none`, e.g. a collapsed
/// [`ItemGroup`](crate::widgets::ItemGroup)/[`DockFrame`](crate::widgets::DockFrame))
/// is skipped entirely — matching the web, where `display: none` removes an
/// element and its descendants from the tab order — so collapsed content can't
/// be Tab-focused or receive key events while invisible.
///
/// A subtree under a [`BaseFields::focus_barrier`](crate::component::BaseFields::focus_barrier) is not
/// descended into: the barrier widget itself is visited (if focusable), its children never are.
/// That's what makes a control which *composes* its content — a [`Button`](crate::widgets::Button)
/// holding an `Icon` + `Label`, or any deeper tree — stay exactly **one** Tab stop, matching the
/// single click target its `event` implements.
fn for_each_focusable(
    c: &mut dyn Component,
    idx: &mut usize,
    f: &mut dyn FnMut(usize, &mut dyn Component),
) {
    if c.base().style.layout.hidden {
        return;
    }
    if c.focusable() {
        f(*idx, c);
        *idx += 1;
    }
    if c.base().focus_barrier {
        return;
    }
    for child in c.base_mut().children.iter_mut() {
        for_each_focusable(child.as_mut(), idx, f);
    }
}

/// Moves keyboard focus across a component tree.
///
/// It keeps **no position of its own**: where focus is, is read off the tree every time (the
/// widget holding [`BaseFields::focused`](crate::component::BaseFields::focused)), so a click, a surface
/// opening and Tab can never disagree about where the keyboard is.
#[derive(Default)]
pub struct FocusManager;

impl FocusManager {
    pub fn new() -> Self {
        Self
    }

    /// The visit index (as used by `apply`) of the focusable that holds the keyboard
    /// in `root`, if any.
    pub fn focused(&self, root: &mut dyn Component) -> Option<usize> {
        settle(root);
        let mut holder = None;
        let mut idx = 0;
        for_each_focusable(root, &mut idx, &mut |i, c| {
            if c.base().focused.get_untracked() {
                holder = Some(i);
            }
        });
        holder
    }

    /// The visit indices of all focusables in **Tab order**: those with an
    /// explicit `tab_index` first (ascending), then unindexed ones in tree
    /// position order. Returns visit indices (as used by [`apply`](Self::apply)).
    fn tab_order(root: &mut dyn Component) -> Vec<usize> {
        let mut items: Vec<(usize, i32)> = Vec::new();
        let mut idx = 0;
        for_each_focusable(root, &mut idx, &mut |i, c| {
            items.push((i, c.base().tab_index.unwrap_or(i32::MAX)));
        });
        // Sort by (tab_index, visit position); both keys are already in `items`.
        items.sort_by_key(|&(visit, ti)| (ti, visit));
        items.into_iter().map(|(visit, _)| visit).collect()
    }

    /// Move focus to the next (`forward = true`) or previous focusable component
    /// in Tab order, wrapping at the ends. Updates each component's `focused`
    /// signal.
    pub fn advance(&mut self, root: &mut dyn Component, forward: bool) {
        let order = Self::tab_order(root);
        let n = order.len();
        if n == 0 {
            return;
        }
        // Current position within the Tab order (by visit index identity).
        let pos = self
            .focused(root)
            .and_then(|f| order.iter().position(|&v| v == f));
        let next_pos = match pos {
            None => {
                if forward {
                    0
                } else {
                    n - 1
                }
            }
            Some(p) => {
                if forward {
                    (p + 1) % n
                } else {
                    (p + n - 1) % n
                }
            }
        };
        self.apply(root, Some(order[next_pos]), true); // keyboard focus → show ring
    }

    /// Deliver a key press to the focused component. Returns whether it consumed it.
    pub fn deliver_key(&mut self, root: &mut dyn Component, key: GridKey) -> Handled {
        self.deliver_event(root, &Event::Key { key, pressed: true })
    }

    /// Deliver an arbitrary event to the focused component only. Returns whether it
    /// consumed it. Used for field-first delivery of semantic events (e.g. a
    /// [`Event::Widget`] intent forwarded to the
    /// focused text field inside a `Dialog`).
    pub fn deliver_event(&mut self, root: &mut dyn Component, ev: &Event) -> Handled {
        // **One router.** This used to find the focused widget by *visit index* and dispatch to it
        // as if it were a root, which is a second way of answering "where does a key go" beside the
        // framework's own — and the two disagree the moment the tab order changes under them. A
        // `CommandPalette` is focusable only while open, so opening one renumbers every index after
        // it: the host went on delivering to the widget that used to hold that number, and typing
        // in the palette did nothing at all while the same palette worked in an app that dispatched
        // from the root.
        //
        // `dispatch` routes a keyboard event to the focus owner and bubbles it, so this is the same
        // question asked once, and ancestors see the event on the way past as they should.
        crate::component::dispatch(root, ev)
    }

    /// Whether any focusable currently has an open overlay (dropdown/popover).
    /// The host checks this to give the overlay first dibs on pointer/key input.
    pub fn overlay_active(&self, root: &mut dyn Component) -> bool {
        Self::overlay_path(root).is_some()
    }

    /// Offer an event to an open overlay first. Returns `Handled::Yes` only if an
    /// overlay is open **and** it actually consumed the event.
    ///
    /// This is the single "overlay first-dibs + consume-when-handled" gate every
    /// event type shares: a grabbing overlay (Modal/dropdown) swallows the input,
    /// while a non-grabbing one (e.g. a [`ToastStack`](crate::widgets::ToastStack))
    /// returns `Handled::No` so the event falls through to the content behind it.
    /// Route input through here before any default/host handling.
    pub fn offer_to_overlay(&self, root: &mut dyn Component, ev: &Event) -> Handled {
        if self.overlay_active(root) {
            self.deliver_to_overlay(root, ev)
        } else {
            Handled::No
        }
    }

    /// Deliver an event to the overlay-active focusable (if any) so it can
    /// capture input outside its layout bounds (e.g. clicks on dropdown rows).
    /// Returns `Handled::Yes` if consumed.
    ///
    /// **Delivered along the path to it, as every event is** — capture down, the overlay, then
    /// bubbling back up through what holds it — so a key the overlay leaves reaches the widget
    /// that owns it: a palette's arrows and Escape are the palette's, around its overlay.
    pub fn deliver_to_overlay(&self, root: &mut dyn Component, ev: &Event) -> Handled {
        match Self::overlay_path(root) {
            Some(path) => crate::component::deliver_to_path(root, &path, ev),
            None => Handled::No,
        }
    }

    /// **The path to the first focusable whose overlay is open**, in focus order.
    fn overlay_path(root: &mut dyn Component) -> Option<Vec<usize>> {
        fn find(c: &dyn Component, at: &mut Vec<usize>) -> bool {
            if c.base().style.layout.hidden {
                return false;
            }
            if c.focusable() && c.overlay_active() {
                return true;
            }
            if c.base().focus_barrier {
                return false;
            }
            for (i, child) in c.base().children.iter().enumerate() {
                at.push(i);
                if find(child.as_ref(), at) {
                    return true;
                }
                at.pop();
            }
            false
        }
        let mut path = Vec::new();
        find(root, &mut path).then_some(path)
    }

    /// Focus the first focusable **without** showing the focus ring (focus-visible = false).
    /// For programmatic initial focus — e.g. a modal's safe-default button — so Enter/activation
    /// works immediately but the ring appears only once the user navigates by keyboard
    /// ([`advance`](Self::advance) shows it). Mirrors the web's focus-visible behaviour.
    pub fn focus_first_quiet(&mut self, root: &mut dyn Component) {
        let target = Self::tab_order(root).first().copied();
        self.apply(root, target, false);
    }

    /// Clear focus (e.g. on Escape).
    pub fn clear(&mut self, root: &mut dyn Component) {
        self.apply(root, None, false);
    }

    /// **Put the keyboard on the focusable called `name`.** Returns whether one was found.
    ///
    /// `name` is the control's declared `key` when it has one, and **the name it reads by** when it
    /// does not — `key` is optional everywhere in this library and a control you point at is no
    /// exception. Gating on a declared key is the mistake `.draggable()` shipped with: silently
    /// dead on every widget nobody had reason to name, and an internal rule an author had to learn
    /// before anything worked. `text_summary` is the same accessible-name
    /// algorithm the picker and the card grid already resolve names with.
    ///
    /// It goes **through the manager**, which is the point: setting a `focused` signal by hand
    /// leaves the manager's own position unset, so the next Tab is spent moving to the first
    /// control instead of the next one — the keyboard appears to do nothing on the first press
    ///
    /// A name that matches nothing leaves the keyboard alone rather than guessing: a stale name
    /// should not silently focus something else.
    pub fn focus_named(&mut self, root: &mut dyn Component, name: &str) -> bool {
        let mut found: Option<usize> = None;
        let mut idx = 0;
        for_each_focusable(root, &mut idx, &mut |i, c| {
            if found.is_none()
                && (c.base().answers_to(name) || c.text_summary().as_deref() == Some(name))
            {
                found = Some(i);
            }
        });
        match found {
            Some(i) => {
                self.apply(root, Some(i), true);
                true
            }
            None => false,
        }
    }

    /// Route a **pointer/scroll** event through the tree with overlay-first dibs, returning whether
    /// it was consumed so the host can fall back (e.g. page-scroll on an unconsumed
    /// [`Event::Scroll`]).
    ///
    /// - An open overlay gets first dibs (see [`offer_to_overlay`](Self::offer_to_overlay));
    ///   if it consumes, routing stops and returns `Handled::Yes`.
    /// - Everything else is delivered to the tree as-is. A press focuses what it landed on in the
    ///   router itself (`focus_on_press`), so every tree does it, not only the ones a manager
    ///   was asked to route.
    ///
    /// Key events are intentionally **not** routed here: the host owns key meaning
    /// (in the app, `config.toml` → keymap → action runs first), so it resolves its
    /// own bindings and uses [`offer_to_overlay`](Self::offer_to_overlay) +
    /// [`deliver_key`](Self::deliver_key) for the leftovers.
    pub fn dispatch(&mut self, root: &mut dyn Component, ev: &Event) -> Handled {
        if self.offer_to_overlay(root, ev) == Handled::Yes {
            return Handled::Yes;
        }
        crate::component::dispatch(root, ev)
    }

    /// Apply a target focus index across the tree. Fires `on_blur`/`on_focus`
    /// only on the components that actually change — those events add/remove the
    /// focus effect. `visible` = keyboard focus (ring shown) vs mouse.
    /// The widget's hook runs first, then the **event** ([`Event::Focus`]/[`Event::Blur`]) reaches
    /// the widget and its registered handlers. There was a `focused` signal and no event, so
    /// nothing could act on the moment focus arrived or left — select the text on focus, commit an
    /// edit on blur, close a dropdown when focus goes elsewhere. Delivered to the widget alone:
    /// focus did not happen *at* a place, so there is nothing for it to bubble through.
    fn apply(&mut self, root: &mut dyn Component, target: Option<usize>, visible: bool) {
        let mut idx = 0;
        for_each_focusable(root, &mut idx, &mut |i, c| {
            let want = Some(i) == target;
            let has = c.base().focused.get_untracked();
            if want && !has {
                focus_widget(c, visible);
            } else if !want && has {
                blur_widget(c);
            }
        });
    }
}

/// Deliver a focus/blur event to one widget: its handlers, then the widget itself.
fn fire(c: &mut dyn Component, ev: &Event) {
    let _ = c.base_mut().run_handlers(ev);
    let _ = crate::component::own_event(c, ev);
}
