//! **The order a container's children are stacked in** — CSS's stacking rule: the children in the
//! flow first, then the positioned ones (placed at a rect of their own, out of the flow), each
//! group in the order the builders declared them.
//!
//! It is the one answer to "what is on top": painting walks it forward, and everything that asks
//! what is under the pointer — a click, a drop, a drag's source, the keyboard's holder, a context
//! menu — walks it backward, so what is drawn on top is always what is reached first.

use super::{Component, WidgetModel};

/// Placed at a rect of its own, out of the flow (CSS `position: absolute`) — or, with no box of its
/// own, standing for one such child (a component whose `render()` is a layer), which is out of the
/// flow with it. A place written on a widget with no box does nothing: only a box is placed.
pub fn is_positioned(child: &dyn Component) -> bool {
    let base = child.base();
    if base.is_contents() {
        base.wrapped().is_some_and(is_positioned)
    } else {
        base.style.layout.placement.is_some()
    }
}

/// Laid out by its container: not positioned and not hidden — what takes room from its siblings
/// and what a container's content reaches.
pub fn is_in_flow(child: &dyn Component) -> bool {
    !is_positioned(child) && !child.base().hidden_in_layout()
}

/// **`children` in stacking order, bottom first**, each with its index in the list. Reversed
/// (`.rev()`), the topmost comes first — the order every pointer walk uses.
pub fn stacking_order(
    children: &[WidgetModel],
) -> impl DoubleEndedIterator<Item = (usize, &WidgetModel)> {
    let flow = children
        .iter()
        .enumerate()
        .filter(|(_, child)| !is_positioned(child.as_ref()));
    let positioned = children
        .iter()
        .enumerate()
        .filter(|(_, child)| is_positioned(child.as_ref()));
    flow.chain(positioned)
}
