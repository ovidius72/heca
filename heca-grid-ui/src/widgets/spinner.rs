//! [`Spinner`] — an indeterminate loading indicator. A display widget animated
//! via [`FrameWalk::tick`](crate::FrameWalk::tick). The scene has no rotation primitive, so the spinner
//! is a **ring of dots** (placed with sin/cos) whose brightness sweeps around
//! the circle — a rotating glow without rotating any geometry.

use crate::builders::LayoutExt;
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::reactive::SignalGet;
use crate::scene::Glow;
use crate::style::Length;
use crate::style::SpaceExt as _;
use heca_core::layout::{Point, Rectangle, Size};

/// Number of dots in the ring.
const DOTS: usize = 8;

/// An indeterminate spinner.
pub struct Spinner {
    base: Base,
    /// Sweep phase in `0.0..1.0`, advanced by `tick`.
    phase: f32,
}

impl Spinner {
    /// A new spinner at the default size.
    pub fn new() -> Self {
        let base = Base::new();
        let widget = Self { base, phase: 0.0 };
        // Read from the theme at every layout, so a reloaded theme re-measures it.
        widget
            .width(Length::theme("widgets.spinner.size"))
            .height(Length::theme("widgets.spinner.size"))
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

        for i in 0..DOTS {
            let frac = i as f32 / DOTS as f32;
            let angle = frac * std::f32::consts::TAU;
            let dx = (angle.cos() as f64) * ring_r;
            let dy = (angle.sin() as f64) * ring_r;

            // Brightness sweeps around: the dot nearest the phase is brightest.
            let mut t = self.phase - frac;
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
                // Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.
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

    // syntax-ok: kept until this widget follows its values through the library
    fn advance(&mut self, dt: f32) -> bool {
        if !self.base.visible.get_untracked() {
            return false;
        }
        self.phase = (self.phase + dt / metrics().spinner.period).rem_euclid(1.0);
        // Damage just the spinner's own rect each frame, so its animation doesn't
        // force a whole-scene redraw.
        self.base.mark_needs_paint();
        true
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutExt for Spinner {}
