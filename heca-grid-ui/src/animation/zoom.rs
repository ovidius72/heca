//! [`Zoom`] — a surface arriving by growing to life size, and leaving by shrinking away.

use super::{Animate, AnimationFrame, countdown::Countdown, smoothstep};
use heca_theme::{Speed, Timing};
/// The far end of the journey when nobody says otherwise — niri's overview, at half life size.
const DEFAULT_FROM: f32 = 0.5;

/// **A zoom**: the surface grows in from [`from`](Zoom::from) to life size, and shrinks back to it
/// on the way out.
///
/// ```ignore
/// Overlay::new().panel(body).animation(Zoom::new().from(0.8))               // grows in from small
/// Overlay::new().panel(body).animation(Zoom::new().from(1.3).duration(Speed::Fast)) // drops in from large
/// ```
///
/// What a fade cannot express: a surface that appears by *zooming out from life size* says "this is
/// the same thing, further away", where a dissolve says "a different picture". An overview opens
/// exactly this way, a dropdown can grow from its trigger, a toast can pop in.
///
/// It owns no drawing. The number becomes a picture through
/// [`PaintCx::with_scale`](crate::component::PaintCx::with_scale), applied by whoever mounts the
/// surface — so nothing is measured again, no widget is told, and no bounds change.
#[derive(Debug, Clone, Copy)]
pub struct Zoom {
    /// The run.
    clock: Countdown,
    leaving: bool,
    /// The scale at the far end of the journey — niri's `0.5`, "half life size".
    from: f32,
}

impl Zoom {
    /// A zoom at the theme's normal step between `DEFAULT_FROM` and life size.
    pub fn new() -> Self {
        Self {
            clock: Countdown::new(Speed::Normal),
            leaving: false,
            from: DEFAULT_FROM,
        }
    }

    /// The *away* end of the journey: below `1.0` the surface grows in from smaller (an overview),
    /// above it, from larger (a dialog dropping toward you).
    pub fn from(mut self, from: f32) -> Self {
        self.from = from.max(0.0);
        self
    }

    /// How long the zoom takes: a step, a time with its unit, or a theme field. No time is a cut.
    pub fn duration(mut self, timing: impl Into<Timing>) -> Self {
        self.clock.set_timing(timing);
        self
    }

    /// The scale to draw at right now: `1.0` at rest, otherwise between `from` and `1.0`.
    ///
    /// Eased with the library's own [`smoothstep`], so a zoom does not read as a linear slide
    /// while everything beside it accelerates.
    pub fn amount(&self) -> f32 {
        let Some(progress) = self.clock.progress() else {
            // **A finished exit rests at `from`, not back at life size.** The scale is where the
            // surface *is*, and one that has zoomed away is small — it has not come back. Resting
            // at `1.0` snapped the exposé's cards to full size for the last frames of an exit whose
            // dissolve was still running, which reads as a flash immediately before they vanish
            // `enter` and `cancel` both clear `leaving`, so this is only ever the completed-exit
            // case.
            return match self.leaving {
                true => self.from,
                false => 1.0,
            };
        };
        // 0 → 1 through the animation, whichever way it is going.
        let eased = smoothstep(progress);
        // Arriving walks `from → 1`; leaving walks `1 → from`.
        let t = match self.leaving {
            true => 1.0 - eased,
            false => eased,
        };
        self.from + (1.0 - self.from) * t
    }

    /// Is a zoom in progress, either way?
    pub fn is_running(&self) -> bool {
        self.clock.is_running()
    }
}

impl Default for Zoom {
    fn default() -> Self {
        Self::new()
    }
}

impl Animate for Zoom {
    fn enter(&mut self) {
        self.leaving = false;
        self.clock.start();
    }

    fn leave(&mut self) {
        self.leaving = true;
        self.clock.start();
    }

    fn cancel(&mut self) {
        self.clock.cancel();
        self.leaving = false;
    }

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
        AnimationFrame::scale(self.amount())
    }

    fn duration(&self) -> f32 {
        self.clock.seconds()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **It arrives at life size and leaves back to where it came from**, and a zero duration is a
    /// cut — so "no animation" needs no special case at any call site.
    #[test]
    fn a_zoom_walks_between_its_far_end_and_life_size() {
        let mut z = Zoom::new()
            .from(0.5)
            .duration(crate::animation::millis(1000));
        assert_eq!(z.amount(), 1.0, "at rest it is life size");
        assert!(!z.is_running());

        z.enter();
        assert!(
            (z.amount() - 0.5).abs() < 0.01,
            "arriving starts at the far end"
        );
        assert!(z.tick(0.5));
        let mid = z.amount();
        assert!(
            mid > 0.5 && mid < 1.0,
            "…and is somewhere between, got {mid}"
        );
        assert!(!z.tick(0.6), "the frame it stops running");
        assert_eq!(z.amount(), 1.0, "…it is life size again");

        z.leave();
        assert!(
            (z.amount() - 1.0).abs() < 0.01,
            "leaving starts at life size"
        );
        assert!(z.tick(0.9));
        assert!(
            z.amount() < 0.6,
            "…and shrinks toward the far end, got {}",
            z.amount()
        );

        // Re-shown mid-flight: present again, not finishing a departure nobody wants.
        z.cancel();
        assert_eq!(z.amount(), 1.0);
        assert!(!z.is_running());

        let mut cut = Zoom::new().duration(crate::animation::millis(0));
        cut.enter();
        assert!(!cut.is_running(), "a duration of zero is a cut");
        assert_eq!(cut.amount(), 1.0);
    }

    /// **A finished leave rests small.** The scale is where the surface *is*, and one that has
    /// zoomed away has not come back — resting at life size snapped the exposé's cards to full for
    /// the last frames of an exit whose dissolve was still running, a flash right before they
    /// vanished.
    #[test]
    fn a_finished_leave_rests_at_from_not_back_at_life_size() {
        let mut z = Zoom::new()
            .from(0.8)
            .duration(crate::animation::millis(200));
        z.enter();
        crate::testing::settle(|| z.tick(0.05));
        assert_eq!(z.amount(), 1.0, "arrived: life size");

        z.leave();
        crate::testing::settle(|| z.tick(0.05));
        assert_eq!(z.amount(), 0.8, "left: still small, not snapped back");

        z.cancel();
        assert_eq!(z.amount(), 1.0, "cancelled is a return to life size");
    }
}
