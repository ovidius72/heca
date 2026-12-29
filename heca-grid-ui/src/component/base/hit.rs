//! Input geometry is read from the current layout, including before the first paint.

use super::{Base, Component, Point, Rectangle, Signal, Size};
use crate::component::PaintTransform;
use crate::component::edge::{EdgeTarget, Orientation};
use crate::style::{Space, SpaceExt as _, Spacing};
use heca_reactive::SignalGet as _;

pub(super) enum Region {
    Edge {
        target: Option<EdgeTarget>,
        reach: Space,
    },
    Panel {
        area: &'static str,
        blocking: bool,
    },
    /// A floating panel that yields to a fresh trigger, even at its current position.
    Reanchorable {
        area: &'static str,
    },
    /// The trigger remains reachable when the panel closes.
    Dropdown {
        area: &'static str,
        open: Signal<bool>,
    },
    /// Disjoint surfaces share a container, leaving the space between them free.
    Children {
        area: &'static str,
    },
}

impl Base {
    /// Axis/line and reach are independent. Changing one keeps the other's declaration.
    pub(crate) fn edge_input(&mut self, target: Option<EdgeTarget>, default: Spacing) {
        if let Some(Region::Edge {
            target: current, ..
        }) = self.hit.as_deref_mut()
        {
            *current = target;
        } else if target.is_some() {
            self.hit = Some(Box::new(Region::Edge {
                target,
                reach: default.into(),
            }));
        }
    }

    pub(crate) fn edge_reach(&mut self, reach: Space) {
        if let Some(Region::Edge { reach: current, .. }) = self.hit.as_deref_mut() {
            *current = reach;
        } else {
            self.hit = Some(Box::new(Region::Edge {
                target: None,
                reach,
            }));
        }
    }

    pub(crate) fn resize_axis(&self) -> Option<Orientation> {
        match self.hit.as_deref() {
            Some(Region::Edge {
                target: Some(EdgeTarget::Sides(axis)),
                ..
            }) => Some(*axis),
            _ => None,
        }
    }

    pub(crate) fn panel_input(&mut self, area: &'static str, blocking: bool) {
        self.hit = Some(Box::new(Region::Panel { area, blocking }));
    }

    pub(crate) fn reanchorable_panel(&mut self, area: &'static str) {
        self.hit = Some(Box::new(Region::Reanchorable { area }));
    }

    pub(crate) fn dropdown_input(&mut self, area: &'static str, open: Signal<bool>) {
        self.hit = Some(Box::new(Region::Dropdown { area, open }));
    }

    pub(crate) fn children_input(&mut self, area: &'static str) {
        self.hit = Some(Box::new(Region::Children { area }));
    }

    /// The same declaration controls both the scrim and outside presses.
    pub(crate) fn has_scrim(&self) -> bool {
        matches!(
            self.hit.as_deref(),
            Some(Region::Panel { blocking: true, .. })
        )
    }

    pub(crate) fn input_panel(&self) -> Option<&dyn Component> {
        match self.hit.as_deref() {
            Some(Region::Panel { area, .. }) => self.child_area(area).map(AsRef::as_ref),
            Some(
                Region::Reanchorable { area }
                | Region::Dropdown { area, .. }
                | Region::Children { area },
            ) => self.part(area),
            Some(Region::Edge { .. }) | None => None,
        }
    }

    pub(crate) fn input_children(&self) -> &[crate::WidgetModel] {
        self.input_panel()
            .map_or(&[], |part| part.base().children.as_slice())
    }

    fn child_regions(&self) -> impl Iterator<Item = Rectangle> {
        self.input_children()
            .iter()
            .filter(|child| {
                child.is_shown()
                    && child
                        .presence()
                        .is_none_or(|p| p.is_open() || p.is_leaving())
            })
            .map(|child| {
                let base = child.base();
                PaintTransform::IDENTITY
                    .nested(base.presence.frame(), child.animation_origin())
                    .rect(base.bounds)
            })
    }

    pub(crate) fn panel_bounds(&self) -> Rectangle {
        self.input_panel().map_or_else(
            || Rectangle::from_size(Size::default()),
            |child| child.base().bounds,
        )
    }

    pub(in crate::component) fn layer_active(&self) -> bool {
        match self.hit.as_deref() {
            Some(Region::Panel { .. } | Region::Reanchorable { .. }) => self.open.get_untracked(),
            Some(Region::Dropdown { open, .. }) => {
                open.get_untracked() && !self.disabled.get_untracked()
            }
            Some(Region::Children { .. }) => !self.input_children().is_empty(),
            Some(Region::Edge { .. }) | None => false,
        }
    }

    pub(in crate::component) fn layer_occludes(&self, pos: Point) -> bool {
        match self.hit.as_deref() {
            Some(Region::Children { .. }) => self.child_regions().any(|rect| rect.contains(pos)),
            Some(Region::Panel { .. } | Region::Dropdown { .. }) => {
                self.layer_active()
                    && (self.has_scrim()
                        || self.input_panel().is_some_and(|panel| covers(panel, pos)))
            }
            _ => false,
        }
    }

    pub(in crate::component) fn input_bounds(&self) -> Option<Rectangle> {
        match self.hit.as_deref() {
            None | Some(Region::Edge { target: None, .. }) => Some(self.bounds),
            Some(Region::Edge {
                target: Some(target),
                reach,
            }) => Some(target.bounds(self.bounds, f64::from(reach.resolve(self.font)))),
            Some(Region::Children { .. }) => self.child_regions().reduce(|a, b| a.union(b)),
            Some(Region::Dropdown { .. }) => Some(if self.layer_active() {
                self.input_panel()
                    .map_or(self.bounds, |panel| self.bounds.union(panel.base().bounds))
            } else {
                self.bounds
            }),
            Some(Region::Panel { .. } | Region::Reanchorable { .. }) => {
                self.layer_active().then(|| {
                    if !self.has_scrim() {
                        self.panel_bounds()
                    } else {
                        self.layout_viewport()
                            .map_or_else(crate::component::plane, Rectangle::from_size)
                    }
                })
            }
        }
    }
}

/// A pass-through box contributes its contents, not its padding or gaps. Keep this
/// geometric: pointer routing itself queries occlusion before it chooses a target.
fn covers(node: &dyn Component, pos: Point) -> bool {
    let base = node.base();
    if !node.is_shown() || base.pointer_transparent {
        return false;
    }
    let Some(pos) = PaintTransform::local_point(node, pos) else {
        return false;
    };
    if base.surface {
        base.children
            .iter()
            .any(|child| covers(child.as_ref(), pos))
    } else {
        base.bounds.contains(pos)
    }
}
