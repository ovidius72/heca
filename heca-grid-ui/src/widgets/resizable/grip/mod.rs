//! The diagonal grip is a single font-sized grid of overlapping strokes.

use crate::builders::PlaceExt;
use crate::{Grid, LayoutExt, Length, Line, Parent};

pub(super) fn corner() -> Grid {
    const STROKES: usize = 3;
    Grid::new()
        .template_column("1fr")
        .template_row("1fr")
        .width("1em")
        .height("1em")
        .padding("px")
        .child(std::array::from_fn::<_, STROKES, _>(|index| {
            let start = index as f32 / STROKES as f32;
            Line::new()
                .start_x(start)
                .start_y(1.0)
                .end_x(1.0)
                .end_y(start)
                .height(Length::FULL)
                .row(1)
                .column(1)
        }))
}
