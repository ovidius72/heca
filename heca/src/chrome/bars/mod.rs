//! **The top and bottom bars — a place a bar item is put in, fetched by name.**
//!
//! A bar is one line across the window: heca's own items on it today, and any program built on heca
//! adds its own through the same door a plugin writes.
//!
//! ```ignore
//! bars("bar.top").start(|| SidebarToggle::left("sidebar_left"));
//! bars("bar.top").center(|| WorkspaceName::new("workspace_name"));
//! bars("bar.bottom").center(|| ColumnDots::new("column_dots"));
//! ```
//!
//! **An item is an interface, not a widget heca knows.** The bar asks each item for a name and for
//! its content, and lays them out; it never learns what the content *is*. An item is built with the
//! same [`ChromeCtx`](crate::providers::ChromeCtx) a dock gets, so it reads app state through the
//! store's signals and follows a change in place, never through `&AppState`.
//!
//! **A bar item is not a dock.** Docks go in a sidebar and carry a header, a grip, a fold and a
//! resize; a bar item is one line, sized to its content. They are different types with different
//! doors, so a dock cannot be put in a bar and an item cannot be put in a sidebar — a compile error,
//! for plugins too.
//!
//! **Where an item sits and how wide it is** is the item's own words (`order` / `flex`), overridden
//! first by whoever added it and then by the user's `[[bar_items]]` — the same three layers a dock
//! has. The bar shell itself owns the part, the row's height, padding and clipping; an item that
//! wrote its own height would stop the bar being a bar.
//!
//! **The three parts** are the bar's left, middle and right — `start`, `center`, `end`. A part lays
//! its items out in shown order; the middle is centred in the whole bar.
//!
//! See [`door`] for the calls, [`item`] for the trait, [`host`] for what applies them, and
//! [`builtin`] for heca's own items.

mod builtin;
mod door;
mod host;
mod item;
mod laid_out;

pub use door::{BarHandle, IntoBarItems, PlaceBarItem, PlacedBarItem, bars};
pub use host::{BarEdit, BarHost};
pub use item::{BarId, BarItem, BarPlacement, BarSide};
pub use laid_out::BarsLaidOut;

pub(crate) use builtin::register_defaults;
pub(crate) use door::build_item;

use crate::chrome::WidgetModel;
use heca_grid_ui::builders::LayoutExt as _;

/// **Place a built item** — the one helper both the bar shell and its tests go through, so an item's
/// `order` and `flex` are said in exactly one place.
///
/// It says what the placement says and nothing else: an item that was given no `order` or `flex`
/// keeps the ones it built itself with.
pub(crate) fn place(body: WidgetModel, placement: BarPlacement) -> WidgetModel {
    let body = match placement.flex {
        Some(parts) => body.flex(parts),
        None => body,
    };
    match placement.order {
        Some(order) => body.order(order),
        None => body,
    }
}
