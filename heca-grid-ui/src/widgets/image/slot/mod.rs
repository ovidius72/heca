//! The loading and error views of an [`Image`](super::Image), each shown while the picture is in
//! its state.

use super::ImageState;
use crate::builders::{LayoutExt as _, Parent as _};
use crate::widgets::{Flex, Visibility};
use heca_reactive::{Signal, SignalGet as _};

// Absolute slots do not change the picture's box; they remain real layout/event children.
pub(super) fn slot(
    view: impl crate::builders::IntoComponent,
    error: bool,
    state: Signal<ImageState>,
) -> crate::WidgetModel {
    // Shown while the picture is in this slot's state: a live value the slot follows itself.
    let slot = Visibility::new()
        .visible(move || {
            matches!(
                (error, state.get()),
                (false, ImageState::Loading) | (true, ImageState::Failed(_) | ImageState::Empty)
            )
        })
        .child(Flex::column().fill_parent().child(view.into_component()));
    crate::WidgetModel::new(slot)
}
