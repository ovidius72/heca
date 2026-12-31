use crate::chrome::*;
use heca_grid_ui::{
    builders::{DragExt, PlaceExt},
    style::Overflow,
    widgets::DockFrame,
};

/// **A dock's header**: the grip it is dragged by, its name, and the fold at the end —
/// then the body, hidden while folded. A `Row` (the row a dock's
/// cursor can stand on) holding the small widgets, at the region's normal size; the rows inside a
/// dock are smaller.
pub(super) fn with_header(
    body: WidgetModel,
    id: &str,
    title: &str,
    folded: bool,
    parts: f32,
) -> WidgetModel {
    // With a share, the body fills what is left under the header; with none ("size me to my
    // content") it does not grow — a zero base size inside a content-sized parent would collapse it
    // to nothing. Said on the body itself: the `Visibility` round it has no box of its own.
    let body = if parts > 0.0 {
        body.flex(1.0).overflow_y(Overflow::Hidden)
    } else {
        body
    };
    // A folded dock is its header alone: the body is not shown.
    let body = heca_grid_ui::widgets::Visibility::new()
        .visible(!folded)
        .child(body);
    let fold = Intent::new("chrome.container.toggle_collapsed")
        .arg("container_id", PropValue::Text(id.to_string()));
    let caret = match folded {
        true => heca_grid_ui::Glyph::CaretRight,
        false => heca_grid_ui::Glyph::CaretDown,
    };
    // A `Row` so the dock's cursor can stand on it (it lights by its key, like any row), holding
    // the parts: the grip, the name, the caret.
    let header = heca_grid_ui::widgets::Row::new()
        // The theme's surface behind it — a shade apart from the dock's rows (their titles have
        // none, its pane cards the `Tinted` veil), so the dock reads as the thing that holds them.
        .variant(heca_grid_ui::widgets::RowVariant::Filled)
        .key(crate::chrome::dock_header_key(id))
        .on_press(fold)
        // The parts straight in the row, so its own air is the only air: grip, name, caret.
        .align("center")
        .gap(heca_grid_ui::style::Spacing::S2)
        .child(Label::new(DockFrame::GRIP).drag_handle())
        .child(Label::new(title).grow(1.0))
        .child(Icon::new(caret));
    // The dock's slot in its region: `parts` of it, and never held open by what it holds.
    WidgetModel::new(
        Flex::column()
            .area(DOCK_BOX)
            .flex(parts)
            .min_height(Length::ZERO)
            .child(header)
            .child(body),
    )
}

/// The name of the column [`with_header`] builds: the dock's box, which takes its share.
const DOCK_BOX: &str = "dock";

/// **A seated dock's box** — the column [`with_header`] builds, by its name, inside the seat found
/// by the dock's id: the wrappers round it have no box of their own (`display: contents`). What a
/// resize reads the dock's height from.
pub(crate) fn dock_box<'a>(
    tree: &'a dyn heca_grid_ui::Component,
    id: &str,
) -> Option<&'a dyn heca_grid_ui::Component> {
    heca_grid_ui::area(heca_grid_ui::node_with_key(tree, id)?, DOCK_BOX)
}

/// **Where a seated dock's share is written** — its [box](dock_box), in place.
pub(crate) fn dock_box_mut<'a>(
    tree: &'a mut dyn heca_grid_ui::Component,
    id: &str,
) -> Option<&'a mut dyn heca_grid_ui::Component> {
    let seat = heca_grid_ui::node_with_key_mut(tree, id)?;
    heca_grid_ui::area_slot(seat.base_mut(), DOCK_BOX).map(|dock| dock.as_mut())
}
