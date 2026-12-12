//! The left gutter of a [`MarkerGroup`](super::MarkerGroup): the grab surface that holds its bar.

use super::bar::MarkerBar;
use crate::builders::LayoutExt;
use crate::component::{Base, Component};
use crate::style::{Length, Space};
use heca_reactive::{Signal, SignalGet as _};

/// **The group's left gutter, as a child** — the grab surface, holding the bar.
///
/// A child of its own so the library hovers it like any widget; it is placed over the gutter the
/// group reserves (out of the flow), sized by that same space. A press on it bubbles to the group,
/// so a draggable group is dragged by its gutter. The bar inside it is laid out, not drawn to a
/// size: inset from the top and bottom by the theme's `bar_inset`, as wide as the theme's
/// `bar_width` — `bar_width_hover` while the gutter is hovered, the "grab here" affordance.
pub(super) struct MarkerGrip {
    base: Base,
}

impl MarkerGrip {
    /// A grip whose bar follows the group's `active` and `nav` values.
    pub(super) fn new(active: Signal<bool>, nav: Signal<bool>) -> Self {
        let base = Base::new();
        let hovered = base.pointer.hovered;
        let bar = MarkerBar::new(active, nav, hovered).width(move || match hovered.get() {
            true => Length::Theme(crate::measure!(widgets.marker_group.bar_width_hover)),
            false => Length::Theme(crate::measure!(widgets.marker_group.bar_width)),
        });
        Self {
            base: base.child(bar),
        }
        .padding_y(Space::Theme(crate::measure!(
            widgets.marker_group.bar_inset
        )))
    }
}

impl Component for MarkerGrip {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl LayoutExt for MarkerGrip {}
