//! The dialog's runtime: the `Component` impl, and the panel it composes.
//!
//! The keyboard and the pointer are the composed [`Overlay`](crate::widgets::Overlay)'s: Tab and the
//! arrows across the buttons (`item_keys`), Esc (`on_dismiss`), a press outside
//! (`on_outside_click`), the panel never wider or taller than the window. The panel adds the one
//! thing only a dialog knows: Enter, when nothing focused took it, presses the primary action.

use super::*;
use crate::component::Component;
use heca_core::layout::Point;
use heca_reactive::SignalGet;

impl Dialog {
    fn is_open(&self) -> bool {
        self.base.open.get_untracked()
    }
}

impl Component for Dialog {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn authored_style(&self) -> &crate::style::Style {
        &self.authored_style
    }
    fn authored_style_mut(&mut self) -> &mut crate::style::Style {
        &mut self.authored_style
    }

    /// **Its arrival and exit are its overlay's** — a host asking whether it is still leaving (to
    /// keep its layer drawn) is answered by the overlay that is.
    fn wraps_surface(&self) -> bool {
        true
    }

    /// Hand the caller's panel style to the panel before it lays itself out.
    fn remeasure(&mut self) {
        self.share_panel_style();
    }

    /// Focusable only while open, so the host's overlay scan routes input here.
    fn focusable(&self) -> bool {
        self.is_open()
    }

    fn overlay_active(&self) -> bool {
        self.is_open()
    }

    /// An open dialog is **modal**: its scrim covers the whole viewport, so every point is occluded
    /// — a host must not synthesize a page-level action anywhere while it is open.
    fn overlay_occludes(&self, _pos: Point) -> bool {
        self.is_open()
    }
}

#[cfg(test)]
use crate::component::{Event, GridKey, Handled, WidgetIntent};
#[cfg(test)]
use heca_core::layout::{Rectangle, Size};

#[cfg(test)]
impl Dialog {
    /// The panel's laid-out bounds, for the tests (a zero rect before the first layout).
    pub(super) fn panel_bounds(&self) -> Rectangle {
        crate::component::area(self, crate::widgets::overlay::PANEL_AREA)
            .map(|panel| panel.base().bounds)
            .unwrap_or_else(|| Rectangle::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)))
    }

    /// The panel's part in `name`'s area, for the tests.
    pub(super) fn part_mut(&mut self, name: &str) -> Option<&mut crate::WidgetModel> {
        crate::component::area_slot(&mut self.base, name)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tab_repro.rs"]
mod tab_repro;

#[cfg(test)]
#[path = "sizing_tests.rs"]
mod sizing_tests;
