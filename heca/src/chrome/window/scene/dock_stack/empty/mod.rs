use crate::chrome::{DOCK_DRAG_KIND, RegionId, WidgetModel};
use heca_grid_ui::{Flex, IdentityExt, LayoutExt, builders::DragExt};

/// Dropping in a vacant sidebar addresses the region itself, not another dock.
pub(super) fn target(region: RegionId) -> WidgetModel {
    WidgetModel::new(
        Flex::column()
            .grow(1.0)
            .key(region.as_str())
            .accepts([DOCK_DRAG_KIND]),
    )
}
