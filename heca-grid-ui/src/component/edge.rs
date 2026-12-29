//! An edge uses the same axis and position for its mark and its input area.

use super::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet as _};

/// Orientation of a divider or resizing edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum Orientation {
    /// A horizontal rule (spans width); place in a column.
    #[default]
    Horizontal,
    /// A vertical rule (spans height); place in a row.
    Vertical,
}

/// **Where an edge's line runs inside its box**, as a share across it — so the box can be bigger
/// than the line: the area a drop counts in, with the line at one side of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EdgeLine {
    /// Standing up, at this share of the box's width from its left.
    Upright(f32),
    /// Lying down, at this share of the box's height from its top.
    Flat(f32),
}

impl Orientation {
    pub(crate) fn middle(self) -> EdgeLine {
        match self {
            Self::Vertical => EdgeLine::Upright(0.5),
            Self::Horizontal => EdgeLine::Flat(0.5),
        }
    }
}

impl EdgeLine {
    /// An unconstrained mark follows the long side of its layout box.
    pub(crate) fn resolve(line: Option<Self>, bounds: Rectangle) -> Self {
        line.unwrap_or_else(|| {
            if bounds.size.h > bounds.size.w {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            }
            .middle()
        })
    }

    pub(crate) fn rect(self, b: Rectangle, thickness: f64) -> Rectangle {
        let start = |length, share| length * f64::from(share) - thickness / 2.0;
        match self {
            Self::Upright(share) => Rectangle::new(
                Point::new(b.loc.x + start(b.size.w, share), b.loc.y),
                Size::new(thickness, b.size.h),
            ),
            Self::Flat(share) => Rectangle::new(
                Point::new(b.loc.x, b.loc.y + start(b.size.h, share)),
                Size::new(b.size.w, thickness),
            ),
        }
    }
}

/// A resize grip extends both sides of the box. A drop edge additionally covers the
/// strip around its mark, even when the mark is against one side of a wide box.
pub(crate) enum EdgeTarget {
    Sides(Orientation),
    Mark(Signal<Option<EdgeLine>>),
}

impl EdgeTarget {
    pub(super) fn bounds(&self, b: Rectangle, reach: f64) -> Rectangle {
        match self {
            Self::Sides(axis) => {
                let thickness = match axis {
                    Orientation::Vertical => b.size.w,
                    Orientation::Horizontal => b.size.h,
                };
                axis.middle().rect(b, thickness + 2.0 * reach)
            }
            Self::Mark(line) => {
                let line = EdgeLine::resolve(line.get_untracked(), b);
                b.union(line.rect(b, 2.0 * reach))
            }
        }
    }
}
