//! The menu panel composes the framed overlay and the selectable rows.
//! The presenter owns opening, selection and keyboard focus.

use super::{ContextMenu, ROWS};
use crate::builders::{LayoutExt, Parent, PlaceExt};
use crate::style::Fill;
use crate::widgets::{Flex, Overlay};
use heca_reactive::SignalGet;

const LAYER_AREA: &str = "menu-layer";

/// The menu's halo, as shares of the theme's glow — `widgets.context_menu.glow` and
/// `glow_strength`.
fn menu_glow() -> crate::widgets::PanelGlow {
    let m = &crate::layout::metrics().context_menu;
    crate::widgets::PanelGlow::new(m.glow, m.glow_strength)
}

impl ContextMenu {
    pub(super) fn panel(&self) -> Overlay {
        let selected = self.selected;
        let column = Flex::column()
            .padding(crate::style::Space::theme(crate::measure!(
                widgets.context_menu.padding
            )))
            .min_width(crate::Length::theme(crate::measure!(
                widgets.context_menu.min_width
            )))
            .max_width(crate::Length::theme(crate::measure!(
                widgets.context_menu.max_width
            )))
            .area(ROWS)
            .child(
                self.menu
                    .items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        let chosen = move || selected.get() == i;
                        crate::WidgetModel::new(item.build_row(chosen))
                    })
                    .collect::<Vec<_>>(),
            );
        Overlay::new()
            .blocking(false)
            .keyboard(false)
            .at_point_to(
                self.anchor,
                crate::style::Space::theme(crate::measure!(widgets.context_menu.anchor_inset)),
                self.centered,
            )
            .panel_edge(Fill::theme("accent").alpha("panel_border"))
            .panel_glow(menu_glow())
            .open(self.base.open)
            // The layer names its panel; the column inside keeps the menu's own name.
            .panel(Flex::column().child(column))
            .area(LAYER_AREA)
    }
}
