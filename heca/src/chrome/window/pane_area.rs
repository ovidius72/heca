//! **The panes cell** — the box the panes are laid out in, as the window grid laid it out.
//!
//! The window is one grid: the bars' rows, and between them a row holding the sidebars and this
//! cell. The tiling engine is handed the cell's size and places every column and pane inside it;
//! the grid places nothing in it. Everything that asks where the panes are — the pointer, the
//! hints, the terminals' frames, the workspace — reads the one box here (through
//! `AppState::pane_area`), so none of them can disagree with what is drawn.

use heca_core::layout::types::Rectangle;
use heca_grid_ui::Component;

use super::window_root::CHROME_KEY;

/// The name the panes cell carries in the chrome.
pub(crate) const PANES_AREA: &str = "heca.panes";

/// **The panes cell's box in the laid-out window `root`** — `None` before the chrome was first laid
/// out.
pub(crate) fn panes_box_in(root: &dyn Component) -> Option<Rectangle> {
    chrome_part_in(root, PANES_AREA).map(|cell| cell.base().bounds)
}

/// **Whether `region`'s sidebar is on screen in the laid-out window `root`** — whether the layout
/// gave it some width. A hidden sidebar is laid out at none, and one squeezed to nothing by a
/// narrow window is there but cannot be seen: nothing is offered in either. The answer is the
/// layout's, never a setting's.
pub(crate) fn sidebar_on_screen_in(root: &dyn Component, region: crate::chrome::RegionId) -> bool {
    chrome_part_in(root, region.as_str())
        .is_some_and(|sidebar| sidebar.base().offset_box().size.w > 0.0)
}

/// The part of the window frame named `name`, in the laid-out window `root`.
fn chrome_part_in<'a>(root: &'a dyn Component, name: &str) -> Option<&'a dyn Component> {
    let chrome = root
        .base()
        .children
        .iter()
        .find(|c| c.base().key.as_deref() == Some(CHROME_KEY))?;
    heca_grid_ui::component::area(chrome.as_ref(), name)
}
