//! The grab zones between columns and between panes, which resize them when dragged.

use std::cell::Cell;
use std::rc::Rc;

use super::{WorkspaceSeams, dividers};
use heca_grid_ui::widgets::Splitter;

/// The grab zone of one edge, which tells the seams how far it was dragged.
pub(super) fn build_edge(
    seams: &WorkspaceSeams,
    working: &Rc<Cell<f32>>,
    edge: dividers::Edge,
) -> Splitter {
    match edge {
        dividers::Edge::Column { col } => {
            Splitter::vertical().on_resize(column_resize(seams, working, col, 1.0))
        }
        // The column's left border: dragging it left makes the column wider.
        dividers::Edge::ColumnStart { col } => {
            Splitter::vertical().on_resize(column_resize(seams, working, col, -1.0))
        }
        dividers::Edge::Pane { col, pane } => {
            let resize = seams.resize_pane.clone();
            Splitter::horizontal().on_resize(move |px| resize(col, pane, px as f64))
        }
    }
}

/// What a drag on an edge of column `col` does: a drag of `px` changes its width by `px` times
/// `sign`, as a share of the working width.
fn column_resize(
    seams: &WorkspaceSeams,
    working: &Rc<Cell<f32>>,
    col: usize,
    sign: f32,
) -> impl Fn(f32) + 'static {
    let (resize, working) = (seams.resize_column.clone(), working.clone());
    move |px| {
        let width = working.get();
        if width > 0.0 {
            resize(col, f64::from(sign * px / width));
        }
    }
}
