//! Attaching live ranges to a container and applying them in tree order.

use super::{Binding, BoundChildren};
use crate::builders::IntoChildren;
use crate::component::Base;

impl IntoChildren for BoundChildren {
    /// What a builder that takes a fixed list gets: nothing yet. The children arrive when the list
    /// is handed to a container's `.child(..)`, which keeps them in step.
    fn into_children(self) -> Vec<crate::WidgetModel> {
        Vec::new()
    }

    fn deferred(self) -> impl IntoChildren + 'static {
        self
    }

    fn attach(self, base: &mut Base) {
        let start = base.children.len();
        // A range may move to another slot or be replaced while its parent survives.
        let scope = heca_reactive::Scope::new();
        let binding = heca_reactive::with_scope(scope, self.bind);
        base.bound.push(Bound {
            start,
            len: 0,
            binding,
            scope,
            placed: self.placed,
        });
    }
}

impl IntoChildren for Option<BoundChildren> {
    /// **An optional live list** — `.child(report.map(|signal| signal.map(build_line)))`. `None`
    /// attaches nothing, the same rule as an optional widget, so a component with a list it may
    /// not have never keeps an always-present empty signal just to have something to hand over.
    fn into_children(self) -> Vec<crate::WidgetModel> {
        Vec::new()
    }

    fn deferred(self) -> impl IntoChildren + 'static {
        self
    }

    fn attach(self, base: &mut Base) {
        if let Some(bound) = self {
            bound.attach(base);
        }
    }
}

/// One range of a container's children that follows a value. Held by the container's [`Base`].
pub(crate) struct Bound {
    /// Where the range begins among the container's children.
    start: usize,
    len: usize,
    binding: Binding,
    scope: heca_reactive::Scope,
    placed: Option<fn(&mut Base)>,
}

impl Drop for Bound {
    fn drop(&mut self) {
        self.scope.dispose();
    }
}

impl Bound {
    pub(crate) fn set_attached(&self, attached: bool) {
        use heca_reactive::SignalUpdate as _;
        self.binding.attached.set(attached);
    }

    pub(crate) fn bind_window(&self) {
        self.binding.window.attach();
    }

    /// Live lists sharing a parent still own distinct key spaces. Fixed siblings
    /// form the parent's own collection, including those between two lists.
    pub(crate) fn collection(ranges: &[Self], index: usize) -> Option<usize> {
        let i = ranges.partition_point(|range| range.start + range.len <= index);
        ranges
            .get(i)
            .filter(|range| index >= range.start)
            .map(|_| i)
    }

    /// **`added` children were put in before the child at `at`**: a range after that child
    /// starts that much further on. One starting at `at` itself is still empty and comes before
    /// that child, so it stays where it is.
    pub(crate) fn shift_after(&mut self, at: usize, added: usize) {
        if self.start > at {
            self.start += added;
        }
    }

    /// Whether the value changed since the children were last put in step.
    pub(crate) fn is_dirty(&self) -> bool {
        self.binding.dirty.get()
    }
}

/// **Put every range of `base`'s children in step with its value** — run by the layout pass on
/// every node before it reads its children, so the frame in which a value changed also lays out
/// and draws it. A range that grows or shrinks moves the ranges after it.
pub(crate) fn apply(base: &mut Base) {
    let mut shift: isize = 0;
    for i in 0..base.bound.len() {
        let start = base.bound[i].start.saturating_add_signed(shift);
        base.bound[i].start = start;
        // A slot default can be restored and immediately covered in one handoff.
        // Observe again only if it actually returns to the applied tree.
        if !heca_reactive::SignalGet::get_untracked(&base.bound[i].binding.attached) {
            base.bound[i].set_attached(true);
        }
        let dirty = base.bound[i].binding.dirty.replace(false);
        if !dirty && !base.bound[i].binding.exiting.get() {
            continue;
        }
        let len = base.bound[i].len;
        let end = (start + len).min(base.children.len());
        let mut range: Vec<crate::WidgetModel> = base.children.drain(start..end).collect();
        let owner = base.render_scope.clone();
        let changed = (base.bound[i].binding.place)(&mut range, owner.as_ref()).unwrap_or(false);
        let new_len = range.len();
        base.children.splice(start..start, range);
        base.bound[i].len = new_len;
        shift += new_len as isize - len as isize;
        if changed {
            // **New or gone children move what is around them**: the next frame lays the tree out
            // again, whoever put it in step — the layout pass, or a frame's tick between layouts.
            base.mark_needs_layout();
            base.mark_needs_paint();
            if let Some(placed) = base.bound[i].placed {
                placed(base);
            }
        }
    }
}

/// **Put every followed range in the whole tree in step** — what the router runs before it
/// delivers an event, so an event never arrives at a tree whose children are a frame behind their
/// values. A palette opened and typed into before the next frame has its field already; without
/// this the first letters went to a field that did not exist yet.
/// Returns whether any receiving node still needs to enter the tree.
pub(crate) fn apply_tree(node: &mut dyn crate::component::Component) -> bool {
    // A view first reached by input has not necessarily been measured yet.
    // Materialize its declaration before walking the ranges it contains.
    if node.base().view_phase.needs_render() {
        node.remeasure();
    }
    settle_children(node.base_mut())
}

pub(crate) fn settle_children(base: &mut Base) -> bool {
    apply(base);
    let mut needs_mount = !base.lifetime.mounted;
    for child in base.children.iter_mut() {
        needs_mount |= apply_tree(child.as_mut());
    }
    needs_mount
}

impl Bound {
    pub(crate) fn placed_len(&self) -> usize {
        self.len
    }

    pub(crate) fn offset_by(&mut self, start: usize) {
        self.start += start;
    }

    pub(crate) fn remove_before(&mut self, end: usize, count: usize) {
        if self.start >= end {
            self.start -= count;
        }
    }
}
