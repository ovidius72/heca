//! A builder called again replaces what it followed; what a widget follows goes with it; a
//! widget following focus reads its signal only when it changes.

use crate::builders::{IntoLive, LayoutExt as _};
use crate::component::{Base, Component, FrameWalk as _};
use crate::layout::LayoutEngine;
use crate::style::{Length, Space};
use crate::widgets::Flex;
use heca_core::layout::Size;
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
use std::cell::Cell;
use std::rc::Rc;

fn lay_out(root: &mut dyn Component) {
    LayoutEngine::new().compute(root, Size::new(300.0, 100.0));
}

/// A live length reading `source`, counting how often it is read.
fn counted(source: Signal<f32>, reads: &Rc<Cell<u32>>) -> impl Fn() -> Length + 'static {
    let reads = reads.clone();
    move || {
        reads.set(reads.get() + 1);
        Length::Px(source.get())
    }
}

/// **A width set twice follows only the second**: the first value changing reads nothing.
#[test]
fn a_width_set_twice_follows_only_the_second() {
    let (first, second) = (signal(10.0), signal(20.0));
    let (old, new) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let mut root = Flex::row()
        .width(counted(first, &old))
        .width(counted(second, &new));
    lay_out(&mut root);
    root.tick(0.0);
    let before = old.get();
    first.set(11.0);
    assert_eq!(
        old.get(),
        before,
        "the replaced width is followed by nothing"
    );
    second.set(21.0);
    assert!(new.get() > 0, "the second is followed");
}

/// **A gap set twice follows only the second.**
#[test]
fn a_gap_set_twice_follows_only_the_second() {
    let (first, second) = (signal(1.0_f32), signal(2.0_f32));
    let reads = Rc::new(Cell::new(0));
    let counted = reads.clone();
    let mut root = Flex::row()
        .gap(move || {
            counted.set(counted.get() + 1);
            Space::Px(first.get())
        })
        .gap(move || Space::Px(second.get()));
    lay_out(&mut root);
    root.tick(0.0);
    let before = reads.get();
    first.set(3.0);
    assert_eq!(
        reads.get(),
        before,
        "the replaced gap is followed by nothing"
    );
}

/// **A value shown twice in the same place shows only the second**, and a fixed value after a
/// followed one lets the followed one go.
#[test]
fn a_value_shown_twice_shows_only_the_second() {
    let base = Base::new();
    let target = signal(0);
    let (first, second) = (signal(1), signal(2));
    first.into_live().show_in(target, &base);
    second.into_live().show_in(target, &base);
    first.set(10);
    assert_eq!(
        target.get_untracked(),
        2,
        "the first is followed by nothing"
    );
    second.set(20);
    assert_eq!(target.get_untracked(), 20, "the second is");
    7.into_live().show_in(target, &base);
    second.set(30);
    assert_eq!(
        target.get_untracked(),
        7,
        "a fixed value lets the followed one go"
    );
}

/// **What a dropped widget followed is followed by nothing** — a live width included.
#[test]
fn a_dropped_widget_follows_no_width() {
    let source = signal(10.0);
    let reads = Rc::new(Cell::new(0));
    let mut root = Flex::row().width(counted(source, &reads));
    lay_out(&mut root);
    drop(root);
    let before = reads.get();
    source.set(12.0);
    assert_eq!(
        reads.get(),
        before,
        "nothing reads it after the widget is gone"
    );
}

/// **A moving value's `running` set twice follows only the second.**
#[test]
fn running_set_twice_follows_only_the_second() {
    use crate::animation::{Cycle, Easing, millis};
    let (first, second) = (signal(true), signal(false));
    let mut base = Base::new();
    let pulse = base
        .cycle(0.0_f32, 1.0, Cycle::new(millis(100)).easing(Easing::Linear))
        .running(first)
        .running(second);
    first.set(false);
    first.set(true);
    assert!(
        !pulse.playing.get_untracked(),
        "the first is followed by nothing"
    );
    second.set(true);
    assert!(pulse.playing.get_untracked(), "the second is");
}

/// **At rest a widget following focus reads no signal**: a change it has not heard yet — still
/// inside a batch — is not seen by a frame, however many run.
#[test]
fn at_rest_focus_follow_reads_no_signal() {
    let open = signal(false);
    let mut root = Flex::row();
    root.base_mut().follow_focus(open);
    root.tick(0.0);
    heca_reactive::batch(|| {
        open.set(true);
        root.tick(0.0);
        assert!(
            !root.base().focused.get_untracked(),
            "a frame reads nothing by itself"
        );
    });
    assert!(
        root.base().is_focused(),
        "the change, heard, takes the keyboard"
    );
}

/// **Following another signal lets the first go**, and stopping lets every signal go.
#[test]
fn a_new_focus_signal_replaces_the_old() {
    let (first, second) = (signal(false), signal(false));
    let mut root = Flex::row();
    root.base_mut().follow_focus(first);
    root.base_mut().follow_focus_modal(second);
    first.set(true);
    assert!(
        !root.base().is_focused(),
        "the first moves nothing any more"
    );
    second.set(true);
    assert!(root.base().is_focused(), "the second does");
    second.set(false);
    assert!(!root.base().is_focused(), "and lets go");

    root.base_mut().stop_focus_follow();
    second.set(true);
    assert!(!root.base().is_focused(), "stopped, nothing moves it");
}

/// **A followed width then a fixed one follows nothing** — the fixed value lets the live one go.
#[test]
fn a_live_width_then_a_fixed_one_follows_nothing() {
    let source = signal(10.0);
    let reads = Rc::new(Cell::new(0));
    let mut root = Flex::row()
        .width(counted(source, &reads))
        .width(Length::Px(40.0));
    lay_out(&mut root);
    root.tick(0.0);
    let before = reads.get();
    source.set(12.0);
    assert_eq!(reads.get(), before, "the live width is followed by nothing");
}

/// **A followed gap then a fixed one follows nothing.**
#[test]
fn a_live_gap_then_a_fixed_one_follows_nothing() {
    let source = signal(1.0_f32);
    let reads = Rc::new(Cell::new(0));
    let counted = reads.clone();
    let mut root = Flex::row()
        .gap(move || {
            counted.set(counted.get() + 1);
            Space::Px(source.get())
        })
        .gap(Space::Px(4.0));
    lay_out(&mut root);
    root.tick(0.0);
    let before = reads.get();
    source.set(3.0);
    assert_eq!(reads.get(), before, "the live gap is followed by nothing");
}
