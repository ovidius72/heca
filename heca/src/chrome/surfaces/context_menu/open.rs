//! Convert a declarer's identity and input source into its contribution target.

use heca_core::layout::{PaneId, Point};
use heca_grid_ui::widgets::MenuAnchor;

use super::ContextTarget;

/// A keyboard anchor identifies the pane, but only a pointer identifies a terminal cell.
pub(crate) fn target_from_subject(
    subject: Option<&str>,
    anchor: MenuAnchor,
    link_at: impl FnOnce(PaneId, Point) -> Option<String>,
) -> ContextTarget {
    let Some(pane_id) = subject.and_then(crate::chrome::pane_id_of_key) else {
        return ContextTarget::Contribution;
    };
    let hyperlink = match anchor {
        MenuAnchor::At(point) => link_at(pane_id, point),
        MenuAnchor::Center(_) | MenuAnchor::Under(_) => None,
    };
    ContextTarget::Pane { pane_id, hyperlink }
}
