//! **Menus, split by what each part actually knows.**
//!
//! | type | what it is |
//! |---|---|
//! | [`MenuItem`] | one row: either sugar (a label and an icon) or **any widget subtree** |
//! | [`Menu`] | a titled list of items. **Content only** — it knows nothing about triggers, anchors
//! or keys |
//! | [`ContextMenu`] | a named presenter: contains one [`Menu`] and shows it on right-click or the
//! host's `open_content_context_menu` action |
//! | `MenuBar` | *not built yet*: contains `Menu`s and shows them as a strip, on a click of a title
//! or its own keybinding |
//!
//! **There is no fourth type, and the panel is not one.** A `ContextMenu` *is* the panel it shows —
//! it holds the rows, lays them out, paints them and hit-tests them. The split above is at the
//! joint a menu bar proves is real: a `MenuBar` will show the **same `Menu` value** as a strip,
//! with its own trigger and its own keyboard convention. The trigger, the anchor and the shortcut
//! belong to whatever *contains* the menu; the menu is content, and stays reusable across every
//! surface that shows one.
//!
//! # What you write
//!
//! ```
//! use heca_grid_ui::prelude::*;
//! use heca_grid_ui::widgets::{ContextMenu, Glyph, Grid, Icon, Label, Menu, MenuItem};
//!
//! # let id = 7u64;
//! # fn rename(_: u64) {}
//! let ctx = ContextMenu::new("pane-menu").child(
//!     Menu::new("Pane", "What you can do with this pane")
//!         // sugar form — a label and an optional icon
//!         .child(MenuItem::new().label("Rename").icon(Glyph::Pencil).on_click(move || rename(id)))
//!         // composed form — any widget subtree, with props
//!         .child(MenuItem::new().child(|| {
//!             Grid::new()
//!                 .child(Icon::new(Glyph::Trash))
//!                 .child(Label::new("Close"))
//!         })),
//! );
//!
//! let row = Row::new().child(Label::new("nvim")).context_menu(ctx);
//! ```
//!
//! There is no row identity to declare, no path string, no menu id to register and no builder
//! registry: the closure captured `id` in the loop that was already drawing that row.
//!
//! # The two forms of a row, and why `child` takes a closure
//!
//! [`MenuItem::label`] / [`MenuItem::icon`] are **sugar** for the row nearly every menu wants.
//! [`MenuItem::child`] takes any widget subtree instead, and **children win when both are given** —
//! the same precedence [`Button`](super::Button) already has.
//!
//! `child` takes a `Fn() -> impl IntoComponent` rather than a widget value because a menu can be
//! shown more than once, and a widget subtree is owned ([`crate::WidgetModel`]): handed over once,
//! it is gone. A **builder** can run again, which is what makes the whole chain — [`MenuItem`],
//! [`Menu`], [`ContextMenu`] — [`Clone`], so one menu value can be declared on several rows and
//! captured by handlers. It also means the rows are built **at the moment the menu opens**, so
//! `enabled(is_custom_name)` is an answer about the state you are opening it in rather than the
//! state it was written in.
//!
//! The rows are **real children**, laid out by the same engine as everything else — `gap`, `grow`,
//! padding and font inheritance all work inside a row, and this widget contains no layout code of
//! its own beyond placing the finished panel at its anchor.
//!
//! # Two roads to show a menu
//!
//! ```ignore
//! // 1. Declared on the widget — covers the two standard triggers.
//! Row::new().context_menu(ctx);
//!
//! // 2. Shown from a handler — for a trigger you invent.
//! Button::from("More").on_click(move |ev| ctx.show(ev));
//! ```
//!
//! The declaration exists **because the keyboard needs it**: with the menu only inside a closure,
//! `prefix+F10` has nothing to find. Both roads run the same code — the declaration is
//! implemented in terms of [`ContextMenu::show`].
//!
//! # Anchors, and why an author never picks one
//!
//! | Trigger | Target | Anchor |
//! |---|---|---|
//! | [`Event::RightClick`] | the widget under the pointer | the pointer |
//! | the host's `open_content_context_menu` action (heca's `prefix+F10`, or any key a host binds to
//! it) | the focused widget | declaring component's centre |
//!
//! The anchor is read **out of the event**: a pointer event carries a cursor, a keyboard event
//! carries the target widget's bounds. No event in flight ⇒ no `show` ⇒ nothing to guess. Both
//! triggers bubble to the **nearest ancestor that declares a menu**: you right-click the `Label`
//! inside a row, not the row; focus sits on a cell, and the menu belongs to the row. Bubbling stops
//! at the first declaring ancestor — menus are never merged, because a menu is a statement about
//! one thing. Nothing in the chain declares one ⇒ nothing opens, with no hidden fallback. (A host
//! that wants "right-click empty space" puts a menu on the **root**, which needs no empty-space
//! hit-test.)
//!
//! # The one host dependency
//!
//! A menu opens above everything, which is a *layer*, and a widget cannot reach one. So the host
//! installs a sink once at startup — the same shape as
//! [`install_frame_request`](crate::component::install_frame_request) — and every show posts to it.
//! No `AppState`, no host type, in any closure a widget holds. See [`crate::menu`].

use crate::component::{Base, Component, Event, GridKey, Handled, WidgetIntent};
use heca_core::layout::{Point, Rectangle};
use heca_reactive::{Signal, SignalGet, SignalUpdate};
use std::rc::Rc;

mod item;
mod menu;
mod panel;
mod presenter;

pub use item::{MenuEntry, MenuItem};
pub use menu::Menu;

/// The name the column of rows carries inside the menu's layer.
const ROWS: &str = "menu.rows";

/// Where a menu appears — chosen by **what triggered it**, never by an author.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuAnchor {
    /// At a point: the panel's top-left goes there, clamped into the viewport. The pointer trigger.
    At(Point),
    /// Centre on the component that owns the menu; clamp to the viewport if needed.
    Center(Rectangle),
    /// Under a widget: the panel hangs off its bottom edge, flipping above and clamping like every
    /// other anchored panel — so the row the menu is *about* stays visible while you read it. The
    /// explicit anchored-panel trigger.
    Under(Rectangle),
}

impl MenuAnchor {
    /// Read the anchor out of the event that asked for the menu.
    ///
    /// This is the whole of "an author never picks an anchor": a pointer event carries a cursor, a
    /// keyboard event carries the target widget's bounds, and an event carrying neither produces
    /// `None` — which shows nothing, rather than guessing a position.
    pub fn from_event(ev: &Event) -> Option<Self> {
        if let Some(pos) = ev.position() {
            return Some(Self::At(pos));
        }
        ev.target_bounds().map(Self::Center)
    }

    /// Apply this anchor to a panel and open it.
    pub fn open(self, panel: ContextMenu) -> ContextMenu {
        match self {
            Self::At(p) => panel.anchor(p).centered(false).default_open(true),
            Self::Center(bounds) => panel
                .anchor(Point::new(
                    bounds.loc.x + bounds.size.w / 2.0,
                    bounds.loc.y + bounds.size.h / 2.0,
                ))
                .centered(true)
                .default_open(true),
            Self::Under(b) => panel
                .anchor(Point::new(b.loc.x, b.loc.y + b.size.h))
                .centered(false)
                .default_open(true),
        }
    }
}

/// **A named presenter for one [`Menu`], shown on right-click or the host's
/// `open_content_context_menu`.**
///
/// It is also the panel: it realizes the menu's rows as real [`Row`](crate::widgets::Row)s in a
/// light [`Overlay`](crate::widgets::Overlay) at the anchor the trigger chose — the overlay places the panel, draws its
/// frame on the overlay layer and keeps it inside the window; the rows are sized by the layout
/// engine and mark the chosen entry themselves. There is no separate panel type.
///
/// ```
/// use heca_grid_ui::prelude::*;
/// use heca_grid_ui::widgets::{ContextMenu, Menu, MenuItem};
///
/// let ctx = ContextMenu::new("pane-menu").child(
///     Menu::new("Pane", "What you can do with this pane")
///         .child(MenuItem::new().label("Rename").on_click(|| {})),
/// );
///
/// // Declared on a widget — or shown from a handler with `ctx.show(ev)`.
/// let row = Row::new().context_menu(ctx);
/// ```
///
/// The name is an **id**, not a title: it is what something else refers to this menu by. The title
/// and the description live on the [`Menu`].
pub struct ContextMenu {
    base: Base,
    name: String,
    menu: Menu,
    /// The entry the cursor is on — what Enter runs, and what its row lights.
    selected: Signal<usize>,
    /// Anchor (top-left preferred position; clamped to the viewport).
    anchor: Signal<Point>,
    /// When true the panel is **centered on the anchor** instead of placed down-right of it.
    centered: bool,
    /// Fired when the menu is **dismissed** (Esc / outside-click) — not when an entry is selected.
    on_dismiss: Option<Rc<dyn Fn()>>,
    /// Fired after an entry ran, whatever it was — the host's hook for taking the layer down.
    after_select: Option<Rc<dyn Fn()>>,
}

impl ContextMenu {
    fn restore_selection(&self, old: &Self) {
        if !self.is_open() || !old.is_open() {
            return;
        }
        let Some(previous) = old.menu.items.get(old.selected.get_untracked()) else {
            return;
        };
        // Quick-pick letters can be assigned afresh. Prefer a unique label or
        // the same callback when a composed row has no text of its own.
        let mut matches = self.menu.items.iter().enumerate().filter(|(_, item)| {
            item.enabled
                && (std::rc::Rc::ptr_eq(&item.on_select, &previous.on_select)
                    || (previous.label.is_some() && item.label == previous.label)
                    || (previous.label.is_none()
                        && previous.key.is_some()
                        && item.key == previous.key))
        });
        if let Some((at, _)) = matches.next()
            && matches.next().is_none()
        {
            self.selected.set(at);
        }
    }
}

#[crate::lifecycle]
impl ContextMenu {
    fn on_mount(&self) {
        crate::component::reaction::when_before_measure(
            self,
            |menu| {
                let open = menu.base.open;
                move || open.get()
            },
            Self::ensure_panel,
        );
    }
}

#[crate::widget]
impl Component for ContextMenu {
    crate::builders::retain_value!(=> restore_selection);

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn focusable(&self) -> bool {
        self.is_open()
    }

    /// On screen only while open: closed, its rows are still children, and gone to every walk.
    fn is_shown(&self) -> bool {
        self.base.visible.get_untracked() && !self.base.style.layout.hidden && self.is_open()
    }

    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        if !self.is_open() {
            return Handled::No;
        }
        match ev {
            // Nav is host-resolved from the configurable `[keys.widgets]` bindings and
            // arrives as a semantic `WidgetIntent` — the menu carries NO hardcoded nav keys.
            // A vertical list: it uses `MenuUp`/`MenuDown` (not the horizontal `Item*`).
            Event::Widget(intent) => match intent {
                WidgetIntent::Dismiss => {
                    self.fire_dismiss();
                    Handled::Yes
                }
                WidgetIntent::Activate => {
                    self.run_selected();
                    Handled::Yes
                }
                WidgetIntent::MenuDown => {
                    self.select_next();
                    Handled::Yes
                }
                WidgetIntent::MenuUp => {
                    self.select_prev();
                    Handled::Yes
                }
                _ => Handled::No,
            },
            // Raw keys are only quick-pick letters: a letter activates its entry
            // directly (case-insensitive).
            Event::Key {
                key: GridKey::Char(c),
                pressed: true,
            } => {
                if let Some(i) = self
                    .menu
                    .items
                    .iter()
                    .position(|e| e.enabled && e.key.is_some_and(|k| k.eq_ignore_ascii_case(c)))
                {
                    self.selected.set(i);
                    self.run_selected();
                    Handled::Yes
                } else {
                    // Not a quick-pick letter — report unhandled so the host can resolve it as a
                    // `WidgetIntent` (nav/activate). Modal capture is the HOST's job (the overlay
                    // branch swallows), not a `Handled::Yes` hardcoded here.
                    Handled::No
                }
            }
            // Other raw keys (arrows, Enter, Tab) are NOT swallowed: report unhandled so the host
            // offers the resolved `WidgetIntent`. The host owns modal capture.
            Event::Key { pressed: true, .. } => Handled::No,
            // **The pointer moves the cursor**: the entry under it becomes the chosen one.
            Event::PointerMove(_) => {
                if let Some(i) = self.pointed_entry() {
                    self.selected.set(i);
                }
                Handled::Yes
            }
            Event::PointerDown(p) if p.button == crate::PointerButton::Left => {
                if let Some(i) = self.pointed_entry() {
                    self.selected.set(i);
                    self.run_selected();
                }
                // A press inside the panel that matched no entry — a disabled row, the padding
                // between rows — does nothing at all. Dismissal is what a press *outside* means,
                // and that arrives as `PointerDownOutside`.
                Handled::Yes
            }
            // The press that landed somewhere else — the whole of "click away to close", with no
            // geometry of this menu's own and nothing to keep in step with the panel placement.
            Event::PointerDownOutside(_) => {
                self.fire_dismiss();
                Handled::No
            }
            // **Claim what you act on, and nothing else.** A catch-all `Handled::Yes` here once ate
            // `Event::TextInput`, and because a host offers text before it resolves the key, every
            // quick-pick letter did nothing at all while 1230 tests passed.
            _ => Handled::No,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(open: Signal<bool>, label: &'static str) -> ContextMenu {
        ContextMenu::new("context")
            .child(Menu::new("Tools", "Actions").child(MenuItem::new().label(label)))
            .open(open)
    }

    #[test]
    fn a_replaced_menu_follows_the_new_signal_and_actions() {
        let previous = heca_reactive::signal(false);
        let current = heca_reactive::signal(false);
        let mut kept = menu(previous, "Old");
        let mut layout = crate::LayoutEngine::new();
        let size = crate::Size::new(400.0, 300.0);
        layout.compute(&mut kept, size);
        previous.set(true);
        menu(current, "New").hand_to(&mut kept);
        layout.compute(&mut kept, size);
        assert!(kept.rows().is_empty(), "drop pending work for the old menu");
        current.set(true);
        layout.compute(&mut kept, size);
        assert_eq!(kept.rows().len(), 1);
        assert_eq!(kept.entry_labels(), [Some("New".into())]);
        assert_eq!(kept.quick_pick_keys(), [Some('a')]);
    }

    #[test]
    fn a_retained_menu_only_builds_the_current_rows_on_mount() {
        let open = heca_reactive::signal(false);
        let mut menu = menu(open, "Rename");
        let size = crate::Size::new(400.0, 300.0);
        let mut layout = crate::LayoutEngine::new();
        layout.compute(&mut menu, size);
        crate::component::lifecycle::unmount_tree(&mut menu);
        open.set(true);
        crate::component::reaction::run_due(&mut menu);
        assert!(menu.rows().is_empty());
        layout.compute(&mut menu, size);
        assert_eq!(menu.rows().len(), 1);
        open.set(false);
        menu.set_menu(Menu::new("Empty", "No actions"));
        open.set(true);
        layout.compute(&mut menu, size);
        assert!(menu.rows().is_empty());
    }
}
