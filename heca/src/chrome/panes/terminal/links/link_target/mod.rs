use super::super::input::Grid as CellGrid;
use super::LINK_SCOPE;
#[cfg(test)]
use super::PROJECTED;
use heca_core::backend::HyperlinkSpan;
use heca_grid_ui::builders::{HintExt, LayoutExt, Parent, PlaceExt};
use heca_grid_ui::style::{Length, Track};
use heca_grid_ui::widgets::{Flex, Grid, HintPlacement};
use heca_reactive::{Memo, SignalGet, SignalWith, create_memo};

pub(super) fn target(span: &HyperlinkSpan, cell: Memo<(f32, f32)>) -> Grid {
    let columns = span.end_col.saturating_sub(span.start_col).max(1);
    let right = span.start_col.saturating_add(columns);
    let bottom = span.row.saturating_add(1);
    let extent = create_memo(move |_| {
        #[cfg(test)]
        PROJECTED.update(|n| n + 1);
        CellGrid::extent(cell.get(), right, bottom)
    });

    // Two tracks per axis: cells before the link and cells in the link. No layout nodes are
    // allocated for the intervening terminal text, even for a link on the last row.
    Grid::new()
        .area("cells")
        .align_self("start")
        .justify_self("start")
        .width(move || extent.with(|s| Length::from(s.w)))
        .height(move || extent.with(|s| Length::from(s.h)))
        .template_column([Track::Fr(span.start_col as f32), Track::Fr(columns as f32)])
        .template_row([Track::Fr(span.row as f32), Track::Fr(1.)])
        .template_area([". .", ". link"])
        .child(
            Flex::row()
                .area("link")
                .hint_scope([LINK_SCOPE])
                .hint_placement(HintPlacement::TopLeftCorner)
                .hint_outside(true)
                .on_hint(heca_view::Intent::new("open_link").arg("url", span.uri.clone().into())),
        )
}
