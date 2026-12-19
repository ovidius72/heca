use super::*;
use crate::event::PointerButton;
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<(&'static str, bool)>>>;
/// A resolved wheel event over the region under test. The router puts a real one here only
/// when the pointer is over the region; these tests call the widget directly, so they say so.
fn wheel(delta_x: f32, delta_y: f32) -> Event {
    Event::Scroll(crate::event::PointerEvent {
        delta_x,
        delta_y,
        ..crate::event::PointerEvent::at(Point::new(10.0, 10.0))
    })
}
/// A **raw** wheel at a point — for the tests that go through the router, which is what
/// decides whose wheel it is.
fn wheel_at(pos: Point, delta_x: f32, delta_y: f32) -> Event {
    Event::wheel(pos, delta_x, delta_y)
}
fn region_with_children(child_heights: &[f64]) -> ScrollRegion {
    let rows: Vec<crate::widgets::Flex> = child_heights
        .iter()
        .map(|&h| crate::widgets::Flex::column().height(h as f32).shrink(0.0))
        .collect();
    laid_out(
        bare(ScrollRegion::new())
            .width(200.0)
            .height(100.0)
            .child(rows),
    )
}
/// A region with the given horizontal overflow and child WIDTHS laid left→right in a 100×100
/// viewport (mirrors `region_with_children`, which lays out heights).
fn h_region_with_widths(overflow_x: crate::Overflow, child_widths: &[f64]) -> ScrollRegion {
    let columns: Vec<crate::widgets::Flex> = child_widths
        .iter()
        .map(|&w| crate::widgets::Flex::column().width(w as f32).shrink(0.0))
        .collect();
    laid_out(
        bare(ScrollRegion::new())
            .overflow_x(overflow_x)
            .direction(crate::style::Direction::Row)
            .width(100.0)
            .height(100.0)
            .child(columns),
    )
}
/// A child `h` tall, kept at its height whatever room it is given (CSS `flex-shrink: 0`).
fn row_of(h: f32) -> crate::widgets::Flex {
    crate::widgets::Flex::column().height(h).shrink(0.0)
}
/// A child `w` × `h`, kept at that size.
fn block(w: f32, h: f32) -> crate::widgets::Flex {
    crate::widgets::Flex::column()
        .width(w)
        .height(h)
        .shrink(0.0)
}
/// A child whose height follows `h`, kept at it — content that grows between layouts.
fn growing(h: heca_reactive::Signal<crate::style::Length>) -> crate::widgets::Flex {
    crate::widgets::Flex::column()
        .height(move || h.get())
        .shrink(0.0)
}
/// `region` — children already given — as a bare 200 × 100 viewport, laid out by the engine.
fn sized(region: ScrollRegion) -> ScrollRegion {
    laid_out(bare(region).width(200.0).height(100.0))
}
/// Lay `region` out again, as the host does after a change — its `on_layout` runs inside.
fn relayout(region: &mut ScrollRegion) {
    crate::LayoutEngine::new().compute(region, ROOM);
}
/// The room every test region is laid out in.
const ROOM: Size = Size::new(1000.0, 1000.0);
/// `region` with no padding and no gap of its own, so its content starts at its corner and each
/// child at the end of the one before — the numbers these tests reason in.
fn bare(region: ScrollRegion) -> ScrollRegion {
    region.padding(0.0).padding_x(0.0).padding_y(0.0).gap(0.0)
}
/// `region` laid out by the engine at its own size, from the window's corner — what every
/// geometry here reads, never bounds stamped by hand.
fn laid_out(mut region: ScrollRegion) -> ScrollRegion {
    crate::LayoutEngine::new().compute(&mut region, ROOM);
    region
}
/// A region wired to all three callbacks, plus the log they write to.
fn recorder() -> (Log, ScrollRegion) {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let (a, b, c) = (log.clone(), log.clone(), log.clone());
    let r = region_with_children(&[400.0])
        .on_scroll_start(move |s| a.borrow_mut().push(("start", s.event.is_some())))
        .on_scroll(move |s| b.borrow_mut().push(("scroll", s.event.is_some())))
        .on_scroll_end(move |s| c.borrow_mut().push(("end", s.event.is_some())));
    (log, r)
}

mod part_0;
mod part_1;
mod part_2;

mod follow_bottom;
#[test]
fn an_idle_viewport_neither_rediscovers_nor_recounts_rows_even_when_measured_again() {
    use super::attention::{CLASSIFICATIONS, INDEX_BUILDS};
    use crate::{
        FlashHandle,
        prelude::*,
        runtime::{WindowFrame, WindowTree},
    };

    let alert = FlashHandle::new();
    let mut region = ScrollRegion::new()
        .width(300.)
        .height(160.)
        .child(Flex::column().height(80.).flash(alert))
        .child(Flex::column().height(400.))
        .pinned(crate::widgets::EdgeHint::new());
    alert.repeat(Tone::Warning);
    let size = Size::new(300., 160.);
    crate::LayoutEngine::new().compute(&mut region, size);
    region.scroll_to(180.);
    let mut window = WindowTree::new(region, Theme::default());
    window.frame(size, 0.);
    window.frame(size, 0.);
    INDEX_BUILDS.set(0);
    CLASSIFICATIONS.set(0);
    for _ in 0..5 {
        window.invalidate_layout();
        window.frame(size, 0.);
    }
    assert_eq!(
        INDEX_BUILDS.get(),
        0,
        "an unchanged region was indexed again"
    );
    assert_eq!(
        CLASSIFICATIONS.get(),
        0,
        "an unchanged set of rows was counted again"
    );
    alert.clear();
    window.frame(size, 0.);
    assert!(
        CLASSIFICATIONS.get() > 0,
        "clearing an alert did not invalidate its projection"
    );
}
