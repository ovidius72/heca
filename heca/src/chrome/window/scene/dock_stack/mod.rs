//! Each sidebar keeps its stack. Rearranging the docks transfers their mounted focus scopes;
//! the drop places between them belong to the arrangement, not to the dock bodies.

use super::{ChromeHost, ChromeIntentEmitter, DragItemRegistry, RegionId, WidgetModel, dock_gap};
mod empty;
mod empty_stack;
pub(super) use empty_stack::empty_stack;
use heca_grid_ui::builders::{IntoChildren, LayoutExt, Parent, PlaceExt};
use heca_grid_ui::{Component, Flex, Length, order::Order, style::Space};
use std::collections::HashMap;

pub(super) type Seat = (Order, String, WidgetModel);
const SIDES: [RegionId; 2] = [RegionId::LeftSidebar, RegionId::RightSidebar];

const STACK_AREA: &str = "docks";

pub(super) fn stack(contents: impl IntoChildren) -> WidgetModel {
    WidgetModel::new(
        Flex::column()
            .area(STACK_AREA)
            .flex(1.0)
            .min_height(Length::ZERO)
            .child(contents),
    )
}

pub(super) fn children(
    host: &ChromeHost,
    region: RegionId,
    mut seats: Vec<Seat>,
    drag: &mut DragItemRegistry,
    emit: Option<&ChromeIntentEmitter>,
) -> impl IntoChildren {
    if seats.is_empty() {
        return vec![empty::target(region)];
    }
    seats.sort_by_key(|(order, _, _)| *order);
    let gap = host
        .layout(region)
        .gap
        .unwrap_or(Space::Step(heca_grid_ui::Spacing::S2));
    let mut previous = None;
    seats
        .into_iter()
        .flat_map(|(_, id, seat)| {
            let separator = previous
                .replace(id.clone())
                .map(|after: String| dock_gap(&after, &id, gap, drag, emit));
            separator.into_iter().chain(std::iter::once(seat))
        })
        .collect()
}

/// Only used for a placement change: membership and the inputs the dock factories read
/// are unchanged. Neither the old nor the new region owns the dock's lifetime.
pub(crate) fn rearrange_docks(
    root: &mut dyn Component,
    host: &ChromeHost,
    drag: &mut DragItemRegistry,
    emit: Option<&ChromeIntentEmitter>,
) {
    // Resolve only the frame's own parts: a provider can use the same area names inside a dock.
    let frame = root
        .base_mut()
        .children
        .iter_mut()
        .find(|child| child.base().key.as_deref() == Some(crate::chrome::CHROME_KEY))
        .expect("the retained chrome frame is seated");
    let middle = frame
        .base_mut()
        .nearest_part_mut(super::chrome_root::MIDDLE_AREA)
        .expect("the chrome frame has a middle row");
    let mut slots = middle
        .children
        .iter_mut()
        .filter_map(|side| {
            let region = SIDES
                .into_iter()
                .find(|r| side.base().grid_area.as_deref() == Some(r.as_str()))?;
            let stack = side
                .base_mut()
                .nearest_part_mut(STACK_AREA)
                .expect("each sidebar has a permanent dock stack, even when empty");
            Some((region, stack))
        })
        .collect::<Vec<_>>();
    assert_eq!(
        slots.len(),
        SIDES.len(),
        "both sidebar stacks are always seated"
    );
    let mut held = HashMap::new();
    for (_, stack) in &mut slots {
        for seat in std::mem::take(&mut stack.children) {
            if let Some(id) = seat.base().scope_key.clone() {
                held.insert(id, seat);
            }
        }
    }
    drag.clear_dock_gaps();
    for (region, stack) in slots {
        let seats = host
            .contributions(region)
            .iter()
            .filter_map(|mount| {
                let seat = held.remove(mount.id())?;
                Some((mount.shown_order(), mount.id().to_owned(), seat))
            })
            .collect();
        children(host, region, seats, drag, emit).attach(stack);
        stack.mark_needs_layout();
    }
    assert!(
        held.is_empty(),
        "a placement-only edit cannot remove a mounted dock"
    );
}
