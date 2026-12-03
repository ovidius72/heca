//! **A bar** — one line across the window, holding the items its host says it holds.
//!
//! A `Surface` row for the fill, holding a `Grid` of three tracks, `1fr auto 1fr`: the middle
//! track is as wide as its items, and the two outer ones share what is left, so the middle part is
//! centred in the whole bar whatever the sides hold. Each track holds a `Flex` row, one per part
//! (`start`, `center`, `end`), which lays its items out in shown order and justifies them to its
//! side.
//!
//! The shell owns what an item does not: the part it sits in, the row's height, its padding (a
//! theme step above and below, two at the sides), the alignment and the size every item takes
//! (`Small`: its text a share of the user's UI font, smaller than a pane's). It never learns what an item is — it asks the host who is in each part, builds
//! them with the one context a dock is built with, and places each with the `order` and `flex` the
//! host resolved for it.

use crate::chrome::bars::{build_item, place};
use crate::chrome::*;
use crate::providers::ChromeCtx;
use heca_grid_ui::builders::{PlaceExt as _, PresenceExt as _};
use heca_grid_ui::style::{Space, WidgetSize};
use heca_grid_ui::widgets::{Grid, Separator};

/// **What a bar is built from** — the bar, who holds it, the context items are built with, its
/// fill, the least height it takes and whether it is shown. Its width is the window grid's; its
/// height is at least `least` and as tall as its content past that.
pub(super) struct BarShell<'a> {
    pub(super) bar: BarId,
    pub(super) host: &'a BarHost,
    pub(super) ctx: &'a ChromeCtx<'a>,
    /// The bar's own colour, from the theme and the user's appearance settings — one derivation
    /// (`chrome_bar_color`), the same way a sidebar's is.
    pub(super) fill: Color,
    /// The least height it takes: the user's setting (`top_bar_height` / `bottom_bar_height`).
    pub(super) least: Space,
    /// Whether it is shown. A hidden bar is out of the window frame, and its row takes no room.
    pub(super) shown: bool,
}

impl BarShell<'_> {
    pub(super) fn build(self) -> Surface {
        let parts = BarSide::ALL.map(|side| {
            let items = self
                .host
                .items(self.bar, side)
                .into_iter()
                .map(|slot| place(build_item(slot.item, self.ctx), slot.placement))
                .collect::<Vec<_>>();
            Flex::row()
                .gap(Space::theme(heca_grid_ui::measure!(widgets.bar.gap)))
                .align("center")
                .justify(side.as_str())
                .child(items)
        });
        let content = Surface::row()
            .grow(1.0)
            .align("center")
            // **The bar's own air, so an item sets none of it** — the theme's `widgets.bar`. An
            // item is laid in as it is and sits the same distance from the top as from the bottom.
            .padding_y(Space::theme(heca_grid_ui::measure!(widgets.bar.padding_y)))
            .padding_x(Space::theme(heca_grid_ui::measure!(widgets.bar.padding_x)))
            // **The bar's size, so an item sets none**: every item, heca's or an extension's,
            // takes it unless it names its own.
            .size(WidgetSize::Small)
            .child(
                Grid::new()
                    .template_column("1fr auto 1fr")
                    .align("center")
                    .grow(1.0)
                    .child(parts),
            );
        // The bottom bar's thin line along its top edge, in the theme's rule colour, so where it
        // begins can be seen: laid over the content's top edge in the same cell, never a row of
        // its own, so a bar is as tall at the bottom as at the top.
        let cell = Grid::new()
            .template_area("bar")
            .grow(1.0)
            .child(content.area("bar"));
        let cell = match self.bar {
            BarId::Bottom => cell.child(Separator::horizontal().area("bar").align_self("start")),
            BarId::Top => cell,
        };
        Surface::column()
            .background(self.fill)
            // syntax-ok: a measure, not a pixel count — the user's least bar height as the config
            // hands it out (a `Space`), the one place it is decided.
            .min_height(self.least)
            .hidden(!self.shown)
            // Named after the bar, so a test or a tool can find it in the window.
            .area(self.bar.as_str())
            .child(cell)
    }
}
