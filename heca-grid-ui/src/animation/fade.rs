//! [`Fade`] — a surface dissolving into or out of the picture.

use super::{Animate, AnimationFrame, countdown::Countdown};
use heca_theme::{Speed, Timing};

/// **A dissolve**: the surface arrives by becoming visible and leaves by becoming invisible.
///
/// ```ignore
/// Overlay::new().panel(body).animation(Fade::new())              // both ways, at the normal step
/// Overlay::new().panel(body).animation(Fade::new().duration(Speed::Slow))
/// Overlay::new().panel(body).animation(Fade::out())              // a cut in, a dissolve out
/// ```
///
/// [`out`](Fade::out) is for a surface that arrives by doing something else — a [`Zoom`](super::Zoom)
/// growing in, a slide — where dissolving at the same time hides the movement before it has played.
/// Riding one on the other is [`Sequence`](super::Sequence)'s job.
///
/// **Linear on purpose.** An eased dissolve spends its first frames barely changing, which on a
/// dismissal reads as the surface hesitating before it goes; a dismissal wants to leave immediately
/// and finish gently.
#[derive(Debug, Clone, Copy)]
pub struct Fade {
    /// The dissolve's run.
    clock: Countdown,
    /// Which way the last gesture went — an arrival or an exit.
    leaving: bool,
    /// Whether arriving dissolves too, or is a cut. See [`Fade::out`].
    fades_in: bool,
}

impl Fade {
    /// A dissolve both ways, at the theme's normal step.
    pub fn new() -> Self {
        Self {
            clock: Countdown::new(Speed::Normal),
            leaving: false,
            fades_in: true,
        }
    }

    /// A dissolve on the way **out only**: arriving is a cut, so the surface is fully present the
    /// moment it appears and something else can carry the arrival.
    pub fn out() -> Self {
        Self {
            fades_in: false,
            ..Self::new()
        }
    }

    /// How long the dissolve takes: a step, a time with its unit, or a theme field. No time at all
    /// means a cut, so "no animation" needs no special case at any call site.
    pub fn duration(mut self, timing: impl Into<Timing>) -> Self {
        self.clock.set_timing(timing);
        self
    }

    /// Current opacity: `1.0` at rest, `0.0` once an exit has played out.
    pub fn amount(&self) -> f32 {
        let Some(progress) = self.clock.progress() else {
            // **A finished exit rests invisible.** The surface has gone; resting at full opacity
            // would flash it back for the frame between the animation ending and its host taking
            // it away. `enter` and `cancel` both clear `leaving`, so this is only ever the
            // completed-exit case.
            return match self.leaving {
                true => 0.0,
                false => 1.0,
            };
        };
        // 0 → 1 through the dissolve, whichever way it is going.
        match self.leaving {
            true => 1.0 - progress,
            false => progress,
        }
    }

    /// Is a dissolve in progress, either way?
    pub fn is_running(&self) -> bool {
        self.clock.is_running()
    }
}

impl Default for Fade {
    fn default() -> Self {
        Self::new()
    }
}

impl Animate for Fade {
    fn enter(&mut self) {
        self.leaving = false;
        if self.fades_in {
            self.clock.start();
        } else {
            self.clock.cancel();
        }
    }

    fn leave(&mut self) {
        self.leaving = true;
        self.clock.start();
    }

    fn cancel(&mut self) {
        self.clock.cancel();
        self.leaving = false;
    }
    /// The dissolve undoes itself even for [`Fade::out`]: the surface is part-way gone, and
    /// cutting it back to full would flash.
    fn turn_back(&mut self) {
        self.leaving = false;
        self.clock.turn_back();
    }

    fn tick(&mut self, dt: f32) -> bool {
        self.clock.tick(dt)
    }

    fn is_leaving(&self) -> bool {
        self.leaving && self.is_running()
    }

    fn frame(&self) -> AnimationFrame {
        AnimationFrame::opacity(self.amount())
    }

    fn duration(&self) -> f32 {
        self.clock.seconds()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Shown again on its way out, a dissolve comes back from where it is**, in the time it had
    /// gone: at the start of the exit almost at once, near its end almost the whole way.
    #[test]
    fn a_dissolve_turns_back_from_where_it_is() {
        for (gone, label) in [(0.010, "start"), (0.100, "middle"), (0.190, "end")] {
            let mut f = Fade::new().duration(crate::animation::millis(200));
            f.leave();
            f.tick(gone);
            let at = f.amount();
            f.turn_back();
            assert!(!f.is_leaving(), "{label}: it is arriving");
            assert!(
                (f.amount() - at).abs() < 1e-4,
                "{label}: no jump ({at} → {})",
                f.amount()
            );
            assert!(f.tick(gone - 0.001), "{label}: still coming back");
            assert!(!f.tick(0.002), "{label}: back in the time it had gone");
            assert_eq!(f.amount(), 1.0, "{label}: fully present");
        }
    }

    /// **A dissolve out only undoes itself too** — a part-gone surface cut back to full flashes.
    #[test]
    fn a_dissolve_out_turns_back_without_a_flash() {
        let mut f = Fade::out().duration(crate::animation::millis(200));
        f.leave();
        f.tick(0.1);
        let at = f.amount();
        f.turn_back();
        assert!(
            (f.amount() - at).abs() < 1e-4,
            "no jump ({at} → {})",
            f.amount()
        );
    }

    #[test]
    fn a_fade_falls_from_one_to_zero_and_then_reports_done() {
        let mut f = Fade::new().duration(crate::animation::millis(100));
        assert_eq!(f.amount(), 1.0, "at rest it is fully present");

        f.leave();
        f.tick(0.05);
        assert!((f.amount() - 0.5).abs() < 0.01, "halfway: {}", f.amount());
        assert!(
            !f.tick(0.05),
            "the frame it finishes is the frame the surface can go"
        );
        assert_eq!(f.amount(), 0.0, "and a finished exit rests invisible");
        assert!(!f.is_leaving(), "…so nothing holds the surface any more");
    }

    /// Both ways by default — a plugin writing `Fade::new()` gets the whole gesture.
    #[test]
    fn arriving_dissolves_in_unless_it_was_asked_not_to() {
        let mut f = Fade::new().duration(crate::animation::millis(100));
        f.enter();
        assert_eq!(f.amount(), 0.0, "an arrival starts invisible");
        crate::testing::settle(|| f.tick(0.05));
        assert_eq!(f.amount(), 1.0, "…and ends fully present");

        let mut cut = Fade::out().duration(crate::animation::millis(100));
        cut.enter();
        assert!(!cut.is_running(), "an exit-only fade arrives as a cut");
        assert_eq!(cut.amount(), 1.0, "…fully present from the first frame");
        cut.leave();
        assert!(cut.is_leaving(), "and still dissolves on the way out");
    }

    /// Re-shown mid-dissolve it is fully there again, not stuck half-transparent.
    #[test]
    fn cancelling_a_fade_restores_the_surface() {
        let mut f = Fade::new().duration(crate::animation::millis(100));
        f.leave();
        f.tick(0.05);
        f.cancel();
        assert_eq!(f.amount(), 1.0);
        assert!(!f.is_running());
    }

    /// A zero duration is "no animation" without the caller needing a special case.
    #[test]
    fn a_zero_duration_fade_never_runs() {
        let mut f = Fade::new().duration(crate::animation::millis(0));
        f.leave();
        assert!(!f.is_running());
        assert!(!f.is_leaving(), "so nothing waits for it");
    }
}
