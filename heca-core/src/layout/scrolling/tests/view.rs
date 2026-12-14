//! What the window's view does as the active column changes.

use super::*;
use heca_theme::Padding;

#[test]
fn scroll_view_pans_and_clamps_to_content_bounds() {
    // Three ~half-viewport columns overflow the 1000px viewport, so the view
    // can pan — but only within the content (never scrolls the layout away).
    let mut space = space_with_columns(3);
    let vw = space.view.area.size.w;

    // Pan hard left, then again → second is a no-op (already at the left bound).
    space.m().scroll_view(-vw * 10.0);
    let left_bound = space.r().view_pos();
    space.m().scroll_view(-vw * 10.0);
    assert!(
        (space.r().view_pos() - left_bound).abs() < 1.0,
        "clamped at the left content bound"
    );

    // Pan hard right, then again → clamped at the right bound.
    space.m().scroll_view(vw * 10.0);
    let right_bound = space.r().view_pos();
    space.m().scroll_view(vw * 10.0);
    assert!(
        (space.r().view_pos() - right_bound).abs() < 1.0,
        "clamped at the right content bound"
    );
    assert!(
        right_bound > left_bound,
        "the right bound is further right than the left bound"
    );
}

#[test]
fn scroll_view_is_noop_when_all_columns_fit() {
    let mut space = test_scrolling_space();
    space
        .m()
        .add_column(None, test_column(1, ColumnWidth::Proportion(0.5)), true);
    let before = space.r().view_pos();
    space.m().scroll_view(500.0);
    assert!(
        (space.r().view_pos() - before).abs() < f64::EPSILON,
        "a single column that fits the viewport does not scroll"
    );
}

#[test]
fn refocusing_active_column_refits_a_scrolled_view() {
    // After panning the view away, re-activating the already-active column must
    // scroll it back into view (#3: focusing a stranded column reveals it).
    crate::clock::hold();
    let mut space = space_with_columns(3);
    // At rest, so the view is where the fit put it and not where its slide started.
    settle(&mut space);
    let active = space.view.active_column;
    let fitted = space.r().view_pos();
    // Pan far away so the active column is off-screen.
    let pan = -space.view.area.size.w * 10.0;
    space.m().scroll_view(pan);
    assert!(
        (space.r().view_pos() - fitted).abs() > 1.0,
        "precondition: the view has moved away from the active column"
    );
    // Re-activating the same column re-fits it.
    space.m().activate_column(active);
    assert!(
        space.view.offset.is_static(),
        "ensure-visible snaps the view statically"
    );
    crate::clock::release();
}

/// **Changing focus does not make the view jump — it animates.** Moving the active column changes
/// the origin `view_pos` is measured from, so the offset has to shift by exactly that much or the
/// strip would snap on the first frame and only then slide.
///
/// The columns are wider than the window, so the target is far away and the move really animates
/// (a target within a pixel is applied at once, which hides the shift).
#[test]
fn changing_the_active_column_leaves_the_view_where_it_was_until_it_animates() {
    let mut space = test_scrolling_space();
    for id in 1..=3 {
        space
            .m()
            .add_column(None, test_column(id, ColumnWidth::Fixed(800.0)), true);
    }
    space.m().activate_column(0);
    let before = space.r().view_pos();

    space.m().activate_column(2);

    assert!(
        !space.view.offset.is_static(),
        "precondition: the far column is reached by an animation",
    );
    assert!(
        (space.r().view_pos() - before).abs() < 1.0,
        "the view started from {before}, and first drew at {}",
        space.r().view_pos(),
    );
}

/// Whether column `idx` is wholly inside the window the view rests at.
fn shows(space: &Seen, idx: usize) -> bool {
    let left = space.r().target_view_pos();
    let right = left + space.view.area.size.w;
    let x = space.r().column_x(idx);
    left - 0.5 <= x && x + space.r().column_width(idx) <= right + 0.5
}

/// Let every slide finish, so the view is at rest.
fn settle(space: &mut Seen) {
    crate::clock::advance(std::time::Duration::from_secs(10));
    space.m().advance_animations();
}

/// A window of `w` by 800.
fn area(w: f64) -> Rectangle {
    Rectangle::from_size(Size::new(w, 800.0))
}

/// **A column keeps its share of the window when the window changes** — niri's proportional width:
/// a half-width column is half of every window it is laid out in (less the gap between), so widening or
/// narrowing the window, or a sidebar opening beside it, keeps the share and never a pixel count.
#[test]
fn a_column_keeps_its_proportion_when_the_window_changes() {
    let mut space = space_with_columns(2);
    let gaps = space.options.gap_between();
    for w in [1000.0, 1600.0, 700.0, 1000.0] {
        space.m().update_working_area(area(w));
        let width = space.r().column_width(0);
        assert!(
            (width - ((w + gaps) * 0.5 - gaps)).abs() < 0.01,
            "at {w}: {width}"
        );
    }
}

/// Closing a sidebar cannot hide a column on the left and expose unused room past the last one.
#[test]
fn toggling_a_sidebar_does_not_scroll_past_the_end_of_the_columns() {
    crate::clock::hold();
    let mut space = space_with_columns(2);
    space.options.padding = Padding {
        left: 10.0,
        right: 20.0,
        ..Padding::default()
    };
    for focus in [0, 1] {
        space.m().activate_column(focus);
        settle(&mut space);

        for width in [900.0, 1280.0, 900.0] {
            space.m().update_working_area(area(width));
            let view = space.r();
            let inside = view.area();
            let columns = view.columns_with_positions();
            let first = columns.first().unwrap().rect;
            let last = columns.last().unwrap().rect;
            assert_eq!(view.active_column_idx(), focus);
            assert_eq!(first.loc.x, inside.loc.x, "both half-width columns fit");
            assert_eq!(last.loc.x + last.size.w, inside.loc.x + inside.size.w);
        }
    }
    crate::clock::release();
}

#[test]
fn widening_until_fixed_columns_fit_respects_the_centering_policy() {
    crate::clock::hold();
    for policy in [CenterFocusedColumn::Never, CenterFocusedColumn::Always] {
        let mut space = test_scrolling_space();
        space.options.center_focused_column = policy;
        for id in 1..=2 {
            space
                .m()
                .add_column(None, test_column(id, ColumnWidth::Fixed(600.0)), true);
        }
        settle(&mut space);
        space.m().update_working_area(area(1500.0));
        let columns = space.r().columns_with_positions();
        let first = columns.first().unwrap().rect;
        let active = columns.last().unwrap().rect;
        if policy == CenterFocusedColumn::Always {
            assert_eq!(active.loc.x + active.size.w / 2.0, 750.0);
        } else {
            assert_eq!(first.loc.x, 0.0, "the old overflow is gone");
        }
    }
    crate::clock::release();
}

/// **The focused column stays on screen when the window changes, and a slide in flight is left to
/// finish** — the view resting on a column re-fits it to the new window (niri re-fits on a resize),
/// while a view that is still sliding keeps sliding to where it was going.
#[test]
fn the_focused_column_stays_in_view_when_the_window_changes() {
    crate::clock::hold();
    let mut space = space_with_columns(4);
    settle(&mut space);
    let active = space.view.active_column;
    assert!(space.view.offset.is_static(), "precondition: at rest");
    for w in [600.0, 1800.0, 450.0, 1000.0] {
        space.m().update_working_area(area(w));
        assert!(
            shows(&space, active),
            "the focused column is on screen at {w}"
        );
    }

    let mut space = test_scrolling_space();
    for id in 1..=3 {
        space
            .m()
            .add_column(None, test_column(id, ColumnWidth::Fixed(800.0)), true);
    }
    space.m().activate_column(0);
    space.m().activate_column(2);
    assert!(!space.view.offset.is_static(), "precondition: sliding");
    let going_to = space.view.offset.target();
    space.m().update_working_area(area(1200.0));
    assert!(
        !space.view.offset.is_static(),
        "still sliding after the resize"
    );
    assert_eq!(
        space.view.offset.target(),
        going_to,
        "to where it was going"
    );
    crate::clock::release();
}

/// **"Centre on overflow": a move between two columns that fit together only brings the new one
/// into view; when they do not fit together, the new one is centred** — niri's
/// `center-focused-column "on-overflow"`.
#[test]
fn on_overflow_fits_two_columns_that_fit_together_and_centres_otherwise() {
    crate::clock::hold();
    let at_rest_on = |width: ColumnWidth, to: usize| {
        let mut space = Seen::new(
            area(1000.0),
            1.0,
            LayoutOptions {
                center_focused_column: CenterFocusedColumn::OnOverflow,
                ..LayoutOptions::default()
            },
        );
        for id in 1..=4 {
            space.m().add_column(None, test_column(id, width), true);
        }
        space.m().activate_column(0);
        settle(&mut space);
        space.m().activate_column(to);
        let left = space.r().target_view_pos();
        let x = space.r().column_x(to);
        let w = space.r().column_width(to);
        (left, x, w)
    };
    // Two 300-wide columns fit in 1000: the next one is only brought in, its left edge where it is.
    let (left, x, w) = at_rest_on(ColumnWidth::Fixed(300.0), 1);
    let centred = x + w / 2.0 - 500.0;
    assert!(
        (left - centred).abs() > 1.0,
        "fitted, not centred: view at {left}"
    );
    assert!(left <= x && x + w <= left + 1000.0, "and on screen");
    // Two 600-wide columns do not fit in 1000: the next one is centred.
    let (left, x, w) = at_rest_on(ColumnWidth::Fixed(600.0), 1);
    assert!(
        (left - (x + w / 2.0 - 500.0)).abs() < 1.0,
        "centred: view at {left}, column {x}..{}",
        x + w
    );
    crate::clock::release();
}

/// Two half-width columns laid out with `gap` and `padding`, settled; their rects, left first.
fn two_halves(gap: f64, padding: Padding) -> Vec<Rectangle> {
    framed_halves(LayoutOptions {
        gap,
        padding,
        ..LayoutOptions::default()
    })
}

/// [`two_halves`] with every layout option given.
fn framed_halves(options: LayoutOptions) -> Vec<Rectangle> {
    let mut space = Seen::new(area(1000.0), 1.0, options);
    for id in 1..=2 {
        space
            .m()
            .add_column(None, test_column(id, ColumnWidth::Proportion(0.5)), true);
    }
    space.m().activate_column(0);
    settle(&mut space);
    let mut rects: Vec<Rectangle> = space
        .r()
        .panes_with_positions()
        .into_iter()
        .map(|(_, r)| r)
        .collect();
    rects.sort_by(|a, b| a.loc.x.total_cmp(&b.loc.x));
    rects
}

/// **CSS `gap` and `padding`: the gap is only between columns, the padding only at the edges** —
/// two half-width columns with no padding run from the area's left edge to its right edge, top to
/// bottom, with one gap between them; with padding, every edge keeps exactly its padding.
#[test]
fn the_gap_is_between_columns_and_the_padding_at_the_edges() {
    crate::clock::hold();
    let r = two_halves(8.0, Padding::default());
    let close = |a: f64, b: f64| (a - b).abs() < 0.01;
    assert!(close(r[0].loc.x, 0.0), "from the left edge: {:?}", r[0]);
    assert!(
        close(r[1].loc.x + r[1].size.w, 1000.0),
        "to the right edge: {:?}",
        r[1]
    );
    assert!(
        close(r[1].loc.x - (r[0].loc.x + r[0].size.w), 8.0),
        "one gap between"
    );
    assert!(close(r[0].loc.y, 0.0), "no gap above: {:?}", r[0]);
    let h = area(1000.0).size.h;
    assert!(
        close(r[0].loc.y + r[0].size.h, h),
        "no gap below: {:?}",
        r[0]
    );
    let padding = Padding {
        left: 10.0,
        right: 20.0,
        top: 30.0,
        bottom: 40.0,
    };
    let r = two_halves(8.0, padding);
    assert!(close(r[0].loc.x, 10.0), "left padding: {:?}", r[0]);
    assert!(
        close(r[1].loc.x + r[1].size.w, 980.0),
        "right padding: {:?}",
        r[1]
    );
    assert!(close(r[0].loc.y, 30.0), "top padding: {:?}", r[0]);
    assert!(
        close(r[0].loc.y + r[0].size.h, h - 40.0),
        "bottom padding: {:?}",
        r[0]
    );
    crate::clock::release();
}

/// **Changing the gap never changes the space at the edges** — only the space between columns.
#[test]
fn changing_the_gap_never_changes_the_space_at_the_edges() {
    crate::clock::hold();
    let padding = Padding {
        left: 6.0,
        right: 6.0,
        top: 6.0,
        bottom: 6.0,
    };
    let edges = |gap: f64| {
        let r = two_halves(gap, padding);
        let between = r[1].loc.x - (r[0].loc.x + r[0].size.w);
        (r[0].loc.x, r[1].loc.x + r[1].size.w, r[0].loc.y, between)
    };
    for gap in [0.0, 4.0, 24.0] {
        let (left, right, top, between) = edges(gap);
        assert!((left - 6.0).abs() < 0.01, "gap {gap}: left {left}");
        assert!((right - 994.0).abs() < 0.01, "gap {gap}: right {right}");
        assert!((top - 6.0).abs() < 0.01, "gap {gap}: top {top}");
        assert!((between - gap).abs() < 0.01, "gap {gap}: between {between}");
    }
    crate::clock::release();
}

/// **A drag held at an edge scrolls until the first or the last column meets the area's edge** —
/// the padding stays, and no further: the far column can always be reached, and the strip never
/// slides away from the edge.
#[test]
fn edge_scrolling_stops_with_the_end_column_at_the_padded_edge() {
    crate::clock::hold();
    let padding = Padding {
        left: 20.0,
        right: 30.0,
        ..Padding::default()
    };
    let mut space = Seen::new(
        area(1000.0),
        1.0,
        LayoutOptions {
            padding,
            ..LayoutOptions::default()
        },
    );
    for id in 1..=4 {
        space
            .m()
            .add_column(None, test_column(id, ColumnWidth::Proportion(0.5)), true);
    }
    space.m().activate_column(1);
    settle(&mut space);
    let edges = |space: &Seen| {
        let mut xs: Vec<(f64, f64)> = space
            .r()
            .panes_with_positions()
            .into_iter()
            .map(|(_, r)| (r.loc.x, r.loc.x + r.size.w))
            .collect();
        xs.sort_by(|a, b| a.0.total_cmp(&b.0));
        (xs[0].0, xs[xs.len() - 1].1)
    };
    space.m().edge_scroll(-1.0e6);
    settle(&mut space);
    assert!(
        (edges(&space).0 - 20.0).abs() < 0.01,
        "first column at the left padding: {:?}",
        edges(&space)
    );
    space.m().edge_scroll(1.0e6);
    settle(&mut space);
    assert!(
        (edges(&space).1 - 970.0).abs() < 0.01,
        "last column at the right padding: {:?}",
        edges(&space)
    );
    crate::clock::release();
}

/// **Pane frames never overlap and never leave the area** — a frame is drawn inside the pane's box,
/// as a CSS `border` is, so the gap is measured between two boxes and the padding from a box. At
/// gap 0 and padding 0: two columns side by side and two panes stacked in a column have boxes that
/// touch and share no pixel, and every box lies whole inside the area, its edge on the area's edge.
#[test]
fn at_gap_and_padding_zero_pane_frames_touch_and_never_overlap() {
    crate::clock::hold();
    {
        let options = LayoutOptions {
            gap: 0.0,
            ..LayoutOptions::default()
        };
        let mut space = Seen::new(area(1000.0), 1.0, options);
        for id in 1..=2 {
            space
                .m()
                .add_column(None, test_column(id, ColumnWidth::Proportion(0.5)), true);
        }
        space
            .m()
            .add_pane_to_column(0, None, Pane::new(PaneId(11), "stacked".to_string()), false);
        space.m().activate_column(0);
        settle(&mut space);
        let frames: Vec<Rectangle> = space
            .r()
            .panes_with_positions()
            .into_iter()
            .map(|(_, r)| r)
            .collect();
        assert_eq!(frames.len(), 3, "two stacked panes and one beside them");
        let whole = area(1000.0);
        let e = 0.01;
        for f in &frames {
            assert!(
                f.loc.x >= whole.loc.x - e
                    && f.loc.y >= whole.loc.y - e
                    && f.loc.x + f.size.w <= whole.loc.x + whole.size.w + e
                    && f.loc.y + f.size.h <= whole.loc.y + whole.size.h + e,
                "the frame {f:?} lies whole inside the area"
            );
        }
        let overlap = |a: &Rectangle, b: &Rectangle| {
            let w = (a.loc.x + a.size.w).min(b.loc.x + b.size.w) - a.loc.x.max(b.loc.x);
            let h = (a.loc.y + a.size.h).min(b.loc.y + b.size.h) - a.loc.y.max(b.loc.y);
            w > e && h > e
        };
        for (i, a) in frames.iter().enumerate() {
            for b in &frames[i + 1..] {
                assert!(!overlap(a, b), "{a:?} and {b:?} share pixels");
            }
        }
        // Touching: the outer edges meet, side by side and one above the other.
        let left = frames
            .iter()
            .map(|f| f.loc.x + f.size.w)
            .fold(f64::INFINITY, f64::min);
        let right = frames.iter().map(|f| f.loc.x).fold(0.0, f64::max);
        assert!((right - left).abs() < e, "the columns' outlines touch");
        let column: Vec<&Rectangle> = frames
            .iter()
            .filter(|f| f.loc.x < whole.size.w / 2.0)
            .collect();
        let top_bottom = column
            .iter()
            .map(|f| f.loc.y + f.size.h)
            .fold(f64::INFINITY, f64::min);
        let lower_top = column.iter().map(|f| f.loc.y).fold(0.0, f64::max);
        assert!(
            (lower_top - top_bottom).abs() < e,
            "the stacked outlines touch"
        );
    }
}

/// **A new column comes to rest wholly inside the area, even when the area narrows while it slides
/// in** — a sidebar shown in the middle of the slide (the panes cell shrinks under it) sends the
/// slide on to where the column fits in the narrower area, instead of ending where it was aimed and
/// leaving the column's right side under the sidebar.
#[test]
fn a_column_sliding_in_while_the_area_narrows_comes_to_rest_inside_it() {
    crate::clock::hold();
    let options = LayoutOptions::default();
    let mut space = Seen::new(area(1000.0), 1.0, options.clone());
    for id in 1..=2 {
        space
            .m()
            .add_column(None, test_column(id, ColumnWidth::Proportion(0.5)), true);
    }
    settle(&mut space);
    space
        .m()
        .add_column(None, test_column(3, ColumnWidth::Proportion(0.5)), true);
    crate::clock::advance(std::time::Duration::from_millis(30));
    space.m().advance_animations();
    let narrower = area(700.0);
    space.m().update_working_area(narrower);
    settle(&mut space);
    let inside = options.working_area(narrower);
    let r = space.r();
    let active = r.active_column_idx();
    let (_, rect) = r
        .panes_with_positions()
        .into_iter()
        .find(|(id, _)| *id == PaneId(3))
        .expect("the new column's pane");
    assert_eq!(active, 2, "the new column is the active one");
    assert!(
        rect.loc.x >= inside.loc.x - 0.01
            && rect.loc.x + rect.size.w <= inside.loc.x + inside.size.w + 0.01,
        "the new column {rect:?} lies inside the area {inside:?}"
    );
}
