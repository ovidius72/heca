//! [`StatusDot`] — a tiny glowing indicator dot in a semantic [`DotStatus`]
//! color (online/warning/error/offline). A display widget: no input, self-sized
//! to a small fixed circle. Pairs well next to a [`Label`](super::Label).

use crate::builders::LayoutExt;
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::Length;
use crate::style::SpaceExt as _;
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// The theme measure the dot is as wide and as tall as.
const DOT_SIZE: crate::MeasureName = crate::measure!(widgets.status_dot.size);

/// Semantic status, mapped to theme tokens at paint time.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    serde::Serialize,
    serde::Deserialize,
    heca_grid_ui_macros::PropName,
)]
#[serde(rename_all = "snake_case")]
pub enum DotStatus {
    /// Healthy / connected (success color).
    #[default]
    Online,
    /// Degraded (warning color).
    Warning,
    /// Failed (danger color).
    Error,
    /// Inactive (muted, no glow).
    Offline,
    /// Further back than [`Offline`](DotStatus::Offline): the muted colour at a fraction of its
    /// strength, no glow — a dot that is there but out of the way, such as a column scrolled off
    /// screen.
    Dim,
    /// The one that is current — the theme's accent colour, with its glow. Where `Online` says
    /// "healthy", this says "this is the one": the pane that has the keyboard among a row of dots.
    Active,
}

/// A small glowing status dot.
pub struct StatusDot {
    base: Base,
    /// What it is showing. A **signal**, so a host that keeps its tree between frames changes the
    /// state in place — the sidebar shows one dot per pane and rewrites its status, rather than
    /// building one dot per state and toggling four of them.
    status: Signal<DotStatus>,
}

#[heca_grid_ui_macros::props]
impl StatusDot {
    /// A new dot with the given `status`.
    pub fn new(status: DotStatus) -> Self {
        let mut base = Base::new();
        // The theme's dot size, a share of the dot's font — read by name at every layout, so a
        // reloaded theme resizes it.
        base.style.layout.width = Length::theme(DOT_SIZE);
        base.style.layout.height = Length::theme(DOT_SIZE);
        // **It never gives way.** Everything shrinks by default, which is right for text and for a
        // card carrying a design width — and wrong for a pip: squeezing one axis of a circle does
        // not make it smaller, it flattens it, and a tight sidebar row left this drawn as a 3px
        // sliver instead of a dot. It is already the smallest thing on any row it appears in, so
        // there is nothing to win by taking space from it.
        base.style.layout.flex_shrink = Some(0.0);
        Self {
            base,
            status: signal(status),
        }
    }

    /// **Show a different status.** The pip changes in place — nothing is rebuilt, and a caller
    /// that holds the dot does not have to hold its signal to say so.
    #[heca_grid_ui_macros::host_only(
        "an imperative state change, not a property a description sets"
    )]
    pub fn set(&self, status: DotStatus) {
        if self.status.get_untracked() != status {
            self.status.set(status);
            self.base.mark_needs_paint();
        }
    }

    /// The status signal, for a host that would rather bind than call — the same value `set`
    /// writes.
    pub fn status_signal(&self) -> Signal<DotStatus> {
        self.status
    }

    /// **What the dot shows** — a status, or one that changes (a `Signal`, a `Memo`, a function
    /// reading signals), followed in place:
    ///
    /// ```ignore
    /// StatusDot::online().status(move || pane.get().status)
    /// ```
    ///
    /// No DOM, Flutter or SwiftUI word for it.
    ///
    /// No DOM counterpart: a status pip has no web element; the name says it.
    #[heca_grid_ui_macros::host_only("a value that changes, which static data cannot drive")]
    pub fn status(mut self, status: impl crate::builders::IntoLive<crate::DotStatus>) -> Self {
        status.into_live().paint_in(self.status, &mut self.base);
        self
    }

    /// Convenience constructors, one per status.
    pub fn online() -> Self {
        Self::new(DotStatus::Online)
    }
    pub fn warning() -> Self {
        Self::new(DotStatus::Warning)
    }
    pub fn error() -> Self {
        Self::new(DotStatus::Error)
    }
    pub fn offline() -> Self {
        Self::new(DotStatus::Offline)
    }
    pub fn dim() -> Self {
        Self::new(DotStatus::Dim)
    }
    pub fn active() -> Self {
        Self::new(DotStatus::Active)
    }
}

impl Component for StatusDot {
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
        paint_dot(cx, self.base.bounds, self.status.get_untracked());
    }
}

impl DotStatus {
    /// The colour this status paints in, from the theme.
    fn color(self, theme: &crate::theme::Theme) -> crate::color::Color {
        let t = &theme.colors;
        match self {
            DotStatus::Online => t.success,
            DotStatus::Warning => t.warning,
            DotStatus::Error => t.danger,
            DotStatus::Offline => t.muted,
            DotStatus::Dim => t.muted.with_alpha_f32(metrics().status_dot.dim_share),
            DotStatus::Active => t.accent,
        }
    }

    /// Whether it glows: a status that is quiet on purpose does not.
    fn glows(self) -> bool {
        !matches!(self, DotStatus::Offline | DotStatus::Dim)
    }
}

/// **Paint one dot** of `status` in `rect` — the one painter, for a [`StatusDot`] and for any widget
/// that draws a row of them itself ([`DotStrip`](super::DotStrip)), so a dot looks the same in both.
pub(super) fn paint_dot(cx: &mut PaintCx, rect: heca_core::layout::Rectangle, status: DotStatus) {
    let color = status.color(cx.theme());
    let glow = status.glows().then_some(Glow {
        color,
        // At the window's base font: a strip of dots draws them without a widget each.
        radius: (metrics()
            .status_dot
            .glow_radius
            .resolve(cx.theme().font_size())
            * metrics().status_dot.glow),
        intensity: metrics().status_dot.glow_intensity,
    });
    cx.rect(rect, color, None, (rect.size.h / 2.0) as f32, glow);
}

impl LayoutExt for StatusDot {}
