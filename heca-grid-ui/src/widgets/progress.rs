//! [`ProgressBar`] — a determinate progress track whose accent fill animates
//! toward a `0.0..=1.0` value. A display widget: bind it to a `Signal<f32>` via
//! [`value`](ProgressBar::value) / [`set`](ProgressBar::set); the fill eases to
//! the target over time in [`FrameWalk::tick`](crate::FrameWalk::tick).

use crate::builders::LayoutExt;
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::reactive::{Signal, SignalGet, SignalUpdate, signal};
use crate::scene::Glow;
use crate::style::Length;
use crate::style::SpaceExt as _;
use heca_core::layout::{Rectangle, Size};

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A determinate progress bar.
pub struct ProgressBar {
    base: Base,
    /// Target value in `0.0..=1.0`, exposed reactively via [`state`](ProgressBar::state).
    value: Signal<f32>,
    /// Animated displayed fraction, eased toward `value`.
    shown: f32,
}

#[heca_grid_ui_macros::props]
impl ProgressBar {
    /// A new bar at 0.
    pub fn new() -> Self {
        let base = Base::new();
        let widget = Self {
            base,
            value: signal(0.0),
            shown: 0.0,
        };
        // Read from the theme at every layout, so a reloaded theme re-measures it.
        widget
            .width(Length::theme("widgets.progress.default_width"))
            .height(Length::theme("widgets.progress.height"))
    }

    /// Set the initial value (clamped to `0.0..=1.0`, no animation).
    #[heca_grid_ui_macros::prop]
    pub fn value(mut self, value: f32) -> Self {
        let v = value.clamp(0.0, 1.0);
        self.value.set(v);
        self.shown = v;
        self
    }

    /// Update the value (clamped); the fill animates toward it.
    pub fn set(&self, value: f32) {
        self.value.set(value.clamp(0.0, 1.0));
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
        let border = cx.border(muted);
        cx.rect(b, surface, border, radius, None);

        // Accent fill from the left, eased to the current fraction.
        let frac = self.shown.clamp(0.0, 1.0) as f64;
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

    // syntax-ok: kept until this widget follows its values through the library
    fn advance(&mut self, dt: f32) -> bool {
        let target = self.value.get_untracked().clamp(0.0, 1.0);
        if (self.shown - target).abs() < 1e-3 {
            self.shown = target;
            return false;
        }
        let step = dt / metrics().progress.anim_duration;
        self.shown = if self.shown < target {
            (self.shown + step).min(target)
        } else {
            (self.shown - step).max(target)
        };
        // Damage just our own rect so the fill ease doesn't force a full redraw.
        self.base.mark_needs_paint();
        true
    }
}

impl Default for ProgressBar {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutExt for ProgressBar {}
