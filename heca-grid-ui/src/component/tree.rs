//! **Questions asked of a whole tree, and moves made to one**: what needs drawing or laying out,
//! where a named area is, and a subtree shifted or wrapped without a new layout.

use super::*;

/// Remove a direct child, returning modal focus before its identity leaves the tree.
/// Works for programmatic removal as well as widgets closed by keyboard or pointer input.
pub fn unmount_child(root: &mut dyn Component, index: usize) -> Option<WidgetModel> {
    if index >= root.base().children.len() {
        return None;
    }
    crate::focus::settle(root);
    root.base_mut().children[index].close();
    crate::focus::settle(root);
    root.base_mut().mark_needs_layout();
    let mut child = root.base_mut().children.remove(index);
    super::lifecycle::unmount_tree(child.as_mut());
    Some(child)
}

/// A shown node can be clipped out while one of its fixed descendants is visible.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Footprint {
    // Motion can change the pixels even when the same clip is completely filled.
    bounds: Rectangle,
    rect: Option<Rectangle>,
    opacity: f32,
}

/// Logical-pixel margin added around each damaged widget so glow/shadow halos —
/// which paint outside the widget's rect — are included in the redrawn region.
const DAMAGE_PAD: f64 = 64.0;

/// Walk the tree and union the bounds of every widget flagged
/// [`needs_paint`](Base::needs_paint) (padded for glow/shadow reach), **clearing
/// the flags**. A moving subtree damages both its last and current window-space
/// footprints, including on the frame it leaves. Returns `None` if nothing changed.
///
/// The host calls this each frame: on an animation/timed frame the result scissors
/// the render to just the changed pixels; on an input frame the host repaints in
/// full (an event can change unknown things) but still calls this to clear flags.
/// A dirty hidden root still invalidates its old bounds once, erasing its last
/// painted frame; its hidden descendants are skipped because their bounds are stale.
pub fn collect_damage(root: &dyn Component) -> Option<Rectangle> {
    fn padded(r: Rectangle) -> Rectangle {
        Rectangle::new(
            Point::new(r.loc.x - DAMAGE_PAD, r.loc.y - DAMAGE_PAD),
            Size::new(r.size.w + 2.0 * DAMAGE_PAD, r.size.h + 2.0 * DAMAGE_PAD),
        )
    }
    fn walk(
        c: &dyn Component,
        parent: PaintTransform,
        opacity: f32,
        clip: Option<Rectangle>,
        visible: bool,
        hand_tip_above: bool,
        acc: &mut Option<Rectangle>,
    ) {
        let b = c.base();
        let visible = visible && c.is_shown();
        let frame = b.presence.frame();
        let world = if frame.scale == 1.0 && frame.offset == (0.0, 0.0) {
            parent
        } else {
            parent.nested(frame, c.animation_origin())
        };
        // Even when the box stands still, inherited opacity changes every painted child.
        let opacity = opacity * frame.opacity;
        // A shown but fully clipped node can still contain a painted fixed layer.
        // Keep its presence distinct from a hidden subtree until the exit walk clears it.
        let current = visible.then(|| {
            // The backdrop and hint use the parent transform. The animated frame
            // can be flush with a clip edge even when the layout box crosses it.
            // Apply the outline allowance to each before combining their damage.
            let painted = |transform: PaintTransform| {
                let bounds = transform.rect(b.bounds);
                let halo = transform.rect(padded(b.bounds));
                let rect = match clip {
                    Some(cut) if !b.is_fixed() => {
                        let reach = DAMAGE_PAD as f32 * transform.scale;
                        crate::scene::let_frame_through(cut, bounds, reach).intersection(halo)
                    }
                    _ => Some(halo),
                };
                Footprint {
                    bounds,
                    rect,
                    opacity,
                }
            };
            let mut current = painted(world);
            if world != parent {
                let outer = painted(parent);
                current.rect = current
                    .rect
                    .into_iter()
                    .chain(outer.rect)
                    .reduce(|a, b| a.union(b));
            }
            current
        });
        let previous = b.last_footprint.replace(current);
        let mut include = |r| *acc = Some(acc.map_or(r, |a| a.union(r)));
        if previous != current {
            for r in previous
                .into_iter()
                .chain(current)
                .filter_map(|frame| frame.rect)
            {
                include(r);
            }
        }
        if b.needs_paint_in_context(visible, hand_tip_above) {
            b.clear_needs_paint();
            let damage = padded(crate::widgets::tooltip::damage(
                b,
                visible,
                hand_tip_above,
                c.damage_bounds(),
            ));
            include(parent.rect(damage));
            if parent != world {
                include(world.rect(damage));
            }
        }
        if !visible && previous.is_none() {
            return;
        }
        if b.children.is_empty() {
            return;
        }
        // Paint may reserve a scrollbar lane or allow glow beyond the layout box.
        let cut = c.children_clip_rect().map(|cut| world.rect(cut));
        let clip = b.child_clip(clip, cut);
        let hand_tip_above = hand_tip_above || crate::widgets::tooltip::hand_tip_here(b);
        for ch in &b.children {
            walk(
                ch.as_ref(),
                world,
                opacity,
                clip,
                visible,
                hand_tip_above,
                acc,
            );
        }
    }
    let mut acc = None;
    walk(
        root,
        PaintTransform::IDENTITY,
        1.,
        None,
        true,
        false,
        &mut acc,
    );
    acc
}

/// Walk the tree and report whether any widget's **overlay surface occludes**
/// `pos` (see [`Component::overlay_occludes`]). The host's gate for synthesizing
/// a page-level action from raw input (e.g. right-click → context menu): if an
/// overlay above the page owns that point — an open modal's scrim, a palette, a
/// toast card — the action must not fire underneath it. Hidden subtrees are
/// skipped (their bounds are stale).
pub fn overlay_occluded_at(root: &dyn Component, pos: Point) -> bool {
    let b = root.base();
    if !root.is_shown() {
        return false;
    }
    let Some(pos) = super::PaintTransform::local_point(root, pos) else {
        return false;
    };
    if root.overlay_occludes(pos) {
        return true;
    }
    b.children
        .iter()
        .any(|c| overlay_occluded_at(c.as_ref(), pos))
}

/// **The part of a tree that named itself `name`** — its grid area, read back.
///
/// A widget with several parts asks for each one by the name it gave it, rather than by its
/// position in `children`. An index is right only for the arrangement it was written for: insert a
/// part and every index after it is wrong, and nothing fails, because the indices are still valid
/// indices. A name is wrong only if nothing carries it, which is exactly the question "is there a
/// header?" should be asking.
///
/// Depth-first, so a part nested inside a wrapper is still found. `None` means no part claims that
/// name — which is how a missing part answers.
pub fn area<'a>(root: &'a dyn Component, name: &str) -> Option<&'a dyn Component> {
    if root.base().grid_area.as_deref() == Some(name) {
        return Some(root);
    }
    root.base().part(name)
}

impl Base {
    /// An internal part belongs to a descendant. Its parent may carry the same name
    /// in an enclosing grid without shadowing it.
    pub(crate) fn part(&self, name: &str) -> Option<&dyn Component> {
        self.children
            .iter()
            .find_map(|child| area(child.as_ref(), name))
    }
}

/// [`area`], for a widget that has to CHANGE the part it finds — hide it, hand it a signal, or
/// swap its contents outright.
///
/// It hands back the **slot** rather than the component, because replacing a part means replacing
/// the model: `*slot = crate::WidgetModel::new(new_thing)`. Searching from a [`Base`] rather than a
/// `Component` is what lets a widget ask about its own parts while it is still being built.
pub fn area_slot<'a>(base: &'a mut Base, name: &str) -> Option<&'a mut crate::WidgetModel> {
    for child in base.children.iter_mut() {
        if child.base().grid_area.as_deref() == Some(name) {
            return Some(child);
        }
        // Take the borrow apart so the recursive call can have it: the child either answers or its
        // own children do, and only one of those borrows is live at a time.
        let found = area_slot(child.base_mut(), name).is_some();
        if found {
            return area_slot(child.base_mut(), name);
        }
    }
    None
}

/// **The node a path of child indices leads to** — a path a walk of this same tree recorded (the
/// keyboard's holder, the node under the pointer, a hint's target). `None` when a step is missing:
/// the tree changed under the path. The one way to follow a path, so no walker keeps its own copy.
pub fn node_at<'a>(root: &'a dyn Component, path: &[usize]) -> Option<&'a dyn Component> {
    path.iter().try_fold(root, |node, &step| {
        node.base().child_on_path(step).map(AsRef::as_ref)
    })
}

/// [`node_at`], answering **the nearest node still standing** when a step is missing — for a
/// caller that acts on what is there (the bounds under the pointer) rather than refusing.
pub fn nearest_on_path<'a>(root: &'a dyn Component, path: &'a [usize]) -> &'a dyn Component {
    nodes_on_path(root, path).last().unwrap_or(root)
}

/// [`node_at`], for a caller that must change the node it reaches.
pub fn node_at_mut<'a>(
    root: &'a mut dyn Component,
    path: &[usize],
) -> Option<&'a mut dyn Component> {
    let mut node = root;
    for &step in path {
        node = node.base_mut().child_on_path_mut(step)?.as_mut();
    }
    Some(node)
}

/// **Every node a path passes through**, the root first and the node it leads to last — for a walk
/// that reads something along the way (the region it is in, whether it is inside a surface). It
/// stops where a step is missing, so its last node is the nearest one still standing.
pub fn nodes_on_path<'a>(
    root: &'a dyn Component,
    path: &'a [usize],
) -> impl Iterator<Item = &'a dyn Component> + 'a {
    let mut steps = path.iter();
    std::iter::successors(Some(root), move |node| {
        node.base().child_on_path(*steps.next()?).map(AsRef::as_ref)
    })
}

/// **The way to the first node below `root` that `found` says yes to**, depth first — a path to
/// hand to [`click`] or [`node_at`].
pub(crate) fn path_where(
    root: &dyn Component,
    found: &dyn Fn(&Base) -> bool,
) -> Option<Vec<usize>> {
    root.base()
        .children
        .iter()
        .enumerate()
        .find_map(|(step, child)| {
            if found(child.base()) {
                return Some(vec![step]);
            }
            path_where(child.as_ref(), found).map(|mut rest| {
                rest.insert(0, step);
                rest
            })
        })
}

/// **Take every layout request in this tree** — whether any widget needs laying out again, and the
/// requests used up as it walks, as a host does once a frame. A check that must leave them for the
/// host reads [`asks_for_layout`] instead.
///
/// The layout twin of [`collect_damage`], and the host calls it the same way — once a frame,
/// before deciding whether to run [`LayoutEngine::compute`](crate::LayoutEngine::compute). It
/// answers a question a repaint cannot: a widget that changed the *shape* of the tree has moved
/// its siblings, and only a layout pass can put them right.
///
/// Unlike damage there is nothing to union — layout is a whole-tree pass, so the answer is a bool.
/// Hidden subtrees are **not** skipped: a subtree that just became hidden is exactly the case that
/// needs the pass, and its stale bounds are what the pass is about to fix.
///
/// ```ignore
/// // In the host's frame, beside the existing damage call:
/// if heca_grid_ui::take_needs_layout(&ui) {
///     self.layout_dirty = true;
/// }
/// ```
pub fn take_needs_layout(root: &dyn Component) -> bool {
    fn walk(c: &dyn Component, found: &mut bool) {
        let b = c.base();
        if b.needs_layout() {
            b.clear_needs_layout();
            *found = true;
        }
        for child in &b.children {
            walk(child.as_ref(), found);
        }
    }
    let mut found = false;
    walk(root, &mut found);
    found
}

/// **Whether anything in `root` asks for a layout — only reading.** The question without the
/// answer being used up: every request stays where it is, for the host's own
/// [`take_needs_layout`] to take. What a check inside the library reaches for, so it never drops a
/// request the host has not seen.
///
/// ```ignore
/// assert!(heca_grid_ui::asks_for_layout(&root), "the new text asks for a layout");
/// ```
pub fn asks_for_layout(root: &dyn Component) -> bool {
    root.base().needs_layout()
        || root
            .base()
            .children
            .iter()
            .any(|child| asks_for_layout(child.as_ref()))
}

/// Translate a component's whole subtree by `(dx, dy)` — bounds only, no re-layout.
///
/// The primitive behind every widget that **places** children the layout engine could not: layout
/// computes each node's natural rect, and the widget then bakes an offset into it so that
/// **bounds === what is drawn === what is clickable**. A
/// [`ScrollRegion`](crate::widgets::ScrollRegion) bakes `-scroll_offset` this way; a
/// [`Select`](crate::widgets::Select) bakes the offset from the trigger's flow to its overlay
/// panel. Because bounds stay truthful, pointer routing, hit-testing and drag resolution — which
/// all read bounds — keep working with no special cases.
///
/// Shifting is destructive, so the widget must re-derive it after every layout pass (the engine
/// calls [`Component::on_layout`] post-order once bounds are natural again).
/// **This is the element's own displacement** — CSS `transform` on a box the layout already
/// placed. A host placing a retained tree at an absolute point is the same operation from the other
/// end, so the app uses this rather than a copy of its own.
///
/// A box placed on the window (`position: fixed`) inside the shifted subtree stays where it is, as
/// a fixed box stays put while the page around it scrolls.
pub fn shift_subtree(c: &mut dyn Component, dx: f64, dy: f64) {
    if c.base().is_fixed() {
        return;
    }
    c.base_mut().bounds.loc.x += dx;
    c.base_mut().bounds.loc.y += dy;
    super::observed_box::shifted(c);
    let n = c.base().children.len();
    for i in 0..n {
        let child = &mut c.base_mut().children[i];
        shift_subtree(child.as_mut(), dx, dy);
    }
}

/// **Put a floating box where it belongs** — the one way an overlay panel, a menu, a tooltip
/// bubble or a group of notifications is moved after layout. The layout engine sized and arranged
/// the box and everything in it; this moves the finished box, children and all, so its top-left
/// corner lands on `to` (CSS `transform: translate`). Where `to` is comes from the shared placement
/// rules ([`place_anchored`](crate::widgets::place_anchored),
/// [`place_beside`](crate::widgets::place_beside), …).
///
/// Returns whether it moved. A box laid out once and kept (an overlay's panel, a menu) must be
/// repainted when it moved; a bubble laid out again every paint must not ask, or it would ask
/// forever — which is why the caller, who knows which it is, decides.
pub fn place_floating(c: &mut dyn Component, to: Point) -> bool {
    let at = c.base().bounds.loc;
    let (dx, dy) = (to.x - at.x, to.y - at.y);
    if dx == 0.0 && dy == 0.0 {
        return false;
    }
    shift_subtree(c, dx, dy);
    true
}

/// **Make a wrapper transparent to layout** — the sizing half of "transparent".
///
/// A wrapper that decorates without changing the picture ([`KeyHint`](crate::widgets::KeyHint),
/// [`Visibility`](crate::widgets::Visibility), [`FocusScope`](crate::widgets::FocusScope),
/// [`KeyHintGroup`](crate::widgets::KeyHintGroup)) hugs its child, so its bounds are the child's —
/// which is what the decoration is positioned off. Hugging alone is not transparency:
///
/// - a child sized as a **share** (`Length::Percent`) resolves that percentage against its parent,
///   and its parent is now the wrapper. A hugged wrapper is `Auto`, so the share resolves against
///   nothing and silently falls back to the child's **content** size — the widget stops being a
///   share and becomes as wide as its text;
/// - the same for a `max_width` a child sets to keep itself inside its container.
///
/// That is why the exposé's cards would not shrink with the window: each card asked for 100% of a
/// wrapper that asked for 100% of nothing, so a card stayed as wide as the path inside it and every
/// card's text ran across its neighbours. `expose/mod.rs` already carried a hand-written workaround
/// — "the room the panel gives it has to be passed on deliberately" — which is one call site fixing
/// a rule that belongs here.
///
/// Adopting whatever the child declares keeps the chain unbroken, and a child that hugs still hugs,
/// because then there is nothing to adopt.
pub fn wrap_transparently(base: &mut Base, child: &dyn Component) {
    wrap_transparently_as(base, child.base().style.layout);
}

/// [`wrap_transparently`] from the child's layout, for a wrapper that holds the child already.
pub(crate) fn wrap_transparently_as(base: &mut Base, child: crate::style::Layout) {
    // **Saying it once, here.** A wrapper is transparent to layout *and* to the picker — it is the
    // widget inside it, so the two must not disagree about what it is.
    base.transparent = true;
    // Its width and height are taken from the child in the layout pass (`layout/build.rs`), once
    // the child has measured itself with its real font — not here, where it has not yet.
    base.style.layout.max_width = base.style.layout.max_width.or(child.max_width);
    base.style.layout.max_height = base.style.layout.max_height.or(child.max_height);
    // **Whether it may be squeezed is the content's answer too.** Everything gives way by default,
    // so a wrapper around something that refuses — a `StatusDot`, whose circle has no narrower
    // version — gave way in its place, and the dot was drawn as a 3px sliver inside a box that had
    // shrunk around it. The wrapper has no opinion of its own; it *is* the widget inside it.
    base.style.layout.flex_shrink = base.style.layout.flex_shrink.or(child.flex_shrink);
    // Nor whether it takes the room left over: a child that grows asked its parent for that room,
    // and the wrapper is what its parent now holds.
    if base.style.layout.flex_grow == 0.0 {
        base.style.layout.flex_grow = child.flex_grow;
    }
    base.style.layout.flex = base.style.layout.flex.or(child.flex);
}
