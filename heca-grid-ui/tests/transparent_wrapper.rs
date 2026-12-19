//! A transparent wrapper (`Visibility`, `KeyHint`, `FocusScope`, `Tooltip`, `KeyHintGroup`) lays its
//! child out exactly as the child would be laid out without it.

use heca_grid_ui::prelude::*;
use heca_grid_ui::{FocusScope, KeyHint, KeyHintGroup, LayoutEngine, Size, Tooltip, Visibility};

fn item() -> Row {
    Row::new().child(Label::new("short")).area("row")
}

/// Puts a row inside one kind of wrapper.
type Wrap = fn(Row) -> heca_grid_ui::WidgetModel;

/// The wrapped row's width in a 300px column, and the same row's width with no wrapper.
fn widths(wrap: impl FnOnce(Row) -> heca_grid_ui::WidgetModel) -> (f64, f64) {
    let measure = |child: heca_grid_ui::WidgetModel| {
        let mut root = Flex::column().width(300.0).child(child);
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 200.0));
        heca_grid_ui::area(&root, "row")
            .expect("the row")
            .base()
            .bounds
            .size
            .w
    };
    (
        measure(wrap(item())),
        measure(heca_grid_ui::WidgetModel::new(item())),
    )
}

#[test]
fn a_wrapped_list_item_fills_its_column_as_it_would_unwrapped() {
    let wrappers: [(&str, Wrap); 5] = [
        ("Visibility", |row| {
            heca_grid_ui::WidgetModel::new(
                Visibility::new()
                    .visible(true)
                    .child(Flex::column().child(row)),
            )
        }),
        ("KeyHint", |row| {
            heca_grid_ui::WidgetModel::new(KeyHint::new(row))
        }),
        ("FocusScope", |row| {
            heca_grid_ui::WidgetModel::new(FocusScope::new(row))
        }),
        ("Tooltip", |row| {
            heca_grid_ui::WidgetModel::new(Tooltip::new(row, "tip"))
        }),
        ("KeyHintGroup", |row| {
            heca_grid_ui::WidgetModel::new(KeyHintGroup::new(row))
        }),
    ];
    for (name, wrap) in wrappers {
        let (wrapped, plain) = widths(wrap);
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

/// **Hidden wrappers take no room, nor do the children they hide** — a slot holds four status dots
/// and shows one: the row is one dot wide, and that dot is at its start.
#[test]
fn hidden_wrappers_take_no_room_in_a_row() {
    use heca_grid_ui::widgets::{StatusDot, Visibility};
    let dot = || StatusDot::new(heca_grid_ui::DotStatus::Online);
    let mut row = heca_grid_ui::Flex::row()
        .child(Visibility::new().visible(false).child(dot()))
        .child(Visibility::new().visible(true).child(dot().key("shown")))
        .child(Visibility::new().visible(false).child(dot()))
        .child(Visibility::new().visible(false).child(dot()));
    let mut alone = heca_grid_ui::Flex::row().child(dot());
    for widget in [&mut row as &mut dyn Component, &mut alone] {
        heca_grid_ui::LayoutEngine::new().compute(widget, heca_grid_ui::Size::new(400.0, 40.0));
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
    use heca_grid_ui::widgets::{Button, Visibility};
    let mut row = heca_grid_ui::Flex::row()
        .child(
            Visibility::new()
                .visible(false)
                .child(Button::from("Hidden")),
        )
        .child(Button::from("Shown"));
    heca_grid_ui::LayoutEngine::new().compute(&mut row, heca_grid_ui::Size::new(400.0, 40.0));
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
    use heca_grid_ui::style::Align;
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
        .child(Tooltip::new(Label::new("path").hidden(hidden), "tip"));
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
        .child(Tooltip::new(
            Tooltip::new(Label::new("path").hidden(true), "inner"),
            "outer",
        ));
    assert_eq!(height(&mut nested), height(&mut alone), "no box, no gap");
}
