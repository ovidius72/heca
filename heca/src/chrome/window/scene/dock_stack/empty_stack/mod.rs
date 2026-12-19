use super::{RegionId, WidgetModel, empty, stack};

/// Even an unoccupied sidebar has a stack with a region drop target.
pub(in super::super) fn empty_stack(region: RegionId) -> WidgetModel {
    stack(empty::target(region))
}
