//! Tree membership. Visibility and a change of parent are not removals.

use super::Component;
use super::intrinsic::{self, MountedHooks};
use super::parentage::{ComponentInstance, ParentLink, TreeEvent};
use crate::intent::DispatchHandler;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Default)]
pub(crate) struct Lifetime {
    pub(super) standalone_queue: Option<super::mount_effects::EffectQueue>,
    pub(super) standalone_observers: Option<super::frame::FrameObservers>,
    pub(crate) mounted: bool,
    /// The ancestor branch the surface is currently in.
    pub(crate) surface_parent_shown: bool,
    /// Initial presentation and focus belong to the retained surface, across a keyed refresh.
    pub(crate) placed_surface: bool,
    pub(crate) placed_surface_focus: bool,
    pub(crate) pending_surface_focus: bool,
    /// Set when layout links a different list of children, not when it only places them.
    pub(crate) children_changed: bool,
    parent: ParentLink,
    observes: bool,
    pub(crate) observed_branch: bool,
    painted: Cell<bool>,
    /// Before the first window paint there is no clip to apply to standalone advances.
    visible: Option<bool>,
    pub(super) before_measure: std::cell::OnceCell<Box<super::reaction::MountedReaction>>,
    hooks: MountedHooks,
    receiver_scope: Option<Rc<super::RenderScope>>,
}

impl Lifetime {
    pub(crate) fn follows_declaration(&self) -> bool {
        self.before_measure.get().is_some()
    }

    pub(super) fn clipped(&self) -> bool {
        self.visible == Some(false)
    }

    pub(super) fn retarget(&self, next: &(impl intrinsic::Definition + 'static)) {
        self.hooks.retarget(next);
    }
    /// Only the window's real paint pass observes visibility, never a drag image or test paint.
    pub(super) fn observe_paint(&self, is_visible: impl FnOnce() -> bool) {
        if self.observes && is_visible() {
            self.painted.set(true);
        }
    }
}

/// A subtree measured on its own keeps the route it inherited from the whole window.
pub(crate) fn mount_tree(node: &mut dyn Component) {
    let _window = intrinsic::enter_tree(node);
    let route = node.base().dispatch_to.clone();
    let mut boxes = super::observed_box::BoxChanges::default();
    mount(node, route, &mut boxes);
    boxes.publish();
}

fn mount(
    node: &mut dyn Component,
    inherited: Option<DispatchHandler>,
    boxes: &mut super::observed_box::BoxChanges,
) -> bool {
    node.base().attach_observer_window();
    boxes.record(node);
    let route = node.base().dispatch_handler.clone().or(inherited);
    node.base_mut().dispatch_to = route.clone();
    if !std::mem::replace(&mut node.base_mut().lifetime.mounted, true) {
        let hooks = crate::intent::dispatching_to(node.base().dispatch_to.clone(), || {
            MountedHooks::start(
                node.intrinsic_hooks(),
                intrinsic::context()
                    .host
                    .as_deref()
                    .map(|cx| cx as &dyn std::any::Any),
            )
        });
        // Hooks can capture a render-local handle by value. Keep its original
        // owner until the guard drops, even when borrowed fields are retargeted.
        let declared = node.intrinsic_hooks().declared();
        let base = node.base_mut();
        if declared {
            base.lifetime.receiver_scope = base.render_scope.clone();
        }
        base.lifetime.hooks = hooks;
        // The first layout precedes mount. Settle the initial value before input or paint.
        if base.lifetime.follows_declaration() {
            super::reaction::run_before_measure(node);
        }
    }
    let base = node.base_mut();
    base.lifetime.observes = base.lifetime.hooks.visibility
        || !base.presented_owners.is_empty()
        || base.observes_motion();
    let mut observed = base.lifetime.observes || base.lifetime.parent.pending();
    let changed = std::mem::take(&mut base.lifetime.children_changed);
    let mut parent = None;
    for i in 0..base.children.len() {
        if changed || !base.children[i].base().lifetime.mounted {
            let parent = parent.get_or_insert_with(|| Rc::new(ComponentInstance::of(base)));
            base.children[i].base_mut().lifetime.parent.place(parent);
        }
        observed |= mount(base.children[i].as_mut(), route.clone(), boxes);
    }
    base.lifetime.observed_branch = observed;
    observed
}

/// Deliver after paint so a handler cannot change the scene halfway through its construction.
/// A hidden ancestor need not have been painted: its previously visible descendants still leave.
pub(crate) fn finish_frame(
    node: &mut dyn Component,
    owners: &mut super::retained_owner::Presentations,
    events: &mut Vec<TreeEvent>,
    moving: &mut bool,
) -> bool {
    let base = node.base_mut();
    if !base.lifetime.observed_branch {
        return false;
    }
    if let Some((previous, current)) = base.lifetime.parent.commit() {
        events.push(TreeEvent::ParentChanged {
            component: ComponentInstance::of(base),
            previous_parent: (*previous).clone(),
            current_parent: (*current).clone(),
        });
    }
    let painted = base.lifetime.painted.take();
    if painted {
        *moving |= base.has_visible_motion();
        owners.seen(&base.presented_owners);
    }
    visibility(node, painted);
    let base = node.base_mut();
    let mut observed = base.lifetime.observes;
    for child in base.children.iter_mut() {
        observed |= finish_frame(child.as_mut(), owners, events, moving);
    }
    base.lifetime.observed_branch = observed;
    observed
}

fn visibility(node: &mut dyn Component, visible: bool) {
    let previous = node.base_mut().lifetime.visible.replace(visible);
    if node.base().lifetime.hooks.visibility && previous.unwrap_or(false) != visible {
        crate::intent::dispatching_to(node.base().dispatch_to.clone(), || {
            MountedHooks::visibility(node.intrinsic_hooks(), visible)
        });
    }
}

/// End membership now, even when the caller keeps the detached subtree alive.
pub(crate) fn unmount_tree(node: &mut dyn Component) {
    unmount_node(node);
    for child in node.base_mut().children.iter_mut() {
        unmount_tree(child.as_mut());
    }
}

/// Invoke the owner's hooks while it and its inherited route are intact.
pub(super) fn unmount_node(node: &mut dyn Component) {
    if !std::mem::take(&mut node.base_mut().lifetime.mounted) {
        return;
    }
    visibility(node, false);
    if node.base().lifetime.hooks.teardown {
        crate::intent::dispatching_to(node.base().dispatch_to.clone(), || {
            MountedHooks::end(node.intrinsic_hooks())
        });
    }
    let base = node.base_mut();
    base.lifetime = Lifetime::default();
    base.dispatch_to = None;
}
