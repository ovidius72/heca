//! [`ProgressBar`] — a determinate progress track whose accent fill moves to a
//! `0.0..=1.0` value. A display widget: give it the caller's `Signal<f32>` via
//! [`value`](ProgressBar::value), or [`set`](ProgressBar::set) it; the fill moves to each new
//! value through the library's [`Transition`](crate::Transition).

use crate::builders::LayoutExt;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::Length;
use crate::style::SpaceExt as _;
use heca_core::layout::{Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A determinate progress bar.
pub struct ProgressBar {
    base: Base,
    /// Target value in `0.0..=1.0`, exposed reactively via [`state`](ProgressBar::state).
    value: Signal<f32>,
    /// The fraction drawn, moving to each new value.
    shown: crate::Animated<f32>,
}

#[heca_grid_ui_macros::props]
impl ProgressBar {
    /// A new bar at 0.
    pub fn new() -> Self {
        let mut base = Base::new().outline(Outline::of(Edge::Theme));
        let value = signal(0.0_f32);
        // The caller's value may be anything; the bar draws it as a fraction.
        let shown = base.animate(
            move || value.get().clamp(0.0, 1.0),
            crate::Transition::new(crate::Timing::theme(|theme| {
                theme.widgets.progress.anim_duration
            }))
            .easing(crate::Easing::Linear),
        );
        let widget = Self { base, value, shown };
        // Read from the theme at every layout, so a reloaded theme re-measures it.
        widget
            .width(Length::theme(crate::measure!(
                widgets.progress.default_width
            )))
            .height(Length::theme(crate::measure!(widgets.progress.height)))
    }

    /// **How far along it is**, `0.0..=1.0` — fixed, or the caller's own value: a `Signal<f32>` is
    /// kept equal both ways. Before the bar is first laid out the fill starts there; after, it moves
    /// there. Outside `0.0..=1.0` it is drawn at the nearer end.
    ///
    /// ```ignore
    /// ProgressBar::new().value(download.done)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn value(self, value: impl crate::builders::IntoLive<f32>) -> Self {
        value.into_live().bind(&self.value, &self.base);
        self
    }

    /// Update the value; the fill moves to it.
    pub fn set(&self, value: f32) {
        self.value.set(value);
    }

    /// The value signal — bind UI to it reactively.
    pub fn state(&self) -> Signal<f32> {
        self.value
    }
}

impl Component for ProgressBar {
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
        let (surface, accent, glow_c, muted, theme_radius) = {
            let t = cx.theme();
            (
                t.colors.surface,
                cx.accent(),
                t.colors.glow,
                t.colors.muted,
                t.border_radius(),
            )
        };
        let b = self.base.bounds;
        // Follow the theme radius, clamped to the bar's pill max (0 → square).
        let radius = theme_radius.min((b.size.h / 2.0) as f32);

        // Track (theme-width border; none when borders are off).
        let border = cx.edge(&self.base, Edge::Theme, muted);
        cx.rect(b, surface, border, radius, None);

        // Accent fill from the left, eased to the current fraction.
        let frac = f64::from(self.shown.get());
        if frac > 0.0 {
            let fill = Rectangle::new(b.loc, Size::new(b.size.w * frac, b.size.h));
            let glow = Some(Glow {
                color: glow_c,
                radius: (metrics().progress.glow_radius.resolve(self.base.font)
                    * metrics().progress.glow),
                intensity: metrics().progress.glow_intensity,
            });
            cx.rect(fill, accent, None, radius, glow);
        }
    }
}

impl Default for ProgressBar {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutExt for ProgressBar {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FrameWalk as _;

    /// How far two fractions may differ and still be the same frame's.
    const SAME: f32 = 1e-3;

    fn laid_out(bar: ProgressBar) -> ProgressBar {
        let mut bar = bar;
        crate::layout::LayoutEngine::new().compute(&mut bar, Size::new(200.0, 100.0));
        bar.tick(0.0);
        bar
    }

    fn full_time() -> f32 {
        let metrics = metrics();
        metrics.seconds(metrics.progress.anim_duration)
    }

    /// **Given before it is shown, the fill starts there**; beyond the ends it is drawn at the end.
    #[test]
    fn it_starts_at_its_value() {
        let mut bar = laid_out(ProgressBar::new().value(1.5));
        assert!((bar.shown.get() - 1.0).abs() < SAME);
        assert!(!bar.tick(full_time()), "nothing moves");
    }

    /// **The caller's value moves the fill at an even pace**, and the caller's signal stays the
    /// bar's own.
    #[test]
    fn the_callers_value_moves_the_fill() {
        let done = signal(0.0_f32);
        let mut bar = laid_out(ProgressBar::new().value(done));
        done.set(0.8);
        assert!(bar.tick(full_time() / 4.0));
        assert!(
            (bar.shown.get() - 0.2).abs() < SAME,
            "even pace: {}",
            bar.shown.get()
        );
        bar.set(0.0);
        assert_eq!(
            done.get_untracked(),
            0.0,
            "a set reaches the caller's value"
        );
    }
}
