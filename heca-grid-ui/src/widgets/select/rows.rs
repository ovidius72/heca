//! Option paths and the visual rows used for sizing, navigation and picking.

use super::*;
use std::ops::ControlFlow;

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

    /// **Cap the list at the options it shows**: [`MAX_VISIBLE`] at most, and no more than fit on
    /// the side its layer hangs from. Its scrollbar's room is kept whether it scrolls or not, so a
    /// lower cap never widens the control.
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
        let mut options = 0;
        self.visit_visual_rows(list.base(), |_, count, extent| {
            let height = if extent > 0. {
                extent
            } else {
                count as f64 * f64::from(self.base.font) * metrics().select.row_height_ratio
            };
            if height > room {
                if extent_to_show == 0. {
                    extent_to_show = room;
                }
                return ControlFlow::Break(());
            }
            extent_to_show = height;
            options += 1;
            if options == MAX_VISIBLE {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        let limit = crate::style::Length::Px((extent_to_show + padding) as f32);
        if self.list_height.get_untracked() != limit {
            self.list_height.set(limit);
            self.base.mark_needs_layout();
        }
    }

    /// Map the list's visual order back to the same Choice indices used by pointer and commit.
    /// Gather visits children in tree order, so their full paths are already sorted.
    fn visit_visual_rows(
        &self,
        list: &Base,
        mut visit: impl FnMut(usize, usize, f64) -> ControlFlow<()>,
    ) {
        crate::widgets::ScrollRegion::visit_projected_content(
            list,
            |path, count, extent| match self.rows.binary_search_by(|row| row.as_slice().cmp(path)) {
                Ok(choice) => visit(choice, count, extent),
                Err(_) => ControlFlow::Continue(()),
            },
        );
    }

    pub(super) fn adjacent_row(&self, down: bool) -> Option<usize> {
        let cursor = self.cursor();
        let mut first = None;
        let mut previous = None;
        let mut found = None;
        self.visit_visual_rows(self.list()?.base(), |row, _, _| {
            if !self.options.enabled_at(row) {
                return ControlFlow::Continue(());
            }
            first.get_or_insert(row);
            if down && previous.is_some() && previous == cursor {
                found = Some(row);
                return ControlFlow::Break(());
            }
            if !down && Some(row) == cursor {
                found = previous.or(Some(row));
                return ControlFlow::Break(());
            }
            previous = Some(row);
            ControlFlow::Continue(())
        });
        // A hidden choice has no visual neighbor. Enter from the corresponding end.
        found.or_else(|| match (down, previous == cursor) {
            (true, false) => first,
            _ => previous,
        })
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
