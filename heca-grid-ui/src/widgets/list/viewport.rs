//! Measured rows, the visible window and the selection it follows.

use super::*;

impl<T: Clone + Eq + std::hash::Hash + 'static> List<T> {
    /// Move the selection by one row, the keyboard's way: it brings the row into view.
    pub(super) fn step(&mut self, down: bool) {
        let len = self.items.with_untracked(Vec::len);
        if len == 0 {
            return;
        }
        let next = match self.selected.current() {
            None => 0,
            Some(at) if down => at.saturating_add(1).min(len - 1),
            Some(at) => at.saturating_sub(1).min(len - 1),
        };
        self.selected.user_changed(Some(next));
    }

    /// The viewport's height: the list's own box.
    fn viewport_h(&self) -> f64 {
        self.base.bounds.size.h
    }

    /// After a layout: follow the measured height, then build the items the viewport now shows.
    pub(super) fn place_window(&mut self) {
        let len = self.items.with_untracked(Vec::len);
        let mut offset = f64::from(self.scroll.get_untracked());
        let visible = self.base.visible_rows();
        let requested = visible.unwrap_or_default().min(len);
        {
            let rows = self.measured.borrow();
            let above = self.above.get_untracked();
            let local = offset - above;
            if visible.is_some()
                && let Some(height) = window::measured_height(&rows, local, requested)
            {
                self.base.measure_rows(Some(height));
            }
            if !rows.is_empty() {
                let total: f64 = rows.iter().sum();
                self.item_h = (total / rows.len() as f64).round();
                // Re-estimating the spacer must not scroll the visible row out
                // of the window. Keep the same point in the measured content.
                if (0.0..total).contains(&local) {
                    let adjusted = self.window.get_untracked().0 as f64 * self.item_h + local;
                    if adjusted != offset {
                        offset = adjusted;
                        self.scroll.set(offset as f32);
                    }
                }
            }
        }
        let (first, last) = self.window.get_untracked();
        if let Some(at) = self.pending_row {
            if at >= len || (first..last).contains(&at) {
                self.pending_row = None;
            } else if self.item_h > 0.
                && let Some(to) = window::reveal(at, self.item_h, offset, self.viewport_h())
            {
                offset = to;
                self.scroll.set(to as f32);
            }
        }
        let (start, end, above, below) = if self.item_h > 0.0 {
            let item_h = self.item_h;
            let (start, end) = window::window(len, item_h, offset, self.viewport_h());
            // A live limit can grow beyond the old window. Measure its new rows
            // before settling, without letting overscan change the cap on scroll.
            let start = start.min(len - requested);
            let end = end.max((start + requested.saturating_add(window::OVERSCAN)).min(len));
            (
                start,
                end,
                start as f64 * item_h,
                (len - end) as f64 * item_h,
            )
        } else {
            // Nothing measured yet: build the items that will show — as many as it shows, or the
            // first few — and measure them; no room is guessed for the rest until then, so the
            // first frame is already as tall as the list will be.
            let first = visible.unwrap_or(window::OVERSCAN + 1).min(len);
            (0, first, 0.0, 0.0)
        };
        let mut moved = false;
        if self.window.get_untracked() != (start, end) {
            self.window.set((start, end));
            moved = true;
        }
        if self.above.get_untracked() != above || self.below.get_untracked() != below {
            self.above.set(above);
            self.below.set(below);
            moved = true;
        }
        if moved {
            self.base.mark_needs_layout();
            crate::component::request_frame();
        }
    }

    /// A selection moved by anything but the pointer brings its row into view; one the pointer moved
    /// does not. A row not built yet is scrolled to by the estimate, and brings itself exactly into
    /// view once built.
    pub(super) fn follow_selection(&mut self, now: Option<usize>) {
        let by_keyboard = !self.pointed.replace(false);
        self.by_keyboard.set(by_keyboard);
        let (start, end) = self.window.get_untracked();
        self.pending_row = now.filter(|at| by_keyboard && !(start..end).contains(at));
        // An overscan row is built but can still be outside the clip. The
        // region reveals it during layout, even when the window stays put.
        if by_keyboard && now.is_some() {
            self.base.mark_needs_layout();
            crate::component::request_frame();
        }
    }
}
