//! The grab zones between columns and between panes, which resize them when dragged.

use super::dividers;
use heca_grid_ui::widgets::Splitter;
use heca_reactive::{ReadSignal, SignalGet};
use heca_view::Intent;

/// The grab zone of one edge, which tells the seams how far it was dragged.
pub(super) fn build_edge(working: ReadSignal<f32>, edge: dividers::Edge) -> Splitter {
    match edge {
        dividers::Edge::Column { col } => {
            Splitter::vertical().on_resize(column_resize(working, col, 1.0))
        }
        // The column's left border: dragging it left makes the column wider.
        dividers::Edge::ColumnStart { col } => {
            Splitter::vertical().on_resize(column_resize(working, col, -1.0))
        }
        dividers::Edge::Pane { col, pane } => Splitter::horizontal().on_resize(move |px| {
            heca_grid_ui::intent::send(
                Intent::new("resize_pane_height_by")
                    .arg("col_idx", col.into())
                    .arg("pane_idx", pane.into())
                    .arg("delta", f64::from(px).into()),
            )
        }),
    }
}

/// What a drag on an edge of column `col` does: a drag of `px` changes its width by `px` times
/// `sign`, as a share of the working width.
fn column_resize(working: ReadSignal<f32>, col: usize, sign: f32) -> impl Fn(f32) + 'static {
    move |px| {
        let width = working.get_untracked();
        if width > 0.0 {
            heca_grid_ui::intent::send(
                Intent::new("resize_column_by")
                    .arg("col_idx", col.into())
                    .arg("delta", f64::from(sign * px / width).into()),
            );
        }
    }
}
