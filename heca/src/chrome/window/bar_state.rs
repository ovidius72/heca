//! **What the bars show, mirrored into the chrome store once a frame** — so a bar item binds a
//! signal and follows a change in place, and the tree is not rebuilt for it.
//!
//! The same split as the rest of the store: the session and the app are the truth, this is the
//! reactive copy a widget reads. Every value is written by a guarded setter, so a frame in which
//! nothing changed repaints nothing.

use crate::app_state::AppState;
use heca_grid_ui::DotStripState;

/// Write the bars' values from the app: the status line, the shown workspace's name, this window's
/// title and the window it follows, and the dots for the columns.
pub(super) fn sync_bar_state(state: &AppState) {
    let bars = &state.chrome_state.bars;
    bars.set_status(crate::chrome::chrome_status_segments(state));
    let layout = state.layout();
    let workspace = layout.active_workspace();
    // The name is the session's own answer, so the bar and the sidebar can never disagree.
    bars.set_workspace_name(workspace.as_ref().map(|ws| ws.label()));
    bars.set_window(
        state.client.title.clone(),
        state
            .client
            .following()
            .and_then(|id| state.windows.iter().find(|window| window.id == id))
            .map(|window| window.title.clone()),
    );
    bars.set_dots(workspace.map_or_else(DotStripState::default, |ws| {
        let scroll = ws.scroll();
        column_dots(
            scroll.area(),
            scroll.columns_with_positions().into_iter().map(|column| {
                (
                    column.rect,
                    column
                        .panes
                        .iter()
                        .any(|pane| Some(pane.id) == state.focused_pane),
                )
            }),
        )
    }));
}

/// **The columns as dots, and the stretch of them in view** — each `(rect, active)` is one column,
/// left to right, `rect` where it is laid out and `area` the box they are viewed through.
///
/// The window is in column units, and fractional: where the left and right edges of the area fall
/// along the strip of columns. An edge inside a column is that column's index plus how far across it
/// the edge is, so a half-scrolled column is half in the window; an edge in the gap between two
/// columns is the start of the next one.
fn column_dots(
    area: heca_core::layout::Rectangle,
    columns: impl Iterator<Item = (heca_core::layout::Rectangle, bool)>,
) -> DotStripState {
    let columns: Vec<(heca_core::layout::Rectangle, bool)> = columns.collect();
    let spans: Vec<(f64, f64)> = columns
        .iter()
        .map(|(rect, _)| (rect.loc.x, rect.loc.x + rect.size.w))
        .collect();
    DotStripState {
        lit: columns.iter().map(|(_, active)| *active).collect(),
        window: (
            position_along(area.loc.x, &spans),
            position_along(area.loc.x + area.size.w, &spans),
        ),
    }
}

/// Where `x` falls along the strip of columns `spans` (each `(left, right)`), in column units.
fn position_along(x: f64, spans: &[(f64, f64)]) -> f32 {
    for (index, &(left, right)) in spans.iter().enumerate() {
        if x < left {
            // In the gap before this column, or before the first: the start of this column.
            return index as f32;
        }
        if x <= right {
            let across = (x - left) / (right - left).max(f64::EPSILON);
            return index as f32 + across as f32;
        }
    }
    spans.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use heca_core::layout::types::{Point, Rectangle, Size};

    fn area() -> Rectangle {
        Rectangle::new(Point::new(0.0, 0.0), Size::new(1000.0, 800.0))
    }

    /// Four columns of 488 with 8 between them, the first starting at `x`.
    fn columns(x: f64) -> Vec<(Rectangle, bool)> {
        (0..4)
            .map(|i| {
                (
                    Rectangle::new(
                        Point::new(x + 496.0 * f64::from(i), 8.0),
                        Size::new(488.0, 784.0),
                    ),
                    i == 1,
                )
            })
            .collect()
    }

    /// Two columns fill the area, the others are past it: the window is the first two, and the
    /// focused column's dot is the lit one.
    #[test]
    fn the_window_is_the_columns_the_area_shows() {
        let state = column_dots(area(), columns(8.0).into_iter());
        assert_eq!(state.lit, [false, true, false, false]);
        assert_eq!(state.window, (0.0, 2.0));
    }

    /// Scrolled so the first column is mostly gone and the third half in: the window starts inside
    /// the first dot and ends half way across the third.
    #[test]
    fn a_half_scrolled_column_is_half_in_the_window() {
        let (start, end) = column_dots(area(), columns(-300.0).into_iter()).window;
        assert!(
            (start - 0.615).abs() < 0.01,
            "starts inside the first: {start}"
        );
        assert!((end - 2.63).abs() < 0.01, "ends inside the third: {end}");
    }

    /// An edge in the gap between columns is the start of the next; past the last, the count.
    #[test]
    fn an_edge_between_columns_or_past_them_is_a_whole_column() {
        let spans = [(0.0, 100.0), (110.0, 210.0)];
        assert_eq!(position_along(105.0, &spans), 1.0, "in the gap");
        assert_eq!(position_along(-5.0, &spans), 0.0, "before the first");
        assert_eq!(position_along(500.0, &spans), 2.0, "past the last");
        assert_eq!(position_along(160.0, &spans), 1.5, "half across the second");
    }

    /// No columns, no dots and an empty window.
    #[test]
    fn no_columns_make_no_dots() {
        let state = column_dots(area(), std::iter::empty());
        assert!(state.lit.is_empty());
        assert_eq!(state.window, (0.0, 0.0));
    }
}
