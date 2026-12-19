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
pub(super) const MIDDLE_AREA: &str = "middle";

use heca_grid_ui::component::{Component, Mounted, ParentView, View};

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ChromeRoot {}

impl ParentView for ChromeRoot {}

impl View for ChromeRoot {
    fn render(&self) -> impl Component {
        Grid::new()
            .template_column("1fr")
            .template_row("auto 1fr auto")
            .template_area([BarId::Top.as_str(), MIDDLE_AREA, BarId::Bottom.as_str()])
            .width(heca_grid_ui::Length::FULL)
            .height(heca_grid_ui::Length::FULL)
    }
}

impl ChromeRoot {
    /// The bars and docks come from the host. Their widgets remain ordinary children.
    pub(super) fn frame(
        frame: ChromeFrame,
        left_sidebar: Flex,
        right_sidebar: Flex,
    ) -> Mounted<ChromeRoot> {
        ChromeRoot::new()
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
}
