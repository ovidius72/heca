//! Shared test fixtures for the actions module.

use super::{ActionCategory, ActionMeta};
use heca_grid_ui::Glyph;

/// A name-keyed action's metadata, as a provider would declare it.
pub(super) fn dyn_meta(name: &str, policy: crate::app::interaction::ActionPolicy) -> ActionMeta {
    ActionMeta::new(name)
        .label("Restart Container")
        .description("Restart the selected Docker container.")
        .category(ActionCategory::System)
        .icon(Glyph::Trash)
        .policy(policy)
}
