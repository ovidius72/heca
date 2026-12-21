//! Caller-owned children travel separately from the tree a layout view renders.
//! Stage them on the wrapper so reconciliation can see moves before first layout.

use crate::builders::{Bound, IntoChildren};
use crate::{Base, WidgetModel};

pub(super) struct Slot {
    name: Option<String>,
    fallback: Option<Batch>,
    fixed: usize,
    lists: usize,
}

impl Slot {
    pub(super) fn stage(base: &mut Base, name: Option<&str>, children: impl IntoChildren) -> Self {
        let start = base.children.len();
        let ranges = base.bound.len();
        children.attach(base);
        Self {
            name: name.map(str::to_owned),
            fallback: None,
            fixed: base.children.len() - start,
            lists: base.bound.len() - ranges,
        }
    }

    fn take(&self, part: &mut Base, end: usize) -> Batch {
        let first = part.bound.len() - self.lists;
        let mut lists = part.bound.split_off(first);
        let count = self.fixed + lists.iter().map(Bound::placed_len).sum::<usize>();
        let start = end - count;
        for list in &mut lists {
            list.remove_before(start, start);
        }
        let children = part.children.drain(start..end).collect();
        for list in &mut part.bound {
            list.remove_before(end, count);
        }
        part.lifetime.children_changed = true;
        Batch { children, lists }
    }
}

#[derive(Default)]
struct Batch {
    children: Vec<WidgetModel>,
    lists: Vec<Bound>,
}

impl IntoChildren for Batch {
    fn into_children(self) -> Vec<WidgetModel> {
        self.children
    }

    fn attach(mut self, base: &mut Base) {
        let start = base.children.len();
        for list in &mut self.lists {
            list.offset_by(start);
        }
        base.bound.append(&mut self.lists);
        base.children.append(&mut self.children);
        base.lifetime.children_changed = true;
    }
}

impl Batch {
    fn all(part: &mut Base) -> Self {
        fn suspend(base: &Base) {
            for range in &base.bound {
                range.set_attached(false);
            }
            for child in &base.children {
                suspend(child.base());
            }
        }
        suspend(part);
        for child in &mut part.children {
            crate::component::lifecycle::unmount_tree(child.as_mut());
        }
        Self {
            children: std::mem::take(&mut part.children),
            lists: std::mem::take(&mut part.bound),
        }
    }
}

/// A declaration waiting for its own render. Its counts must never describe
/// children that still belong to a prior render.
#[derive(Default)]
pub(super) struct Projection(Vec<(Slot, Batch)>);

impl Projection {
    pub(super) fn take(root: &mut Base, slots: Vec<Slot>, placed: bool) -> Self {
        let mut parts = Vec::with_capacity(slots.len());
        for mut slot in slots.into_iter().rev() {
            let (part, end) = if placed {
                root.content_end(slot.name.as_deref())
            } else {
                let end = root.children.len();
                (&mut *root, end)
            };
            let batch = slot.take(part, end);
            if let Some(default) = slot.fallback.take() {
                default.attach(part);
            }
            parts.push((slot, batch));
        }
        parts.reverse();
        Self(parts)
    }

    pub(super) fn install(mut self, tree: &mut WidgetModel, old: Self) -> Vec<Slot> {
        if self.0.is_empty() {
            return Vec::new();
        }
        let root = tree.as_mut().projected_container();
        self.select(root);
        self.reconcile(old);
        let mut installed = Vec::with_capacity(self.0.len());
        for (mut slot, batch) in self.0 {
            if root.single_slot(slot.name.as_deref()) {
                slot.fallback = Some(Batch::all(root.content_end(slot.name.as_deref()).0));
            }
            root.fill_content(slot.name.as_deref(), batch);
            installed.push(slot);
        }
        installed
    }

    fn select(&mut self, root: &Base) {
        // Resolve last-fill-wins before matching keys. Discarded declarations
        // must never claim a mounted widget or retain a live range.
        let mut seen = std::collections::BTreeSet::new();
        self.0.reverse();
        self.0.retain(|(slot, _)| {
            !root.single_slot(slot.name.as_deref()) || seen.insert(slot.name.clone())
        });
        self.0.reverse();
    }

    pub(super) fn stage(mut self, root: &Base, wrapper: &mut Base) -> Vec<Slot> {
        self.select(root);
        self.attach(wrapper)
    }

    pub(super) fn attach(self, wrapper: &mut Base) -> Vec<Slot> {
        self.0
            .into_iter()
            .map(|(slot, batch)| {
                batch.attach(wrapper);
                slot
            })
            .collect()
    }

    /// Siblings in a slot share a key space even across separate child calls.
    /// Bound lists remain separate collections inside that space.
    pub(super) fn reconcile(&mut self, old: Self) {
        use std::collections::BTreeMap;
        let mut previous = BTreeMap::new();
        for (slot, batch) in old.0 {
            batch.attach(previous.entry(slot.name).or_insert_with(Base::container));
        }
        for (name, mut before) in previous {
            let mut after = Base::container();
            let mut matching: Vec<_> = self
                .0
                .iter_mut()
                .filter(|(slot, _)| slot.name == name)
                .collect();
            for (_, batch) in &mut matching {
                std::mem::take(batch).attach(&mut after);
            }
            crate::reconcile::carry_children(&mut before, &mut after);
            for (slot, batch) in matching.into_iter().rev() {
                let end = after.children.len();
                *batch = slot.take(&mut after, end);
            }
        }
    }
}
