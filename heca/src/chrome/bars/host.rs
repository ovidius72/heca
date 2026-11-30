//! **`BarHost` — owns the two bars' items**: which item each bar knows, the part it sits in, and in
//! what order and how wide it is shown.
//!
//! An item enters through [`bars(..)`](fn@super::bars), queued until the window starts and applied
//! by [`BarHost::mount_pending`]; a later call is applied by [`apply_pending`](BarHost::apply_pending)
//! each frame. Unlike a dock, an item is not *seated* and started: it is **built** each time the
//! chrome tree is built, with the frame's [`ChromeCtx`](crate::providers::ChromeCtx), and follows
//! state through the signals it binds — so nothing here subscribes and nothing is pushed into it.
//!
//! **The one order, read at every step** (the same as a dock's):
//!
//! 1. a change the RPC asked for ([`BarEdit`]) — what a script moved or hid, now;
//! 2. the user's `[[bar_items]]` entry for the item's id — `location`, `side`, `order`, `flex`;
//! 3. the part, order and flex the code named when it added the item ([`PlacedBarItem`]);
//! 4. the item's own [`order`](super::BarItem::order) / [`flex`](super::BarItem::flex).
//!
//! `location = "none"` hides an item without taking it out: its code still runs, so a later change
//! can bring it back. An item an entry names that no code added is said out loud once and ignored.

use std::hash::{Hash, Hasher};

use heca_config::bars::{BarItemEntry, entry_for};
use heca_grid_ui::order::Order;

use super::door::{BarOp, BarRecipe, PlacedBarItem, take_pending};
use super::item::{BarId, BarItem, BarPlacement, BarSide};

/// **An item a bar knows** — its own build seam, where the code put it, and how to make it again.
struct DeclaredItem {
    bar: BarId,
    side: BarSide,
    placement: BarPlacement,
    item: Box<dyn BarItem>,
}

/// **A change the RPC asked for**, kept until a restart. Kept apart from the user's `[[bar_items]]`
/// (the file) and from the code's placement: a script changes what is on screen **now** and never
/// rewrites either.
#[derive(Clone, Debug, PartialEq)]
pub struct BarOverride {
    /// Hidden by `bar.remove`, `false` once `bar.add` / `bar.move` put it back.
    pub hidden: bool,
    /// The bar it was moved to, when a change said so.
    pub bar: Option<BarId>,
    /// The part it was moved to.
    pub side: Option<BarSide>,
    /// A new `order`, from `bar.move`.
    pub order: Option<Order>,
    /// A new `flex`, from `bar.add` / `bar.move`.
    pub flex: Option<f32>,
}

/// **A change the RPC asked the bars for** — applied through the one host path, so an RPC call and
/// a native call cannot drift.
#[derive(Clone, Debug, PartialEq)]
pub enum BarEdit {
    /// `bar.remove <id>` — take the item out of its bar until a restart, without taking it out of
    /// the host (a later `bar.add` puts the same item back).
    Hide { id: String },
    /// `bar.add` / `bar.move <id> <bar> <side> [order] [flex]` — show the item in `bar`'s part
    /// `side`, at `order`, taking `flex` of the part's remaining width.
    Place {
        id: String,
        bar: BarId,
        side: BarSide,
        order: Option<Order>,
        flex: Option<f32>,
    },
}

/// **One item in a bar, as it is shown** — the item and the placement it was resolved to.
pub(crate) struct BarSlot<'a> {
    pub(crate) item: &'a dyn BarItem,
    pub(crate) placement: BarPlacement,
}

/// One item of `bar`, as `bar.list` reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct BarListEntry {
    pub id: String,
    pub bar: BarId,
    pub side: BarSide,
    pub order: Option<Order>,
    pub flex: Option<f32>,
}

/// The two bars' items, and what the user and the RPC said about each.
#[derive(Default)]
pub struct BarHost {
    /// Every item a bar knows, in the order the code added them.
    declared: Vec<DeclaredItem>,
    /// Every recipe seen, by item id — so `bar.add` can put back an item a door took out.
    known: Vec<(String, BarRecipe)>,
    /// The user's `[[bar_items]]` as last applied ([`heca_config::bars`]).
    items: Vec<BarItemEntry>,
    /// What the RPC changed since start, by item id.
    overrides: Vec<(String, BarOverride)>,
}

impl BarHost {
    /// An empty host — nothing declared, nothing moved.
    pub fn new() -> Self {
        Self::default()
    }

    /// **Apply every `bars(..)` call made so far**, as the window starts, with `items` — the user's
    /// `[[bar_items]]` — deciding where each item goes. Later calls are applied by
    /// [`apply_pending`](Self::apply_pending), a later `[[bar_items]]` by [`reload`](Self::reload).
    pub fn mount_pending(&mut self, items: &[BarItemEntry]) {
        self.items = items.to_vec();
        self.apply_pending();
        self.report_unknown_entries();
    }

    /// **Apply the `bars(..)` calls made since the last time** — the window calls this every frame,
    /// so a plugin adds or takes out an item while the app runs. Nothing queued, nothing done. Says
    /// whether anything was applied, so the window draws the change.
    pub fn apply_pending(&mut self) -> bool {
        let pending = take_pending();
        if pending.is_empty() {
            return false;
        }
        for op in pending {
            match op {
                BarOp::Place { bar, side, placed } => self.declare(bar, side, placed),
                BarOp::Remove(id) => self.remove_by_id(&id),
                BarOp::Retain { bar, keep } => {
                    self.declared.retain(|d| d.bar != bar || keep(d.item.id()));
                }
            }
        }
        true
    }

    /// **The user changed `[[bar_items]]` and reloaded**: the file is re-read; where each item goes,
    /// its part, order and flex follow it on the next build (`chrome_signature` sees the change).
    /// An entry naming no item is said out loud once.
    pub fn reload(&mut self, items: &[BarItemEntry]) {
        self.items = items.to_vec();
        self.report_unknown_entries();
    }

    /// **Do what the RPC asked**, through the same resolution the native calls use. An id no item
    /// has is an error naming the items that exist, so a script's typo is answered, not swallowed.
    pub fn apply_edit(&mut self, edit: BarEdit) -> Result<(), String> {
        match edit {
            BarEdit::Hide { id } => {
                self.declared
                    .iter()
                    .find(|d| d.item.id() == id)
                    .ok_or_else(|| self.no_item(&id))?;
                self.upsert_override(&id, |over| over.hidden = true);
                Ok(())
            }
            BarEdit::Place {
                id,
                bar,
                side,
                order,
                flex,
            } => {
                if !self.declared.iter().any(|d| d.item.id() == id) {
                    self.declare_known(&id, bar, side)?;
                }
                self.upsert_override(&id, |over| {
                    over.hidden = false;
                    over.bar = Some(bar);
                    over.side = Some(side);
                    if order.is_some() {
                        over.order = order;
                    }
                    if flex.is_some() {
                        over.flex = flex;
                    }
                });
                Ok(())
            }
        }
    }

    /// **The items of `bar`'s part `side`, in the order they are shown** — resolved, sorted by
    /// order (ties as added), ready to build. What the bar shell draws.
    pub(crate) fn items(&self, bar: BarId, side: BarSide) -> Vec<BarSlot<'_>> {
        let mut slots: Vec<BarSlot<'_>> = self
            .declared
            .iter()
            .filter_map(|d| {
                let over = self.over(&d.item.id());
                let (at_bar, at_side) = self.where_it_goes(d, over)?;
                (at_bar == bar && at_side == side).then(|| BarSlot {
                    item: d.item.as_ref(),
                    placement: self.placement_of(d, over),
                })
            })
            .collect();
        // Lower first; ties, and every item that said nothing, keep the order they were added.
        slots.sort_by_key(|slot| slot.placement.order.unwrap_or_default());
        slots
    }

    /// **Every item of `bar`, as `bar.list` reports it** — part by part, left to right, each part in
    /// the order it is shown.
    pub fn list(&self, bar: BarId) -> Vec<BarListEntry> {
        let mut out = Vec::new();
        for side in BarSide::ALL {
            for slot in self.items(bar, side) {
                out.push(BarListEntry {
                    id: slot.item.id().to_string(),
                    bar,
                    side,
                    order: slot.placement.order,
                    flex: slot.placement.flex,
                });
            }
        }
        out
    }

    /// **Where every item sits, as one value** — each bar, each part, each item in shown order with
    /// its placement. The window rebuilds its chrome when this changes, so an item moved,
    /// reordered, added or taken out by any path (a call, an RPC, a reload) is on screen at the next
    /// frame, and no path has to ask for it.
    pub fn arrangement(&self, into: &mut impl Hasher) {
        for bar in BarId::ALL {
            bar.hash(into);
            for slot in BarSide::ALL.iter().flat_map(|side| self.items(bar, *side)) {
                slot.item.id().hash(into);
                slot.placement.order.hash(into);
                slot.placement.flex.map(f32::to_bits).hash(into);
            }
        }
    }

    /// The item ids a bar knows — what a "no such item" message lists.
    fn ids(&self) -> Vec<String> {
        self.declared
            .iter()
            .map(|d| d.item.id().to_string())
            .collect()
    }

    fn no_item(&self, id: &str) -> String {
        format!(
            "there is no bar item '{id}' — the items are: {}",
            self.ids().join(", ")
        )
    }

    /// Remember an item (a second declaration of the same id replaces it) and its recipe, then let
    /// the user's entry and the RPC's change place it — resolved lazily, so nothing is copied.
    fn declare(&mut self, bar: BarId, side: BarSide, placed: PlacedBarItem) {
        let PlacedBarItem {
            item,
            placement,
            recipe,
        } = placed;
        let id = item.id().to_string();
        if let Some(recipe) = recipe.clone() {
            self.known.retain(|(known, _)| known != &id);
            self.known.push((id.clone(), recipe));
        }
        self.declared.retain(|d| d.item.id() != id);
        self.declared.push(DeclaredItem {
            bar,
            side,
            placement,
            item,
        });
    }

    /// `bar.add` for an item a door took out: remake it from the recipe it was added with, and
    /// declare it in the part the RPC named. An id no recipe was ever seen for is an error.
    fn declare_known(&mut self, id: &str, bar: BarId, side: BarSide) -> Result<(), String> {
        let Some((_, recipe)) = self.known.iter().find(|(known, _)| known == id) else {
            return Err(self.no_item(id));
        };
        let item = recipe();
        self.declared.retain(|d| d.item.id() != id);
        self.declared.push(DeclaredItem {
            bar,
            side,
            placement: BarPlacement::default(),
            item,
        });
        Ok(())
    }

    fn remove_by_id(&mut self, id: &str) {
        if !self.declared.iter().any(|d| d.item.id() == id) {
            crate::chrome::input::identity::warn_author(format!(
                "[heca] there is no bar item '{id}' to remove — the items are: {}",
                self.ids().join(", "),
            ));
            return;
        }
        self.declared.retain(|d| d.item.id() != id);
    }

    fn over(&self, id: &str) -> Option<&BarOverride> {
        self.overrides
            .iter()
            .find(|(known, _)| known == id)
            .map(|(_, over)| over)
    }

    fn upsert_override(&mut self, id: &str, change: impl FnOnce(&mut BarOverride)) {
        if let Some((_, over)) = self.overrides.iter_mut().find(|(known, _)| known == id) {
            change(over);
            return;
        }
        let mut over = BarOverride {
            hidden: false,
            bar: None,
            side: None,
            order: None,
            flex: None,
        };
        change(&mut over);
        self.overrides.push((id.to_string(), over));
    }

    /// **Where the item goes**: the RPC's bar/side, else the user's `location`/`side`, else the
    /// code's. `None` when it is hidden — the RPC hid it, or `location = "none"`.
    fn where_it_goes(
        &self,
        d: &DeclaredItem,
        over: Option<&BarOverride>,
    ) -> Option<(BarId, BarSide)> {
        if over.is_some_and(|over| over.hidden) {
            return None;
        }
        let entry = entry_for(&self.items, d.item.id());
        let bar = match over.and_then(|over| over.bar) {
            Some(bar) => bar,
            None => match entry.and_then(|e| e.location.as_deref()) {
                None => d.bar,
                Some("none") => return None,
                Some(name) => match name.parse::<BarId>() {
                    Ok(bar) => bar,
                    Err(()) => {
                        crate::chrome::input::identity::warn_author(format!(
                            "[heca] [[bar_items]] '{}': location \"{name}\" is not a bar — it goes \
                             to '{}'. The bars are 'bar.top' and 'bar.bottom', or \"none\" to hide it",
                            d.item.id(),
                            d.bar,
                        ));
                        d.bar
                    }
                },
            },
        };
        let side = match over.and_then(|over| over.side) {
            Some(side) => side,
            None => match entry.and_then(|e| e.side.as_deref()) {
                None => d.side,
                Some(name) => match name.parse::<BarSide>() {
                    Ok(side) => side,
                    Err(()) => {
                        crate::chrome::input::identity::warn_author(format!(
                            "[heca] [[bar_items]] '{}': side \"{name}\" is not a part — it stays in \
                             '{}'. The parts are 'start', 'center' and 'end'",
                            d.item.id(),
                            d.side,
                        ));
                        d.side
                    }
                },
            },
        };
        Some((bar, side))
    }

    /// **The placement it takes**: the RPC's, then the user's, then the code's, then the item's own.
    fn placement_of(&self, d: &DeclaredItem, over: Option<&BarOverride>) -> BarPlacement {
        let entry = entry_for(&self.items, d.item.id());
        let order = over
            .and_then(|over| over.order)
            .or_else(|| entry.and_then(|e| e.order.map(Order::from)))
            .or(d.placement.order)
            .or_else(|| d.item.order());
        let flex = over
            .and_then(|over| over.flex)
            .or_else(|| entry.and_then(|e| e.flex))
            .or(d.placement.flex)
            .or_else(|| d.item.flex());
        BarPlacement { order, flex }
    }

    fn report_unknown_entries(&self) {
        for entry in &self.items {
            if !self.declared.iter().any(|d| d.item.id() == entry.id) {
                crate::chrome::input::identity::warn_author(format!(
                    "[heca] [[bar_items]] '{}': there is no bar item with that id — the items are: {}",
                    entry.id,
                    self.ids().join(", "),
                ));
            }
        }
    }
}
