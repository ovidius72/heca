//! Overflow per axis (CSS `overflow-x` / `overflow-y`): an axis that does not cut is open for
//! paint and for the pointer alike, and an axis that is `Hidden` is moved by code, never by the
//! user.

use heca_grid_ui::prelude::*;
use heca_grid_ui::{
    Component, DrawCommand, Event, Handled, LayoutEngine, Overflow, PaintCx, Point, Scene, Size,
    Theme, dispatch, hit_test, paint_widget,
};
use heca_reactive::SignalGet as _;

/// A strip 100 × 20 cut across only, holding a button wider and taller than it.
fn strip() -> Flex {
    let mut root = Flex::column().align(Align::Start).child(
        Flex::row()
            .width(100.0)
            .height(20.0)
            .align(Align::Start)
            .overflow_x(Overflow::Hidden)
            .child(Button::primary("wide").width(300.0).height(60.0)),
    );
    LayoutEngine::new().compute(&mut root, Size::new(400.0, 400.0));
    root
}

/// **The cut is the strip's box across and open down** — what hangs below is drawn.
#[test]
fn a_strip_cut_across_draws_what_hangs_below_it() {
    let root = strip();
    let own = root.base().children[0].base().bounds;
    let mut scene = Scene::new();
    paint_widget(&root, &mut PaintCx::new(&mut scene, &Theme::default()));
    let clip = scene
        .iter()
        .find_map(|cmd| match cmd {
            DrawCommand::PushClip(rect) => Some(*rect),
            _ => None,
        })
        .expect("the strip cuts what it holds");
    assert_eq!(
        (clip.loc.x, clip.size.w),
        (own.loc.x, own.size.w),
        "cut across"
    );
    assert!(
        clip.loc.y < own.loc.y && clip.loc.y + clip.size.h > own.loc.y + own.size.h + 40.0,
        "open down: {clip:?} vs {own:?}"
    );
}

/// **The pointer meets the same cut** — the button is pressed below the strip, and not past its
/// end.
#[test]
fn a_strip_cut_across_takes_the_pointer_below_it_and_not_past_its_end() {
    let root = strip();
    let own = root.base().children[0].base().bounds;
    let below = Point::new(own.loc.x + 10.0, own.loc.y + own.size.h + 20.0);
    let past = Point::new(own.loc.x + own.size.w + 20.0, own.loc.y + 10.0);
    assert!(hit_test(&root, below).is_some(), "below the strip is open");
    assert!(hit_test(&root, past).is_none(), "past its end is cut");
}

/// A region 100 × 40 holding content three times as wide, across as `overflow_x` says, its
/// horizontal offset in `offset_x`.
fn region(overflow_x: Overflow, offset_x: heca_reactive::Signal<f32>) -> ScrollRegion {
    let mut region = ScrollRegion::new()
        .scroll_offset_x(offset_x)
        .overflow_x(overflow_x)
        .overflow_y(Overflow::Clip)
        .direction(Direction::Row)
        .width(100.0)
        .height(40.0)
        .child(Flex::row().width(300.0).height(40.0).shrink(0.0));
    LayoutEngine::new().compute(&mut region, Size::new(100.0, 40.0));
    region
}

fn wheel_across(region: &mut ScrollRegion) -> Handled {
    let at = Point::new(50.0, 20.0);
    dispatch(region, &Event::pointer_moved(at));
    dispatch(region, &Event::wheel(at, -1.0, 0.0))
}

/// **`Hidden` is moved by code, never by the wheel; `Scroll` by both.**
#[test]
fn a_hidden_axis_is_moved_by_code_and_not_by_the_wheel() {
    let offset_x = heca_reactive::signal(0.0_f32);
    let mut hidden = region(Overflow::Hidden, offset_x);
    assert_eq!(
        wheel_across(&mut hidden),
        Handled::No,
        "the wheel passes it by"
    );
    assert_eq!(offset_x.get_untracked(), 0.0);
    assert_eq!(hidden.scroll_to_x(50.0), 50.0, "code moves it");

    let mut scroll = region(Overflow::Scroll, heca_reactive::signal(0.0));
    assert_eq!(
        wheel_across(&mut scroll),
        Handled::Yes,
        "the wheel moves a Scroll axis"
    );
}

/// **The overflow follows a value**, as a size does: set to a value that changes, the axis takes
/// each new one at the next layout — nothing rebuilt.
#[test]
fn an_overflow_follows_the_value_it_was_given() {
    use heca_grid_ui::Overflow;
    let down = heca_reactive::signal(false);
    let mut region = heca_grid_ui::ScrollRegion::new().overflow_y(move || {
        if down.get() {
            Overflow::Scroll
        } else {
            Overflow::Clip
        }
    });
    heca_grid_ui::LayoutEngine::new().compute(&mut region, heca_grid_ui::Size::new(100.0, 100.0));
    assert_eq!(region.base().style.layout.overflow_y, Overflow::Clip);
    heca_reactive::SignalUpdate::set(&down, true);
    heca_grid_ui::LayoutEngine::new().compute(&mut region, heca_grid_ui::Size::new(100.0, 100.0));
    assert_eq!(region.base().style.layout.overflow_y, Overflow::Scroll);
}
