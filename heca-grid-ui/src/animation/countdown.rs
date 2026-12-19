//! [`Countdown`] — the one clock a timed animation runs on: started, stepped by the frame walk,
//! read as how far through it is.

use heca_theme::Timing;

/// **A run of one timing, counted down frame by frame.** What every animation that lasts a while
/// counts with — a surface's dissolve, zoom and slide — so none of them keeps its own seconds.
///
/// Its timing is a [`Timing`]: a step of the theme's motion scale, a time with its unit, or one of
/// the theme's widget motions read through its field. It is resolved when a run starts, in the
/// theme of the window it runs in, and held for that run, so a run's pace never changes halfway.
/// No time at all is a cut: the run never starts, so "no animation" needs no special case.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Countdown {
    timing: Timing,
    /// Seconds the current run lasts, resolved when it started.
    span: f32,
    /// Seconds left of the current run, or `None` at rest.
    left: Option<f32>,
}

impl Countdown {
    /// At rest, with `timing` for its runs.
    pub(crate) fn new(timing: impl Into<Timing>) -> Self {
        Self {
            timing: timing.into(),
            span: 0.0,
            left: None,
        }
    }

    /// Run with `timing` from now on.
    pub(crate) fn set_timing(&mut self, timing: impl Into<Timing>) {
        self.timing = timing.into();
    }

    /// **How long a run lasts now**, in seconds, in the window's theme.
    pub(crate) fn seconds(&self) -> f32 {
        crate::layout::metrics().seconds(self.timing)
    }

    /// Start a run from its beginning. `false` for a timing of no time: a cut, nothing runs.
    pub(crate) fn start(&mut self) -> bool {
        self.start_share(1.0)
    }

    /// **Start a run lasting `share` of the timing** — what a value turning back takes: only the
    /// share of the way it undoes. `false` when that is no time: a cut, nothing runs.
    pub(crate) fn start_share(&mut self, share: f32) -> bool {
        self.start_in(share, &crate::layout::metrics())
    }

    pub(crate) fn seconds_in(&self, theme: &crate::layout::Metrics) -> f32 {
        theme.seconds(self.timing)
    }

    pub(crate) fn start_in(&mut self, share: f32, theme: &crate::layout::Metrics) -> bool {
        self.span = self.seconds_in(theme) * share.clamp(0.0, 1.0);
        self.left = (self.span > 0.0).then_some(self.span);
        self.left.is_some()
    }

    /// **Run back the way it came, from where it is** — a surface shown again on its way out. The
    /// run keeps its whole length and counts from the far end, so the way back takes exactly the
    /// time it is from there: a reversal of a reversal is still measured on the whole way, never
    /// on its last leg. At rest, a run from the start. `false` when nothing is left to undo.
    ///
    /// It assumes the run in flight covers the whole way, as a presence's always does; a run
    /// started on a share ([`start_share`](Self::start_share)) would turn back by the wrong time.
    pub(crate) fn turn_back(&mut self) -> bool {
        let Some(left) = self.left else {
            return self.start();
        };
        let back = self.span - left;
        self.left = (back > 0.0).then_some(back);
        self.left.is_some()
    }

    /// Stop, at rest.
    pub(crate) fn cancel(&mut self) {
        self.left = None;
    }

    /// Step by `dt` seconds. `true` while the run is still going.
    pub(crate) fn tick(&mut self, dt: f32) -> bool {
        let Some(left) = self.left else { return false };
        let left = left - dt;
        self.left = (left > 0.0).then_some(left);
        self.left.is_some()
    }

    /// **How far through the run it is**, `0.0` to `1.0`, or `None` at rest.
    pub(crate) fn progress(&self) -> Option<f32> {
        let left = self.left?;
        Some(1.0 - (left / self.span).clamp(0.0, 1.0))
    }

    /// **Seconds until the run is `share` of the way through** — `None` at rest, `0.0` once past.
    pub(crate) fn seconds_until(&self, share: f32) -> Option<f32> {
        let left = self.left?;
        Some((left - (1.0 - share.clamp(0.0, 1.0)) * self.span).max(0.0))
    }

    /// Whether a run is going.
    pub(crate) fn is_running(&self) -> bool {
        self.left.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use heca_theme::{Motion, Speed};
    use std::time::Duration;

    /// **A run goes from the start to the end over its time, and then rests.**
    #[test]
    fn a_run_counts_from_start_to_end() {
        let mut clock = Countdown::new(Motion::Time(Duration::from_millis(200)));
        assert_eq!(clock.progress(), None, "at rest");
        assert!(clock.start());
        assert_eq!(clock.progress(), Some(0.0));
        assert!(clock.tick(0.1));
        assert!((clock.progress().unwrap_or_default() - 0.5).abs() < 1e-5);
        assert!(!clock.tick(0.1), "the run ends on time");
        assert_eq!(clock.progress(), None);
    }

    /// **No time at all is a cut**: the run never starts.
    #[test]
    fn no_time_is_a_cut() {
        let mut clock = Countdown::new(Motion::Time(Duration::ZERO));
        assert!(!clock.start());
        assert!(!clock.is_running());
    }

    /// **A share of the timing lasts that share**, and no share is a cut.
    #[test]
    fn a_share_lasts_its_share() {
        let mut clock = Countdown::new(Motion::Time(Duration::from_millis(200)));
        assert!(clock.start_share(0.25));
        assert!(!clock.tick(0.05), "a quarter of 200 ms ends after 50 ms");
        assert!(!clock.start_share(0.0), "no share is a cut");
    }

    /// **Turning back takes the time it is from the far end** — almost nothing at the start of a
    /// run, almost all of it at the end, and on a reversal of a reversal the time on the whole way
    /// (100 ms here), never the last leg's 50 ms nor the full 200 ms.
    #[test]
    fn turning_back_takes_the_way_it_undoes() {
        let mut clock = Countdown::new(Motion::Time(Duration::from_millis(200)));
        clock.start();
        clock.tick(0.010);
        assert!(clock.turn_back());
        assert!(!clock.tick(0.011), "10 ms out, 10 ms back");

        clock.start();
        clock.tick(0.190);
        assert!(clock.turn_back());
        assert!(
            clock.tick(0.189),
            "190 ms out is still on its way back after 189 ms"
        );
        assert!(!clock.tick(0.002), "and back after 190 ms");

        clock.start();
        clock.tick(0.150);
        clock.turn_back(); // 150 ms back to go
        clock.tick(0.050); // 50 ms of it done: 100 ms from the far end
        assert!(clock.turn_back());
        assert!(clock.tick(0.099), "still going after 99 ms");
        assert!(
            !clock.tick(0.002),
            "ends after the 100 ms it is from the far end"
        );
    }

    /// **At rest, turning back is a run from the start.**
    #[test]
    fn turning_back_at_rest_runs_whole() {
        let mut clock = Countdown::new(Motion::Time(Duration::from_millis(200)));
        assert!(clock.turn_back());
        assert_eq!(clock.progress(), Some(0.0));
    }

    /// **A step is read in the window's theme** when the run starts.
    #[test]
    fn a_step_is_read_from_the_theme() {
        let clock = Countdown::new(Speed::Slow);
        let slow = heca_theme::MotionScale::default().slow;
        assert!((clock.seconds() - slow.as_secs_f32()).abs() < 1e-6);
    }
}
