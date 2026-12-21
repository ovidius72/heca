//! A moving value's rules, through the widget door: a base animates, the layout starts it, the
//! frame walk steps it.

use super::{Cycle, Easing, Transition, millis};
use crate::builders::Parent as _;
use crate::builders::PresenceExt as _;
use crate::component::{Component, FrameWalk};
use crate::layout::LayoutEngine;
use crate::testing::Frames;
use crate::widgets::Flex;
use heca_core::layout::Size;
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
use std::cell::Cell;
use std::rc::Rc;

/// How far two values may differ and still be the same frame's value.
const SAME: f32 = 1e-4;

fn lay_out(root: &mut dyn Component) {
    LayoutEngine::new().compute(root, Size::new(300.0, 100.0));
}

/// A widget moving a number toward `source` over 200 ms at an even pace, laid out.
fn moving(source: Signal<f32>) -> (Flex, super::Animated<f32>) {
    moving_while(source, signal(true))
}

/// [`moving`], shown while `shown` is true.
fn moving_while(source: Signal<f32>, shown: Signal<bool>) -> (Flex, super::Animated<f32>) {
    let mut root = Flex::row().visible(shown);
    let value = root
        .base_mut()
        .animate(source, Transition::new(millis(200)).easing(Easing::Linear));
    lay_out(&mut root);
    root.tick(0.0);
    (root, value)
}

fn near(value: f32, expected: f32) -> bool {
    (value - expected).abs() < SAME
}

/// **It starts at its source's value, with no run.**
#[test]
fn it_starts_at_its_source() {
    let source = signal(0.4);
    let (mut root, value) = moving(source);
    assert!(near(value.get(), 0.4));
    assert!(!root.tick(0.1), "nothing moves at rest");
}

/// **(b) A new value runs for the full time** and ends there.
#[test]
fn a_new_value_runs_the_full_time() {
    let source = signal(0.0);
    let (mut root, value) = moving(source);
    source.set(1.0);
    assert!(root.tick(0.1));
    assert!(near(value.get(), 0.5), "{}", value.get());
    assert!(!root.tick(0.1), "the run ends on time");
    assert!(near(value.get(), 1.0));
}

/// **(a) Turning back takes only the share it undoes**: a quarter of the way out is a quarter of
/// the time back.
#[test]
fn turning_back_takes_the_share_it_undoes() {
    let source = signal(0.0);
    let (mut root, value) = moving(source);
    source.set(1.0);
    root.tick(0.05);
    assert!(near(value.get(), 0.25));
    source.set(0.0);
    assert!(root.tick(0.025), "half of the 50 ms back");
    assert!(near(value.get(), 0.125), "{}", value.get());
    assert!(!root.tick(0.025), "back in a quarter of the time");
    assert!(near(value.get(), 0.0));
}

/// **Turning back twice counts the way left**: half out, half of that back, then out again is
/// three quarters of the time.
#[test]
fn turning_back_twice_counts_the_way_left() {
    let source = signal(0.0);
    let (mut root, value) = moving(source);
    source.set(1.0);
    root.tick(0.1);
    source.set(0.0);
    root.tick(0.05);
    assert!(near(value.get(), 0.25), "{}", value.get());
    source.set(1.0);
    assert!(root.tick(0.1), "three quarters of 200 ms is 150 ms");
    assert!(root.tick(0.04), "still going at 140 ms");
    assert!(!root.tick(0.02), "ended by 160 ms");
    assert!(near(value.get(), 1.0));
}

/// **(c) The same value again changes nothing**: a source read again that gives the same value
/// keeps the run's pace and curve — it is not started over from where it is.
#[test]
fn the_same_value_changes_nothing() {
    let (target, unrelated) = (signal(0.0_f32), signal(0_u32));
    let mut root = Flex::row();
    // Read again whenever `unrelated` changes, giving the same value.
    let value = root.base_mut().animate(
        move || {
            unrelated.get();
            target.get()
        },
        Transition::new(millis(200)),
    );
    lay_out(&mut root);
    root.tick(0.0);
    target.set(1.0);
    root.tick(0.1);
    unrelated.set(1);
    root.tick(0.05);
    let expected = super::smoothstep(0.75);
    assert!(
        near(value.get(), expected),
        "{} — the run was started over",
        value.get()
    );
}

/// **(d) No time at all is a cut**: the value is there at once, and nothing runs.
#[test]
fn no_time_is_a_cut() {
    let source = signal(0.0);
    let mut root = Flex::row();
    let value = root.base_mut().animate(source, Transition::new(millis(0)));
    lay_out(&mut root);
    root.tick(0.0);
    source.set(1.0);
    assert!(near(value.get(), 1.0));
    assert!(!root.tick(0.0));
}

/// **(e) Each run reads its time in the theme of its window**, when it starts — a theme changed
/// between runs gives the next run its new time, and never changes the one going.
#[test]
fn each_run_reads_its_time_when_it_starts() {
    let quick = crate::Theme::default();
    let mut slow = crate::Theme::default();
    slow.colors.motion.normal = quick.colors.motion.normal * 2;
    let normal = quick.colors.motion.normal.as_secs_f32();

    let source = signal(0.0);
    let mut root = Flex::row();
    let value = root.base_mut().animate(
        source,
        Transition::new(heca_theme::Speed::Normal).easing(Easing::Linear),
    );
    LayoutEngine::new()
        .theme(&quick)
        .compute(&mut root, Size::new(300.0, 100.0));
    root.tick(0.0);
    source.set(1.0);
    LayoutEngine::new()
        .theme(&slow)
        .compute(&mut root, Size::new(300.0, 100.0));
    assert!(
        !root.tick(normal),
        "the run going keeps the time it started with"
    );
    source.set(0.0);
    assert!(
        root.tick(normal),
        "the next run takes the slower theme's time"
    );
    assert!(near(value.get(), 0.5), "{}", value.get());
}

/// **(h) Hidden, nothing moves and no frame is asked for**; shown again, it is at its source's
/// value with no run.
#[test]
fn hidden_it_neither_moves_nor_asks() {
    let frames = Frames::count();
    let (source, shown) = (signal(0.0), signal(true));
    let (mut root, value) = moving_while(source, shown);
    source.set(1.0);
    root.tick(0.05);
    shown.set(false);
    assert!(!root.tick(0.05), "hidden mid-run, it stops");
    frames.served();
    source.set(0.5);
    assert_eq!(
        frames.served(),
        0,
        "a new value while hidden asks for nothing"
    );
    shown.set(true);
    assert!(!root.tick(0.05), "shown again: no run");
    assert!(near(value.get(), 0.5), "{}", value.get());
}

/// **(h) Hidden since it was built, a new value asks for no frame.**
#[test]
fn hidden_since_built_it_asks_for_nothing() {
    let frames = Frames::count();
    let (source, shown) = (signal(0.0), signal(false));
    let mut root = Flex::row().visible(shown);
    let value = root
        .base_mut()
        .animate(source, Transition::new(millis(200)));
    lay_out(&mut root);
    frames.served();
    // Before any step has seen it: it must not take itself for shown.
    source.set(1.0);
    assert_eq!(frames.served(), 0);
    shown.set(true);
    root.tick(0.0);
    assert!(near(value.get(), 1.0));
}

/// **A cut is written now, shown or not** — there is no run to skip, so whoever reads the value
/// reads the new one, even before the widget has been shown once.
#[test]
fn a_cut_is_written_now_shown_or_not() {
    let source = signal(0.0);
    let mut root = Flex::row().visible(false);
    let value = root.base_mut().animate(source, Transition::new(millis(0)));
    lay_out(&mut root);
    source.set(1.0);
    assert!(near(value.get(), 1.0), "written now: {}", value.get());
}

/// **(h) Inside a hidden parent it is hidden too** — no step, no frame.
#[test]
fn inside_a_hidden_parent_it_is_hidden() {
    let frames = Frames::count();
    let source = signal(0.0);
    let mut child = Flex::row();
    let value = child
        .base_mut()
        .animate(source, Transition::new(millis(200)).easing(Easing::Linear));
    let shown = signal(true);
    let mut root = Flex::column().visible(shown).child(child);
    lay_out(&mut root);
    root.tick(0.0);
    shown.set(false);
    root.tick(0.0);
    frames.served();
    source.set(1.0);
    assert!(!root.tick(0.1), "nothing moves under a hidden parent");
    assert_eq!(frames.served(), 0);
    assert!(near(value.get(), 0.0), "{}", value.get());
}

/// **A dropped widget follows nothing**: its source is no longer read, by its run or by anything
/// else the widget followed.
#[test]
fn a_dropped_widget_follows_nothing() {
    use crate::builders::PresenceExt as _;
    let source = signal(0.0);
    let reads = Rc::new(Cell::new(0));
    let counted = reads.clone();
    let read = move || {
        counted.set(counted.get() + 1);
        source.get()
    };
    let shown = signal(true);
    let shown_reads = Rc::new(Cell::new(0));
    let shown_counted = shown_reads.clone();
    let closed = Rc::new(Cell::new(0));
    let closes = closed.clone();
    let mut root = Flex::row()
        .visible(move || {
            shown_counted.set(shown_counted.get() + 1);
            shown.get()
        })
        .on_close(move || closes.set(closes.get() + 1));
    let open = root.base().open;
    root.base_mut().animate(read, Transition::new(millis(200)));
    // An action after a change, and a value the widget is drawn again for.
    let (reacted, watched) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (reacts, watches) = (reacted.clone(), watched.clone());
    root.base_mut().on_change(
        move || {
            reacts.set(reacts.get() + 1);
            source.get()
        },
        |_: &mut Flex, _| {},
    );
    root.base_mut().repaint_on(move || {
        watches.set(watches.get() + 1);
        source.get();
    });
    lay_out(&mut root);
    // The first frame wires what runs when it closes.
    root.tick(0.0);
    drop(root);
    let before = [reads.get(), shown_reads.get(), reacted.get(), watched.get()];
    source.set(1.0);
    shown.set(false);
    open.set(true);
    open.set(false);
    assert_eq!(
        closed.get(),
        0,
        "its close action ran after the widget went"
    );
    assert_eq!(
        reads.get(),
        before[0],
        "the run's source was read after the widget went"
    );
    assert_eq!(
        shown_reads.get(),
        before[1],
        "a followed value was read after the widget went"
    );
    assert_eq!(
        reacted.get(),
        before[2],
        "an on_change was read after the widget went"
    );
    assert_eq!(
        watched.get(),
        before[3],
        "a watched value was read after the widget went"
    );
}

/// A widget cycling a number from 0 to 1 over 200 ms at an even pace.
fn cycling(how: Cycle) -> (Flex, super::Cycling<f32>) {
    cycling_while(how, signal(true))
}

/// [`cycling`], shown while `shown` is true.
fn cycling_while(how: Cycle, shown: Signal<bool>) -> (Flex, super::Cycling<f32>) {
    let mut root = Flex::row().visible(shown);
    let value = root.base_mut().cycle(0.0, 1.0, how.easing(Easing::Linear));
    (root, value)
}

/// **Nothing moves before the widget is laid out**, and then it plays from its first value.
#[test]
fn a_cycle_starts_when_laid_out() {
    let (mut root, value) = cycling(Cycle::new(millis(200)));
    assert!(!root.tick(0.1), "not laid out: nothing moves");
    lay_out(&mut root);
    root.tick(0.0);
    assert!(root.tick(0.1));
    assert!(near(value.get(), 0.5), "{}", value.get());
}

/// **(g) It plays its times, then rests at its second value.**
#[test]
fn a_cycle_plays_its_times() {
    let (mut root, value) = cycling(Cycle::new(millis(200)).repeat(2));
    lay_out(&mut root);
    root.tick(0.0);
    assert!(root.tick(0.2), "the first time ends, the second begins");
    assert!(near(value.get(), 0.0));
    assert!(!root.tick(0.2), "after the second time it rests");
    assert!(near(value.get(), 1.0));
}

/// **(g) Forever keeps going.**
#[test]
fn a_cycle_forever_keeps_going() {
    let (mut root, _) = cycling(Cycle::new(millis(200)).repeat_forever());
    lay_out(&mut root);
    root.tick(0.0);
    for _ in 0..10 {
        assert!(root.tick(0.1));
    }
}

/// **(g) Told not to run from the start, it never starts** — a caret in a field without the
/// keyboard does not blink — and asks for no frame.
#[test]
fn a_cycle_not_running_never_starts() {
    let frames = Frames::count();
    let (root, value) = cycling(Cycle::new(millis(200)).repeat_forever());
    let value = value.running(false);
    let mut root = root;
    lay_out(&mut root);
    frames.served();
    assert!(!root.tick(0.1));
    assert!(near(value.get(), 0.0));
    assert_eq!(frames.served(), 0);
}

/// **Running follows its value**: stopped, it rests at its first value; playing again, it starts
/// from there.
#[test]
fn a_cycle_follows_whether_it_runs() {
    let playing = signal(true);
    let (root, value) = cycling(Cycle::new(millis(200)).repeat_forever());
    let value = value.running(playing);
    let mut root = root;
    lay_out(&mut root);
    root.tick(0.0);
    root.tick(0.1);
    playing.set(false);
    assert!(near(value.get(), 0.0));
    assert!(!root.tick(0.1));
    playing.set(true);
    assert!(root.tick(0.05));
    assert!(near(value.get(), 0.25), "{}", value.get());
}

/// **A restart starts over from its first value.**
#[test]
fn a_restart_starts_over() {
    crate::clock::hold();
    let (mut root, value) = cycling(Cycle::new(millis(200)).repeat_forever());
    lay_out(&mut root);
    root.tick(0.0);
    root.tick(0.15);
    value.restart();
    crate::clock::advance(std::time::Duration::from_millis(50));
    assert!(near(value.get(), 0.0));
    root.tick(0.05);
    assert!(near(value.get(), 0.25), "{}", value.get());
}

/// **(h) A cycle hidden mid-run rests, asks for nothing, and starts over when shown.**
#[test]
fn a_hidden_cycle_rests_and_starts_over() {
    let frames = Frames::count();
    let shown = signal(true);
    let (mut root, value) = cycling_while(Cycle::new(millis(200)).repeat_forever(), shown);
    lay_out(&mut root);
    root.tick(0.0);
    root.tick(0.1);
    shown.set(false);
    assert!(!root.tick(0.1));
    frames.served();
    assert!(!root.tick(0.1));
    assert_eq!(frames.served(), 0);
    shown.set(true);
    assert!(root.tick(0.0));
    assert!(root.tick(0.05));
    assert!(near(value.get(), 0.25), "{}", value.get());
}

/// **A yes-or-no moves an amount between nothing and whole**; a fixed one never runs.
#[test]
fn a_flag_moves_between_nothing_and_whole() {
    let on = signal(false);
    let mut root = Flex::row();
    let amount = root
        .base_mut()
        .animate_flag(on, Transition::new(millis(200)).easing(Easing::Linear));
    let fixed = root
        .base_mut()
        .animate_flag(true, Transition::new(millis(200)));
    lay_out(&mut root);
    root.tick(0.0);
    assert!(near(amount.get(), 0.0) && near(fixed.get(), 1.0));
    on.set(true);
    root.tick(0.05);
    assert!(near(amount.get(), 0.25), "{}", amount.get());
    root.tick(0.2);
    assert!(near(amount.get(), 1.0));
    assert_eq!(
        root.base().runs.len(),
        1,
        "a fixed flag has nothing to follow"
    );
}

/// **Lit is hovered and enabled**, followed as either changes.
#[test]
fn lit_is_hovered_and_enabled() {
    let root = Flex::row();
    let lit = root.base().hover_lit();
    assert!(!lit.get_untracked());
    root.base().pointer.hovered.set(true);
    assert!(lit.get_untracked());
    root.base().disabled.set(true);
    assert!(!lit.get_untracked(), "a disabled widget is not lit");
}

#[test]
fn the_observer_uses_its_own_timing_when_another_window_writes() {
    let observing = crate::Theme::default();
    let mut writing = crate::Theme::default();
    writing.colors.motion.normal = std::time::Duration::ZERO;
    let source = signal(0.0_f32);
    let mut reader = Flex::row();
    let value = reader.base_mut().animate(
        source,
        Transition::new(heca_theme::Speed::Normal).easing(Easing::Linear),
    );
    let glide = reader
        .base_mut()
        .glide(source, super::Glide::new(heca_theme::Speed::Normal));
    let playing = signal(false);
    let cycle = reader
        .base_mut()
        .cycle(
            0_f32,
            1.,
            Cycle::new(heca_theme::Speed::Normal).easing(Easing::Linear),
        )
        .running(playing);
    let size = Size::new(300., 100.);
    LayoutEngine::new()
        .theme(&observing)
        .compute(&mut reader, size);
    reader.tick(0.);
    let window = crate::WindowContext::capture();
    LayoutEngine::new()
        .theme(&writing)
        .compute(&mut Flex::row(), size);
    source.set(1.);
    playing.set(true);
    window.enter();
    assert!(reader.tick(observing.colors.motion.normal.as_secs_f32() / 2.));
    assert!(near(value.get(), 0.5));
    assert!(near(cycle.get(), 0.5));
    assert!(glide.get() > 0. && glide.get() < 1.);
}

#[test]
fn a_stepped_cycle_counts_the_sleep_between_wakes() {
    use crate::animation::Steps;
    use std::time::Duration;
    crate::clock::hold();
    let mut root = Flex::row();
    let value = root.base_mut().cycle(
        0.0_f32,
        1.0,
        Cycle::new(millis(1000))
            .easing(Easing::Steps(Steps::None(2)))
            .repeat_forever(),
    );
    let paused = signal(false);
    let value = value.paused(paused);
    lay_out(&mut root);
    root.tick(0.);
    for expected in [1., 0., 1.] {
        crate::clock::advance(Duration::from_millis(500));
        root.tick(0.05);
        assert!(near(value.get(), expected), "{}", value.get());
    }
    crate::clock::advance(Duration::from_millis(400));
    paused.set(true);
    crate::clock::advance(Duration::from_secs(2));
    paused.set(false);
    crate::clock::advance(Duration::from_millis(110));
    root.tick(0.05);
    assert!(near(value.get(), 0.));
    crate::clock::release();
}

#[test]
fn the_first_layout_schedules_a_continuous_cycle() {
    use crate::runtime::{WindowFrame, WindowTree};
    let mut window = WindowTree::new(crate::Spinner::new(), crate::Theme::default());
    window.frame(Size::new(300., 100.), 0.);
    assert_eq!(window.next_redraw(), Some(0.));
}

#[test]
fn motion_handles_end_with_the_widget() {
    let mut root = Flex::row();
    let base = root.base_mut();
    let value = base.animate::<f32>(0_f32, Transition::new(millis(200)));
    let glide = base.glide(signal(0_f32), super::Glide::new(millis(200)));
    let cycle = base.cycle(0_f32, 1., Cycle::new(millis(200)));
    let timer = base.timer(|| (true, None));
    drop(root);
    assert!(value.value.try_get_untracked().is_none());
    assert!(glide.value.try_get_untracked().is_none());
    assert!(glide.snaps.try_get_untracked().is_none());
    assert!(timer.value.try_get_untracked().is_none());
    assert!(cycle.value.try_get_untracked().is_none());
    assert!(cycle.playing.try_get_untracked().is_none());
    assert!(cycle.paused.try_get_untracked().is_none());
    assert!(cycle.restarts.try_get_untracked().is_none());
}

#[test]
fn a_timer_beyond_the_clock_range_sleeps() {
    let mut root = Flex::row();
    root.base_mut()
        .timer(|| (true, Some(std::time::Duration::MAX)));
    lay_out(&mut root);
    root.tick(0.);
    assert_eq!(root.next_redraw(), None);
}

#[test]
fn the_first_cycle_uses_the_layout_theme_even_if_created_in_another_window() {
    use crate::runtime::{WindowFrame, WindowTree};
    let size = Size::new(300., 100.);
    let normal = crate::Theme::default();
    let mut cut = normal.clone();
    cut.colors.motion.normal = std::time::Duration::ZERO;
    for (ambient, owner, wake) in [(&cut, &normal, Some(0.)), (&normal, &cut, None)] {
        LayoutEngine::new()
            .theme(ambient)
            .compute(&mut Flex::row(), size);
        let mut reader = Flex::row();
        reader
            .base_mut()
            .cycle(0_f32, 1., Cycle::new(heca_theme::Speed::Normal));
        let mut window = WindowTree::new(reader, owner.clone());
        window.frame(size, 0.);
        assert_eq!(window.next_redraw(), wake);
    }
}

#[test]
fn pausing_from_another_window_preserves_the_observers_restart_period() {
    crate::clock::hold();
    let observing = crate::Theme::default();
    let mut writing = observing.clone();
    writing.colors.motion.normal = std::time::Duration::ZERO;
    let paused = signal(false);
    let mut reader = Flex::row();
    let cycle = reader
        .base_mut()
        .cycle(
            0_f32,
            1.,
            Cycle::new(heca_theme::Speed::Normal)
                .easing(Easing::Steps(super::Steps::End(2)))
                .repeat_forever(),
        )
        .paused(paused);
    let size = Size::new(300., 100.);
    LayoutEngine::new()
        .theme(&observing)
        .compute(&mut reader, size);
    reader.tick(0.);
    let window = crate::WindowContext::capture();
    LayoutEngine::new()
        .theme(&writing)
        .compute(&mut Flex::row(), size);
    let period = observing.colors.motion.normal;
    crate::clock::advance(period);
    paused.set(true);
    cycle.restart();
    paused.set(false);
    window.enter();
    assert_eq!(reader.next_redraw(), Some(period.as_secs_f32() / 2.));
    assert_eq!(cycle.get(), 0.);
}

#[test]
fn continuous_cycles_do_not_charge_a_long_pause_to_the_first_frame() {
    crate::clock::hold();
    let paused = signal(false);
    let (mut root, cycle) = cycling(Cycle::new(millis(200)));
    let cycle = cycle.paused(paused);
    lay_out(&mut root);
    root.tick(0.);
    paused.set(true);
    crate::clock::advance(std::time::Duration::from_secs(5));
    paused.set(false);
    crate::clock::advance(std::time::Duration::from_millis(50));
    root.tick(5.05);
    assert!(near(cycle.get(), 0.25));
}
