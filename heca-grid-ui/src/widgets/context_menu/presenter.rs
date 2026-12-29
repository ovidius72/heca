use super::{ContextMenu, Menu, MenuAnchor, ROWS};
use crate::builders::IntoLive as _;
use crate::component::{Base, Event};
use heca_core::layout::{Point, Rectangle};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
use std::rc::Rc;

/// Cloning a menu gives you **another declaration of the same menu**, not a second view of one
/// panel: the content is shared (it is all `Rc` and plain data) while the widget state — bounds,
/// children, open, selection — starts fresh. That is what lets one `ContextMenu` value be declared
/// on every row of a list.
impl Clone for ContextMenu {
    fn clone(&self) -> Self {
        Self {
            base: Self::menu_base(),
            name: self.name.clone(),
            menu: self.menu.clone(),
            selected: signal(0),
            anchor: signal(self.anchor.get_untracked()),
            centered: self.centered,
            on_dismiss: self.on_dismiss.clone(),
            after_select: self.after_select.clone(),
        }
    }
}

impl ContextMenu {
    /// A menu identified by `name`, with no content yet — add it with
    /// [`child`](ContextMenu::child).
    ///
    /// `name` is an **id**: what another component refers to this menu by. It is not shown; the
    /// title a panel displays comes from the [`Menu`].
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            base: Self::menu_base(),
            name: name.into(),
            menu: Menu::default(),
            selected: signal(0),
            anchor: signal(Point::new(0.0, 0.0)),
            centered: false,
            on_dismiss: None,
            after_select: None,
        }
    }

    /// **The menu's own box** — one definition, used by [`new`](ContextMenu::new) **and** by
    /// `Clone`, so a cloned declaration is the same widget.
    ///
    /// **Open is focused.** The menu follows `open` into
    /// [`BaseFields::focused`](crate::component::BaseFields::focused)
    /// ([`Base::follow_focus_modal`]), which is the whole of how it hears the keyboard: keys and
    /// the intents they resolve to go to the focus owner and bubble, so an open menu is on the
    /// path and a closed one is not. Its layer leaves the keyboard here (`keyboard(false)`).
    fn menu_base() -> Base {
        // The keyboard is in the menu while it is open; its cursor row shows where, not a ring
        // round the menu.
        let mut base = Base::new().focus_ring(false).one_child();
        base.reanchorable_panel(Self::PANEL);
        let open = base.open;
        base.follow_focus_modal(open);
        // **A menu locks because it is a menu.** It demands a choice, so nothing behind it is
        // reachable while it is up — even though its panel is small. Without that, a prefix
        // sequence deliberately falling through the menu's key path reached the app and ran.
        base.lock = true;
        base
    }

    /// Opening a previously built menu reuses its rows.
    pub(super) fn ensure_panel(&mut self) {
        if self.base.children.is_empty() {
            self.realize();
        }
    }

    /// The one [`Menu`] this presenter shows. Calling it again replaces the menu.
    ///
    /// One menu per context menu, deliberately: a panel showing two lists would make its entries
    /// mean different targets in the same place.
    pub fn child(mut self, menu: Menu) -> Self {
        self.set_menu(menu);
        self
    }

    /// This menu's id.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The menu content, for a host that merges contributions into a [named](Menu::name) menu
    /// before showing it.
    pub fn menu(&self) -> &Menu {
        &self.menu
    }

    /// Replace the content — the host's seam for a merged menu.
    pub fn set_menu(&mut self, menu: Menu) {
        self.menu = menu;
        if self.is_open() {
            self.realize();
        } else if !self.base.children.is_empty() {
            self.base.fill_content(None, None::<crate::WidgetModel>);
        }
    }

    /// **Show this menu, anchored from the event that asked for it.**
    ///
    /// The escape hatch for a trigger you invent — a left click, a long press:
    ///
    /// ```ignore
    /// Button::from("More").on_click(move |ev| ctx.show(ev));
    /// ```
    ///
    /// The anchor is never the author's: a pointer event gives the cursor, a keyboard event gives
    /// the target widget's bounds. An event with neither shows nothing rather than guessing a
    /// position — there is no sensible default for "somewhere".
    pub fn show(&self, ev: &Event) {
        if let Some(anchor) = MenuAnchor::from_event(ev) {
            crate::menu::present(self.clone(), anchor, None);
        }
    }

    /// Open or close the panel. Opening **realizes the rows** — the builders run here.
    #[heca_grid_ui_macros::prop]
    pub fn default_open(mut self, open: bool) -> Self {
        self.base.open.set(open);
        if open {
            self.ensure_panel();
        }
        self
    }

    /// The preferred top-left position, clamped into the viewport at layout — a point, or one
    /// the host keeps (the cursor where the menu was asked for), followed in place.
    #[heca_grid_ui_macros::prop]
    pub fn anchor(mut self, at: impl crate::builders::IntoLive<Point>) -> Self {
        at.into_live().layout_in(self.anchor, &mut self.base);
        self
    }

    /// **What opens the menu** — your `Signal<bool>`, or the name of the action that opens it. It
    /// closes itself on its dismiss key, a choice or a click outside, and writes your signal
    /// `false` when it does. The same `.open` every surface takes — see
    /// [`IntoOpen`](crate::builders::IntoOpen).
    #[heca_grid_ui_macros::host_only("a described menu opens through its own `default_open`")]
    pub fn open(self, by: impl crate::builders::IntoOpen) -> Self {
        let own = self.base.open;
        by.into_open().apply(own, Self::follow_open, self)
    }

    /// Keep a stable target for the layer, focus and the mounted reaction across rebindings.
    fn follow_open(mut self, open: Signal<bool>) -> Self {
        if open != self.base.open {
            open.into_live().bind(&self.base.open, &self.base);
        }
        if self.is_open() {
            self.ensure_panel();
        }
        self
    }

    /// Centre the panel on the anchor (anchor = desired centre) instead of placing its top-left
    /// there — for a trigger with no pointer position.
    #[heca_grid_ui_macros::prop]
    pub fn centered(mut self, on: bool) -> Self {
        self.centered = on;
        self
    }

    /// Rebuild the panel only when opening or replacing the declaration.
    fn realize(&mut self) {
        self.assign_quick_picks();
        let layer = self.panel();
        self.base.fill_content(None, crate::WidgetModel::new(layer));
        self.base.mark_needs_layout();
        self.selected.set(self.enabled_from(0, true).unwrap_or(0));
    }

    /// The name the menu's panel carries — the framed box the rows are laid out in, its edge
    /// inside it — what finds the panel inside a tree.
    pub const PANEL: &'static str = crate::widgets::Overlay::PANEL;

    /// **The rows, in order** — real children, laid out by the engine. Empty until the menu opens.
    pub fn rows(&self) -> &[crate::WidgetModel] {
        self.base
            .part(ROWS)
            .map_or(&[], |column| column.base().children.as_slice())
    }

    /// **Where the panel is on screen** — the framed box, its edge inside it, the rows inside
    /// that. Empty before the menu opens.
    pub fn panel_bounds(&self) -> Rectangle {
        self.base.panel_bounds()
    }

    /// **Give every enabled row a quick-pick letter it does not already have.**
    ///
    /// The menu does this, not its author: hosts were each writing `let mut letters = 'a'..='z'`
    /// beside their own loop, so a menu built in one place had keycaps and the same menu built in
    /// another had none. A letter an author set explicitly is kept and never handed out twice; a
    /// disabled row gets none, since it cannot be picked.
    ///
    /// Runs at open, **after** any contributed rows have been merged in — so a plugin's row is
    /// lettered too, rather than being the one row you cannot reach from the keyboard.
    fn assign_quick_picks(&mut self) {
        let taken: Vec<char> = self
            .menu
            .items
            .iter()
            .filter_map(|i| i.key.map(|k| k.to_ascii_lowercase()))
            .collect();
        let mut free = ('a'..='z').filter(|c| !taken.contains(c));
        for item in &mut self.menu.items {
            if item.enabled && item.key.is_none() {
                item.key = free.next();
            }
        }
    }

    /// The quick-pick letter of each row, in order — what a test reads back to prove the widget
    /// assigned them rather than its caller.
    pub fn quick_pick_keys(&self) -> Vec<Option<char>> {
        self.menu.items.iter().map(|i| i.key).collect()
    }

    /// The rows' labels, in order — what a caller (or a test) can read back off a built panel.
    pub fn entry_labels(&self) -> Vec<Option<String>> {
        self.menu.item_labels()
    }

    pub(super) fn is_open(&self) -> bool {
        self.base.open.get_untracked()
    }

    fn selected(&self) -> usize {
        self.selected.get_untracked()
    }

    /// Index of the first enabled entry at or after `from`, wrapping search forward
    /// then backward; `None` if every entry is disabled.
    fn enabled_from(&self, from: usize, forward: bool) -> Option<usize> {
        let n = self.menu.items.len();
        if n == 0 {
            return None;
        }
        let mut i = from.min(n - 1);
        for _ in 0..n {
            if self.menu.items[i].enabled {
                return Some(i);
            }
            i = if forward {
                (i + 1) % n
            } else {
                (i + n - 1) % n
            };
        }
        None
    }

    /// Move the selection to the next enabled entry (↓).
    pub fn select_next(&mut self) {
        let n = self.menu.items.len();
        if n == 0 {
            return;
        }
        let at = self.selected();
        if let Some(i) = self.enabled_from((at + 1).min(n - 1), true) {
            self.selected.set(if i == at {
                self.enabled_from(at, true).unwrap_or(i)
            } else {
                i
            });
        }
    }

    /// Move the selection to the previous enabled entry (↑).
    pub fn select_prev(&mut self) {
        let prev = self.selected().saturating_sub(1);
        if let Some(i) = self.enabled_from(prev, false) {
            self.selected.set(i);
        }
    }

    /// Run the selected entry (if enabled) and close.
    pub fn run_selected(&mut self) {
        if let Some(e) = self.menu.items.get(self.selected())
            && e.enabled
        {
            // **The menu comes down first, then the entry runs.** Not cosmetic: while the panel is
            // up the host is in its overlay domain, and an action dispatched from there is refused
            // by the interaction policy — `[heca] interaction: blocked intent`. Every menu closes
            // before it acts, so the entry lands in the state the user is actually returning to.
            if let Some(f) = &self.after_select {
                f();
            }
            (e.on_select)();
        }
        self.close();
    }

    /// Called **after an entry ran**, whatever the entry was.
    ///
    /// The host's seam for taking the panel's layer down. It is here rather than in each item
    /// because an item is a plain closure that knows nothing about layers — and requiring every
    /// author to close the menu they opened is a rule that gets forgotten exactly once per menu.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn after_select(mut self, f: impl Fn() + 'static) -> Self {
        self.after_select = Some(Rc::new(f));
        self
    }

    /// Set the callback fired when the menu is **dismissed** (Esc / outside-click). The host
    /// wires this to its overlay-close path (mirrors
    /// [`Dialog::on_dismiss`](crate::widgets::Dialog)).
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Dismiss (Esc / outside-click): fire [`on_dismiss`](Self::on_dismiss), then close. Distinct
    /// from [`run_selected`](Self::run_selected), which is a *choice*, not a dismissal.
    pub(super) fn fire_dismiss(&mut self) {
        if let Some(f) = &self.on_dismiss {
            f();
        }
        self.close();
    }

    fn close(&mut self) {
        self.base.open.set(false);
        self.selected.set(self.enabled_from(0, true).unwrap_or(0));
    }

    /// **The enabled entry under the pointer**, asked of the framework rather than hit-tested here:
    /// hover is marked along the target's ancestor chain before an event is delivered, so the row
    /// answering `hovered` is the row the pointer is on.
    pub(super) fn pointed_entry(&self) -> Option<usize> {
        self.rows()
            .iter()
            .position(|row| row.base().hovered())
            .filter(|&i| self.menu.items.get(i).is_some_and(|item| item.enabled))
    }
}
