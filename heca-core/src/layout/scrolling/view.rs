//! The view of a scrolling space: where it is looking, and the moves that change what it shows.

use super::*;

impl ScrollingRef<'_> {
    /// Current view position (column_x + view_offset).
    pub fn view_pos(&self) -> f64 {
        if self.space.columns.is_empty() {
            return 0.0;
        }
        let offset = if self.view.initial {
            self.compute_view_offset_for_column(self.view.active_column, None)
        } else {
            self.view.offset.current()
        };
        self.column_x(self.view.active_column) + offset
    }

    /// Target view position.
    pub fn target_view_pos(&self) -> f64 {
        if self.space.columns.is_empty() {
            return 0.0;
        }
        let offset = if self.view.initial {
            self.compute_view_offset_for_column(self.view.active_column, None)
        } else {
            self.view.offset.target()
        };
        self.column_x(self.view.active_column) + offset
    }

    /// Compute the view offset to fit a column into view.
    pub fn compute_view_offset_for_column(&self, idx: usize, prev_idx: Option<usize>) -> f64 {
        if self.space.is_centering_focused_column() {
            return self.compute_view_offset_centered(idx);
        }

        match self.space.options.center_focused_column {
            CenterFocusedColumn::Always => self.compute_view_offset_centered(idx),
            CenterFocusedColumn::OnOverflow => {
                let Some(prev_idx) = prev_idx else {
                    return self.compute_view_offset_fit(idx);
                };
                if prev_idx == idx {
                    return self.compute_view_offset_fit(idx);
                }

                // Check if both columns fit together.
                let source_idx = if prev_idx > idx {
                    (idx + 1).min(self.space.columns.len() - 1)
                } else {
                    idx.saturating_sub(1)
                };
                let source_x = self.column_x(source_idx);
                let source_w = self.column_width(source_idx);
                let target_x = self.column_x(idx);
                let target_w = self.column_width(idx);

                let total_width = if source_x < target_x {
                    target_x - source_x + target_w
                } else {
                    source_x - target_x + source_w
                };

                if total_width <= self.area().size.w {
                    self.compute_view_offset_fit(idx)
                } else {
                    self.compute_view_offset_centered(idx)
                }
            }
            CenterFocusedColumn::Never => self.compute_view_offset_fit(idx),
        }
    }

    fn compute_view_offset_fit(&self, idx: usize) -> f64 {
        let col_x = self.column_x(idx);
        let col_w = self.column_width(idx);
        let mode = self
            .columns
            .get(idx)
            .map(|c| c.sizing_mode())
            .unwrap_or(SizingMode::Normal);

        if mode.is_fullscreen() {
            return 0.0;
        }

        // The area is already inside its padding, so a column brought into view may touch its
        // edge: the space kept at the edges is the padding, never the gap between columns.
        let area = self.area();

        // Use the stored seed: target_view_pos itself derives this fit for a fresh view.
        compute_new_view_offset(
            self.column_x(self.view.active_column) + self.view.offset.target() + area.loc.x,
            area.size.w,
            col_x,
            col_w,
        ) - area.loc.x
    }

    fn compute_view_offset_centered(&self, idx: usize) -> f64 {
        let col_w = self.column_width(idx);
        let mode = self
            .columns
            .get(idx)
            .map(|c| c.sizing_mode())
            .unwrap_or(SizingMode::Normal);

        if mode.is_fullscreen() {
            return self.compute_view_offset_fit(idx);
        }

        let area = self.area();

        // Columns wider than view are left-aligned.
        if area.size.w <= col_w {
            return self.compute_view_offset_fit(idx);
        }

        -(area.size.w - col_w) / 2.0 - area.loc.x
    }

    /// Check if any animations are ongoing.
    pub fn are_animations_ongoing(&self) -> bool {
        self.view.offset.is_animation_ongoing() || self.view.motion.is_animating()
    }
}

impl ScrollingMut<'_> {
    /// Activate a column and animate the view to bring it into view.
    /// NIRI behavior: focus changes scroll the viewport.
    pub fn activate_column(&mut self, idx: usize) {
        self.view.activate_column(&*self.space, idx);
    }

    /// Scroll the view (statically) so the active column is on-screen. Mirrors the
    /// re-fit that [`update_working_area`](Self::update_working_area) does on a
    /// window resize — used after a manual column resize that pushes the active
    /// column's edge off the viewport, and when re-focusing an already-active
    /// column that was scrolled out of view. A column wider than the viewport
    /// is left-aligned; use [`scroll_view`](Self::scroll_view) to pan across its
    /// overflow. No-op while a view animation/gesture is in flight.
    pub fn ensure_active_column_visible(&mut self) {
        self.view.ensure_active_column_visible(&*self.space);
    }

    /// Pan the view horizontally by `delta` logical px (positive = reveal content
    /// to the **right**), clamped to the content bounds so it never scrolls the
    /// whole layout off-screen. Lets the user reach column overflow / content
    /// scrolled past an edge. Snaps statically for responsiveness; no-op when
    /// all columns already fit the viewport.
    pub fn scroll_view(&mut self, delta: f64) {
        if self.space.columns.is_empty() {
            return;
        }
        let area = self.area();
        let last = self.space.columns.len() - 1;
        let first_left = self.reader().column_x(0);
        let last_right = self.reader().column_x(last) + self.reader().column_width(last);
        // Everything fits → nothing to scroll.
        if last_right - first_left <= area.size.w {
            return;
        }
        // view_pos() is where the panes area's left edge falls in column space; the area the
        // columns are laid out in starts `area.loc.x` (its padding) further right.
        let min_view = first_left - area.loc.x; // column 0 at the area's left edge
        let max_view = last_right - area.loc.x - area.size.w; // last column at its right edge
        let new_view = (self.reader().view_pos() + delta).clamp(min_view, max_view);
        let new_offset = new_view - self.reader().column_x(self.view.active_column);
        self.view.offset = ViewOffset::Static(new_offset);
    }

    /// Pan the view for a drag held at the window's edge. Unlike [`scroll_view`](Self::scroll_view)
    /// it may reveal every column before the active one, and scrolls until the last column's edge
    /// meets the right edge of the area (plus a gap of padding) — a drag has to be able to reach
    /// any column to drop on it.
    pub fn edge_scroll(&mut self, delta: f64) {
        if self.space.columns.is_empty() {
            return;
        }
        let area = self.area();
        let last = self.space.columns.len() - 1;
        let active_x = self.reader().column_x(self.view.active_column);
        let last_right = self.reader().column_x(last) + self.reader().column_width(last);
        // As offsets from the active column: from the first column at the area's left edge…
        let min_view = -active_x - area.loc.x;
        // …to the last column at its right edge.
        let max_view = (last_right - area.loc.x - area.size.w - active_x).max(min_view);
        let current = self.view.offset.current();
        let new_off = (current + delta).clamp(min_view, max_view);
        self.view.offset.offset(new_off - current);
    }

    /// Align the view so the active column is fully visible.
    /// If the column is off-screen, animate the view to bring it into view.
    pub fn align_view_to_active_column(&mut self) {
        self.view.align_to_active(&*self.space);
    }

    /// Update the working area (e.g., on resize).
    ///
    /// The view is fitted to the new area at once when it rests, and a slide under way is sent on to
    /// where the active column sits in the new area — a slide aimed while the area was another size
    /// would otherwise come to rest with the column partly outside (a sidebar shown while a new
    /// column slides in left it under the sidebar).
    pub fn update_working_area(&mut self, working_area: Rectangle) {
        self.view.area = working_area;
        if self.space.columns.is_empty() {
            return;
        }
        match &self.view.offset {
            ViewOffset::Static(_) => {
                let offset = self
                    .reader()
                    .compute_view_offset_for_column(self.view.active_column, None);
                self.view.offset = ViewOffset::Static(offset);
            }
            ViewOffset::Animation(_) => self.view.align_to_active(&*self.space),
            ViewOffset::Gesture(_) => {}
        }
    }

    /// Advance animations for all columns, panes, and the view offset.
    pub fn advance_animations(&mut self) {
        // Advance view offset animation.
        if let ViewOffset::Animation(anim) = &self.view.offset
            && anim.is_done()
        {
            self.view.offset = ViewOffset::Static(anim.target());
        }

        // Forget the slides that finished, and those of columns and panes that are gone.
        let space = &*self.space;
        self.view.motion.advance(
            |id| space.columns.iter().any(|c| c.id == id),
            |id| {
                space
                    .columns
                    .iter()
                    .any(|c| c.panes.iter().any(|p| p.id == id))
            },
        );
    }
}

impl ScrollView {
    /// Commit the same initial fit reads already use before a mutation changes the scroll.
    pub(crate) fn initialize(&mut self, space: &ScrollingSpace) {
        if !self.initial {
            return;
        }
        if !space.columns.is_empty() {
            let offset = space
                .through(self)
                .compute_view_offset_for_column(self.active_column, None);
            self.offset = ViewOffset::Static(offset);
        }
        self.initial = false;
    }

    /// Make column `idx` of `space` the active one, easing the view to bring it on screen. An
    /// already-active column is re-fitted, so re-focusing one scrolled out of view reveals it.
    pub(crate) fn activate_column(&mut self, space: &ScrollingSpace, idx: usize) {
        if idx >= space.columns.len() {
            return;
        }
        self.initialize(space);
        if self.active_column == idx {
            self.ensure_active_column_visible(space);
            return;
        }

        let prev_idx = self.active_column;
        let (new_offset, new_col_x, old_col_x) = {
            let now = space.through(self);
            (
                now.compute_view_offset_for_column(idx, Some(prev_idx)),
                now.column_x(idx),
                now.column_x(prev_idx),
            )
        };

        // Offset the view to account for column position change.
        self.offset.offset(old_col_x - new_col_x);

        // Animate to new view offset.
        let pixel = 1.0 / self.scale;
        let to_diff = new_offset - self.offset.target();
        if to_diff.abs() < pixel {
            self.offset.offset(to_diff);
        } else {
            self.offset = ViewOffset::Animation(Animation::new(
                self.offset.current(),
                new_offset,
                AnimationConfig::default(),
            ));
        }

        self.active_column = idx;
        self.activate_prev_on_removal = None;
    }

    /// Fit the active column on screen, statically. Nothing happens while the view is easing.
    fn ensure_active_column_visible(&mut self, space: &ScrollingSpace) {
        if !space.columns.is_empty() && self.offset.is_static() {
            let offset = space
                .through(self)
                .compute_view_offset_for_column(self.active_column, None);
            self.offset = ViewOffset::Static(offset);
        }
    }
}
