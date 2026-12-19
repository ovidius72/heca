use crate::component::Component;
use heca_core::layout::Rectangle;

/// **Which way the list a drop target sits in runs** — the way to its next item.
///
/// Read from where the target's neighbours are drawn, so nothing declares it: a row of tabs is
/// read left to right, a column of rows top to bottom, and a reversed list the other way round.
/// It decides which half of a target is *before* and which edge the insertion line is drawn on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Flow {
    /// Top to bottom — a column, and what a target with no neighbours is read as.
    #[default]
    Down,
    /// Bottom to top.
    Up,
    /// Left to right — a row.
    Right,
    /// Right to left.
    Left,
}

impl Flow {
    /// Whether the list runs across the screen rather than down it.
    pub fn is_horizontal(self) -> bool {
        matches!(self, Self::Right | Self::Left)
    }

    /// Whether *before* is the far end of the axis — the bottom, or the right.
    pub(super) fn is_reversed(self) -> bool {
        matches!(self, Self::Up | Self::Left)
    }

    /// The way the list runs at child `index` of `parent`, from where its nearest drawn
    /// neighbour sits. A neighbour that also takes drops is preferred, because that is the list
    /// the target belongs to; a header beside it is only the fallback.
    pub(super) fn of(parent: &dyn Component, index: usize) -> Self {
        // The child the target's path steps into, and its siblings before and after it.
        let children = &parent.base().children;
        let (before, rest) = children.split_at(index.min(children.len()));
        let Some((this, after)) = rest.split_first() else {
            return Self::default();
        };
        let this = this.base().bounds;
        let pick = |targets_only: bool| {
            let fits = |c: &dyn Component| {
                c.is_shown()
                    && c.base().bounds.size.w > 0.0
                    && (!targets_only || c.is_drop_target())
            };
            let before = before.iter().rev().find(|c| fits(c.as_ref()));
            let after = after.iter().find(|c| fits(c.as_ref()));
            // From the item before to this one, or from this one to the item after: either way
            // the step points the way the list runs.
            before
                .map(|b| (b.base().bounds, this))
                .or_else(|| after.map(|a| (this, a.base().bounds)))
        };
        let Some((from, to)) = pick(true).or_else(|| pick(false)) else {
            return Self::default();
        };
        let centre = |r: Rectangle| (r.loc.x + r.size.w / 2.0, r.loc.y + r.size.h / 2.0);
        let ((fx, fy), (tx, ty)) = (centre(from), centre(to));
        let (dx, dy) = (tx - fx, ty - fy);
        match (dx.abs() > dy.abs(), dx > 0.0, dy >= 0.0) {
            (true, true, _) => Self::Right,
            (true, false, _) => Self::Left,
            (false, _, true) => Self::Down,
            (false, _, false) => Self::Up,
        }
    }
}
