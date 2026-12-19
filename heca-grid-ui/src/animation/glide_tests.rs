//! A glide's rules, through the widget door: a base glides, the layout starts it, the frame walk
//! steps it.

use super::{Distance, Glide, Gliding, millis};
use crate::builders::PresenceExt as _;
use crate::component::{Component, FrameWalk};
use crate::layout::LayoutEngine;
use crate::testing::Frames;
use crate::widgets::Flex;
use heca_core::layout::{Point, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

/// The time constant every glide here settles with, in seconds.
const TAU: f32 = 0.1;

/// One frame of a fast display, in seconds — a few milliseconds.
const FRAME: f32 = 0.004;

/// How far two values may differ and still be the same frame's value.
const SAME: f64 = 1e-3;

/// The glide every test here settles with: the time constant [`TAU`].
fn settle() -> Glide {
    Glide::new(millis((TAU * 1000.0) as u64))
}

fn lay_out(root: &mut dyn Component) {
    LayoutEngine::new().compute(root, Size::new(300.0, 100.0));
}

/// A widget gliding a number toward `source` with the time constant [`TAU`], laid out and shown.
fn gliding(source: Signal<f64>) -> (Flex, Gliding<f64>) {
    gliding_while(source, signal(true))
}

/// [`gliding`], shown while `shown` is true.
fn gliding_while(source: Signal<f64>, shown: Signal<bool>) -> (Flex, Gliding<f64>) {
    let mut root = Flex::row().visible(shown);
    let value = root.base_mut().glide(source, settle());
    lay_out(&mut root);
    root.tick(0.0);
    (root, value)
}

fn near(value: f64, expected: f64) -> bool {
    (value - expected).abs() < SAME
}

/// **It starts at its source's value, and asks for nothing at rest.**
#[test]
fn a_glide_starts_at_its_source() {
    let source = signal(40.0);
    let (mut root, value) = gliding(source);
    assert!(near(value.get(), 40.0));
    assert!(!root.tick(FRAME), "nothing moves at rest");
}

/// **One time constant covers the share `1 − e^(−1)` of the way** — an exponential settle.
#[test]
fn a_glide_covers_its_share_in_one_time_constant() {
    let source = signal(0.0);
    let (mut root, value) = gliding(source);
    source.set(100.0);
    assert!(root.tick(TAU));
    let share = 1.0 - (-1.0_f64).exp();
    assert!(near(value.get(), 100.0 * share), "{}", value.get());
}

/// **It lands exactly and stops asking for frames** once within half a pixel.
#[test]
fn a_glide_lands_and_stops() {
    let source = signal(0.0);
    let (mut root, value) = gliding(source);
    source.set(100.0);
    let mut frames = 0;
    while root.tick(FRAME) {
        frames += 1;
        assert!(frames < 10_000, "it never arrived");
    }
    assert_eq!(value.get(), 100.0, "landed exactly");
    assert!(!root.tick(FRAME), "and asks for nothing more");
}

/// **One long frame lands where many short ones do** — frame-rate independent.
#[test]
fn one_long_frame_lands_where_many_short_ones_do() {
    let (long_source, short_source) = (signal(0.0), signal(0.0));
    let (mut long, long_value) = gliding(long_source);
    let (mut short, short_value) = gliding(short_source);
    long_source.set(100.0);
    short_source.set(100.0);
    let steps = 25;
    long.tick(FRAME * steps as f32);
    for _ in 0..steps {
        short.tick(FRAME);
    }
    assert!(
        (long_value.get() - short_value.get()).abs() < 0.01,
        "{} against {}",
        long_value.get(),
        short_value.get()
    );
}

/// **A target that moves every frame is followed without a stop at each move**: every frame the
/// value moves on, never starting again from rest, and it trails the target by a steady distance —
/// the target's speed times the time constant — instead of falling further behind.
#[test]
fn a_target_moving_every_frame_is_followed_without_a_stop() {
    /// How far the target moves each frame, in pixels.
    const STRIDE: f64 = 1.0;
    let source = signal(0.0);
    let (mut root, value) = gliding(source);
    let mut before = value.get();
    let mut last_step = 0.0;
    let frames = (TAU * 20.0 / FRAME) as usize;
    for frame in 1..=frames {
        source.set(STRIDE * frame as f64);
        assert!(root.tick(FRAME), "still going at frame {frame}");
        let step = value.get() - before;
        assert!(step > 0.0, "stopped at frame {frame}");
        assert!(
            step >= last_step - SAME,
            "slowed down at frame {frame}: {step} after {last_step}"
        );
        (before, last_step) = (value.get(), step);
    }
    let speed = STRIDE / f64::from(FRAME);
    let lag = source.get() - value.get();
    let steady = speed * f64::from(TAU);
    assert!(
        (lag - steady).abs() < steady * 0.05,
        "it trails by {lag}, not the steady {steady}"
    );
}

/// **No time at all is a cut**: the value is the target at once, and nothing runs.
#[test]
fn a_glide_with_no_time_is_a_cut() {
    let source = signal(0.0);
    let mut root = Flex::row();
    let value = root.base_mut().glide(source, Glide::new(millis(0)));
    lay_out(&mut root);
    root.tick(0.0);
    source.set(100.0);
    assert!(near(value.get(), 100.0));
    assert!(!root.tick(FRAME));
}

/// **An action following a gliding value acts on this frame's value** — the frame the glide
/// moves in also runs what the move sets off, so nothing drawn trails the value by a frame.
#[test]
fn an_action_after_a_glide_step_runs_in_the_same_frame() {
    let source = signal(0.0);
    let mut root = Flex::row();
    let value = root.base_mut().glide(source, settle());
    let seen = std::rc::Rc::new(std::cell::Cell::new(0.0));
    let said = seen.clone();
    root.base_mut()
        .on_change(move || value.get(), move |_: &mut Flex, at| said.set(at));
    lay_out(&mut root);
    root.tick(0.0);
    source.set(100.0);
    root.tick(FRAME);
    assert!(
        near(seen.get(), value.get_untracked()),
        "the action saw {} in the frame the glide reached {}",
        seen.get(),
        value.get_untracked()
    );
}

/// **A cut is written now, shown or not** — there is no glide to skip, so whoever reads the value
/// reads the new one, even before the widget has been shown once.
#[test]
fn a_cut_is_written_now_shown_or_not() {
    let source = signal(0.0);
    let mut root = Flex::row().visible(false);
    let value = root.base_mut().glide(source, Glide::new(millis(0)));
    lay_out(&mut root);
    source.set(100.0);
    assert!(near(value.get(), 100.0), "written now: {}", value.get());
}

/// **`snap` lands on the source now and leaves nothing running**; the next change glides again.
#[test]
fn a_snap_lands_now_and_the_next_change_glides() {
    let source = signal(0.0);
    let (mut root, value) = gliding(source);
    source.set(100.0);
    root.tick(FRAME);
    value.snap();
    assert_eq!(value.get(), 100.0, "there now");
    assert!(!root.tick(FRAME), "nothing left to run");
    source.set(200.0);
    assert!(root.tick(FRAME), "the next change glides");
    assert!(
        value.get() > 100.0 && value.get() < 200.0,
        "{}",
        value.get()
    );
}

/// **A snap at rest writes nothing** — the value is already there.
#[test]
fn a_snap_at_rest_changes_nothing() {
    let source = signal(40.0);
    let (mut root, value) = gliding(source);
    let writes = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = writes.clone();
    heca_reactive::create_effect(move |_: Option<()>| {
        value.get();
        counted.set(counted.get() + 1);
    });
    value.snap();
    assert_eq!(writes.get(), 1, "only the effect's own first read");
    assert!(!root.tick(FRAME));
}

/// **Hidden, nothing moves and no frame is asked for**; shown again, it is at its target.
#[test]
fn a_hidden_glide_neither_moves_nor_asks() {
    let frames = Frames::count();
    let (source, shown) = (signal(0.0), signal(true));
    let (mut root, value) = gliding_while(source, shown);
    source.set(100.0);
    root.tick(FRAME);
    shown.set(false);
    assert!(!root.tick(FRAME), "hidden mid-glide, it stops");
    frames.served();
    source.set(50.0);
    assert_eq!(
        frames.served(),
        0,
        "a new target while hidden asks for nothing"
    );
    shown.set(true);
    assert!(!root.tick(FRAME), "shown again: no glide");
    assert!(near(value.get(), 50.0), "{}", value.get());
}

/// **A value not in pixels says how close is arrived**: an amount between `0` and `1`, a third of
/// the way from its target, would land at once under a pixel's floor; under its own it glides.
#[test]
fn a_glide_arrives_within_its_own_distance() {
    /// Close enough for an amount between `0` and `1`.
    const AMOUNT_ARRIVED: f64 = 1e-3;
    /// Less than a pixel's floor away.
    const START: f64 = 0.7;
    let source = signal(START);
    let mut root = Flex::row();
    let value = root
        .base_mut()
        .glide(source, settle().arrive_within(AMOUNT_ARRIVED));
    lay_out(&mut root);
    root.tick(0.0);
    source.set(1.0);
    assert!(
        root.tick(FRAME),
        "a pixel's floor would have landed it at once"
    );
    assert!(value.get() < 1.0, "{}", value.get());
    while root.tick(FRAME) {}
    assert_eq!(value.get(), 1.0);
}

/// **A value with parts has arrived only once every part has**: its distance is the largest gap.
#[test]
fn a_distance_is_the_largest_gap_of_any_part() {
    let (from, to) = (Point::new(0.0, 0.0), Point::new(3.0, -7.0));
    assert_eq!(from.distance(&to), 7.0);
    assert_eq!(to.distance(&from), 7.0);
}

/// **A glide of a point moves both parts together.**
#[test]
fn a_glide_of_a_point_moves_both_parts() {
    let source = signal(Point::new(0.0, 0.0));
    let mut root = Flex::row();
    let value = root.base_mut().glide(source, settle());
    lay_out(&mut root);
    root.tick(0.0);
    source.set(Point::new(100.0, 50.0));
    root.tick(TAU);
    let at = value.get();
    assert!(
        (at.y * 2.0 - at.x).abs() < SAME,
        "{at:?}: the parts kept together"
    );
}
