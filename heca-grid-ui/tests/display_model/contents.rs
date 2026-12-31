//! A widget with no box of its own (`display: contents`).

use super::{bounds_of, item};
use heca_grid_ui::prelude::*;
use heca_grid_ui::style::TextSize;
use heca_grid_ui::{
    Elapsed, FocusScope, KeyHint, KeyHintGroup, LayoutEngine, Size, Tooltip, Visibility,
};
use heca_reactive::{SignalUpdate as _, signal};

/// Builds one kind of sized child.
type Child = fn() -> Flex;

/// The wrapped row's width in a 300px column, and the same row's width with no wrapper.
fn widths(wrap: impl FnOnce(Row) -> heca_grid_ui::WidgetModel) -> (f64, f64) {
    let measure = |child: heca_grid_ui::WidgetModel| {
        let mut root = Flex::column().width(300.0).child(child);
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 200.0));
        bounds_of(&root, "row").size.w
    };
    (
        measure(wrap(item())),
        measure(heca_grid_ui::WidgetModel::new(item())),
    )
}

#[test]
fn a_wrapped_list_item_fills_its_column_as_it_would_unwrapped() {
    for (name, wrap) in every_wrapper() {
        let (wrapped, plain) = widths(|row| wrap(heca_grid_ui::WidgetModel::new(row)));
        // The row's frame takes no layout space: it is as wide as the column.
        assert_eq!(plain, 300.0);
        assert_eq!(
            wrapped, plain,
            "{name} keeps its child as wide as the column"
        );
    }
}

#[test]
fn a_wrapped_child_in_a_row_keeps_its_natural_width_and_a_growing_one_still_grows() {
    let mut root = Flex::row()
        .width(300.0)
        .child(Visibility::new().visible(true).child(Label::new("short")))
        .child(
            Visibility::new()
                .visible(true)
                .child(Flex::row().grow(1.0).child(Label::new("rest"))),
        );
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 40.0));
    let first = root.base().children[0].base().bounds.size.w;
    let second = root.base().children[1].base().children[0]
        .base()
        .bounds
        .size
        .w;
    assert!(
        first < 100.0,
        "a label in a row keeps its own width, got {first}"
    );
    assert_eq!(
        first + second,
        300.0,
        "the growing child takes the rest of the row"
    );
}

/// **Every child is laid out in the parent**, as if written there: a second `.child(..)` adds, as
/// on any parent, and each keeps its own limit and its place among the parent's children.
#[test]
fn each_child_of_a_widget_with_no_box_is_laid_out_in_its_parent() {
    let mut root = Flex::row().width(300.0).gap(10).child(
        FocusScope::new()
            .area("wrapper")
            .child(Flex::row().width(100).height(20).area("first"))
            .child(Flex::row().width(50).height(30).area("second")),
    );
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let bounds = |area| bounds_of(&root, area);
    let (first, second, wrapper) = (bounds("first"), bounds("second"), bounds("wrapper"));
    assert_eq!((first.loc.x, first.size.w), (0.0, 100.0));
    assert_eq!(
        (second.loc.x, second.size.w),
        (110.0, 50.0),
        "the row's gap is between them"
    );
    assert_eq!(
        (wrapper.loc.x, wrapper.size.w, wrapper.size.h),
        (0.0, 160.0, 30.0),
        "its rect is the area they cover"
    );
}

/// **A grid places the boxes of a child with no box of its own** — each by the area it names.
#[test]
fn a_grid_places_what_a_widget_with_no_box_holds() {
    let mut grid = Grid::new()
        .template_column("100px 200px")
        .template_row("40px")
        .template_area(["left right"])
        .child(
            KeyHint::new()
                .child(Flex::row().area("right"))
                .child(Flex::row().area("left")),
        );
    LayoutEngine::new().compute(&mut grid, Size::new(300.0, 40.0));
    let bounds = |area| bounds_of(&grid, area);
    assert_eq!((bounds("left").loc.x, bounds("left").size.w), (0.0, 100.0));
    assert_eq!(
        (bounds("right").loc.x, bounds("right").size.w),
        (100.0, 200.0)
    );
}

/// **A grid area named on a widget with no box of its own is reported** — only a box takes a cell;
/// what it holds is placed as it says itself.
#[test]
fn an_area_on_a_widget_with_no_box_in_a_grid_is_reported() {
    let said = heca_grid_ui::testing::defects(|| {
        let mut grid = Grid::new()
            .template_column("100px 200px")
            .template_row("40px")
            .template_area(["left right"])
            .child(
                FocusScope::new()
                    .key("scope")
                    .area("right")
                    .child(Flex::row().key("held")),
            );
        LayoutEngine::new().compute(&mut grid, Size::new(300.0, 40.0));
        let held = heca_grid_ui::node_with_key(&grid, "held").expect("the held row");
        assert_eq!(held.base().bounds.loc.x, 0.0, "the area does nothing");
    });
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("`scope`") && said[0].contains("`area`"),
        "{}",
        said[0]
    );
}

/// **A tree that did not change changes no node** — a widget with no box of its own included.
#[test]
fn laying_out_a_settled_tree_with_no_box_widgets_changes_nothing() {
    let mut root = Flex::column()
        .width(300)
        .child(FocusScope::new().child(KeyHint::new().child(item()).child(item())));
    let mut engine = LayoutEngine::new();
    engine.compute(&mut root, Size::new(300.0, 100.0));
    engine.compute(&mut root, Size::new(300.0, 100.0));
    assert_eq!(engine.updated_nodes(), 0);
}

/// **A widget given a box and back** — its children move between its box and its parent's in the
/// same retained tree, and each layout is the one the tree describes.
#[test]
fn a_widget_given_a_box_and_back_is_laid_out_each_way() {
    let mut root = Flex::column()
        .width(300)
        .child(FocusScope::new().area("wrapper").child(item()));
    let mut engine = LayoutEngine::new();
    let room = Size::new(300.0, 100.0);
    for (display, width) in [(None, 300.0), (Some(Display::Flex), 100.0), (None, 300.0)] {
        let scope = root.base_mut().children[0].base_mut();
        scope.style.layout.display = display;
        scope.style.layout.direction = Direction::Column;
        scope.style.layout.width = display.map_or(Length::Auto, |_| Length::Px(100.0));
        scope.mark_needs_layout();
        engine.compute(&mut root, room);
        let row = bounds_of(&root, "row");
        assert_eq!(row.size.w, width, "{display:?}");
        engine.compute(&mut root, room);
        assert_eq!(engine.updated_nodes(), 0, "{display:?} settles");
    }
}

/// **A box property on a widget with no box does nothing, and saying it is reported**, naming the
/// property and the one word that gives it a box.
#[test]
fn a_size_on_a_widget_with_no_box_is_reported() {
    let said = heca_grid_ui::testing::defects(|| {
        let mut root = Flex::column()
            .width(300)
            .child(FocusScope::new().width(100).key("scope").child(item()));
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
        let row = bounds_of(&root, "row");
        assert_eq!(row.size.w, 300.0, "the width does nothing");
    });
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("`scope`") && said[0].contains("`width`"),
        "{}",
        said[0]
    );
    assert!(said[0].contains(".display(Display::Flex)"), "{}", said[0]);
}

/// **A widget with no box that holds nothing covers nothing** — the area its holder covers is
/// that of what is laid out, not stretched to where the empty one was placed.
#[test]
fn an_empty_widget_with_no_box_adds_nothing_to_what_its_holder_covers() {
    let mut root = Flex::column()
        .width(300)
        .child(Flex::row().height(20))
        .child(
            FocusScope::new()
                .area("scope")
                .child(Flex::row().height(20).area("held"))
                .child(KeyHint::new()),
        );
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    assert_eq!(bounds_of(&root, "scope"), bounds_of(&root, "held"));
}

/// **A shorthand is reported by the name it was written with**, not as each side it writes.
#[test]
fn a_shorthand_on_a_widget_with_no_box_is_reported_once() {
    let said = heca_grid_ui::testing::defects(|| {
        let mut root = Flex::column()
            .width(300)
            .child(FocusScope::new().padding(4).key("scope").child(item()));
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    });
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("so `padding` written"), "{}", said[0]);
}

/// **A box property written later on a widget already laid out is reported too** — once, on the
/// layout after the write, not on every layout.
#[test]
fn a_share_written_on_a_widget_with_no_box_already_laid_out_is_reported_once() {
    let mut root = Flex::column()
        .width(300)
        .child(FocusScope::new().key("scope").child(item()));
    let mut engine = LayoutEngine::new();
    let room = Size::new(300.0, 100.0);
    engine.compute(&mut root, room);
    let said = heca_grid_ui::testing::defects(|| {
        let scope = heca_grid_ui::node_with_key_mut(&mut root, "scope").expect("the scope");
        scope.set_flex(2.0);
        scope.base_mut().mark_needs_layout();
        engine.compute(&mut root, room);
        heca_grid_ui::node_with_key_mut(&mut root, "scope")
            .expect("the scope")
            .base_mut()
            .mark_needs_layout();
        engine.compute(&mut root, room);
    });
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("`scope`") && said[0].contains("`flex`"),
        "{}",
        said[0]
    );
}

#[test]
fn nested_wrappers_use_the_current_live_width_limit_in_one_layout() {
    let limit = signal(Length::Px(100.0));
    let mut root = Flex::column().width(300.0).child(
        FocusScope::new()
            .area("wrapper")
            .child(KeyHint::new().child(item().max_width(limit))),
    );
    let mut engine = LayoutEngine::new();
    let room = Size::new(300.0, 100.0);
    engine.compute(&mut root, room);
    let wrapper = bounds_of(&root, "wrapper");
    assert_eq!(wrapper.size.w, 100.0);
    limit.set(Length::Px(300.0));
    engine.compute(&mut root, room);
    let row = bounds_of(&root, "row");
    assert_eq!(row.size.w, 300.0);
}

#[test]
fn nested_wrappers_apply_a_live_percentage_maximum_once() {
    let limit = signal(Length::FULL);
    let child = || Flex::row().max_width(limit).max_height(limit);
    let mut root = Flex::column()
        .width(400)
        .child(child().height(20).area("plain"))
        .child(FocusScope::new().child(KeyHint::new().child(child().height(20).area("wrapped"))));
    let mut engine = LayoutEngine::new();
    let area_size = |root: &dyn Component, area| bounds_of(root, area).size;
    for (value, expected) in [
        (Length::FULL, 400.),
        (Length::HALF, 200.),
        (Length::FULL, 400.),
    ] {
        limit.set(value);
        engine.compute(&mut root, Size::new(400., 100.));
        assert_eq!(
            (area_size(&root, "plain").w, area_size(&root, "wrapped").w),
            (expected, expected),
            "{value:?}"
        );
    }

    let mut grid = Grid::new()
        .template_column("400px 400px")
        .template_row("400px")
        .template_area(["plain wrapped"])
        .child(child().area("plain"))
        .child(FocusScope::new().child(KeyHint::new().child(child().area("wrapped"))));
    for (value, side) in [
        (Length::HALF, 200.),
        (Length::FULL, 400.),
        (Length::HALF, 200.),
    ] {
        limit.set(value);
        engine.compute(&mut grid, Size::new(800., 400.));
        let expected = Size::new(side, side);
        assert_eq!(
            (area_size(&grid, "plain"), area_size(&grid, "wrapped")),
            (expected, expected),
            "{value:?}",
        );
    }
}

#[test]
fn nested_wrappers_resolve_preferred_and_minimum_sizes_against_the_outer_box() {
    let column = signal(Length::Px(400.0));
    let limit = signal(Length::FULL);
    let children: [(&str, Child); 3] = [
        ("relative minimum", || Flex::row().min_width("75%")),
        ("fixed minimum", || Flex::row().min_width(300)),
        ("preferred share", || Flex::row().width("50%")),
    ];
    for (name, child) in children {
        let child = || child().height(20).max_width(limit);
        let mut root = Flex::column()
            .width(column)
            .child(child().area("plain"))
            .child(
                FocusScope::new()
                    .area("outer")
                    .child(KeyHint::new().child(child().area("wrapped"))),
            );
        let mut engine = LayoutEngine::new();
        for (room, maximum) in [
            (400.0, Length::FULL),
            (400.0, Length::HALF),
            (800.0, Length::HALF),
            (400.0, Length::FULL),
        ] {
            column.set(Length::Px(room));
            limit.set(maximum);
            engine.compute(&mut root, Size::new(f64::from(room), 100.0));
            let width = |area| bounds_of(&root, area).size.w;
            let plain = width("plain");
            assert_eq!(
                (width("outer"), width("wrapped")),
                (plain, plain),
                "{name} at {room}px with {maximum:?}"
            );
        }
    }
}

#[test]
fn a_placed_child_keeps_its_rect_through_any_number_of_wrappers() {
    let placed = || {
        Flex::column()
            .at_rect(10.0, 50.0, 200.0, 100.0)
            .area("placed")
    };
    let wrappers: [(&str, Wrapper); 3] = [
        ("none", |child| child),
        ("one", |child| {
            heca_grid_ui::WidgetModel::new(FocusScope::new().child(child))
        }),
        ("two", |child| {
            heca_grid_ui::WidgetModel::new(FocusScope::new().child(KeyHint::new().child(child)))
        }),
    ];
    for (name, wrap) in wrappers {
        let mut root = Flex::column()
            .width(400)
            .height(300)
            .child(wrap(heca_grid_ui::WidgetModel::new(placed())));
        LayoutEngine::new().compute(&mut root, Size::new(400.0, 300.0));
        let bounds = bounds_of(&root, "placed");
        assert_eq!(
            (bounds.loc.x, bounds.loc.y, bounds.size.w, bounds.size.h),
            (10.0, 50.0, 200.0, 100.0),
            "{name} wrapper"
        );
    }
}

/// Wraps the content in one kind of wrapper.
type Wrapper = fn(heca_grid_ui::WidgetModel) -> heca_grid_ui::WidgetModel;

fn every_wrapper() -> [(&'static str, Wrapper); 6] {
    [
        ("Visibility", |content| {
            heca_grid_ui::WidgetModel::new(Visibility::new().visible(true).child(content))
        }),
        ("KeyHint", |content| {
            heca_grid_ui::WidgetModel::new(KeyHint::new().child(content))
        }),
        ("FocusScope", |content| {
            heca_grid_ui::WidgetModel::new(FocusScope::new().child(content))
        }),
        ("Tooltip", |content| {
            heca_grid_ui::WidgetModel::new(Tooltip::from("tip").child(content))
        }),
        ("KeyHintGroup", |content| {
            heca_grid_ui::WidgetModel::new(KeyHintGroup::new().child(content))
        }),
        ("two wrappers", |content| {
            heca_grid_ui::WidgetModel::new(FocusScope::new().child(KeyHint::new().child(content)))
        }),
    ]
}

/// One parent, the content and the sibling after it.
type Case = (&'static str, fn() -> Flex, fn() -> Flex, fn() -> Flex);

/// **Wrapped content is laid out exactly as unwrapped** — its own minimum, margins, shrinking
/// and growing hold, and the sibling after it lands where it would. Each case is a way a wrapper
/// that was a box of its own got it wrong.
#[test]
fn wrapped_content_is_laid_out_as_it_is_unwrapped() {
    let cases: [Case; 6] = [
        (
            "a box never narrower than tall",
            || Flex::row().width(300).align("start"),
            || {
                Flex::row()
                    .min_width_to_height()
                    .padding_y(10)
                    .child(Label::new("7"))
            },
            || Flex::row().width(20).height(20),
        ),
        (
            "a relative margin",
            || Flex::column().width(400),
            || Flex::row().height(20).margin_left(Length::Percent(0.1)),
            || Flex::row().height(20),
        ),
        (
            "a set width in a row too narrow",
            || Flex::row().width(100),
            || Flex::row().width(80).height(20),
            || Flex::row().width(70).height(20),
        ),
        (
            "growing above a minimum",
            || Flex::row().width(300),
            || Flex::row().grow(1.0).min_width(100),
            || Flex::row().grow(1.0).width(150),
        ),
        (
            "a margin and no minimum",
            || Flex::column().width(200),
            || Flex::row().height(20).margin(10),
            || Flex::row().height(20),
        ),
        (
            "a set size that grows",
            || Flex::row().width(300),
            || Flex::row().width(60).height(20).grow(1.0),
            || Flex::row().width(60).height(20),
        ),
    ];
    for (name, parent, content, sibling) in cases {
        let place = |content: heca_grid_ui::WidgetModel| {
            let mut root = parent().child(content).child(sibling().area("sibling"));
            LayoutEngine::new().compute(&mut root, Size::new(400.0, 200.0));
            let bounds = |area| bounds_of(&root, area);
            (bounds("content"), bounds("sibling"))
        };
        let plain = place(heca_grid_ui::WidgetModel::new(content().area("content")));
        for (wrapper, wrap) in every_wrapper() {
            assert_eq!(
                place(wrap(heca_grid_ui::WidgetModel::new(
                    content().area("content")
                ))),
                plain,
                "{name} in {wrapper}"
            );
        }
    }
}

#[test]
fn a_wrapper_contains_both_rows_of_a_fixed_or_live_list() {
    let rows = signal(Vec::<&str>::new());
    let row = |name| Label::new(name).key(name);
    let fixed = FocusScope::new().child([row("first"), row("second")]);
    let live = FocusScope::new().child(rows.map(move |name| row(*name)));
    let size = Size::new(300.0, 100.0);
    let mut engine = LayoutEngine::new();
    let mut live_root = Flex::column().child(live.area("wrapper"));
    engine.compute(&mut live_root, size);
    rows.set(vec!["first", "second"]);
    for root in [
        &mut live_root,
        &mut Flex::column().child(fixed.area("wrapper")),
    ] {
        engine.compute(root, size);
        let wrapper = heca_grid_ui::area(root, "wrapper").expect("the wrapper");
        let first = heca_grid_ui::node_with_key(wrapper, "first").expect("first row");
        let second = heca_grid_ui::node_with_key(wrapper, "second").expect("second row");
        let region = wrapper.base().bounds;
        assert!(first.base().bounds.loc.y < second.base().bounds.loc.y);
        assert_eq!(
            region.size.h,
            first.base().bounds.size.h + second.base().bounds.size.h
        );
    }
}

/// **Hidden wrappers take no room, nor do the children they hide** — a slot holds four status dots
/// and shows one: the row is one dot wide, and that dot is at its start.
#[test]
fn hidden_wrappers_take_no_room_in_a_row() {
    use heca_grid_ui::widgets::StatusDot;
    let dot = || StatusDot::new(heca_grid_ui::DotStatus::Online);
    let mut row = Flex::row()
        .child(Visibility::new().visible(false).child(dot()))
        .child(Visibility::new().visible(true).child(dot().key("shown")))
        .child(Visibility::new().visible(false).child(dot()))
        .child(Visibility::new().visible(false).child(dot()));
    let mut alone = Flex::row().child(dot());
    for widget in [&mut row as &mut dyn Component, &mut alone] {
        LayoutEngine::new().compute(widget, Size::new(400.0, 40.0));
    }
    assert_eq!(
        row.base().bounds.size.w,
        alone.base().bounds.size.w,
        "one dot wide"
    );
    let shown = heca_grid_ui::node_with_key(&row, "shown").expect("the shown dot");
    assert_eq!(
        shown.base().bounds.loc.x,
        row.base().bounds.loc.x,
        "at the start"
    );
}

/// **What a hidden wrapper holds is out of reach too** — no picker letter, no pointer, no paint for
/// a button inside a `Visibility` that does not show.
#[test]
fn what_a_hidden_wrapper_holds_is_out_of_reach() {
    let mut row = Flex::row()
        .child(
            Visibility::new()
                .visible(false)
                .child(Button::from("Hidden")),
        )
        .child(Button::from("Shown"));
    LayoutEngine::new().compute(&mut row, Size::new(400.0, 40.0));
    let hints = heca_grid_ui::collect_hints(&row);
    assert_eq!(
        hints.len(),
        1,
        "only the shown button is offered a letter: {hints:?}"
    );
    let theme = heca_grid_ui::Theme::default();
    let mut scene = heca_grid_ui::Scene::new();
    heca_grid_ui::paint_child(&row, &mut heca_grid_ui::PaintCx::new(&mut scene, &theme));
    let painted: Vec<_> = scene
        .iter()
        .filter_map(|command| match command {
            heca_grid_ui::DrawCommand::Text(text) => Some(text.text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(painted, ["Shown"], "only the shown button is drawn");
}

/// **A wrapper sized by its content still lets its child be cut** — a label that cuts, wrapped and
/// centred in a column narrower than its words, stays inside the column as it does unwrapped. A
/// flexible track would take the label's whole natural width there and push the column out.
#[test]
fn a_wrapped_label_in_a_centred_column_is_cut_to_the_column() {
    // A plain label: it cuts at its end by default.
    let label = || Label::new("a-label-far-wider-than-its-column");
    let width = |child: heca_grid_ui::WidgetModel| {
        let mut root = Flex::column().align(Align::Center).child(child);
        LayoutEngine::new().compute(&mut root, Size::new(80.0, 40.0));
        root.base().bounds.size.w
    };
    let plain = width(heca_grid_ui::WidgetModel::new(label()));
    let wrapped = width(heca_grid_ui::WidgetModel::new(
        Visibility::new().visible(true).child(label()),
    ));
    assert_eq!(plain, 80.0, "unwrapped, the label is cut to the column");
    assert_eq!(wrapped, plain, "wrapped, it is cut the same way");
}

/// **A wrapper around a hidden widget is not there either** — in a column with a gap, a wrapped
/// label that hides itself leaves the column as tall as if it had never been placed, the gap
/// included, and showing it again brings both back. A wrapper that kept its box kept the gap.
#[test]
fn a_wrapper_around_a_hidden_widget_leaves_no_gap() {
    use heca_reactive::{SignalUpdate as _, signal};
    let hidden = signal(true);
    let height = |root: &mut Flex| {
        LayoutEngine::new().compute(root, Size::new(200.0, 200.0));
        root.base().bounds.size.h
    };
    let mut alone = Flex::column().gap(Spacing::S3).child(Label::new("name"));
    let mut with_hidden = Flex::column()
        .gap(Spacing::S3)
        .child(Label::new("name"))
        .child(Tooltip::from("tip").child(Label::new("path").hidden(hidden)));
    let alone = height(&mut alone);
    assert_eq!(height(&mut with_hidden), alone, "hidden: no box, no gap");
    hidden.set(false);
    assert!(
        height(&mut with_hidden) > alone,
        "shown again: the label and its gap are back"
    );
}

/// **Two wrappers deep, the same** — a hidden label in a tooltip in a tooltip leaves no gap: the
/// question goes down through every wrapper.
#[test]
fn a_wrapper_around_a_wrapper_around_a_hidden_widget_leaves_no_gap() {
    let height = |root: &mut Flex| {
        LayoutEngine::new().compute(root, Size::new(200.0, 200.0));
        root.base().bounds.size.h
    };
    let mut alone = Flex::column().gap(Spacing::S3).child(Label::new("name"));
    let mut nested = Flex::column()
        .gap(Spacing::S3)
        .child(Label::new("name"))
        .child(
            Tooltip::from("outer")
                .child(Tooltip::from("inner").child(Label::new("path").hidden(true))),
        );
    assert_eq!(height(&mut nested), height(&mut alone), "no box, no gap");
}

/// **Text runs held by a widget with no box of its own sit on the row's line**, however many it
/// holds — each where it would be written straight in the row.
#[test]
fn runs_held_by_a_widget_with_no_box_sit_on_the_rows_line() {
    let runs = |wrapped: bool| {
        let small = |key: &'static str| Label::new("small").font_size(TextSize::Xs).key(key);
        let big = Label::new("BIG").font_size(TextSize::Lg);
        let mut row = if wrapped {
            Flex::row()
                .child(big)
                .child(FocusScope::new().child(small("a")).child(small("b")))
        } else {
            Flex::row().child(big).child(small("a")).child(small("b"))
        };
        LayoutEngine::new().compute(&mut row, Size::new(400.0, 100.0));
        let top = |key| {
            heca_grid_ui::node_with_key(&row, key)
                .expect(key)
                .base()
                .bounds
                .loc
                .y
        };
        (top("a"), top("b"))
    };
    let (straight, wrapped) = (runs(false), runs(true));
    assert!(
        straight.0 > 0.0,
        "the small runs move down to the big one's line"
    );
    assert_eq!(wrapped, straight);
}

/// **`Elapsed` has no box of its own** — its label is laid out in the row as if written there.
#[test]
fn elapsed_lays_its_label_in_its_parent() {
    let mut row = Flex::row()
        .gap(10)
        .child(Flex::row().width(20))
        .child(Elapsed::since(
            std::time::SystemTime::now(),
            Label::new("").key("ago"),
        ))
        .child(Label::new("next").key("after"));
    LayoutEngine::new().compute(&mut row, Size::new(300.0, 40.0));
    let bounds = |key| {
        heca_grid_ui::node_with_key(&row, key)
            .expect(key)
            .base()
            .bounds
    };
    let (ago, after) = (bounds("ago"), bounds("after"));
    assert_eq!(ago.loc.x, 30.0, "after the first box and the row's gap");
    assert_eq!(
        after.loc.x,
        ago.loc.x + ago.size.w + 10.0,
        "the row's gap after it"
    );
}

/// **A window root with no box of its own lays out what it holds in the window's column** — in
/// their `order`, sharing its height by their `flex` parts, as a column box would: a body that
/// scrolls takes what is left, not its content's height.
#[test]
fn a_root_with_no_box_shares_the_window_by_parts() {
    let body = heca_grid_ui::ScrollRegion::new()
        .flex(1.0)
        .area("main")
        .child(Flex::column().height(1000));
    let mut root = FocusScope::new()
        .child(Flex::row().height(20).order(1).area("footer"))
        .child(Flex::row().height(20).area("header"))
        .child(body);
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 200.0));
    let (header, body, footer) = (
        bounds_of(&root, "header"),
        bounds_of(&root, "main"),
        bounds_of(&root, "footer"),
    );
    assert_eq!((header.loc.y, body.loc.y), (0.0, 20.0), "in order");
    assert_eq!(body.size.h, 160.0, "the body takes what is left");
    assert_eq!(footer.loc.y, 180.0, "the footer last, by its order");
}
