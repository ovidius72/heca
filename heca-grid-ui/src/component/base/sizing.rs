//! Resolve a widget's natural dimensions alongside the author's layout.

use super::Base;
use crate::style::{Align, GridTemplate, Length, SizeToken};
use heca_reactive::{Signal, SignalGet as _};
use std::{cell::Cell, rc::Rc};

#[derive(Default)]
pub(super) struct Sizing {
    width: Length,
    height: Length,
    align: Option<Align>,
    constraint: Option<HeightConstraint>,
    /// Reserved space for scrollbars on the right and bottom, in layout pixels.
    gutters: (f32, f32),
}

enum HeightConstraint {
    Content(SizeToken),
    Resizable {
        minimum: Rc<Cell<f32>>,
        requested: Signal<Option<f32>>,
    },
}

impl Base {
    /// Set both axes together, including the axis that goes back to auto on rotation.
    pub(crate) fn set_natural_size(&mut self, width: Length, height: Length, align: Option<Align>) {
        let sizing = self.sizing.get_or_insert_default();
        sizing.width = width;
        sizing.height = height;
        sizing.align = align;
    }

    /// The smallest usable content box, inside both the padding and the outline.
    pub(crate) fn min_content_height(&mut self, height: SizeToken) {
        self.sizing.get_or_insert_default().constraint = Some(HeightConstraint::Content(height));
    }

    pub(crate) fn resizable_height(
        &mut self,
        minimum: Rc<Cell<f32>>,
        requested: Signal<Option<f32>>,
    ) {
        self.relayout_on(requested);
        self.sizing.get_or_insert_default().constraint =
            Some(HeightConstraint::Resizable { minimum, requested });
    }

    /// Only a definite minimum can be inherited before the parent itself has been sized.
    pub(crate) fn child_min_height(&self, area: &str) -> f32 {
        let Some(child) = self.child_area(area) else {
            return 0.0;
        };
        match child.taffy_style().min_size.height.expand() {
            taffy::ExpandedLengthPercentageAuto::Length(height) => height.max(0.0),
            _ => 0.0,
        }
    }

    /// The bar can use authored padding. Reserve only the space still missing.
    pub(crate) fn reserve_gutters(&mut self, right: f32, bottom: f32) {
        let gutters = (right, bottom);
        if self.sizing.as_ref().map_or((0., 0.), |s| s.gutters) != gutters {
            self.sizing.get_or_insert_default().gutters = gutters;
            self.mark_needs_layout();
        }
    }

    pub(super) fn trailing_padding(&self) -> (f32, f32) {
        let layout = &self.style.layout;
        let right = layout.pad_right(self.font);
        let bottom = layout.pad_bottom(self.font);
        match &self.sizing {
            Some(size) => (right.max(size.gutters.0), bottom.max(size.gutters.1)),
            None => (right, bottom),
        }
    }

    /// Resolve on a copy. A live dimension may return to auto on the very next layout.
    pub(in crate::component) fn layout_style(
        &self,
        grid: Option<GridTemplate<'_>>,
    ) -> taffy::Style {
        let layout = &self.style.layout;
        let mut resolved;
        let layout = if let Some(size) = self.sizing.as_deref() {
            resolved = *layout;
            if resolved.width == Length::Auto {
                resolved.width = size.width;
            }
            if resolved.height == Length::Auto {
                resolved.height = size.height;
            }
            resolved.align_self = resolved.align_self.or(size.align);
            if size.gutters != (0., 0.) {
                let (right, bottom) = self.trailing_padding();
                resolved.padding_right = Some(crate::style::Space::Px(right));
                resolved.padding_bottom = Some(crate::style::Space::Px(bottom));
            }
            &resolved
        } else {
            layout
        };
        let mut style = match grid {
            Some(grid) => layout.to_taffy_grid(self.font, grid.columns, grid.rows),
            None => layout.to_taffy(self.font),
        };
        if let Some(constraint) = self
            .sizing
            .as_ref()
            .and_then(|size| size.constraint.as_ref())
        {
            constraint.apply(self, &mut style);
        }
        style
    }
}

impl HeightConstraint {
    fn apply(&self, base: &Base, style: &mut taffy::Style) {
        let floor = match self {
            Self::Content(height) => {
                let layout = &base.style.layout;
                base.resolve(*height)
                    + layout.pad_top(base.font)
                    + layout.pad_bottom(base.font)
                    + 2.0 * base.border_width(&crate::layout::laid_out().1)
            }
            Self::Resizable { minimum, requested } => {
                if let Some(height) = requested.get_untracked() {
                    style.size.height = taffy::Dimension::length(height);
                }
                minimum.get()
            }
        };
        // A percentage needs the parent. Leave it to the layout engine.
        use taffy::ExpandedLengthPercentageAuto::{Auto, Length};
        let minimum = &mut style.min_size.height;
        *minimum = match minimum.expand() {
            Auto => taffy::LengthPercentageAuto::length(floor),
            Length(height) => taffy::LengthPercentageAuto::length(height.max(floor)),
            _ => return,
        };
    }
}
