//! Resolve the identity a menu declarer published into its contribution target.

use heca_core::layout::PaneId;

use super::ContextTarget;
use crate::app_state::AppState;

/// The hyperlink is resolved here rather than by the pane, and that is the one thing this path
/// still owes to the terminal: whether the clicked cell holds a link is a question about the
/// terminal's own contents, and until the terminal is a component the only thing that can answer is
/// the host. A keyboard-opened menu passes no point and so never gets a link entry, which is right
/// — there is no cell under a keystroke.
pub(crate) fn target_from_subject(
    state: &AppState,
    subject: Option<&str>,
    at: Option<heca_core::layout::Point>,
) -> ContextTarget {
    let Some(pane_id) = subject.and_then(pane_id_from_key) else {
        return ContextTarget::Contribution;
    };
    let hyperlink = at.and_then(|p| {
        crate::chrome::panes::terminal::of_pane(state, pane_id)?.link_at((p.x as f32, p.y as f32))
    });
    ContextTarget::Pane { pane_id, hyperlink }
}

/// `pane:<id>` → the pane. The identity a pane publishes about itself; anything else is not a pane.
pub(super) fn pane_id_from_key(key: &str) -> Option<PaneId> {
    key.strip_prefix("pane:")?.parse().ok().map(PaneId)
}
