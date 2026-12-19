//! **Rows wanting attention out of sight are counted at the edges, and a click goes to them** — a
//! `ScrollRegion` with an `EdgeHint` pinned in it.

#[path = "common/mod.rs"]
mod common;

use heca_grid_ui::FrameWalk as _;
use heca_grid_ui::prelude::*;
use heca_grid_ui::widgets::{EdgeHint, PinnedScroll, RevealEdge, Row, ScrollRegion};
use heca_grid_ui::{DrawCommand, Event, FlashHandle, LayoutEngine, PointerButton, Size, Theme};
use std::cell::Cell;
use std::rc::Rc;

const SIZE: Size = Size::new(300.0, 200.0);

#[test]
fn the_first_presented_frame_places_an_existing_alert_on_the_correct_edge() {
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};

    let flash = FlashHandle::new();
    flash.repeat(Tone::Warning);
    let region = ScrollRegion::new()
        .width(Length::FULL)
        .height(Length::FULL)
        .child(Flex::column().height(300.0))
        .child(Row::new().height(40.0).flash(flash))
        .pinned(EdgeHint::new());
    let mut window = WindowTree::new(region, Theme::default());
    let scene = window.frame(SIZE, 0.0);
    let count = scene
        .iter()
        .find_map(|command| match command {
            DrawCommand::Text(text) if text.text == "1" => Some(text.rect),
            _ => None,
        })
        .expect("the offscreen alert is indicated on the first frame");
    assert!(
        count.loc.y > SIZE.h / 2.0,
        "the only alert is below, not above: {count:?}"
    );
}

#[test]
fn finite_alerts_expire_and_change_nearest_tone_even_when_paint_has_no_flash_to_animate() {
    use heca_grid_ui::{
        clock,
        runtime::{WindowFrame, WindowTree},
    };
    use std::time::Duration;
    clock::hold();
    let first = FlashHandle::new();
    let short = FlashHandle::new();
    let long = FlashHandle::new();
    let pin = Cell::new(None);
    let picked = Rc::new(Cell::new(""));
    let row = |name, flash| {
        let picked = picked.clone();
        Row::new()
            .height(50.)
            .flash(flash)
            .on_hint(move || picked.set(name))
    };
    let region = ScrollRegion::new()
        .width(Length::FULL)
        .height(Length::FULL)
        .child(Flex::column().height(300.))
        .child(row("first", first))
        .child(row("short", short))
        .child(row("long", long))
        .pinned(|p: PinnedScroll| {
            pin.set(Some(p));
            Label::new("pin")
        });
    let pin = pin.get().expect("pinned factory got its own region");
    first.repeat_for(Tone::Danger, Duration::from_secs(1));
    short.repeat_for(Tone::Warning, Duration::from_secs(2));
    long.repeat(Tone::Success);
    let mut theme = Theme::default();
    theme.colors.flash.enabled = false;
    let mut window = WindowTree::new(region, theme);
    window.frame(SIZE, 0.);
    window.frame(SIZE, 0.);
    assert_eq!(pin.facts().attention_below, 3);
    assert_eq!(pin.facts().tone_below, Some(Tone::Danger));
    assert_eq!(window.next_redraw(), Some(1.));
    clock::advance(Duration::from_secs(1));
    window.frame(SIZE, 0.);
    assert_eq!(
        pin.facts().attention_below,
        2,
        "expiry changed no geometry and received no input"
    );
    assert_eq!(pin.facts().tone_below, Some(Tone::Warning));
    assert_eq!(window.next_redraw(), Some(1.));
    clock::advance(Duration::from_secs(1));
    // The request is made before a frame has serviced the deadline.
    pin.reveal(RevealEdge::Below);
    window.frame(SIZE, 0.);
    assert_eq!(picked.get(), "long");
    window.tree_mut().scroll_to(0.);
    window.frame(SIZE, 0.);
    assert_eq!(pin.facts().attention_below, 1);
    assert_eq!(pin.facts().tone_below, Some(Tone::Success));
    long.clear();
    window.frame(SIZE, 0.);
    assert_eq!(pin.facts().attention_below, 0);
    clock::release();
}

#[test]
fn a_nested_pins_indicator_is_not_an_additional_row_in_the_outer_viewport() {
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};
    let alert = FlashHandle::new();
    let picked = Rc::new(Cell::new(0));
    let hit = picked.clone();
    let inner_pin = Cell::new(None);
    let outer_pin = Cell::new(None);
    let inner = ScrollRegion::new()
        .height(120.)
        .child(Flex::column().height(300.))
        .child(
            Row::new()
                .height(50.)
                .flash(alert)
                .on_hint(move || hit.set(hit.get() + 1)),
        )
        .pinned(EdgeHint::new())
        .pinned(|p: PinnedScroll| {
            inner_pin.set(Some(p));
            Flex::row()
        });
    let outer = ScrollRegion::new()
        .width(Length::FULL)
        .height(Length::FULL)
        .child(Flex::column().height(300.))
        .child(inner)
        .pinned(|p: PinnedScroll| {
            outer_pin.set(Some(p));
            Flex::row()
        });
    alert.repeat(Tone::Warning);
    let mut window = WindowTree::new(outer, Theme::default());
    window.frame(SIZE, 0.);
    window.frame(SIZE, 0.);
    let outer = outer_pin.get().unwrap();
    let inner = inner_pin.get().unwrap();
    assert_eq!(outer.facts().attention_below, 1);
    assert_eq!(inner.facts().attention_below, 1);
    inner.reveal(RevealEdge::Below);
    window.frame(SIZE, 0.);
    assert_eq!(picked.get(), 1);
    assert_eq!(inner.facts().attention_below, 0);
    assert_eq!(
        outer.facts().attention_below,
        1,
        "the inner request scrolled the outer region"
    );
}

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
    region.scroll_to_child(5);
    let texts = frame(&mut region);
    let pill = counts(&texts).pop().expect("the lower pill");
    let centre =
        heca_grid_ui::Point::new(pill.loc.x + pill.size.w / 2., pill.loc.y + pill.size.h / 2.);
    let (path, _) = heca_grid_ui::collect_hints(&region)
        .into_iter()
        .find(|(path, rect)| {
            rect.contains(centre)
                && heca_grid_ui::node_at(&region, path)
                    .is_some_and(|node| node.text_summary().as_deref() == Some("1"))
        })
        .expect("the pill owns a pick letter");
    activated.set(None);
    assert!(heca_grid_ui::fire_hint(&mut region, &path));
    frame(&mut region);
    assert_eq!(
        activated.get(),
        Some(11),
        "a letter on the pill reaches the same row"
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
