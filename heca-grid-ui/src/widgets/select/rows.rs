//! Option paths and the visual rows used for sizing, navigation and picking.

use super::*;

impl Select {
    /// Finds the options in the list (each new one joins it once) and records their paths.
    pub(super) fn gather_options(&mut self) {
        let (group, options) = (self.group.clone(), self.options.clone());
        let mut rows = std::mem::take(&mut self.rows);
        let mut index = 0;
        if let Some(list) = self.list_mut() {
            options.refresh(list.base_mut(), &group, &mut |_, path| {
                if let Some(row) = rows.get_mut(index) {
                    path.clone_into(row);
                } else {
                    rows.push(path.to_vec());
                }
                index += 1;
            });
        }
        rows.truncate(index);
        self.rows = rows;
    }

    pub(super) fn size_list(&self) {
        let Some(viewport) = self.base.layout_viewport() else {
            return;
        };
        let b = self.base.bounds;
        let gap = 2.0 * f64::from(metrics().select.panel_gap.resolve(self.base.font));
        let space_below = (viewport.h - (b.loc.y + b.size.h) - gap).max(0.0);
        let space_above = (b.loc.y - gap).max(0.0);
        let Some(list) = self.list() else { return };
        let padding = 2.0 * f64::from(metrics().select.panel_padding.resolve(self.base.font));
        let room = (space_above.max(space_below) - padding).max(0.);
        // The layer chooses the side. Cap the region at a whole option, counting all
        // intervening content (including dividers) in both the height and child count.
        let mut extent_to_show = 0.;
        for (_, count, extent) in self.visual_rows(list.base()).take(MAX_VISIBLE) {
            let height = if extent > 0. {
                extent
            } else {
                count as f64 * f64::from(self.base.font) * metrics().select.row_height_ratio
            };
            if height > room {
                if extent_to_show == 0. {
                    extent_to_show = room;
                }
                break;
            }
            extent_to_show = height;
        }
        let limit = crate::style::Length::Px((extent_to_show + padding) as f32);
        if self.list_height.get_untracked() != limit {
            self.list_height.set(limit);
            self.base.mark_needs_layout();
        }
    }

    /// Map the list's visual order back to the same Choice indices used by pointer and commit.
    /// Gather visits direct children in tree order, so their paths are already sorted.
    fn visual_rows<'a>(&'a self, list: &'a Base) -> impl Iterator<Item = (usize, usize, f64)> + 'a {
        crate::widgets::ScrollRegion::content_extents(list).filter_map(|(index, count, extent)| {
            self.rows
                .binary_search_by_key(&Some(index), |path| path.first().copied())
                .ok()
                .map(|choice| (choice, count, extent))
        })
    }

    pub(super) fn adjacent_row(&self, down: bool) -> Option<usize> {
        let cursor = self.cursor();
        let mut rows = self
            .visual_rows(self.list()?.base())
            .map(|(i, _, _)| i)
            .filter(|&i| self.options.enabled_at(i))
            .peekable();
        let first = rows.peek().copied();
        let mut previous = None;
        while let Some(row) = rows.next() {
            if Some(row) == cursor {
                return Some(if down { rows.next() } else { previous }.unwrap_or(row));
            }
            previous = Some(row);
        }
        // A hidden choice has no visual neighbor. Enter from the corresponding end.
        if down { first } else { previous }
    }

    /// **The option under the pointer**, asked of the framework: hover is marked along the
    /// target's ancestor chain before an event is delivered, so the row answering `hovered` is the
    /// row the user sees there — never row arithmetic, never a hit-test of this widget's own. A
    /// row scrolled out of the panel is under no point the panel shows.
    pub(super) fn pointed_row(&self) -> Option<usize> {
        let list = self.list()?;
        self.rows.iter().enumerate().find_map(|(i, row)| {
            let node = crate::node_at(list, row)?;
            (node.base().hovered() && self.options.enabled_node_at(i, node.base().focus_id()))
                .then_some(i)
        })
    }
}
