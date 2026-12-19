//! **How roomy the panel is**, per `[settings] command_palette_size` — the palette's size
//! variants in one place. The widths are the theme's (`widgets.command_palette.width_sm/md/lg`);
//! everything else (padding, gaps, the row's air, where the panel sits) is the theme's and the
//! composed widgets', so there is no geometry here.

use super::WidgetSize;
use crate::style::Length;

/// The panel's width and how many rows it shows before it scrolls, per size. The width is the
/// theme's size step, resolved at the panel's font at every layout; the overlay caps the panel at
/// the viewport, so a small window is safe however wide this is.
pub(super) const fn panel_metrics(size: WidgetSize) -> (Length, usize) {
    match size {
        WidgetSize::Caption | WidgetSize::Small => (
            Length::theme(crate::measure!(widgets.command_palette.width_sm)),
            9,
        ),
        WidgetSize::Normal => (
            Length::theme(crate::measure!(widgets.command_palette.width_md)),
            12,
        ),
        WidgetSize::Large | WidgetSize::Header => (
            Length::theme(crate::measure!(widgets.command_palette.width_lg)),
            16,
        ),
    }
}
