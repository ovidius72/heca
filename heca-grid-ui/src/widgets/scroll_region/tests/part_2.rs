use super::*;
use crate::FrameWalk as _;
use crate::layout::metrics;

/// The alignment travels as a property, so a described surface reaches it — the capability
/// `axes` and `placeholder` both lacked for months.
#[test]
fn the_reveal_alignment_is_a_property_and_defaults_to_minimal() {
    use crate::prop::{PropInput, SetProp};
    assert_eq!(
        ScrollRegion::new().clone_reveal_align(),
        RevealAlign::Minimal
    );
    let centred = ScrollRegion::new().set_prop("reveal_align", &PropInput::Text("center".into()));
    assert_eq!(centred.clone_reveal_align(), RevealAlign::Center);
}
#[test]
fn ensure_visible_is_noop_when_item_already_visible() {
    let mut r = region_with_children(&[60.0, 60.0]);
    r.scroll_to(0.0);
    // child[0] natural 0..60 → visual 0..60, fully inside vp 0..100.
    r.ensure_visible(Rectangle::new(Point::new(0.0, 0.0), Size::new(200.0, 60.0)));
    assert!(
        r.scroll_offset.get_untracked().abs() < 1e-6,
        "no scroll when already visible"
    );
}
#[test]
fn scroll_to_child_brings_a_direct_child_into_view() {
    let mut r = region_with_children(&[60.0, 60.0]); // max 20
    r.scroll_to_child(1); // child[1] below → scroll to 20
    assert!((r.scroll_offset.get_untracked() - 20.0_f32).abs() < 1e-6);
    // Out-of-range index is a no-op (no panic, no scroll change).
    let before = r.scroll_offset.get_untracked();
    r.scroll_to_child(99);
    assert!((r.scroll_offset.get_untracked() - before).abs() < f32::EPSILON);
}
/// A relayout that GROWS the viewport (resize / zoom-out) must re-clamp a
/// stale offset — otherwise content stays shifted past the edge with no
/// scrollbar left to bring it back (the "scrollbar disappears after zoom"
/// regression).
#[test]
fn on_layout_reclamps_a_stale_offset_when_the_viewport_grows() {
    // vp 100, content 120
    let viewport = heca_reactive::signal(crate::style::Length::Px(100.0));
    let mut r = laid_out(
        bare(ScrollRegion::new())
            .width(200.0)
            .height(move || viewport.get())
            .child([row_of(60.0), row_of(60.0)]),
    );
    r.scroll_to(20.0); // at max
    // The viewport grows past the content, and the next layout puts the natural bounds back.
    viewport.set(crate::style::Length::Px(200.0));
    relayout(&mut r);
    // Offset re-clamped to the new max (0): content back at the top, not left
    // shifted off-screen.
    assert!(r.scroll_offset.get_untracked().abs() < f32::EPSILON);
    assert!(r.base.children[0].base().bounds.loc.y.abs() < f64::EPSILON);
}
/// A held press in the scrollbar track pages once immediately, then repeats
/// after the initial delay at the repeat interval, and stops on release.
#[test]
fn held_track_press_repeats_paging_until_released() {
    // vp 100 (h), content 600 → max 500; one page = 100.
    let mut r = region_with_children(&[300.0, 300.0]);
    // Press in the vertical track lane, below the thumb.
    let pos = Point::new(195.0, 90.0);
    assert_eq!(
        crate::component::dispatch(&mut r, &Event::pointer_pressed(pos, PointerButton::Left)),
        Handled::Yes
    );
    assert!(
        (r.scroll_offset.get_untracked() - 100.0).abs() < 1e-3,
        "first page fires on press"
    );
    // A frame shows it, and the clock moves only when told.
    crate::clock::hold();
    let step = |r: &mut ScrollRegion, secs: f32| {
        crate::clock::advance(std::time::Duration::from_secs_f32(secs));
        r.tick(0.0);
    };
    let m = metrics();
    let (delay, every) = (
        m.seconds(m.scroll_region.track_repeat_delay),
        m.seconds(m.scroll_region.track_repeat_interval),
    );
    r.tick(0.0);
    // Held but before the initial delay: a wake at the delay, no extra page.
    let wake = r
        .next_redraw()
        .expect("a held press wakes the host for its repeat");
    assert!((wake - delay).abs() < 0.01, "woken at the delay: {wake}");
    step(&mut r, delay / 2.0);
    assert!((r.scroll_offset.get_untracked() - 100.0).abs() < 1e-3);
    // Past the delay: a repeat fires.
    step(&mut r, delay / 2.0);
    assert!(
        (r.scroll_offset.get_untracked() - 200.0).abs() < 1e-3,
        "repeat after the delay"
    );
    // Steady repeat at the interval.
    step(&mut r, every);
    assert!(
        (r.scroll_offset.get_untracked() - 300.0).abs() < 1e-3,
        "repeat at the interval"
    );
    // Release disarms it: no further paging however long we wait, and no wake asked.
    crate::component::dispatch(&mut r, &Event::pointer_released(pos, PointerButton::Left));
    step(&mut r, 0.0);
    assert_eq!(r.next_redraw(), None, "nothing to wake for once released");
    step(&mut r, 1.0);
    assert!(
        (r.scroll_offset.get_untracked() - 300.0).abs() < 1e-3,
        "stopped on release"
    );
}
#[test]
fn horizontal_extent_and_max_offset() {
    let r = h_region_with_widths(crate::Overflow::Scroll, &[80.0, 80.0]); // content 160, vp 100
    assert!((r.content_extent_x() - 160.0).abs() < f64::EPSILON);
    assert!((r.max_offset_x() - 60.0).abs() < f64::EPSILON);
}
#[test]
fn horizontal_axis_off_means_no_horizontal_scroll() {
    // A vertical-only region ignores horizontal overflow entirely.
    let r = h_region_with_widths(crate::Overflow::Clip, &[80.0, 80.0]);
    assert_eq!(r.max_offset_x(), 0.0);
    assert!(r.h_thumb_rect().is_none());
}
#[test]
fn horizontal_thumb_appears_only_when_content_overflows() {
    let fits = h_region_with_widths(crate::Overflow::Scroll, &[40.0, 40.0]); // 80 ≤ 100
    assert!(fits.h_thumb_rect().is_none());
    let over = h_region_with_widths(crate::Overflow::Scroll, &[80.0, 80.0]); // 160 > 100
    assert!(over.h_thumb_rect().is_some());
}
#[test]
fn scroll_to_x_clamps_to_bounds() {
    let mut r = h_region_with_widths(crate::Overflow::Scroll, &[80.0, 80.0]); // max_x 60
    assert!(
        (r.scroll_to_x(1000.0) - 60.0).abs() < f32::EPSILON,
        "clamped to max"
    );
    assert!((r.scroll_to_x(-5.0)).abs() < f32::EPSILON, "clamped to 0");
}
/// Nested regions: the wheel goes to children FIRST, so an inner hovered
/// scrollable consumes it and the outer region stays put (innermost wins).
#[test]
fn nested_region_consumes_the_wheel_before_the_outer_one() {
    // Inner region at the top of the outer content: 100×50 viewport, content 200.
    let inner_offset = heca_reactive::signal(0.0_f32);
    let inner = bare(ScrollRegion::new().scroll_offset(inner_offset))
        .width(100.0)
        .height(50.0)
        .shrink(0.0)
        .child(block(100.0, 200.0));
    // Outer: 200×100 viewport, vertical content 300 (scrollable) — a filler below the inner
    // region makes the OUTER content overflow too.
    let mut outer = sized(ScrollRegion::new().child(inner).child(block(200.0, 250.0)));

    // The wheel is routed by position now: over the inner region, it is the inner region's.
    let pos = Point::new(10.0, 10.0);
    let handled = crate::component::dispatch(&mut outer, &wheel_at(pos, 0.0, 1.0));
    assert_eq!(handled, Handled::Yes);
    assert!(
        inner_offset.get_untracked() > 0.0,
        "inner (hovered) region scrolled"
    );
    assert!(
        outer.scroll_offset.get_untracked().abs() < f32::EPSILON,
        "outer region did not scroll while the inner one consumed the wheel"
    );

    // Over the outer region but OFF the inner one: now the outer scrolls.
    let pos = Point::new(150.0, 80.0);
    let handled = crate::component::dispatch(&mut outer, &wheel_at(pos, 0.0, 1.0));
    assert_eq!(handled, Handled::Yes);
    assert!(
        outer.scroll_offset.get_untracked() > 0.0,
        "outer region scrolls when no child consumed the wheel"
    );
}
/// A horizontal-only region shows NO vertical thumb even with tall content, and a
/// horizontal thumb when it overflows — the axes gate both scrollbars.
#[test]
fn horizontal_only_region_gates_both_scrollbars() {
    let r = laid_out(
        bare(ScrollRegion::new().horizontal())
            .width(100.0)
            .height(100.0)
            .child(block(300.0, 500.0)),
    );
    assert!(
        r.thumb_rect().is_none(),
        "vertical axis disabled → no vertical thumb"
    );
    assert_eq!(r.max_offset(), 0.0);
    assert!(
        r.h_thumb_rect().is_some(),
        "horizontal overflow → horizontal thumb"
    );
}
/// The host's own `scroll_to` reports too — with **no event**, which is exactly how a listener
/// avoids reacting to its own call and fighting the user.
#[test]
fn a_programmatic_scroll_reports_with_no_event() {
    let (log, mut r) = recorder();
    r.scroll_to(40.0);
    assert_eq!(
        log.borrow().as_slice(),
        &[("start", false), ("scroll", false)],
        "start then scroll, neither caused by input",
    );
}
/// Nothing is reported when nothing moved — a clamped no-op at either end is not a scroll.
#[test]
fn a_clamped_no_op_reports_nothing() {
    let (log, mut r) = recorder();
    r.scroll_to(0.0);
    assert!(log.borrow().is_empty(), "already at the top; nothing moved");
    r.scroll_to(1e9);
    let n = log.borrow().len();
    r.scroll_to(1e9);
    assert_eq!(
        log.borrow().len(),
        n,
        "already at the bottom the second time"
    );
}
/// The wheel carries its event through, and `on_scroll` fires per movement.
#[test]
fn the_wheel_reports_with_the_event_that_caused_it() {
    let (log, mut r) = recorder();
    crate::component::dispatch(&mut r, &Event::pointer_moved(Point::new(50.0, 50.0)));
    crate::component::dispatch(&mut r, &wheel(0.0, 1.0));
    assert_eq!(
        log.borrow().as_slice(),
        &[("start", true), ("scroll", true)]
    );
}
/// A wheel gesture has no release, so its end is a **pause**: `scroll_end` fires once the idle
/// timeout has passed, not before — the host woken at that moment, with no frames in between.
#[test]
fn a_wheel_gesture_ends_after_the_idle_timeout_and_not_before() {
    let (log, mut r) = recorder();
    crate::component::dispatch(&mut r, &Event::pointer_moved(Point::new(50.0, 50.0)));
    crate::component::dispatch(&mut r, &wheel(0.0, 1.0));

    crate::clock::hold();
    let idle = metrics().seconds(metrics().scroll_region.wheel_idle_end);
    r.tick(0.0);
    let wake = r.next_redraw().expect("a pending end wakes the host");
    assert!(
        (wake - idle).abs() < 0.01,
        "woken when the silence is long enough: {wake}"
    );
    crate::clock::advance(std::time::Duration::from_secs_f32(idle / 2.0));
    r.tick(0.0);
    assert!(
        !log.borrow().iter().any(|(k, _)| *k == "end"),
        "half the idle time is not the end of a gesture",
    );
    crate::clock::advance(std::time::Duration::from_secs_f32(idle));
    r.tick(0.0);
    assert_eq!(log.borrow().last(), Some(&("end", false)), "settled");
    r.tick(0.0);
    assert_eq!(
        r.next_redraw(),
        None,
        "and it stops asking for frames once it has settled"
    );
}
/// A thumb drag ends on its release — no timer involved, and the release is the event reported.
#[test]
fn a_thumb_drag_ends_on_the_release() {
    let (log, mut r) = recorder();
    let lane_x = r.base.bounds.loc.x + r.base.bounds.size.w - 2.0;
    crate::component::dispatch(
        &mut r,
        &Event::pointer_pressed(Point::new(lane_x, 5.0), PointerButton::Left),
    );
    crate::component::dispatch(&mut r, &Event::pointer_moved(Point::new(lane_x, 40.0)));
    assert!(
        log.borrow().iter().any(|(k, _)| *k == "scroll"),
        "the drag scrolled it"
    );
    assert!(
        !log.borrow().iter().any(|(k, _)| *k == "end"),
        "not while the button is down"
    );

    crate::component::dispatch(
        &mut r,
        &Event::pointer_released(Point::new(900.0, 900.0), PointerButton::Left),
    );
    assert_eq!(
        log.borrow().last(),
        Some(&("end", true)),
        "the release ended it"
    );
}
/// The payload answers the questions a listener would otherwise have to ask the region.
#[test]
fn the_payload_carries_the_whole_picture() {
    let seen = Rc::new(RefCell::new(None));
    let sink = seen.clone();
    let mut r = region_with_children(&[400.0]).on_scroll(move |s| {
        sink.replace(Some((s.offset_y, s.max_y, s.content.h, s.viewport.h)));
    });
    r.scroll_to(1e9);
    let (offset_y, max_y, content_h, viewport_h) = seen.borrow().expect("reported");
    assert_eq!(
        offset_y, max_y,
        "scrolled to the bottom, and it says so without asking"
    );
    assert_eq!(content_h, 400.0);
    assert_eq!(viewport_h, 100.0);
    assert_eq!(max_y, (content_h - viewport_h) as f32);
}
#[test]
fn releasing_one_request_does_not_reveal_an_unchanged_fallback() {
    let first_nav = heca_reactive::signal(true);
    let first = crate::widgets::Row::new()
        .nav_selected(first_nav)
        .height(40.0)
        .shrink(0.0);
    let last = crate::widgets::Row::new()
        .nav_selected(true)
        .height(40.0)
        .shrink(0.0);
    let mut r = sized(
        ScrollRegion::new()
            .child(first)
            .child(row_of(400.0))
            .child(last),
    );
    r.follow_revealed();
    r.scroll_to(100.0);

    first_nav.set(false);
    r.follow_revealed();

    assert_eq!(
        r.scroll_offset.get_untracked(),
        100.0,
        "the fallback was already requesting: releasing another request is not navigation"
    );
}

#[test]
fn a_fallback_that_requests_again_is_revealed() {
    let (first_nav, last_nav) = (heca_reactive::signal(true), heca_reactive::signal(true));
    let first = crate::widgets::Row::new()
        .nav_selected(first_nav)
        .height(40.0)
        .shrink(0.0);
    let last = crate::widgets::Row::new()
        .nav_selected(last_nav)
        .height(40.0)
        .shrink(0.0);
    let last_box = last.base().offset_box_signal();
    let mut r = sized(
        ScrollRegion::new()
            .child(first)
            .child(row_of(400.0))
            .child(last),
    );
    r.follow_revealed();
    r.scroll_to(100.0);
    first_nav.set(false);
    last_nav.set(false);
    r.follow_revealed();

    last_nav.set(true);
    r.follow_revealed();

    // Its bottom at the viewport's bottom, wherever the layout put it.
    let in_view = last_box.get().loc.y + last_box.get().size.h - r.base.bounds.size.h;
    assert_eq!(
        f64::from(r.scroll_offset.get_untracked()),
        in_view,
        "a renewed navigation request still brings its row into view"
    );
}

/// **A click that pushes a selected row does not drag the view after it** — the browser's rule.
/// A row selected far below is moved by content growing above it after a press (a list gaining
/// a row); the view stays. A key afterwards resumes following it.
#[test]
fn a_pointer_press_pauses_following_a_target_it_only_pushed() {
    // Content grows above the selected row, pushing it down — a list gaining a row.
    let above = heca_reactive::signal(crate::style::Length::Px(400.0));
    let row = crate::widgets::Row::new()
        .nav_selected(true)
        .height(40.0)
        .shrink(0.0);
    let mut r = sized(
        ScrollRegion::new()
            .child(row_of(40.0))
            .child(growing(above))
            .child(row),
    );
    r.follow_revealed();
    let at = r.scroll_offset.get_untracked();

    r.on_event_capture(&Event::PointerDown(crate::event::PointerEvent::at(
        Point::new(10.0, 10.0),
    )));
    above.set(crate::style::Length::Px(600.0));
    relayout(&mut r);
    assert_eq!(
        r.scroll_offset.get_untracked(),
        at,
        "a click that pushed the row must not move the view"
    );

    r.on_event_capture(&Event::TextInput("x".into()));
    above.set(crate::style::Length::Px(620.0));
    relayout(&mut r);
    assert!(
        r.scroll_offset.get_untracked() > at,
        "typing resumes following it"
    );
}

#[test]
fn manual_scrolling_pauses_reflow_following_until_typing_moves_the_target() {
    // Content grows above the selected row, pushing it down — a list gaining a row.
    let above = heca_reactive::signal(crate::style::Length::Px(400.0));
    let row = crate::widgets::Row::new()
        .nav_selected(true)
        .height(40.0)
        .shrink(0.0);
    let row_box = row.base().offset_box_signal();
    let mut r = sized(
        ScrollRegion::new()
            .child(row_of(40.0))
            .child(growing(above))
            .child(row),
    );
    r.follow_revealed();
    r.scroll_to(100.0);

    above.set(crate::style::Length::Px(420.0));
    relayout(&mut r);
    assert_eq!(
        r.scroll_offset.get_untracked(),
        100.0,
        "layout reflow must not undo the reader's scroll"
    );

    r.on_event_capture(&Event::TextInput("x".into()));
    above.set(crate::style::Length::Px(440.0));
    relayout(&mut r);
    // Its bottom at the viewport's bottom, wherever the layout put it.
    let in_view = row_box.get().loc.y + row_box.get().size.h - r.base.bounds.size.h;
    assert_eq!(
        f64::from(r.scroll_offset.get_untracked()),
        in_view,
        "typing resumes following a moving cursor"
    );
}

/// **A pinned child is not content**: it is placed over the viewport, so a scroll never moves it,
/// it adds nothing to how far the content reaches, and a reveal it asks for moves nothing.
#[test]
fn a_pinned_child_is_not_content() {
    // A selected row asks to be revealed — so if the region took it for content, the reveal
    // would scroll back to it.
    let pinned = crate::widgets::Row::new().nav_selected(true);
    let mut r = sized(
        ScrollRegion::new()
            .child([row_of(60.0), row_of(60.0)])
            .pinned(pinned),
    );
    assert_eq!(
        r.max_offset(),
        20.0,
        "content 120 in 100: the pinned child adds nothing"
    );
    r.scroll_to(20.0);
    r.follow_revealed();
    let placed = r
        .base
        .children
        .iter()
        .find(|child| crate::component::is_positioned(child.as_ref()))
        .expect("the pinned child");
    assert_eq!(
        placed.base().bounds.loc.y,
        0.0,
        "never shifted by the scroll"
    );
    assert_eq!(
        r.scroll_offset.get_untracked(),
        20.0,
        "its reveal moved nothing"
    );
}
/// A region 100 wide moved across by code only, four columns of 50 in it, held by `share`.
fn anchored(share: impl crate::builders::IntoLive<f32>) -> ScrollRegion {
    let columns: Vec<crate::widgets::Flex> = (0..4)
        .map(|_| crate::widgets::Flex::column().width(50.0).shrink(0.0))
        .collect();
    laid_out(
        bare(ScrollRegion::new())
            .overflow_x(crate::Overflow::Hidden)
            .overflow_y(crate::Overflow::Clip)
            .smooth_scroll(true)
            .scroll_anchor(share)
            .direction(crate::style::Direction::Row)
            .width(100.0)
            .height(100.0)
            .child(columns),
    )
}
/// **The anchored share sits at the middle of the viewport** — `0.375` of 200 is 75, the
/// viewport's middle is 50, so the content is moved 25 left — and the first place is taken at
/// once.
#[test]
fn an_anchor_puts_its_share_of_the_content_at_the_middle() {
    let mut r = anchored(0.375);
    r.sync_shift();
    assert!(
        (r.applied_offset_x - 25.0).abs() < 1e-6,
        "{}",
        r.applied_offset_x
    );
}
/// **A point before the start can be centred too** — the first column's middle, `0.125`, wants
/// the content moved 25 right: an anchor is not an offset clamped at the start.
#[test]
fn an_anchor_centres_the_first_item_past_the_start() {
    let mut r = anchored(0.125);
    r.sync_shift();
    assert!(
        (r.applied_offset_x + 25.0).abs() < 1e-6,
        "{}",
        r.applied_offset_x
    );
}
/// **A new share glides there** over several frames, through the region's own glide.
#[test]
fn a_changed_anchor_glides_to_its_new_place() {
    let share = heca_reactive::signal(0.375_f32);
    let mut r = anchored(share);
    r.sync_shift();
    // One frame on screen first: a glide nobody has seen yet is simply there when shown.
    r.tick(crate::testing::FRAME_SECONDS);
    share.set(0.875);
    r.tick(crate::testing::FRAME_SECONDS);
    assert!(
        r.applied_offset_x < 125.0,
        "not there on the first frame: {}",
        r.applied_offset_x
    );
    let mut frames = 0;
    while r.tick(crate::testing::FRAME_SECONDS) && frames < 240 {
        frames += 1;
    }
    assert!(frames > 1, "over several frames");
    assert!(
        (r.applied_offset_x - 125.0).abs() < 0.5,
        "and arrived: {}",
        r.applied_offset_x
    );
}
