//! **A bar** — one line across the window, holding the items its host says it holds.
//!
//! A `Surface` row for the fill, holding a `Grid` of three tracks, `1fr auto 1fr`: the middle
//! track is as wide as its items, and the two outer ones share what is left, so the middle part is
//! centred in the whole bar whatever the sides hold. Each track holds a `Flex` row, one per part
//! (`start`, `center`, `end`), which lays its items out in shown order and justifies them to its
//! side.
//!
//! The shell owns what an item does not: the part it sits in, the row's height, its padding (a
//! theme step above and below, two at the sides) and the alignment. It never learns what an item is — it asks the host who is in each part, builds
//! them with the one context a dock is built with, and places each with the `order` and `flex` the
//! host resolved for it.

use crate::chrome::bars::{build_item, place};
use crate::chrome::*;
use crate::providers::ChromeCtx;
use heca_grid_ui::style::Spacing;
use heca_grid_ui::widgets::{Grid, Separator};

/// **What a bar is built from** — the bar, who holds it, the context items are built with, its box
/// and its fill.
pub(super) struct BarShell<'a> {
    pub(super) bar: BarId,
    pub(super) host: &'a BarHost,
    pub(super) ctx: &'a ChromeCtx<'a>,
    pub(super) width: f32,
    pub(super) height: f32,
    /// The bar's own colour, from the theme and the user's appearance settings — one derivation
    /// (`chrome_bar_color`), the same way a sidebar's is.
    pub(super) fill: Color,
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
                .gap(Spacing::Sm)
                .align("center")
                .justify(side.as_str())
                .child(items)
        });
        let content = Surface::row()
            .grow(1.0)
            .align("center")
            // **The bar's own air, so an item sets none of it**: one theme step above and below
            // and two at the sides. An item is laid in as it is and sits the same distance from
            // the top as from the bottom, whatever it is.
            .padding_y(Spacing::Xs)
            .padding_x(Spacing::Sm)
            .child(
                Grid::new()
                    .template_column("1fr auto 1fr")
                    .align("center")
                    .grow(1.0)
                    .child(parts),
            );
        let bar = Surface::column()
            .width(self.width)
            .height(self.height)
            .background(self.fill)
            // A bar is as tall as its height says: nothing squeezes it.
            .shrink(0.0);
        // The bottom bar has a thin line along its top edge, in the theme's rule colour, so where it
        // begins can be seen.
        match self.bar {
            BarId::Bottom => bar.child(Separator::horizontal()).child(content),
            BarId::Top => bar.child(content),
        }
    }
}
