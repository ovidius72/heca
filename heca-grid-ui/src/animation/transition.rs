//! **How a value moves**: [`Transition`] — to each new value it is given, as CSS `transition` —
//! and [`Cycle`] — between two values on its own, as CSS `animation` — with the [`Easing`] they
//! move by.

use heca_theme::Timing;

/// **How the time of a run is spent** — CSS `transition-timing-function`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Easing {
    /// The same pace from start to end (CSS `linear`).
    Linear,
    /// Speeding up, then settling — the library's one smoothed pace, so two values moving together
    /// read as the same material. The default.
    #[default]
    Standard,
    /// In jumps, never in between (CSS `steps()`): a caret's blink, a ticking hand.
    Steps(Steps),
}

/// **How many jumps, and which ends show** — CSS `steps(n, jump-end | jump-none)`.
///
/// No jumps at all — `End(0)`, `None(0)` or `None(1)` — moves at an even pace, never a panic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Steps {
    /// `n` jumps, the end never shown before the run ends: `0, 1/n, …, (n-1)/n` (CSS `jump-end`).
    End(u32),
    /// `n` values with both ends shown: `0, 1/(n-1), …, 1` (CSS `jump-none`). A caret is
    /// `None(2)`: fully on for the first half, off for the second.
    None(u32),
}

impl Easing {
    /// `progress` (`0.0..=1.0`, the time spent) as the share of the way the value has gone.
    pub(crate) fn apply(self, progress: f32) -> f32 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::Standard => super::smoothstep(t),
            Easing::Steps(steps) => steps.apply(t),
        }
    }
}

impl Easing {
    /// **Where its next jump is**, as a share of the run, after `progress` — `None` for a pace that
    /// moves on every frame. A stepped value changes only at its jumps, so a frame between two of
    /// them would draw the same picture: the run sleeps until the next one instead.
    pub(crate) fn next_jump(self, progress: f32) -> Option<f32> {
        let Easing::Steps(steps) = self else {
            return None;
        };
        let jumps = match steps {
            Steps::End(n) if n > 0 => n,
            Steps::None(n) if n > 1 => n,
            _ => return None,
        };
        let next = ((progress.clamp(0.0, 1.0) * jumps as f32).floor() + 1.0) / jumps as f32;
        Some(next.min(1.0))
    }
}

impl Steps {
    fn apply(self, t: f32) -> f32 {
        // The jumps, and the values they land on past the first one.
        let (jumps, landings) = match self {
            Steps::End(n) if n > 0 => (n, n),
            Steps::None(n) if n > 1 => (n, n - 1),
            _ => return t,
        };
        // The last landing is reached at the end exactly, never past it.
        let jump = ((t * jumps as f32).floor() as u32).min(landings);
        jump as f32 / landings as f32
    }
}

/// What a transition and a cycle share: how long a run lasts and how it is paced.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Timed {
    pub(crate) timing: Timing,
    pub(crate) easing: Easing,
}

impl Timed {
    fn new(timing: impl Into<Timing>) -> Self {
        Self {
            timing: timing.into(),
            easing: Easing::default(),
        }
    }
}

/// **A value moving to each new value it is given** — CSS `transition`, SwiftUI
/// `.animation(_, value:)`. Handed to [`Base::animate`](crate::component::Base::animate) with the
/// value it follows:
///
/// ```ignore
/// let knob = base.animate(move || if on.get() { 1.0 } else { 0.0 }, Transition::new(Speed::Fast));
/// ```
///
/// Its time is a step of the theme's motion scale (`Speed::Fast`), a time with its unit, or a
/// theme field (`Timing::theme(|t| ..)`), read when each run starts.
#[derive(Debug, Clone, Copy)]
pub struct Transition(pub(crate) Timed);

impl Transition {
    /// Runs lasting `timing`, at the [`Standard`](Easing::Standard) pace.
    pub fn new(timing: impl Into<Timing>) -> Self {
        Self(Timed::new(timing))
    }

    /// Paced by `easing` instead.
    pub fn easing(mut self, easing: Easing) -> Self {
        self.0.easing = easing;
        self
    }
}

/// How many times a cycle plays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Repeat {
    Times(u32),
    Forever,
}

/// **A value moving between two values on its own** — CSS `animation`. Handed to
/// [`Base::cycle`](crate::component::Base::cycle) with its two ends; it plays once unless told to
/// repeat:
///
/// ```ignore
/// let sweep = base.cycle(0.0, 1.0, Cycle::new(period).easing(Easing::Linear).repeat_forever());
/// let caret = base
///     .cycle(1.0, 0.0, Cycle::new(blink).easing(Easing::Steps(Steps::None(2))).repeat_forever())
///     .running(focused);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Cycle {
    pub(crate) timed: Timed,
    pub(crate) repeat: Repeat,
}

impl Cycle {
    /// One run lasting `timing`, at the [`Standard`](Easing::Standard) pace.
    pub fn new(timing: impl Into<Timing>) -> Self {
        Self {
            timed: Timed::new(timing),
            repeat: Repeat::Times(1),
        }
    }

    /// Paced by `easing` instead.
    pub fn easing(mut self, easing: Easing) -> Self {
        self.timed.easing = easing;
        self
    }

    /// Played `times` times, then resting at its second value (CSS `animation-iteration-count`).
    /// No times at all plays nothing.
    pub fn repeat(mut self, times: u32) -> Self {
        self.repeat = Repeat::Times(times);
        self
    }

    /// Played for as long as it runs (CSS `infinite`).
    pub fn repeat_forever(mut self) -> Self {
        self.repeat = Repeat::Forever;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **`End` never shows the end before the run ends; `None` shows both ends** (rule f).
    #[test]
    fn steps_land_where_css_lands() {
        let end = Easing::Steps(Steps::End(4));
        assert_eq!(end.apply(0.0), 0.0);
        assert_eq!(end.apply(0.3), 0.25);
        assert_eq!(end.apply(0.99), 0.75);
        assert_eq!(end.apply(1.0), 1.0);
        let none = Easing::Steps(Steps::None(3));
        assert_eq!(none.apply(0.0), 0.0);
        assert_eq!(none.apply(0.4), 0.5);
        assert_eq!(none.apply(0.7), 1.0);
    }

    /// **A caret's two halves**: `None(2)` is the start for the first half, the end for the second.
    #[test]
    fn a_caret_is_on_then_off() {
        let caret = Easing::Steps(Steps::None(2));
        assert_eq!(caret.apply(0.0), 0.0);
        assert_eq!(caret.apply(0.49), 0.0);
        assert_eq!(caret.apply(0.5), 1.0);
        assert_eq!(caret.apply(0.99), 1.0);
    }

    /// **No jumps moves at an even pace** — never a division by zero.
    #[test]
    fn no_jumps_is_even() {
        for steps in [Steps::End(0), Steps::None(0), Steps::None(1)] {
            assert_eq!(Easing::Steps(steps).apply(0.3), 0.3, "{steps:?}");
        }
    }
}
