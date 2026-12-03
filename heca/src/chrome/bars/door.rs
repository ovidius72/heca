//! **`bars("top")` — a bar is a place, reached by name, that holds items.**
//!
//! ```ignore
//! bars("top").start(|| SidebarToggle::left("sidebar_left"));
//! bars("top").start(|| WindowTitle::new("window_title"));
//! bars("top").center(|| WorkspaceName::new("workspace_name"));
//! bars("bottom").start(|| StatusLine::new("status"));
//! bars("bottom").center(|| ColumnDots::new("column_dots"));
//! bars("bottom").end(|| Version::new("version"));
//! bars("bottom").remove("status");            // by id, wherever it is
//! bars("bottom").retain(|id| id != "clock");
//! ```
//!
//! That is the whole surface, and it is the line a plugin author writes: no host object, no
//! crate-private type, no registry id. A bar is not a widget you build — it **already exists** in
//! the window, it is **shared** (heca adds its own items, every program built on heca adds its own,
//! the user's `[[bar_items]]` moves them), so it is fetched by name and changed with operations,
//! exactly like [`regions(..)`](fn@crate::chrome::regions) for docks.
//!
//! **A bar item is not a dock.** The two are different types with different doors, so a dock
//! cannot be put in a bar and an item cannot be put in a sidebar — a compile error, for plugins too.
//!
//! **How it works.**
//! 1. A call (`start`, `center`, `end`, `remove`, `retain`) is queued — at once, from anywhere on
//!    the window's thread, before `heca::run` or while the app runs.
//! 2. The window's [`BarHost`](crate::chrome::BarHost) applies the queue as the window starts and
//!    then on every frame, in the order the calls were made.
//! 3. Where each item goes, in what order and how much room it takes is the user's `[[bar_items]]`
//!    first; the part named in the call, and the item's own `.order(..)` / `.flex(..)`, count where
//!    the user said nothing.
//! 4. An item handed over as a recipe (`|| Clock::new("clock")`) can be made again by the host.
//!
//! **What each piece owns:**
//!
//! | who | says |
//! |---|---|
//! | the bar | which items it holds, in what order they were added |
//! | each item | its width (its content, or `.width(..)`), its share `.flex(n)`, its `.order(..)` |
//! | whoever adds it | share and place, when adding: `.start(Clock::new("c").flex(0.0))`; it wins |
//!
//! **The bar never sizes an item**: one with no `flex` is as wide as its content, and `flex` only
//! shares out what the part has left once every item took its own width.
//!
//! No method takes an index: an item inserted by a plugin would shift everyone after it with
//! nothing failing. The ends are stable, and an item that needs a particular place says so with
//! `.order`.

use crate::chrome::WidgetModel;
use crate::providers::ChromeCtx;
use heca_grid_ui::order::Order;

use super::item::{BarId, BarItem, BarPlacement, BarSide};

/// **The bar called `name`** — see the module docs.
///
/// Never fails: an unknown name gives a handle whose every call reports the name and the ones that
/// exist, and does nothing else.
///
/// A program built on heca adds an item the same way heca adds its own:
///
/// ```
/// use heca::{BarItem, ChromeCtx, bars};
/// use heca_grid_ui::{WidgetModel, widgets::Label};
///
/// struct Clock;
///
/// impl BarItem for Clock {
///     fn id(&self) -> &str {
///         "clock"
///     }
///     fn build(&self, _cx: &ChromeCtx<'_>) -> WidgetModel {
///         Label::new("12:00").into()
///     }
/// }
///
/// bars("bar.top").end(|| Clock);
/// ```
///
/// **A dock is not a bar item**, so it cannot be put in a bar — a compile error:
///
/// ```compile_fail
/// use heca::{Provider, bars};
///
/// fn put_in_a_bar(dock: impl Provider + 'static) {
///     bars("bar.top").end(dock);
/// }
/// ```
pub fn bars(name: &str) -> BarHandle {
    BarHandle {
        bar: name.parse().ok(),
        name: name.to_string(),
    }
}

/// A bar, fetched by name. Every call returns the handle, so calls chain.
pub struct BarHandle {
    bar: Option<BarId>,
    name: String,
}

impl BarHandle {
    /// **Add at the start of the bar** — one item or several, in the order given.
    pub fn start<M>(self, items: impl IntoBarItems<M>) -> Self {
        self.put(BarSide::Start, items)
    }

    /// **Add in the middle**, centred in the whole bar.
    pub fn center<M>(self, items: impl IntoBarItems<M>) -> Self {
        self.put(BarSide::Center, items)
    }

    /// **Add at the end of the bar** — one item or several, in the order given.
    pub fn end<M>(self, items: impl IntoBarItems<M>) -> Self {
        self.put(BarSide::End, items)
    }

    /// **Take out the item whose id is `id`**, wherever it is. An id no item has is said out loud.
    ///
    /// Removing a built-in is allowed — that is the point — so nothing in the app may assume a
    /// particular item is there.
    pub fn remove(self, id: &str) -> Self {
        self.queue(vec![BarOp::Remove(id.to_string())])
    }

    /// **Keep only the items `keep` says yes to**, by id.
    pub fn retain(self, keep: impl Fn(&str) -> bool + 'static) -> Self {
        let Some(bar) = self.bar else {
            return self.unknown();
        };
        self.queue(vec![BarOp::Retain {
            bar,
            keep: Box::new(keep),
        }])
    }

    fn put<M>(self, side: BarSide, items: impl IntoBarItems<M>) -> Self {
        let Some(bar) = self.bar else {
            return self.unknown();
        };
        let ops = items
            .into_bar_items()
            .into_iter()
            .map(|placed| BarOp::Place { bar, side, placed })
            .collect();
        self.queue(ops)
    }

    fn unknown(self) -> Self {
        crate::chrome::input::identity::warn_author(format!(
            "[heca] there is no bar called '{}' — the bars are 'bar.top' and 'bar.bottom'. \
             Nothing was changed.",
            self.name,
        ));
        self
    }

    fn queue(self, ops: Vec<BarOp>) -> Self {
        if self.bar.is_none() {
            return self.unknown();
        }
        QUEUE.with(|q| q.borrow_mut().extend(ops));
        self
    }
}

/// One queued change to a bar, applied in the order it was made.
pub(crate) enum BarOp {
    Place {
        bar: BarId,
        side: BarSide,
        placed: PlacedBarItem,
    },
    Remove(String),
    Retain {
        bar: BarId,
        keep: Box<dyn Fn(&str) -> bool>,
    },
}

thread_local! {
    /// Changes made and not yet applied by the host.
    static QUEUE: std::cell::RefCell<Vec<BarOp>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Take every queued change, in the order made. The host calls this; nothing else should.
pub(crate) fn take_pending() -> Vec<BarOp> {
    QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

/// **How to make a bar item again** — what `.start(|| Clock::new("clock"))` hands over.
pub(crate) type BarRecipe = std::rc::Rc<dyn Fn() -> Box<dyn BarItem>>;

/// **A bar item on its way into a bar**, carrying what its placer said about it.
pub struct PlacedBarItem {
    pub(crate) item: Box<dyn BarItem>,
    pub(crate) placement: BarPlacement,
    /// How to make the item again, when it was handed over as a recipe.
    pub(crate) recipe: Option<BarRecipe>,
}

impl PlacedBarItem {
    /// CSS `order` — see [`PlaceBarItem::order`].
    pub fn order(mut self, order: impl Into<Order>) -> Self {
        self.placement.order = Some(order.into());
        self
    }

    /// CSS `flex: <n>` — see [`PlaceBarItem::flex`].
    pub fn flex(mut self, parts: f32) -> Self {
        self.placement.flex = Some(parts);
        self
    }
}

impl From<Box<dyn BarItem>> for PlacedBarItem {
    fn from(item: Box<dyn BarItem>) -> Self {
        PlacedBarItem {
            item,
            placement: BarPlacement::default(),
            recipe: None,
        }
    }
}

/// **`.flex` and `.order` on any bar item you add** — built once here, for every item type there is
/// or will be.
pub trait PlaceBarItem: Sized {
    /// Box it with nothing said yet — what the two builders start from.
    fn into_placed(self) -> PlacedBarItem;

    /// **CSS `order` — where it sits among its part's items.** Lower first, ties as added; a list
    /// (`[0, 5]`) lands between two items at `0` and `1`.
    fn order(self, order: impl Into<Order>) -> PlacedBarItem {
        self.into_placed().order(order)
    }

    /// **CSS `flex: <n>` — `n` parts of its part's remaining width.** `0.0` is as wide as its
    /// content.
    fn flex(self, parts: f32) -> PlacedBarItem {
        self.into_placed().flex(parts)
    }
}

impl<I: BarItem + 'static> PlaceBarItem for I {
    fn into_placed(self) -> PlacedBarItem {
        PlacedBarItem::from(Box::new(self) as Box<dyn BarItem>)
    }
}

impl PlaceBarItem for Box<dyn BarItem> {
    fn into_placed(self) -> PlacedBarItem {
        PlacedBarItem::from(self)
    }
}

/// **One bar item or several** — what [`BarHandle::start`] and friends take: an item, an item with
/// `.flex` / `.order` said about it, a recipe that makes an item (`|| Clock::new("clock")`), or a
/// list of any of them.
///
/// `M` only tells an item from a recipe (`AsItem` / `AsRecipe`); nobody writes it.
pub trait IntoBarItems<M> {
    /// The items, each with what its placer said.
    fn into_bar_items(self) -> Vec<PlacedBarItem>;
}

/// [`IntoBarItems`]'s mark for an item handed over as itself.
pub struct AsItem;
/// [`IntoBarItems`]'s mark for an item handed over as the recipe that makes it.
pub struct AsRecipe;
/// [`IntoBarItems`]'s mark for a recipe that also says the item's `.flex` / `.order`.
pub struct AsPlacedRecipe;

impl<F> IntoBarItems<AsPlacedRecipe> for F
where
    F: Fn() -> PlacedBarItem + 'static,
{
    fn into_bar_items(self) -> Vec<PlacedBarItem> {
        let first = self();
        let recipe: BarRecipe = std::rc::Rc::new(move || self().item);
        vec![PlacedBarItem {
            recipe: Some(recipe),
            ..first
        }]
    }
}

impl<F, I> IntoBarItems<AsRecipe> for F
where
    F: Fn() -> I + 'static,
    I: BarItem + 'static,
{
    fn into_bar_items(self) -> Vec<PlacedBarItem> {
        let recipe: BarRecipe = std::rc::Rc::new(move || Box::new(self()) as Box<dyn BarItem>);
        let mut placed = PlacedBarItem::from(recipe());
        placed.recipe = Some(recipe);
        vec![placed]
    }
}

impl<I: BarItem + 'static> IntoBarItems<AsItem> for I {
    fn into_bar_items(self) -> Vec<PlacedBarItem> {
        vec![self.into_placed()]
    }
}

impl IntoBarItems<AsItem> for Box<dyn BarItem> {
    fn into_bar_items(self) -> Vec<PlacedBarItem> {
        vec![self.into_placed()]
    }
}

impl IntoBarItems<AsItem> for PlacedBarItem {
    fn into_bar_items(self) -> Vec<PlacedBarItem> {
        vec![self]
    }
}

impl<M, D: IntoBarItems<M>> IntoBarItems<M> for Vec<D> {
    fn into_bar_items(self) -> Vec<PlacedBarItem> {
        self.into_iter()
            .flat_map(IntoBarItems::into_bar_items)
            .collect()
    }
}

impl<M, D: IntoBarItems<M>, const N: usize> IntoBarItems<M> for [D; N] {
    fn into_bar_items(self) -> Vec<PlacedBarItem> {
        self.into_iter()
            .flat_map(IntoBarItems::into_bar_items)
            .collect()
    }
}

/// **Build one item** — the one place a [`BarItem`] becomes a widget, so the shell and a test take
/// the identical path.
pub(crate) fn build_item(item: &dyn BarItem, cx: &ChromeCtx<'_>) -> WidgetModel {
    item.build(cx)
}
