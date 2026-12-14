//! [`Spinner`] — an indeterminate loading indicator. A display widget whose sweep is the library's
//! [`Cycle`](crate::Cycle), repeated for as long as it is shown. The scene has no rotation
//! primitive, so the spinner is a **ring of dots** (placed with sin/cos) whose brightness sweeps
//! around the circle — a rotating glow without rotating any geometry.

use crate::builders::LayoutExt;
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::Length;
use crate::style::SpaceExt as _;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::SignalGet;

/// An indeterminate spinner.
pub struct Spinner {
    base: Base,
    /// Sweep phase in `0.0..1.0`, going round for ever.
    phase: crate::Cycling<f32>,
}

impl Spinner {
    /// A new spinner at the default size.
    pub fn new() -> Self {
        let mut base = Base::new();
        let phase = base.cycle(
            0.0,
            1.0,
            crate::Cycle::new(crate::Timing::theme(|theme| theme.widgets.spinner.period))
                .easing(crate::Easing::Linear)
                .repeat_forever(),
        );
        let widget = Self { base, phase };
        // Read from the theme at every layout, so a reloaded theme re-measures it.
        widget
            .width(Length::theme(crate::measure!(widgets.spinner.size)))
            .height(Length::theme(crate::measure!(widgets.spinner.size)))
    }
}

impl Component for Spinner {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let accent = cx.accent();
        let b = self.base.bounds;
        let cx_pt = b.loc.x + b.size.w / 2.0;
        let cy_pt = b.loc.y + b.size.h / 2.0;
        let ring_r = (b.size.w.min(b.size.h) / 2.0) * (1.0 - metrics().spinner.dot_frac);
        let dot_r = ring_r * metrics().spinner.dot_frac * 2.0;

        // The theme's count; none draws nothing.
        let dots = crate::style::Count::theme(|theme| theme.widgets.spinner.dots).get();
        for i in 0..dots {
            let frac = i as f32 / dots as f32;
            let angle = frac * std::f32::consts::TAU;
            let dx = (angle.cos() as f64) * ring_r;
            let dy = (angle.sin() as f64) * ring_r;

            // Brightness sweeps around: the dot nearest the phase is brightest.
            let mut t = self.phase.get() - frac;
            t -= t.floor();
            let brightness =
                metrics().spinner.min_alpha + (1.0 - metrics().spinner.min_alpha) * (1.0 - t);
            let alpha = (brightness.clamp(0.0, 1.0) * 255.0).round() as u8;

            let dot = Rectangle::new(
                Point::new(cx_pt + dx - dot_r / 2.0, cy_pt + dy - dot_r / 2.0),
                Size::new(dot_r, dot_r),
            );
            let glow = Some(Glow {
                color: accent,
                // Per-widget glow, intended: this widget's own measure, still scaled by
                // `glow_size`.
                radius: metrics().spinner.glow_radius.resolve(self.base.font)
                    * metrics().spinner.glow,
                intensity: metrics().spinner.glow_intensity * brightness,
            });
            cx.rect(
                dot,
                accent.with_alpha(alpha),
                None,
                (dot_r / 2.0) as f32,
                glow,
            );
        }
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FrameWalk as _;
    use heca_reactive::SignalUpdate as _;

    /// How far two phases may differ and still be the same frame's.
    const SAME: f32 = 1e-3;

    fn period() -> f32 {
        let metrics = metrics();
        metrics.seconds(metrics.spinner.period)
    }

    /// **It sweeps round at an even pace for as long as it is shown, and rests while hidden.**
    #[test]
    fn it_sweeps_while_shown() {
        use crate::builders::PresenceExt as _;
        let shown = heca_reactive::signal(true);
        let mut spinner = Spinner::new().visible(shown);
        crate::layout::LayoutEngine::new().compute(&mut spinner, Size::new(100.0, 100.0));
        spinner.tick(0.0);
        assert!(spinner.tick(period() / 4.0));
        assert!(
            (spinner.phase.get() - 0.25).abs() < SAME,
            "even pace: {}",
            spinner.phase.get()
        );
        assert!(spinner.tick(period()), "round again: it does not stop");
        shown.set(false);
        assert!(!spinner.tick(period() / 4.0), "hidden, nothing moves");
    }
}
