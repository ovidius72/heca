//! The terminal's content laid out: its header, when it has one, over its body.

use super::{BODY_AREA, CONTENT_AREA, HEADER_AREA};
use heca_grid_ui::widgets::Grid;
use heca_grid_ui::{LayoutExt, Parent, PlaceExt, PresenceExt};

/// The header, when there is one, over the body — each in its named area of one grid.
pub(crate) fn layout(
    header: Option<heca_grid_ui::WidgetModel>,
    body: impl heca_grid_ui::builders::IntoChildren,
) -> Grid {
    let grid = Grid::new()
        .area(CONTENT_AREA)
        .keyboard_to(BODY_AREA)
        .width(heca_grid_ui::Length::FULL)
        .height(heca_grid_ui::Length::FULL);
    let body = heca_grid_ui::widgets::Flex::column()
        .area(BODY_AREA)
        .width(heca_grid_ui::Length::FULL)
        .height(heca_grid_ui::Length::FULL)
        .child(body);
    match header {
        Some(header) => grid
            .template_row("auto 1fr")
            .template_area([HEADER_AREA, BODY_AREA])
            .child(header.area(HEADER_AREA))
            .child(body),
        None => grid
            .template_row("1fr")
            .template_area([BODY_AREA])
            .child(body),
    }
}
