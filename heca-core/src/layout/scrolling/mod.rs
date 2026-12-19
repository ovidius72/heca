use super::animation::{Animation, AnimationConfig};
use super::column::{Column, Pane};
use super::types::*;
use super::view_offset::{ViewOffset, compute_new_view_offset};
use super::window_view::ScrollView;

mod effect;
mod pane_effect;
pub use effect::{ColumnEffect, Positions};
pub use pane_effect::{PaneEffect, SpaceEffect};
pub use places::{Place, PlaceKind};

/// Minimum width (logical px) a column may be shrunk to by a manual resize, so a
/// column never becomes a thin line.
pub const MIN_COLUMN_WIDTH: f64 = 150.0;

/// **The least width the scrolling area keeps**, as the measure a layout builder takes — the same
/// [`MIN_COLUMN_WIDTH`], so a window too narrow for its sidebars still keeps one column of room.
pub fn least_column_width() -> heca_theme::theme::Space {
    heca_theme::theme::Space::Px(MIN_COLUMN_WIDTH as f32)
}
/// The smallest share of the area a column's width may be given as a proportion — a floor for
/// the share that resolves to [`MIN_COLUMN_WIDTH`], so a very wide area never asks for none.
pub const MIN_COLUMN_SHARE: f64 = 0.01;

/// Which way along the columns a pane moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
}

/// The columns of panes in one workspace — **the content every window shares**.
///
/// This is heca's equivalent of NIRI's `ScrollingSpace<W>`: columns are arranged left-to-right
/// with gaps. Where a window is looking at them — the scroll offset, the active column, the box
/// they are laid out in — is not here: it is a [`ScrollView`], held by the window. Anything that
/// needs both goes through [`ScrollingRef`] / [`ScrollingMut`], made with
/// [`through`](Self::through) / [`through_mut`](Self::through_mut).
#[derive(Debug, Clone)]
pub struct ScrollingSpace {
    /// Columns of panes.
    pub columns: Vec<Column>,
    /// Layout options.
    pub options: LayoutOptions,
}

/// A [`ScrollingSpace`] as one window sees it: the reads that need a view.
#[derive(Clone, Copy)]
pub struct ScrollingRef<'a> {
    space: &'a ScrollingSpace,
    view: &'a ScrollView,
}

/// A [`ScrollingSpace`] as one window sees it: the moves, which change the content and move the
/// view with it.
pub struct ScrollingMut<'a> {
    space: &'a mut ScrollingSpace,
    view: &'a mut ScrollView,
}

impl ScrollingSpace {
    pub fn new(options: LayoutOptions) -> Self {
        Self {
            columns: Vec::new(),
            options,
        }
    }

    /// This space as the window holding `view` sees it.
    pub fn through<'a>(&'a self, view: &'a ScrollView) -> ScrollingRef<'a> {
        ScrollingRef { space: self, view }
    }

    /// This space, moved by the window holding `view`.
    pub fn through_mut<'a>(&'a mut self, view: &'a mut ScrollView) -> ScrollingMut<'a> {
        view.initialize(self);
        ScrollingMut { space: self, view }
    }

    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }

    /// A new column holding `pane`, at the layout's
    /// [`default_column_width`](LayoutOptions::default_column_width).
    pub fn new_column(&self, id: ColumnId, pane: Pane) -> Column {
        Column::new(id, pane, self.options.default_column_width)
    }

    /// Where pane `pane_id` sits: its column index and its row within that column.
    pub fn pane_indices(&self, pane_id: PaneId) -> Option<(usize, usize)> {
        self.columns.iter().enumerate().find_map(|(ci, col)| {
            col.panes
                .iter()
                .position(|p| p.id == pane_id)
                .map(|pi| (ci, pi))
        })
    }

    fn is_centering_focused_column(&self) -> bool {
        self.options.center_focused_column == CenterFocusedColumn::Always
            || (self.options.always_center_single_column && self.columns.len() <= 1)
    }
}

impl<'a> ScrollingRef<'a> {
    /// **How wide column `idx` is on screen** — worked out from the column's width and the box it
    /// is laid out in each time it is asked, so it is never out of date and the shared content
    /// holds no window's pixels.
    pub fn column_width(&self, idx: usize) -> f64 {
        self.space.columns.get(idx).map_or(0.0, |column| {
            column.resolve_width(self.area().size.w, self.space.options.gap_between())
        })
    }

    /// X position of each column (cumulative, starting at 0), and one past the last.
    pub fn column_xs(&self) -> impl Iterator<Item = f64> + '_ {
        let gap = self.space.options.gap_between();
        let mut x = 0.0;
        let widths = (0..self.space.columns.len())
            .map(|idx| self.column_width(idx))
            .chain(std::iter::once(0.0));
        widths.map(move |width| {
            let rv = x;
            x += width + gap;
            rv
        })
    }

    /// X position of a specific column.
    pub fn column_x(&self, idx: usize) -> f64 {
        self.column_xs().nth(idx).unwrap_or(0.0)
    }

    /// How tall each pane of column `col_idx` is.
    pub fn pane_heights(&self, col_idx: usize) -> Vec<f64> {
        self.space
            .columns
            .get(col_idx)
            .map_or_else(Vec::new, |column| {
                column.pane_heights(self.area().size.h, self.space.options.gap_between())
            })
    }

    /// Compute the Y offset of a pane within a column.
    pub fn pane_y_in_column(&self, col_idx: usize, pane_idx: usize) -> f64 {
        let gap = self.space.options.gap_between();
        let mut y = 0.0;
        for height in self.pane_heights(col_idx).iter().take(pane_idx) {
            y += height + gap;
        }
        y
    }

    pub(super) fn capture_column_positions(&self) -> Vec<(ColumnId, f64)> {
        self.column_xs()
            .zip(self.space.columns.iter())
            .map(|(x, col)| (col.id, x))
            .collect()
    }

    /// **The box the columns are laid out in** — the panes area with its padding taken off
    /// ([`Padding`](heca_theme::Padding), CSS `padding`). Every read of where the columns go asks
    /// here.
    pub fn area(&self) -> Rectangle {
        self.space.options.working_area(self.view.area)
    }

    /// Index of the column the window has focused.
    pub fn active_column_idx(&self) -> usize {
        self.view.active_column
    }

    pub fn active_column(&self) -> Option<&'a Column> {
        self.space.columns.get(self.view.active_column)
    }

    /// The row of the focused pane in column `col_idx` for this window: the pane the view points at
    /// by id, or the first when it points at none or at a pane that is gone. `None` for a missing
    /// or empty column.
    pub fn active_pane_row(&self, col_idx: usize) -> Option<usize> {
        let col = self.space.columns.get(col_idx)?;
        if col.panes.is_empty() {
            return None;
        }
        let row = self
            .view
            .focused_pane(col.id)
            .and_then(|id| col.panes.iter().position(|p| p.id == id))
            .unwrap_or(0);
        Some(row)
    }

    pub fn active_pane(&self) -> Option<&'a Pane> {
        let col_idx = self.view.active_column;
        let row = self.active_pane_row(col_idx)?;
        self.space.columns.get(col_idx)?.panes.get(row)
    }

    /// Get all panes with their render positions.
    pub fn panes_with_positions(&self) -> Vec<(PaneId, Rectangle)> {
        self.laid_out_columns()
            .into_iter()
            .flat_map(|col| col.panes)
            .map(|p| (p.id, p.rect))
            .collect()
    }

    /// **Where each column is on screen**, with the panes inside it — one walk, so a caller asking
    /// about a column and a caller asking about a pane cannot disagree about where either sits.
    ///
    /// The column geometry was always computed here and then thrown away: only the pane rects came
    /// out, and anything wanting a column's box had to rebuild the same arithmetic from
    /// [`column_x`](Self::column_x), the render offset, the view offset and the gaps.
    pub fn columns_with_positions(&self) -> Vec<LaidOutColumn> {
        self.laid_out_columns()
    }

    /// The one walk both public views are built on.
    fn laid_out_columns(&self) -> Vec<LaidOutColumn> {
        let view_off = Point::new(-self.view_pos(), 0.0);
        let gap = self.space.options.gap_between();

        self.space
            .columns
            .iter()
            .enumerate()
            .map(|(col_idx, col)| {
                let col_pos = Point::new(
                    self.column_x(col_idx) + self.view.motion.column_offset(col.id),
                    0.0,
                );
                let mut pane_y = self.area().loc.y;
                let mut panes = Vec::with_capacity(col.panes.len());
                let width = self.column_width(col_idx);
                let heights = self.pane_heights(col_idx);

                for (pane_idx, pane) in col.panes.iter().enumerate() {
                    let height = heights
                        .get(pane_idx)
                        .copied()
                        .unwrap_or(self.area().size.h / col.panes.len().max(1) as f64);
                    let size = Size::new(width, height);

                    // **Flow, then transform.** The slot is where the column stacks this pane; the
                    // displacement is the pane's own, from a move animation or a drag in flight.
                    // They are returned apart because a container places its children by the first
                    // and the child carries the second — the same split CSS makes between layout
                    // and `transform`.
                    let displacement = self.view.motion.pane_offset(pane.id);
                    let slot = view_off + col_pos + Point::new(0.0, pane_y);
                    panes.push(LaidOutPane {
                        id: pane.id,
                        rect: Rectangle::new(slot + displacement, size),
                        slot: Rectangle::new(slot, size),
                        displacement,
                    });

                    pane_y += size.h + gap;
                }

                LaidOutColumn {
                    id: col.id,
                    idx: col_idx,
                    rect: enclosing(&panes).unwrap_or_else(|| {
                        // An empty column has no panes to span, so it is its own width at the top
                        // of the working area — the box it would occupy the moment one arrives.
                        Rectangle::new(
                            view_off + col_pos + Point::new(0.0, self.area().loc.y),
                            Size::new(width, 0.0),
                        )
                    }),
                    panes,
                }
            })
            .collect()
    }
}

impl std::ops::Deref for ScrollingRef<'_> {
    type Target = ScrollingSpace;

    fn deref(&self) -> &ScrollingSpace {
        self.space
    }
}

impl std::ops::Deref for ScrollingMut<'_> {
    type Target = ScrollingSpace;

    fn deref(&self) -> &ScrollingSpace {
        self.space
    }
}

impl ScrollingMut<'_> {
    /// The same space, for the reads that only look.
    pub fn reader(&self) -> ScrollingRef<'_> {
        ScrollingRef {
            space: self.space,
            view: self.view,
        }
    }

    /// Index of the column the window has focused.
    pub fn active_column_idx(&self) -> usize {
        self.view.active_column
    }

    /// **The box the columns are laid out in** — the panes area with its padding taken off
    /// ([`Padding`](heca_theme::Padding), CSS `padding`). Every read of where the columns go asks
    /// here.
    pub fn area(&self) -> Rectangle {
        self.space.options.working_area(self.view.area)
    }

    /// Current view position (column_x + view_offset).
    pub fn view_pos(&self) -> f64 {
        self.reader().view_pos()
    }

    pub fn active_pane(&self) -> Option<&Pane> {
        let col_idx = self.view.active_column;
        let row = self.reader().active_pane_row(col_idx)?;
        self.space.columns.get(col_idx)?.panes.get(row)
    }

    pub fn active_column_mut(&mut self) -> Option<&mut Column> {
        self.space.columns.get_mut(self.view.active_column)
    }

    /// Focus the pane at `row` of column `col_idx` for this window — by the pane's id, so it stays
    /// put when panes are added, removed or reordered around it.
    pub fn focus_pane_in(&mut self, col_idx: usize, row: usize) {
        if let Some(col) = self.space.columns.get(col_idx)
            && let Some(pane) = col.panes.get(row)
        {
            let (col_id, pane_id) = (col.id, pane.id);
            self.view.focus_pane(col_id, pane_id);
        }
    }

    /// Move the focus up one pane in the active column. `false` at the top, or with no pane.
    pub fn focus_up(&mut self) -> bool {
        let col_idx = self.view.active_column;
        match self.reader().active_pane_row(col_idx) {
            Some(row) if row > 0 => {
                self.focus_pane_in(col_idx, row - 1);
                true
            }
            _ => false,
        }
    }

    /// Move the focus down one pane in the active column. `false` at the bottom, or with no pane.
    pub fn focus_down(&mut self) -> bool {
        let col_idx = self.view.active_column;
        let last = self
            .space
            .columns
            .get(col_idx)
            .map_or(0, |c| c.panes.len().saturating_sub(1));
        match self.reader().active_pane_row(col_idx) {
            Some(row) if row < last => {
                self.focus_pane_in(col_idx, row + 1);
                true
            }
            _ => false,
        }
    }
}

/// **One column as it is laid out on screen**, and the panes stacked inside it.
///
/// `rect` spans the **slots** it holds — a column is the box its contents occupy in the layout, so
/// a pane being dragged away does not stretch the column it is leaving.
#[derive(Clone, Debug, PartialEq)]
pub struct LaidOutColumn {
    /// The column's own identity — stable across a split, unlike its index.
    pub id: ColumnId,
    /// Its position in the strip, for the actions that still address a column positionally.
    pub idx: usize,
    /// The box it occupies, in the same space [`ScrollingRef::panes_with_positions`] reports.
    pub rect: Rectangle,
    /// Its panes, top to bottom.
    pub panes: Vec<LaidOutPane>,
}

/// **One pane as it is laid out**, with its flow position and its own displacement kept apart.
///
/// `slot` is where its column stacks it; `displacement` is what a move animation or a drag in
/// flight has shifted it by; `rect` is the two together, which is where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaidOutPane {
    pub id: PaneId,
    /// Where it is drawn — `slot` plus `displacement`.
    pub rect: Rectangle,
    /// Where its column stacks it, before any displacement of its own.
    pub slot: Rectangle,
    /// Its own offset, from a move animation or a drag in flight.
    pub displacement: Point,
}

/// The smallest box containing every pane's **slot** — `None` when there are none.
fn enclosing(panes: &[LaidOutPane]) -> Option<Rectangle> {
    let mut it = panes.iter().map(|p| p.slot);
    let first = it.next()?;
    Some(it.fold(first, |acc, r| {
        let x = acc.loc.x.min(r.loc.x);
        let y = acc.loc.y.min(r.loc.y);
        let right = (acc.loc.x + acc.size.w).max(r.loc.x + r.size.w);
        let bottom = (acc.loc.y + acc.size.h).max(r.loc.y + r.size.h);
        Rectangle::new(Point::new(x, y), Size::new(right - x, bottom - y))
    }))
}

#[cfg(test)]
mod tests;

mod columns;
mod focus;
mod places;
mod resize;
mod view;
