//! Resolve the size a subtree asks of its parent, then distribute flex shares among siblings.

use super::{Component, LayoutEngine};

/// What a measured subtree asks of the box that contains it, before that box applies its rules.
pub(super) struct ParentSizing {
    pub(super) shrink: Option<f32>,
    pub(super) part: Option<f32>,
}

impl ParentSizing {
    /// What `c` declared about its place among its siblings.
    pub(super) fn resolve(c: &dyn Component) -> Self {
        let own = &c.base().style.layout;
        Self {
            shrink: own.flex_shrink,
            part: own.flex,
        }
    }
}

impl LayoutEngine {
    /// **Give each box in `laid` its `flex` parts of the line** — the boxes a flex box, or the
    /// window, lays out.
    ///
    /// **Parts are a ratio between the children, not a fraction of the room.** CSS gives out only
    /// that fraction of the free space when the grow factors add up to less than one, so a lone
    /// dock left at share 0.6 (its neighbour folded) filled 60% of the sidebar and left the rest
    /// empty. Parts that add up to less than one are scaled to add up to one, so what they share is
    /// always all of it, in the proportions they said.
    pub(super) fn scale_flex_parts(
        &mut self,
        laid: &[super::Laid],
    ) -> Result<(), taffy::TaffyError> {
        let parts: Vec<_> = laid
            .iter()
            .filter_map(|item| item.sizing.part.map(|part| (item.node, part)))
            .collect();
        let total: f32 = parts.iter().map(|&(_, part)| part.max(0.0)).sum();
        let scale = if total > 0.0 && total < 1.0 {
            total.recip()
        } else {
            1.0
        };
        for (node, part) in parts {
            let grow = part * scale;
            let current = self.tree.style(node)?;
            if grow != current.flex_grow {
                let mut style = current.clone();
                style.flex_grow = grow;
                self.tree.set_style(node, style)?;
                self.updated += 1;
            }
        }
        Ok(())
    }
}
