use crate::chrome::*;
use heca_grid_ui::{builders::DragExt, style::Overflow, widgets::DockFrame};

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
    // With a share, the body fills what is left under the header and the column fills the dock's
    // slot; with none ("size me to my content") neither grows — a zero base size inside a
    // content-sized parent would collapse it to nothing.
    let column = Flex::column().child(header);
    WidgetModel::new(if parts > 0.0 {
        column
            .flex(1.0)
            .min_height(Length::ZERO)
            .child(body.flex(1.0).overflow_y(Overflow::Hidden))
    } else {
        column.child(body)
    })
}
