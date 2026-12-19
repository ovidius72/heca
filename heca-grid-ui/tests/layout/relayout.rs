use super::*;
use heca_grid_ui::FrameWalk as _;
use heca_reactive::SignalUpdate as _;

/// **Collapsing a dock or a group asks for the layout pass that re-places its rows.**
///
/// The toggle runs on a CLICK, outside any layout pass, so applying `hidden` moves nothing on its
/// own — every row keeps the bounds it already had and is painted where it used to be. That is
/// what put a dock's rows on top of each other, and left nothing on screen when it was reopened,
/// until an unrelated window resize happened to run a pass.
#[test]
fn collapsing_a_dock_or_a_group_asks_for_a_layout() {
    use heca_grid_ui::{Component, DockFrame, ItemGroup, Label, PointerButton, Row, RowVariant};

    // A dock and a group, each collapsed by the same gesture a user makes: a click on its header.
    let mut dock = DockFrame::new("PANES")
        .child(
            Row::new()
                .variant(RowVariant::List)
                .child(Label::new("zsh")),
        )
        .child(
            Row::new()
                .variant(RowVariant::List)
                .child(Label::new("nvim")),
        );
    dock.base_mut().style.layout.width = Length::Px(300.0);
    LayoutEngine::new()
        .base_font(14.0)
        .compute(&mut dock, Size::new(300.0, 400.0));
    let _ = heca_grid_ui::take_needs_layout(&dock);

    let header = dock.base().children[0].base().bounds;
    let at = Point::new(
        header.loc.x + header.size.w / 2.0,
        header.loc.y + header.size.h / 2.0,
    );
    heca_grid_ui::dispatch(&mut dock, &Event::pointer_pressed(at, PointerButton::Left));
    heca_grid_ui::dispatch(&mut dock, &Event::pointer_released(at, PointerButton::Left));
    assert!(
        heca_grid_ui::take_needs_layout(&dock),
        "a dock collapsed and nobody asked for a layout — its rows keep their old bounds",
    );

    let mut group = ItemGroup::new("COLUMN")
        .child(Row::new().variant(RowVariant::List).child(Label::new("a")))
        .child(Row::new().variant(RowVariant::List).child(Label::new("b")));
    group.base_mut().style.layout.width = Length::Px(300.0);
    LayoutEngine::new()
        .base_font(14.0)
        .compute(&mut group, Size::new(300.0, 400.0));
    let _ = heca_grid_ui::take_needs_layout(&group);

    let header = group.base().children[0].base().bounds;
    let at = Point::new(
        header.loc.x + header.size.w / 2.0,
        header.loc.y + header.size.h / 2.0,
    );
    heca_grid_ui::dispatch(&mut group, &Event::pointer_pressed(at, PointerButton::Left));
    heca_grid_ui::dispatch(
        &mut group,
        &Event::pointer_released(at, PointerButton::Left),
    );
    assert!(
        heca_grid_ui::take_needs_layout(&group),
        "a group collapsed and nobody asked for a layout — its rows keep their old bounds",
    );
}

/// **Showing or hiding a wrapped child asks for a layout pass**, because `hidden` is the engine's
/// `display: none` — flipping it moves every sibling, and a repaint alone redraws them all where
/// they used to be.
#[test]
fn revealing_a_hidden_child_asks_for_the_layout_that_moves_its_siblings() {
    use heca_grid_ui::{Label, Visibility};

    let shown = heca_reactive::signal(false);
    let row = Visibility::new()
        .visible(shown)
        .child(Label::new("~/projects/heca"));
    let mut page = Flex::column().child(Label::new("zsh")).child(row);
    LayoutEngine::new()
        .base_font(14.0)
        .compute(&mut page, Size::new(300.0, 200.0));
    let _ = heca_grid_ui::take_needs_layout(&page);

    page.tick(heca_grid_ui::testing::FRAME_SECONDS);
    assert!(
        !heca_grid_ui::take_needs_layout(&page),
        "nothing changed, nothing to lay out"
    );

    // The path arrives.
    shown.set(true);
    page.tick(heca_grid_ui::testing::FRAME_SECONDS);
    assert!(
        heca_grid_ui::take_needs_layout(&page),
        "a row appeared and nobody asked for a layout — it stays collapsed until something else does",
    );
}

/// **A label whose text changes is measured again, with no frame stepped and nothing checking it.**
/// The label declares that its size follows its text; writing the text is enough for the library
/// to ask for the layout that gives it its new width.
#[test]
fn a_new_text_asks_for_the_layout_that_gives_the_label_its_width() {
    use heca_grid_ui::Label;
    use heca_reactive::signal;

    let words = signal(String::from("zsh"));
    let mut label = Label::new(words);
    let mut engine = LayoutEngine::new().base_font(14.0);
    engine.compute(&mut label, Size::new(600.0, 200.0));
    let _ = heca_grid_ui::take_needs_layout(&label);
    let before = label.base().bounds.size.w;

    words.set(String::from("~/projects/heca, a longer folder"));
    assert!(
        heca_grid_ui::take_needs_layout(&label),
        "the text changed and nobody asked for a layout — the label keeps its old width",
    );
    engine.compute(&mut label, Size::new(600.0, 200.0));
    assert!(
        label.base().bounds.size.w > before,
        "and once laid out it is as wide as its new text"
    );
}
