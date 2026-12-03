//! A mark of the open pick: an empty place with its letter, or an outline round a column.

use super::PickMark;
use heca_grid_ui::widgets::LandingSlot;
use heca_grid_ui::{IdentityExt, PresenceExt};

/// A mark of the open pick, built: an empty place with its letter, or an outline round a column. It
/// decorates — a press goes through to what is under it.
pub(super) fn pick_mark(mark: &PickMark, name: &str) -> heca_grid_ui::WidgetModel {
    let slot = match mark {
        PickMark::Gap { letter, .. } => LandingSlot::new().edge(true).label(letter.to_string()),
        PickMark::Row { letter, .. } => LandingSlot::new().edge(true).label(letter.to_string()),
        PickMark::Column(_) => LandingSlot::new().filled(true),
    };
    heca_grid_ui::WidgetModel::new(slot.pointer_transparent(true).key(name))
}
