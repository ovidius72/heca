//! `List`: builds only what is on screen; the keyboard moves and chooses.

use heca_reactive::{Signal, SignalGet as _, SignalUpdate as _, signal};
mod common;

use heca_grid_ui::FrameWalk as _;
use heca_grid_ui::prelude::*;
use heca_grid_ui::widgets::{Label, List};
use heca_grid_ui::{Event, LayoutEngine, Size, Theme, WidgetIntent};

fn names(n: usize) -> Signal<Vec<String>> {
    signal((0..n).map(|i| format!("Item {i:03}")).collect())
}

/// A frame as a host draws one: tick, lay out, paint — returning the texts drawn.
fn frame(list: &mut dyn Component, viewport: Size) -> Vec<String> {
    heca_grid_ui::testing::frame(list, viewport);
    common::texts(&common::paint_in(list, &Theme::default(), viewport))
        .into_iter()
        .map(|t| t.text)
        .collect()
}

/// **Three hundred items, a screenful built.** The rows on screen are drawn, and the list builds
/// only those and a few beyond — a palette that built every row took a third of a second to open.
#[test]
fn a_long_list_builds_only_what_is_on_screen() {
    let built = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let counted = built.clone();
    let mut list = List::new(names(300))
        .height(Length::FULL)
        .render_item(move |name, _| {
            counted.set(counted.get() + 1);
            Label::new(name.clone())
        });
    let viewport = Size::new(400.0, 300.0);
    for _ in 0..3 {
        frame(&mut list, viewport);
    }
    let drawn = frame(&mut list, viewport);
    assert!(
        drawn.contains(&"Item 000".to_string()),
        "the first rows are drawn: {drawn:?}"
    );
    assert!(built.get() < 60, "built {} of 300 items", built.get());
}

/// **The arrows move the selection and the list follows it; Enter chooses it.** Moving down past
/// the bottom brings the row into view, even one that was not built when the move began.
#[test]
fn the_keyboard_moves_the_selection_into_view_and_enter_chooses_it() {
    let chosen = std::rc::Rc::new(std::cell::Cell::new(None));
    let got = chosen.clone();
    let selected = signal(Some(0));
    let mut list = List::new(names(300))
        .height(Length::FULL)
        .render_item(|name, _| Label::new(name.clone()))
        .selected(selected)
        .on_choose(move |at| got.set(Some(at)));
    common::give_keyboard(&mut list);
    let viewport = Size::new(400.0, 300.0);
    frame(&mut list, viewport);
    for _ in 0..40 {
        heca_grid_ui::dispatch(&mut list, &Event::Widget(WidgetIntent::MenuDown));
        frame(&mut list, viewport);
    }
    let drawn = frame(&mut list, viewport);
    assert_eq!(selected.get_untracked(), Some(40));
    assert!(
        drawn.contains(&"Item 040".to_string()),
        "row 40 was brought into view: {drawn:?}"
    );
    assert!(
        !drawn.contains(&"Item 000".to_string()),
        "and the top scrolled away"
    );

    heca_grid_ui::dispatch(&mut list, &Event::Widget(WidgetIntent::Activate));
    assert_eq!(chosen.get(), Some(40), "Enter chose the selected row");
}

/// **Writing the selection selects that row and brings it into view** — far down the list, where
/// nothing was built.
#[test]
fn writing_the_selection_brings_a_far_row_into_view() {
    let selected = signal(None);
    let mut list = List::new(names(300))
        .height(Length::FULL)
        .render_item(|name, _| Label::new(name.clone()))
        .selected(selected);
    let viewport = Size::new(400.0, 300.0);
    frame(&mut list, viewport);
    frame(&mut list, viewport);
    selected.set(Some(250));
    for _ in 0..4 {
        frame(&mut list, viewport);
    }
    let drawn = frame(&mut list, viewport);
    assert!(
        drawn.contains(&"Item 250".to_string()),
        "row 250 is on screen: {drawn:?}"
    );
}

/// **`visible_items(n)` makes the list exactly `n` of its items tall** — from the first frame,
/// before anything was measured, and after; in a box far taller than that.
#[test]
fn visible_items_makes_the_list_that_many_items_tall_from_the_first_frame() {
    let rows = |n| {
        List::new(names(n))
            .render_item(|name, _| Label::new(name.clone()))
            .area("results")
    };
    let mut root = Flex::column()
        .height(Length::FULL)
        .child(rows(300).visible_items(5));
    let mut five = Flex::column().height(Length::FULL).child(rows(5));
    let list_h = |root: &mut Flex| {
        root.tick(heca_grid_ui::testing::FRAME_SECONDS);
        LayoutEngine::new().compute(root, Size::new(400., 800.));
        heca_grid_ui::area(root, "results")
            .unwrap()
            .base()
            .bounds
            .size
            .h
    };
    let first = list_h(&mut root);
    // Compare the actual stack. Rounding each row independently accumulates error.
    let expected = list_h(&mut five);
    assert!(expected > 0. && expected < 800.);
    assert_eq!(first, expected);
    for _ in 0..3 {
        assert_eq!(list_h(&mut root), expected);
    }
}

#[test]
fn a_live_row_limit_settles_without_replacing_the_authors_ceiling() {
    let rows = signal(1usize);
    let mut root = Flex::column().height(Length::FULL).child(
        List::new(names(12))
            .render_item(|name, _| Label::new(name.clone()))
            .visible_items(rows)
            .max_height(100.0)
            .area("results"),
    );
    let mut height = |n| {
        rows.set(n);
        root.tick(heca_grid_ui::testing::FRAME_SECONDS);
        LayoutEngine::new().compute(&mut root, Size::new(400.0, 800.0));
        let list = heca_grid_ui::area(&root, "results").unwrap();
        assert_eq!(
            list.authored_style().layout.max_height,
            Some(Length::Px(100.0))
        );
        list.base().bounds.size.h
    };
    let one = height(1);
    assert!(one > 0.0 && one < 100.0);
    assert_eq!(height(10), 100.0);
    assert_eq!(height(1), one);
}

/// **A builder reaches every row, in whatever order it is written** — the selected row's outline
/// is as wide as `border_width` says, given before `render_item` or after it.
#[test]
fn the_rows_outline_follows_border_width_written_in_any_order() {
    use heca_grid_ui::{PropInput, SetProp};
    let viewport = Size::new(400.0, 300.0);
    let drawn = |list: List<String>| {
        let mut list = list.height(Length::FULL).selected(signal(Some(0)));
        heca_grid_ui::testing::frame(&mut list, viewport);
        format!("{:?}", common::paint_in(&list, &Theme::default(), viewport))
    };
    let label = |name: &String, _| Label::new(name.clone());
    let plain = drawn(List::new(names(3)).render_item(label));
    let after = drawn(List::new(names(3)).render_item(label).border_width(6.0));
    let before = drawn(List::new(names(3)).border_width(6.0).render_item(label));
    assert_ne!(plain, after, "a wider outline is drawn");
    assert_eq!(
        before, after,
        "the order the builders are written in does not matter"
    );
    let described = |value: &PropInput| {
        drawn(
            List::new(names(3))
                .render_item(label)
                .set_prop("border_width", value),
        )
    };
    for value in [PropInput::Number(6.0), PropInput::Text("6.0".into())] {
        assert!(List::<String>::accepts_prop("border_width", &value));
        assert_eq!(described(&value), after);
    }
    for value in [PropInput::Bool(true), PropInput::Number(f64::MAX)] {
        assert!(!List::<String>::accepts_prop("border_width", &value));
        assert_eq!(described(&value), plain);
        let configured = List::new(names(3)).border_width(6.0).render_item(label);
        assert_eq!(drawn(configured.set_prop("border_width", &value)), after);
    }
}

#[test]
fn the_visible_rows_are_measured_without_averaging_in_the_overscan() {
    let count = signal(1usize);
    let height = |heights: Vec<i32>| {
        Flex::column().height(Length::FULL).child(
            List::new(signal(heights))
                .render_item(|&h, _| Flex::row().height(h))
                .visible_items(count)
                .area("results"),
        )
    };
    let measure = |root: &mut Flex| {
        root.tick(heca_grid_ui::testing::FRAME_SECONDS);
        LayoutEngine::new().compute(root, Size::new(420., 800.));
        heca_grid_ui::area(root, "results")
            .unwrap()
            .base()
            .bounds
            .size
            .h
    };
    for (first, rest) in [(20, 100), (100, 20)] {
        let mut list = height(vec![first, rest, rest, rest]);
        count.set(1);
        let one = measure(&mut height(vec![first]));
        let two = one + measure(&mut height(vec![rest]));
        for (limit, expected) in [(1, one), (2, two), (0, 0.), (1, one)] {
            count.set(limit);
            assert_eq!(measure(&mut list), expected);
        }
    }
}

#[test]
fn a_removed_selection_cannot_choose_or_name_a_detached_row() {
    let items = names(2);
    let mut list = List::new(items)
        .render_item(|name, _| Label::new(name.clone()))
        .selected(signal(Some(1)))
        .on_choose(|_| panic!("a removed row was chosen"));
    let selected = list.selected_item();
    common::give_keyboard(&mut list);
    let room = Size::new(420., 400.);
    frame(&mut list, room);
    assert!(selected().is_some());
    for rows in [vec![String::from("Item 000")], vec![]] {
        items.set(rows);
        frame(&mut list, room);
        assert!(selected().is_none());
        heca_grid_ui::dispatch(&mut list, &Event::Widget(WidgetIntent::Activate));
    }
}

#[test]
fn a_live_limit_can_grow_and_reopen_around_a_distant_selection() {
    let selected = signal(Some(0));
    let count = signal(1usize);
    let list = List::new(signal((0..100).collect::<Vec<i32>>()))
        .selected(selected)
        .visible_items(count)
        .area("results")
        .render_item(|&index, _| Flex::row().height(if index == 0 { 100 } else { 20 }));
    let selected_item = list.selected_item();
    let mut root = Flex::column().height(Length::FULL).child(list);
    let mut render = || {
        frame(&mut root, Size::new(420., 800.));
        heca_grid_ui::area(&root, "results")
            .unwrap()
            .base()
            .bounds
            .size
            .h
    };
    let tall = render();
    selected.set(Some(80));
    let one = render();
    assert!(one > 0. && one < tall);
    for n in [2, 7, 0, 1, 4] {
        count.set(n);
        assert_eq!(render(), one * n as f64);
        assert!(selected_item().is_some());
    }
}

#[test]
fn the_initial_jump_survives_a_new_estimate_in_both_directions() {
    for (first, rest) in [(20, 100), (100, 20)] {
        let list = List::new(signal((0..100).collect::<Vec<i32>>()))
            .visible_items(1)
            .selected(signal(Some(80)))
            .render_item(move |&i, _| {
                Flex::row()
                    .height(if i == 0 { first } else { rest })
                    .area(format!("row-{i}"))
            });
        let mut root = Flex::column().height(Length::FULL).child(list.area("list"));
        frame(&mut root, Size::new(420., 800.));
        let viewport = heca_grid_ui::area(&root, "list").unwrap().base().bounds;
        let row = heca_grid_ui::area(&root, "row-80").unwrap().base().bounds;
        assert!(row.loc.y >= viewport.loc.y);
        assert!(row.loc.y + row.size.h <= viewport.loc.y + viewport.size.h);
    }
}

#[test]
fn the_keyboard_reveals_a_built_row_without_resizing_the_window() {
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};

    let list = List::new(names(100))
        .visible_items(1)
        .area("results")
        .selected(signal(Some(80)))
        .render_item(|_, index| Flex::row().height(20).area(format!("item-{index}")));
    list.base().focus(false);
    let mut window = WindowTree::new(
        Flex::column().height(Length::FULL).child(list),
        Theme::default(),
    );
    let room = Size::new(420., 800.);
    for index in [80, 81] {
        if index == 81 {
            assert_eq!(
                window.handle(&Event::Widget(WidgetIntent::MenuDown)),
                Handled::Yes
            );
        }
        window.frame(room, heca_grid_ui::testing::FRAME_SECONDS);
        let viewport = heca_grid_ui::area(window.tree(), "results")
            .unwrap()
            .base()
            .bounds;
        let row = heca_grid_ui::area(window.tree(), &format!("item-{index}"))
            .unwrap()
            .base()
            .bounds;
        assert!(row.loc.y >= viewport.loc.y);
        assert!(row.loc.y + row.size.h <= viewport.loc.y + viewport.size.h);
    }
}
