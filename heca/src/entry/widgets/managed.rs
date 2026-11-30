//! The description the server keeps for a pane whose content comes from a widget factory.

use heca_core::layout::PaneId;
use heca_view::{PropMap, WidgetId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) type ManagedWidgets = BTreeMap<PaneId, ManagedWidget>;

/// Enough data to realize the component in any window that attaches to the session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ManagedWidget {
    pub(crate) factory: WidgetId,
    #[serde(default, skip_serializing_if = "PropMap::is_empty")]
    pub(crate) args: PropMap,
}
