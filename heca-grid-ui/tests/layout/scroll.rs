use super::*;
use heca_grid_ui::style::Display;

fn measured_rows(count: impl heca_grid_ui::builders::IntoLive<usize>) -> ScrollRegion {
    ScrollRegion::new()
        .padding(0)
        .gap(0)
        .visible_children(count)
        .child([Flex::row().height(30), Flex::row().height(30)])
}

#[test]
fn a_growing_row_window_can_exceed_its_preferred_height() {
    let short = Length::Percent(0.025);
    for (height, maximum, grow, flex, expected) in [
        (Length::Px(20.0), Length::Auto, 0.0, None, 20.0),
        (Length::Px(20.0), Length::Auto, 1.0, None, 30.0),
        (short, Length::Auto, 0.0, None, 10.0),
        (short, Length::Auto, 1.0, None, 30.0),
        (short, Length::Percent(0.75), 0.0, None, 10.0),
        (short, Length::Percent(0.75), 1.0, None, 30.0),
        (short, Length::Px(20.0), 1.0, None, 20.0),
        (short, Length::Auto, 0.0, Some(1.0), 30.0),
        (short, Length::Percent(0.75), 0.0, Some(1.0), 30.0),
        (short, Length::Px(20.0), 0.0, Some(1.0), 20.0),
        (Length::Auto, Length::Percent(0.05), 0.0, Some(1.0), 20.0),
    ] {
        for wrapped in [false, true] {
            let mut rows = measured_rows(1)
                .height(height)
                .max_height(maximum)
                .grow(grow)
                .key("rows");
            if let Some(part) = flex {
                rows = rows.flex(part);
            }
            let root = Flex::column().height(400);
            let root = if wrapped {
                root.child(
                    heca_grid_ui::FocusScope::new().child(heca_grid_ui::KeyHint::new().child(rows)),
                )
            } else {
                root.child(rows)
            };
            let mut root = root.child(Flex::row().height(20).key("after"));
            LayoutEngine::new().compute(&mut root, Size::new(200.0, 400.0));
            let rows = node_with_key(&root, "rows").expect("the scroll viewport");
            let after = node_with_key(&root, "after").expect("the following row");
            assert_eq!(
                (rows.base().bounds.size.h, after.base().bounds.loc.y),
                (expected, expected),
                "height {height:?}, maximum {maximum:?}, grow {grow}, flex {flex:?}, wrapped {wrapped}"
            );
        }
    }
}

/// **A row window in wrappers with no box of their own is laid out as it is unwrapped** — its
/// minimum, its margins and its shares are of the column, whatever wraps it.
#[test]
fn a_row_window_in_wrappers_without_a_box_is_laid_out_as_unwrapped() {
    type Rows = fn() -> ScrollRegion;
    type Wrap = fn(ScrollRegion) -> heca_grid_ui::WidgetModel;
    let cases: [(&str, Rows); 6] = [
        ("a relative minimum", || measured_rows(1).min_height("25%")),
        ("a margin", || measured_rows(1).min_height("25%").margin(5)),
        ("a relative margin", || {
            measured_rows(1)
                .margin_top(Length::Percent(0.05))
                .margin_bottom(Length::Percent(0.05))
        }),
        ("a preferred share", || measured_rows(1).height("5%")),
        ("a capped share", || {
            measured_rows(2).height(Length::HALF).max_height("5%")
        }),
        ("a share that grows", || {
            measured_rows(1).height("2.5%").grow(1.0)
        }),
    ];
    let wrappers: [(&str, Wrap); 2] = [
        ("one wrapper", |rows| {
            heca_grid_ui::WidgetModel::new(heca_grid_ui::FocusScope::new().child(rows))
        }),
        ("two wrappers", |rows| {
            heca_grid_ui::WidgetModel::new(
                heca_grid_ui::FocusScope::new().child(heca_grid_ui::KeyHint::new().child(rows)),
            )
        }),
    ];
    for (name, rows) in cases {
        for height in [400.0, 800.0] {
            let place = |rows: heca_grid_ui::WidgetModel| {
                let mut root = Flex::column()
                    .height(height)
                    .child(rows)
                    .child(Flex::row().height(20).key("after"));
                LayoutEngine::new().compute(&mut root, Size::new(200.0, height));
                let rows = node_with_key(&root, "rows").expect("the scroll viewport");
                let after = node_with_key(&root, "after").expect("the following row");
                (rows.base().bounds, after.base().bounds.loc.y)
            };
            let plain = place(heca_grid_ui::WidgetModel::new(rows().key("rows")));
            for (wrapped, wrap) in wrappers {
                assert_eq!(
                    place(wrap(rows().key("rows"))),
                    plain,
                    "{name} in {wrapped}, column {height}"
                );
            }
        }
    }
}

/// **A wrapper with a box of its own holds a row window as any box does** — its limits, its
/// minimum and its padding are its box's, and what the rows ask in shares is of that box.
#[test]
fn a_wrapper_with_its_own_box_holds_a_row_window_as_a_box_does() {
    type Wrap = fn(ScrollRegion) -> heca_grid_ui::FocusScope;
    // The rows' top and height, the wrapper's height, and where the next row starts.
    let cases: [(&str, Wrap, (f64, f64), f64); 6] = [
        (
            "a maximum",
            |rows| {
                heca_grid_ui::FocusScope::new()
                    .display(Display::Flex)
                    .max_height(20)
                    .child(rows)
            },
            (0., 20.),
            20.,
        ),
        (
            "a relative maximum",
            |rows| {
                heca_grid_ui::FocusScope::new()
                    .display(Display::Flex)
                    .max_height("5%")
                    .child(rows)
            },
            (0., 20.),
            20.,
        ),
        (
            "a minimum",
            |rows| {
                heca_grid_ui::FocusScope::new()
                    .display(Display::Flex)
                    .min_height(100)
                    .child(rows)
            },
            (0., 30.),
            100.,
        ),
        (
            "padding",
            |rows| {
                heca_grid_ui::FocusScope::new()
                    .display(Display::Flex)
                    .padding_y(10)
                    .child(rows)
            },
            (10., 30.),
            50.,
        ),
        (
            "a share of the wrapper",
            |rows| {
                heca_grid_ui::FocusScope::new()
                    .display(Display::Flex)
                    .height(100)
                    .child(rows.min_height("50%"))
            },
            (0., 50.),
            100.,
        ),
        (
            "a nested box",
            |rows| {
                heca_grid_ui::FocusScope::new().child(
                    heca_grid_ui::KeyHint::new()
                        .display(Display::Flex)
                        .padding_y(10)
                        .max_height(20)
                        .child(rows),
                )
            },
            (10., 0.),
            20.,
        ),
    ];
    for (name, wrap, (top, height), outer) in cases {
        let mut root = Flex::column()
            .height(400)
            .child(wrap(measured_rows(1).key("rows")).key("wrapper"))
            .child(Flex::row().height(20).key("after"));
        LayoutEngine::new().compute(&mut root, Size::new(200.0, 400.0));
        let bounds = |key| node_with_key(&root, key).expect(key).base().bounds;
        let (rows, wrapper, after) = (bounds("rows"), bounds("wrapper"), bounds("after"));
        assert_eq!(
            (rows.loc.y, rows.size.h, wrapper.size.h, after.loc.y),
            (top, height, outer, outer),
            "{name}"
        );
    }
}

#[test]
fn a_wrapped_row_window_reserves_space_for_its_edges() {
    for (width, padding, margin, max_height, viewport, following) in [
        (200., 5, Length::Px(0.), Length::Auto, 30., 40.),
        (200., 20, Length::Px(0.), Length::Auto, 30., 70.),
        (200., 0, Length::Px(5.), Length::Auto, 30., 40.),
        (200., 5, Length::Px(5.), Length::Percent(0.10), 20., 40.),
        (200., 5, Length::Percent(0.05), Length::Auto, 30., 60.),
        (300., 5, Length::Percent(0.05), Length::Auto, 30., 70.),
    ] {
        let rows = measured_rows(1)
            .margin_top(margin)
            .margin_bottom(margin)
            .key("rows");
        let mut root = Flex::column()
            .width(width)
            .height(400)
            .align("stretch")
            .child(
                heca_grid_ui::FocusScope::new()
                    .display(Display::Flex)
                    .padding_y(padding)
                    .max_height(max_height)
                    .child(rows),
            )
            .child(Flex::row().height(20).key("after"));
        LayoutEngine::new().compute(&mut root, Size::new(width, 400.));
        let rows = node_with_key(&root, "rows").expect("the scroll viewport");
        let after = node_with_key(&root, "after").expect("the following row");
        assert_eq!(
            (rows.base().bounds.size.h, after.base().bounds.loc.y),
            (viewport, following),
            "width {width}, padding {padding}, margin {margin:?}, maximum {max_height:?}",
        );
    }
}

#[test]
fn visible_children_wakes_layout_and_releases_the_old_measurement() {
    use heca_reactive::{SignalUpdate as _, signal};
    let count = signal(1usize);
    let rows = || measured_rows(count);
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
