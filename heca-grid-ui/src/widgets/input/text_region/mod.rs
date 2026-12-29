use super::content;
use crate::builders::{LayoutExt, Parent, PlaceExt};
use heca_reactive::SignalGet;

/// The input's scrolling part, found by name: it holds the text and moves it.
pub(super) const REGION_AREA: &str = "region";

/// **The scrolling part around the text** — one line that scrolls sideways, or a growing block that
/// scrolls down when `multiline` — with the view following its offsets.
pub(super) fn text_region(
    view: &std::rc::Rc<std::cell::RefCell<content::View>>,
) -> crate::WidgetModel {
    use crate::Overflow;
    let multiline = view.borrow().multiline;
    // One line scrolls across; a growing field scrolls down — the same part, following the field.
    let region = crate::ScrollRegion::new()
        .overflow_x(move || {
            if multiline.get() {
                Overflow::Clip
            } else {
                Overflow::Scroll
            }
        })
        .overflow_y(move || {
            if multiline.get() {
                Overflow::Scroll
            } else {
                Overflow::Clip
            }
        });
    // It takes the field's width and the room left in it, and grows down only as far as the field's
    // lines allow — a value the field works out at every layout and the region follows.
    let limit = view.clone();
    // The offsets are the field's, so the caret it keeps in view moves the region.
    let (offset_x, offset_y) = {
        let view = view.borrow();
        (view.offset_x, view.offset_y)
    };
    let region = region
        .scroll_offset_x(offset_x)
        .scroll_offset(offset_y)
        .padding_y("0")
        .grow(1.0)
        .width(crate::style::Length::FULL)
        .max_height(move || limit.borrow().region_max_height);
    crate::WidgetModel::new(
        region
            .child(content::Content::new(view.clone()))
            .area(REGION_AREA),
    )
}
