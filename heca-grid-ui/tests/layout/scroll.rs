use super::*;

#[test]
fn visible_children_wakes_layout_and_releases_the_old_measurement() {
    use heca_reactive::{SignalUpdate as _, signal};
    let count = signal(1usize);
    let rows = || {
        ScrollRegion::new()
            .padding(0)
            .gap(0)
            .visible_children(count)
            .child([Flex::row().height(30), Flex::row().height(30)])
    };
    let mut region = rows().max_height(50);
    let mut layout = LayoutEngine::new();
    let room = Size::new(200.0, 100.0);
    layout.compute(&mut region, room);
    assert_eq!(region.base().bounds.size.h, 30.0);
    heca_grid_ui::take_needs_layout(&region);
    count.set(2);
    assert!(heca_grid_ui::take_needs_layout(&region));
    layout.compute(&mut region, room);
    assert_eq!(region.base().bounds.size.h, 50.0);
    assert_eq!(
        region.authored_style().layout.max_height,
        Some(Length::Px(50.0))
    );
    count.set(1);
    layout.compute(&mut region, room);
    assert_eq!(region.base().bounds.size.h, 30.0);

    let mut column = Flex::column()
        .height(400)
        .child(rows().key("rows").max_height("75%").flex(1.0));
    for (limit, expected) in [(1, 30.), (0, 0.), (2, 60.), (1, 30.)] {
        count.set(limit);
        layout.compute(&mut column, Size::new(200., 400.));
        assert_eq!(
            node_with_key(&column, "rows").unwrap().base().bounds.size.h,
            expected
        );
    }
    for height in [Length::FULL, Length::Px(80.0), Length::Auto] {
        let mut region = rows().height(height).max_height(Length::HALF);
        for (limit, expected) in [(1, 30.0), (2, 50.0)] {
            count.set(limit);
            layout.compute(&mut region, room);
            assert_eq!(region.base().bounds.size.h, expected, "{height:?}");
        }
    }
}

/// Whole-page scroll premise: a root `ScrollRegion` sized to the viewport,
/// holding a natural-width page column (`align(Start)`, width `Auto`), must report
/// horizontal overflow measured from that DIRECT child when a grandchild row is
/// wider than the viewport — with `flex_shrink: 0` the column adopts its widest
/// child instead of being clamped to the available width.
#[test]
fn root_scroll_region_sees_horizontal_overflow_through_a_natural_width_page() {
    let page = Flex::column()
        .align(Align::Center)
        .child(fixed_box(300.0, 20.0)) // wider than the 100px viewport
        .child(fixed_box(50.0, 20.0));
    let mut root = ScrollRegion::new()
        .both()
        .align(Align::Start) // don't stretch the page to the viewport width
        .width(Length::Px(100.0))
        .height(Length::Px(100.0))
        .child(page);

    LayoutEngine::new().compute(&mut root, Size::new(100.0, 100.0));

    let page_w = root.base().children[0].base().bounds.size.w;
    assert!(
        page_w >= 300.0,
        "page column adopts its widest child (got {page_w}), not the viewport width"
    );
    // The region measures overflow from its direct child → horizontal scrolling works.
    assert!(
        root.scroll_to_x(10_000.0) > 0.0,
        "root region reports a positive max horizontal offset"
    );
}

#[test]
fn disabling_bars_releases_the_gutters_without_changing_authored_padding() {
    let mut region = ScrollRegion::new()
        .both()
        .width(100)
        .height(100)
        .padding(0)
        .gap(0)
        .padding_right(12)
        .padding_bottom(17)
        .child(Flex::row().width(300).height(300).shrink(0.));
    let mut layout = LayoutEngine::new();
    let room = Size::new(300., 300.);
    layout.compute(&mut region, room);
    let bounds = region.base().bounds;
    assert!(region.children_clip_rect().unwrap().size.w < bounds.size.w);
    let mut region = region.scrollbars(false);
    layout.compute(&mut region, room);
    assert_eq!(region.children_clip_rect().unwrap(), bounds);
    assert_eq!(region.base().content_rect().size, Size::new(88., 83.));
}

#[test]
fn the_other_scrollbar_only_adds_travel_for_content_it_covers() {
    let room = Size::new(100., 100.);
    let mut layout = LayoutEngine::new();
    for (width, height) in [(300, 32), (32, 300), (300, 96), (96, 300)] {
        let mut region = ScrollRegion::new()
            .both()
            .width(100)
            .height(100)
            .padding(0)
            .gap(0)
            .child(Flex::row().width(width).height(height).shrink(0.));
        layout.compute(&mut region, room);
        let view = region.children_clip_rect().unwrap().size;
        assert_eq!(
            region.scroll_to_x(1000.),
            (f64::from(width) - view.w).max(0.) as f32
        );
        assert_eq!(
            region.scroll_to(1000.),
            (f64::from(height) - view.h).max(0.) as f32
        );
    }
}

#[test]
fn a_revealed_row_clears_the_horizontal_bar() {
    let row = |height: i32| Flex::row().width(300).height(height).shrink(0.);
    let mut region = ScrollRegion::new()
        .both()
        .width(100)
        .height(100)
        .padding(0)
        .gap(0)
        .child(row(80))
        .child(row(20).key("item"))
        .child(row(40));
    LayoutEngine::new().compute(&mut region, Size::new(100., 100.));
    region.scroll_to_child(1);
    let clip = region.children_clip_rect().unwrap();
    let item = heca_grid_ui::node_with_key(&region, "item")
        .unwrap()
        .base()
        .bounds;
    assert_eq!(item.loc.y + item.size.h, clip.loc.y + clip.size.h);
}
