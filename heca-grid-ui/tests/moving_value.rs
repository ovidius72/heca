//! **A widget written outside the library moves and follows values through the public doors** —
//! the same `animate`, `cycle`, `show_in` and `paint_in` heca's own widgets use, and nothing else.

use heca_grid_ui::builders::IntoLive;
use heca_grid_ui::prelude::*;
use heca_grid_ui::{Base, Component, FrameWalk, LayoutEngine, Motion, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
use std::time::Duration;

/// How far two values may differ and still be the same frame's value.
const SAME: f32 = 1e-4;

fn millis(n: u64) -> Motion {
    Motion::Time(Duration::from_millis(n))
}

/// **A dial, as a third party writes one**: a needle that eases to its value, a pulse while it is
/// on, a caption it draws and a status it shows.
struct Dial {
    base: Base,
    needle: Animated<f32>,
    pulse: Cycling<f32>,
    caption: Signal<String>,
    status: Signal<String>,
}

impl Dial {
    fn new(value: impl IntoLive<f32>, on: impl IntoLive<bool>) -> Self {
        let mut base = Base::new();
        let needle = base.animate(value, Transition::new(millis(200)).easing(Easing::Linear));
        let pulse = base
            .cycle(
                0.0,
                1.0,
                Cycle::new(millis(100))
                    .easing(Easing::Linear)
                    .repeat_forever(),
            )
            .running(on);
        Self {
            base,
            needle,
            pulse,
            caption: signal(String::new()),
            status: signal(String::new()),
        }
    }

    /// What it draws under the needle — followed, and drawn again when it changes.
    fn caption(mut self, text: impl IntoLive<String>) -> Self {
        text.into_live().paint_in(self.caption, &mut self.base);
        self
    }

    /// What it reports — followed, for as long as the dial lives.
    fn status(self, text: impl IntoLive<String>) -> Self {
        text.into_live().show_in(self.status, &self.base);
        self
    }
}

impl Component for Dial {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

fn near(value: f32, expected: f32) -> bool {
    (value - expected).abs() < SAME
}

fn lay_out(dial: &mut Dial) {
    LayoutEngine::new().compute(dial, Size::new(100.0, 100.0));
    dial.tick(0.0);
}

/// **Its needle eases to each new value**, through the library's run, stepped by the frame walk.
#[test]
fn the_needle_eases_to_its_value() {
    let value = signal(0.0);
    let mut dial = Dial::new(value, false);
    lay_out(&mut dial);
    value.set(1.0);
    assert!(dial.tick(0.1));
    assert!(near(dial.needle.get(), 0.5), "{}", dial.needle.get());
    assert!(!dial.tick(0.1));
    assert!(near(dial.needle.get(), 1.0));
}

/// **Its pulse plays while it is on, and rests while it is off.**
#[test]
fn the_pulse_plays_while_on() {
    let on = signal(true);
    let mut dial = Dial::new(0.0, on);
    lay_out(&mut dial);
    assert!(dial.tick(0.05));
    assert!(near(dial.pulse.get(), 0.5), "{}", dial.pulse.get());
    on.set(false);
    assert!(!dial.tick(0.05));
    assert!(near(dial.pulse.get(), 0.0));
}

/// **What it draws is followed and drawn again; what it reports is followed** — the two public
/// doors a widget author uses for a value that changes.
#[test]
fn it_follows_what_it_draws_and_reports() {
    let words = signal(String::from("idle"));
    let mut dial = Dial::new(0.0, false).caption(words).status(words);
    lay_out(&mut dial);
    dial.base().clear_needs_paint();
    words.set(String::from("busy"));
    assert_eq!(dial.caption.get(), "busy");
    assert_eq!(dial.status.get(), "busy");
    assert!(
        dial.base().needs_paint(),
        "a new caption draws the dial again"
    );
}
