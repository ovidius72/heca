//! Row coverage for retained terminal texture copies.
use heca_core::backend::{TerminalDamage, TerminalRowRange};

/// Sort and coalesce adjacent/overlapping row ranges into a minimal set.
pub fn merge_row_ranges(mut ranges: Vec<TerminalRowRange>) -> Vec<TerminalRowRange> {
    ranges.retain(|r| r.end > r.start);
    ranges.sort_by_key(|r| r.start);
    let mut merged: Vec<TerminalRowRange> = Vec::with_capacity(ranges.len());
    for r in ranges {
        match merged.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => merged.push(r),
        }
    }
    merged
}

/// **The rows to draw for a copy of `damage`**: each damaged range with the row on either side of
/// it, within the `rows` there are. A copied band begins and ends on whole pixels and a row seldom
/// does, so the pixels at a band's edges belong partly to the next row: that row is drawn too —
/// its background and whatever its letters reach into — or the copy would lay a seam of empty
/// pixels into the retained picture.
pub(super) fn rows_to_draw(damage: &TerminalDamage, rows: usize) -> TerminalDamage {
    match damage {
        TerminalDamage::Rows(ranges) => TerminalDamage::Rows(merge_row_ranges(
            ranges
                .iter()
                .filter(|range| range.start < range.end && range.start < rows)
                .map(|range| {
                    TerminalRowRange::new(
                        range.start.saturating_sub(1),
                        range.end.saturating_add(1).min(rows),
                    )
                })
                .collect(),
        )),
        whole => whole.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_or_out_of_grid_ranges_do_not_grow_into_visible_rows() {
        let damage = TerminalDamage::Rows(vec![
            TerminalRowRange::new(1, 1),
            TerminalRowRange::new(10, usize::MAX),
        ]);
        assert_eq!(rows_to_draw(&damage, 10), TerminalDamage::Rows(vec![]));
    }

    /// **The rows next to a copied band are drawn with it**: its edges round out to whole pixels that
    /// belong partly to them, so without them the copy would leave a seam of empty pixels.
    #[test]
    fn the_rows_next_to_a_damaged_band_are_drawn_with_it() {
        let damage = TerminalDamage::Rows(vec![
            TerminalRowRange::new(3, 5),
            TerminalRowRange::new(6, 7),
        ]);
        assert_eq!(
            rows_to_draw(&damage, 10),
            TerminalDamage::Rows(vec![TerminalRowRange::new(2, 8)])
        );
    }

    #[test]
    fn the_rows_drawn_stay_within_the_grid() {
        let damage = TerminalDamage::Rows(vec![
            TerminalRowRange::new(0, 1),
            TerminalRowRange::new(9, 10),
        ]);
        assert_eq!(
            rows_to_draw(&damage, 10),
            TerminalDamage::Rows(vec![
                TerminalRowRange::new(0, 2),
                TerminalRowRange::new(8, 10)
            ])
        );
    }
}
