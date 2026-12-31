//! A widget given a box with `.display(Display::Flex)`.

use super::{bounds_of, item};
use heca_grid_ui::prelude::*;
use heca_grid_ui::{FocusScope, LayoutEngine, Size};

/// **A wrapper given a box and a width is a box that wide**, and its content fills it as a box's
/// does.
#[test]
fn a_wrapper_given_a_box_and_a_width_is_a_box_that_wide() {
    let mut root = Flex::column().width(300).child(
        FocusScope::new()
            .display(Display::Flex)
            .direction(Direction::Column)
            .width(100)
            .area("wrapper")
            .child(Flex::row().height(20).area("content")),
    );
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let width = |area| bounds_of(&root, area).size.w;
    assert_eq!((width("wrapper"), width("content")), (100.0, 100.0));
}

/// **A wrapper given a box: its content's shares are of that box** — 75% of a box at most 350
/// wide, not of the column around it.
#[test]
fn a_wrapper_given_a_box_is_the_box_its_contents_shares_are_of() {
    let mut root = Flex::column().width(400).child(
        FocusScope::new()
            .display(Display::Flex)
            .direction(Direction::Column)
            .max_width(350)
            .area("wrapper")
            .child(item().max_width("75%")),
    );
    LayoutEngine::new().compute(&mut root, Size::new(400.0, 100.0));
    let width = |area| bounds_of(&root, area).size.w;
    assert_eq!((width("wrapper"), width("row")), (350.0, 263.0));
}

/// **A wrapper given a box: its padding is its box's** — what it holds is laid out inside it, and
/// the next sibling starts after it.
#[test]
fn a_wrapper_given_a_box_keeps_its_padding_round_what_it_holds() {
    let mut root = Flex::column()
        .width(400)
        .child(
            FocusScope::new()
                .display(Display::Flex)
                .direction(Direction::Column)
                .padding(10)
                .area("wrapper")
                .child(Flex::row().height(20).area("content")),
        )
        .child(Flex::row().height(20).area("after"));
    LayoutEngine::new().compute(&mut root, Size::new(400.0, 200.0));
    let bounds = |area| bounds_of(&root, area);
    let (wrapper, content, after) = (bounds("wrapper"), bounds("content"), bounds("after"));
    assert_eq!(
        (
            content.loc.x,
            content.loc.y,
            content.size.w,
            wrapper.size.h,
            after.loc.y
        ),
        (10.0, 10.0, 380.0, 40.0, 40.0)
    );
}

#[test]
fn a_placed_wrapper_keeps_its_own_box_whatever_its_content_needs() {
    for minimum in [Length::Px(300.0), Length::Percent(0.75)] {
        let mut root = Flex::column().width(400).height(300).child(
            FocusScope::new()
                .display(Display::Flex)
                .direction(Direction::Column)
                .area("wrapper")
                .at_rect(10.0, 10.0, 200.0, 50.0)
                .child(Flex::row().min_width(minimum).area("content")),
        );
        LayoutEngine::new().compute(&mut root, Size::new(400.0, 300.0));
        let width = |area| bounds_of(&root, area).size.w;
        // The content fills the placed box; 75% of that box is less, 75% of the column would
        // be 300.
        let content = match minimum {
            Length::Percent(_) => 200.0,
            _ => 300.0,
        };
        assert_eq!(
            (width("wrapper"), width("content")),
            (200.0, content),
            "{minimum:?}: shares of the content are of the placed box"
        );
    }
}

#[test]
fn zero_grow_on_a_wrapper_given_a_box_holds_it_in_either_builder_order() {
    let child = || Flex::row().width(60.0).grow(1.0);
    for wrapped in [
        FocusScope::new()
            .display(Display::Flex)
            .grow(0.0)
            .child(child()),
        FocusScope::new()
            .child(child())
            .display(Display::Flex)
            .grow(0.0),
    ] {
        let mut root = Flex::row().width(300.0).child(wrapped.area("wrapper"));
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
        let wrapper = bounds_of(&root, "wrapper");
        assert_eq!(wrapper.size.w, 60.0);
    }
}

/// **A grid told `Display::Flex` shares its room by its children's parts**, as any flex box does:
/// what it lays out as is what `display` says, not whether it has a template.
#[test]
fn a_grid_told_to_display_as_flex_shares_by_parts() {
    let mut root = Grid::new()
        .template_column("1fr")
        .display(Display::Flex)
        .direction(Direction::Row)
        .width(300)
        .height(40)
        .child(Flex::row().flex(1.0).area("one"))
        .child(Flex::row().flex(2.0).area("two"));
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 40.0));
    let width = |area| bounds_of(&root, area).size.w;
    assert_eq!((width("one"), width("two")), (100.0, 200.0));
}
