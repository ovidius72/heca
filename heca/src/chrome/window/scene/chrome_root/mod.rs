//! The window's frame: the two bars and, between them, the sidebars and the panes cell.

use crate::chrome::{BarId, Flex, Surface};
use heca_grid_ui::builders::{LayoutExt as _, Parent as _, PlaceExt as _};
use heca_grid_ui::widgets::Grid;

/// What the chrome frame is built from: the two bars, each sizing and hiding itself, and the space
/// between a sidebar and the panes. Its size is the window's, taken through the layout.
pub(in crate::chrome::window) struct ChromeFrame {
    /// The top bar — at least its least height, hidden when it is not shown.
    pub(in crate::chrome::window) top_bar: Surface,
    /// The bottom bar, on the same rule.
    pub(in crate::chrome::window) bottom_bar: Surface,
    /// The space between a sidebar and the panes — the middle row's one gap.
    pub(in crate::chrome::window) sidebar_gap: heca_grid_ui::style::Space,
}

/// The window frame's middle row: the sidebars and the panes cell between them.
const MIDDLE_AREA: &str = "middle";

/// **The window's frame, as one grid** (`auto 1fr auto`): a bar row at the top and one at the
/// bottom, each as tall as its bar — which is at least its least height — and the middle row
/// taking the rest. A hidden bar leaves its row empty, and an empty `auto` row takes no room. Each
/// part names its area, so a hidden one moves nothing else. The middle row holds the sidebars and,
/// between them, the **panes cell** — the box the panes are laid out in
/// ([`PANES_AREA`](super::super::PANES_AREA)). Nothing here works out a size: the grid does, in the same
/// pass that lays everything else out.
pub(super) fn chrome_root(frame: ChromeFrame, left_sidebar: Flex, right_sidebar: Flex) -> Grid {
    let top = BarId::Top.as_str();
    let bottom = BarId::Bottom.as_str();
    // The whole window, through the library: the window root fills the window, and this fills
    // the root.
    Grid::new()
        .template_column("1fr")
        .template_row("auto 1fr auto")
        .template_area([top, MIDDLE_AREA, bottom])
        .width(heca_grid_ui::Length::FULL)
        .height(heca_grid_ui::Length::FULL)
        .child(frame.top_bar)
        .child(
            // The sidebars at their own widths and the panes cell taking what is left, a gap
            // between each. The panes cell keeps its least width: in a window too narrow for
            // everyone the sidebars give it up, each in proportion to its width. The panes are
            // drawn by the workspace over this cell; the cell itself is empty.
            Flex::row()
                .area(MIDDLE_AREA)
                // syntax-ok: a measure, not a pixel count — the user's sidebar gap as the config
                // hands it out (a `Space`), the one place it is decided.
                .gap(frame.sidebar_gap)
                .child(left_sidebar)
                .child(
                    Flex::row()
                        .grow(1.0)
                        .min_width(heca_core::layout::scrolling::least_column_width())
                        .area(super::super::PANES_AREA),
                )
                .child(right_sidebar),
        )
        .child(frame.bottom_bar)
}
