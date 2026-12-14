//! **Rows wanting attention out of sight are counted at the edges, and a click goes to them** — a
//! `ScrollRegion` with an `EdgeHint` pinned in it.

#[path = "common/mod.rs"]
mod common;

use heca_grid_ui::FrameWalk as _;
use heca_grid_ui::prelude::*;
use heca_grid_ui::widgets::{EdgeHint, Row, ScrollRegion};
use heca_grid_ui::{DrawCommand, Event, FlashHandle, LayoutEngine, PointerButton, Size, Theme};
use std::cell::Cell;
use std::rc::Rc;

const SIZE: Size = Size::new(300.0, 200.0);

fn frame(region: &mut ScrollRegion) -> Vec<(String, heca_grid_ui::Rectangle)> {
    LayoutEngine::new().compute(region, SIZE);
    region.tick(heca_grid_ui::testing::FRAME_SECONDS);
    LayoutEngine::new().compute(region, SIZE);
    let scene = common::paint_in(region, &Theme::default(), SIZE);
    scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some((t.text.clone(), t.rect)),
            _ => None,
        })
        .collect()
}

#[test]
fn rows_wanting_attention_out_of_sight_are_counted_and_a_click_reveals_and_activates_one() {
    let activated = Rc::new(Cell::new(None::<usize>));
    let flashes: Vec<FlashHandle> = (0..12).map(|_| FlashHandle::new()).collect();
    let mut region = ScrollRegion::new().height(Length::Px(200.0));
    for (i, flash) in flashes.iter().enumerate() {
        let activated = activated.clone();
        region = region.child(
            Row::new()
                .flash(*flash)
                .height(Length::Px(40.0))
                .on_click(move |_| activated.set(Some(i)))
                .child(Label::new(format!("row {i}"))),
        );
    }
    let mut region = region.pinned(EdgeHint::new());
    let counts = |texts: &[(String, heca_grid_ui::Rectangle)]| -> Vec<heca_grid_ui::Rectangle> {
        texts
            .iter()
            .filter(|(t, _)| t.parse::<usize>().is_ok())
            .map(|(_, r)| *r)
            .collect()
    };
    let texts = frame(&mut region);
    assert!(
        counts(&texts).is_empty(),
        "nothing wants attention: no hint: {texts:?}"
    );

    flashes[0].repeat(Tone::Warning);
    flashes[11].repeat(Tone::Warning);
    region.scroll_to_child(5);
    let texts = frame(&mut region);
    let pills = counts(&texts);
    assert_eq!(pills.len(), 2, "one above, one below: {texts:?}");
    assert!(
        texts
            .iter()
            .filter(|(t, _)| t.parse::<usize>().is_ok())
            .all(|(t, _)| t == "1"),
        "each pill counts one: {texts:?}"
    );
    let below = *pills
        .iter()
        .max_by(|a, b| a.loc.y.total_cmp(&b.loc.y))
        .unwrap();
    assert!(
        texts.iter().any(|(t, _)| t == "row 5"),
        "the rows under the hint still draw"
    );

    // A finite burst is not attention.
    flashes[0].clear();
    flashes[0].trigger(Tone::Success);
    let texts = frame(&mut region);
    assert_eq!(
        counts(&texts).len(),
        1,
        "a burst is not attention: {texts:?}"
    );

    let at = heca_grid_ui::Point::new(
        below.loc.x + below.size.w / 2.0,
        below.loc.y + below.size.h / 2.0,
    );
    heca_grid_ui::dispatch(
        &mut region,
        &Event::pointer_pressed(at, PointerButton::Left),
    );
    heca_grid_ui::dispatch(
        &mut region,
        &Event::pointer_released(at, PointerButton::Left),
    );
    let texts = frame(&mut region);
    assert!(
        texts.iter().any(|(t, _)| t == "row 11"),
        "the row is brought into view: {texts:?}"
    );
    assert_eq!(
        activated.get(),
        Some(11),
        "and activated, as picking it would"
    );
}

/// **The lower pill stands at the bottom edge even when the upper one is hidden** — each pill has
/// its own row of the hint's grid, so a hidden one never moves the other.
#[test]
fn the_lower_pill_stays_at_the_bottom_when_the_upper_one_is_hidden() {
    let flashes: Vec<FlashHandle> = (0..12).map(|_| FlashHandle::new()).collect();
    let mut region = ScrollRegion::new().height(Length::Px(200.0));
    for (i, flash) in flashes.iter().enumerate() {
        region = region.child(
            Row::new()
                .flash(*flash)
                .height(Length::Px(40.0))
                .child(Label::new(format!("row {i}"))),
        );
    }
    let mut region = region.pinned(EdgeHint::new());
    flashes[11].repeat(Tone::Warning);
    let texts = frame(&mut region);
    let pills: Vec<_> = texts
        .iter()
        .filter(|(t, _)| t.parse::<usize>().is_ok())
        .map(|(_, r)| *r)
        .collect();
    assert_eq!(pills.len(), 1, "only the lower pill: {texts:?}");
    assert!(
        pills[0].loc.y > SIZE.h / 2.0,
        "the lower pill sits in the lower half: {pills:?}"
    );
}
