//! [`DotStrip`] — a row of dots with a window over it: a map of a long strip of things, and of how
//! much of the strip is in view.
//!
//! The window is **still**; the dots move through it. Each dot is one item of the strip, lit or not;
//! the window says which stretch of the strip is in view, in dot units and **not** in whole dots —
//! `1.5..3.0` is half of the second item and all of the third — so a dot half in view sits half in
//! the frame. The strip is shifted so the middle of the window is always the middle of the widget.
//!
//! Display only: the host writes the state ([`DotStripState`]) and the widget follows it.

use crate::builders::LayoutExt;
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::style::Spacing;
use crate::style::{Space, SpaceExt as _};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, signal};

use super::status_dot::{DotStatus, paint_dot};
use super::surface::paint_outline;

/// **What a [`DotStrip`] shows**: the items, and which stretch of them is in view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DotStripState {
    /// One entry per item, in order: `true` for the one that is current (drawn in the accent).
    pub lit: Vec<bool>,
    /// The stretch in view, `(start, end)` in dot units: `0.0` is the start of the first item and
    /// `1.0` the end of it, so `(1.5, 3.0)` is half the second and all the third.
    pub window: (f32, f32),
}

/// A row of dots with a still window over it.
pub struct DotStrip {
    base: Base,
    state: Signal<DotStripState>,
}

#[heca_grid_ui_macros::props]
impl DotStrip {
    /// An empty strip: no dots, no window.
    pub fn new() -> Self {
        let mut base =
            Base::new().outline(crate::component::Outline::of(crate::component::Edge::Theme));
        // Like a dot, it never gives way: squeezing it would shift every dot off the frame.
        base.style.layout.flex_shrink = Some(0.0);
        Self {
            base,
            state: signal(DotStripState::default()),
        }
    }

    /// **Show this state** — a value, or one that changes (a `Signal`, a `Memo`, a function reading
    /// signals), followed in place: the dots move and the frame resizes when it changes, with
    /// nothing rebuilt.
    ///
    /// ```ignore
    /// DotStrip::new().state(cx.state().column_dots())
    /// ```
    ///
    /// No DOM, Flutter or SwiftUI word for it.
    ///
    /// No DOM counterpart: the name says it.
    #[heca_grid_ui_macros::host_only("a value that changes, which static data cannot drive")]
    pub fn state(
        mut self,
        state: impl crate::builders::IntoLive<crate::widgets::DotStripState>,
    ) -> Self {
        state.into_live().layout_in(self.state, &mut self.base);
        self
    }

    /// The state signal, to write from the host.
    #[heca_grid_ui_macros::host_only("a live host signal, which static data cannot drive")]
    pub fn state_signal(&self) -> Signal<DotStripState> {
        self.state
    }
}

impl Default for DotStrip {
    fn default() -> Self {
        Self::new()
    }
}

impl DotStrip {
    /// **The strip's measures, in px**: a dot's diameter, the distance between two dots' centres and
    /// the air above and below them. The dot is a share of the font; the air between dots and above
    /// them is the theme's own steps (`Sm` and `Xs`), so a theme that spaces things more spaces this
    /// more. Read by the widget's size and by its painting, so the two cannot disagree.
    fn metrics(&self) -> (f64, f64, f64) {
        let font = self.base.font;
        let dot = f64::from(font * metrics().dot_strip.dot_em);
        let gap = f64::from(Space::Step(Spacing::S2).resolve(font));
        let pad = f64::from(Space::Step(Spacing::S1).resolve(font));
        (dot, dot + gap, pad)
    }
}

impl Component for DotStrip {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// Room for `widgets.dot_strip.capacity` dots and the air above and below them.
    fn intrinsic_size(&self) -> Option<Size> {
        let (dot, pitch, pad) = self.metrics();
        Some(Size::new(
            f64::from(metrics().dot_strip.capacity) * pitch,
            dot + 2.0 * pad,
        ))
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let state = self.state.get_untracked();
        let own = self.base.bounds;
        let (dot, pitch, _) = self.metrics();
        let (start, end) = state.window;
        let middle = f64::from((start + end) / 2.0);
        let (centre_x, centre_y) = (own.loc.x + own.size.w / 2.0, own.loc.y + own.size.h / 2.0);
        for (index, &lit) in state.lit.iter().enumerate() {
            let at = index as f32 + 0.5;
            let x = centre_x + (f64::from(at) - middle) * pitch;
            // The ends of a long strip are cut, whole dots at a time.
            if x - dot / 2.0 < own.loc.x || x + dot / 2.0 > own.loc.x + own.size.w {
                continue;
            }
            let status = match (lit, at >= start && at < end) {
                (true, _) => DotStatus::Active,
                (false, true) => DotStatus::Offline,
                (false, false) => DotStatus::Dim,
            };
            let rect = Rectangle::new(
                Point::new(x - dot / 2.0, centre_y - dot / 2.0),
                Size::new(dot, dot),
            );
            paint_dot(cx, rect, status);
        }
        // The window: still, in the middle, as wide as the stretch in view.
        let width = (f64::from(end - start) * pitch).min(own.size.w);
        if width > 0.0 {
            let frame = Rectangle::new(
                Point::new(centre_x - width / 2.0, own.loc.y),
                Size::new(width, own.size.h),
            );
            // In the muted colour rather than the border's: a frame that has to be found among
            // dots needs more than the hairline a panel's edge is.
            let color = cx.theme().colors.muted;
            paint_outline(
                cx,
                &self.base,
                frame,
                color,
                crate::color::Color::TRANSPARENT,
                None,
            );
        }
    }
}

impl LayoutExt for DotStrip {}
