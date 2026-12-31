//! **CSS `display`** — how a widget lays out what it holds: a box, or none of its own.
//!
//! - [`contents`]: a widget with no box of its own (`Visibility`, `KeyHint`, `FocusScope`,
//!   `Tooltip`, `KeyHintGroup`, `Elapsed` by default, any widget that says so) is not in the layout — what it
//!   holds is laid out in its parent, and its rect is the area its children cover.
//! - [`given_a_box`]: `.display(Display::Flex)` gives such a widget a box, which holds its children
//!   as any box does.
//! - [`view_root`]: a `View` is its `render()`'s root — what is written where it is placed is laid
//!   on that root.

use heca_grid_ui::prelude::*;

mod contents;
mod given_a_box;
mod view_root;

/// **Where the box named `area` was laid out** — the one lookup every test reads its boxes with.
fn bounds_of(root: &dyn Component, area: &str) -> heca_grid_ui::Rectangle {
    heca_grid_ui::area(root, area)
        .unwrap_or_else(|| panic!("no box named `{area}`"))
        .base()
        .bounds
}

/// A row whose width the tests read: a short label, in area `row`.
fn item() -> Row {
    Row::new().child(Label::new("short")).area("row")
}
