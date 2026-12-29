//! [`Gauge`] — a segmented Tron energy meter. A display widget: lit segments
//! grow with a `0.0..=1.0` value and shift color along the bar (success → warning
//! → danger), so a near-full gauge reads "hot". Its value is fixed or follows the caller's
//! ([`value`](Gauge::value)).

use crate::builders::LayoutExt;
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::Length;
use crate::style::SpaceExt as _;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, signal};

/// Number of segments.
const SEGMENTS: usize = 12;

/// A segmented energy meter.
pub struct Gauge {
    base: Base,
    value: Signal<f32>,
}

#[heca_grid_ui_macros::props]
impl Gauge {
    /// A new gauge at 0.
    pub fn new() -> Self {
        let mut base = Base::new();
        let value = signal(0.0);
        // Its value changes how it looks, never its size.
        base.repaint_on(value);
        let widget = Self { base, value };
        // Read from the theme at every layout, so a reloaded theme re-measures it.
        widget
            .width(Length::theme(crate::measure!(widgets.gauge.default_width)))
            .height(Length::theme(crate::measure!(widgets.gauge.height)))
    }

    /// **How full it is**, `0.0..=1.0` — fixed, or the caller's own value, followed: a
    /// `Signal<f32>` is kept equal both ways. Outside `0.0..=1.0` it is drawn at the nearer end.
    ///
    /// ```ignore
    /// Gauge::new().value(move || load.get())
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn value(self, value: impl crate::builders::IntoLive<f32>) -> Self {
        value.into_live().bind(&self.value, &self.base);
        self
    }
}

impl Component for Gauge {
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
        let (success, warning, danger, muted, glow_c) = {
            let t = cx.theme();
            (
                t.colors.success,
                t.colors.warning,
                t.colors.danger,
                t.colors.muted,
                t.colors.glow,
            )
        };
        let b = self.base.bounds;
        let value = self.value.get_untracked().clamp(0.0, 1.0);
        let lit = (value * SEGMENTS as f32).round() as usize;

        let n = SEGMENTS as f64;
        let seg_w = ((b.size.w
            - (n - 1.0) * f64::from(metrics().gauge.segment_gap.resolve(self.base.font)))
            / n)
            .max(0.0);
        for i in 0..SEGMENTS {
            let x = b.loc.x
                + i as f64
                    * (seg_w + f64::from(metrics().gauge.segment_gap.resolve(self.base.font)));
            let rect = Rectangle::new(Point::new(x, b.loc.y), Size::new(seg_w, b.size.h));
            let frac = i as f32 / SEGMENTS as f32;
            // Color shifts along the bar: low=success, mid=warning, high=danger.
            let color = if frac < metrics().gauge.warning_from {
                success
            } else if frac < metrics().gauge.danger_from {
                warning
            } else {
                danger
            };
            if i < lit {
                let glow = Some(Glow {
                    color: glow_c,
                    // Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.
                    radius: metrics().gauge.glow_radius.resolve(self.base.font)
                        * metrics().gauge.glow,
                    intensity: metrics().gauge.glow_intensity,
                });
                cx.rect(rect, color, None, 1.0, glow);
            } else {
                cx.rect(
                    rect,
                    muted.with_alpha(cx.theme().colors.interaction.unlit),
                    None,
                    1.0,
                    None,
                );
            }
        }
    }
}

impl Default for Gauge {
    fn default() -> Self {
        Self::new()
    }
}
