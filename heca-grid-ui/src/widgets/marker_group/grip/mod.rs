//! The left gutter of a [`MarkerGroup`](super::MarkerGroup): the bar it draws and the grab surface
//! it is.

use crate::builders::LayoutExt;
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet};

/// **The group's left gutter, as a child** — the bar it draws and the grab surface it is.
///
/// A child of its own so the library hovers it like any widget; it is placed over the gutter the
/// group reserves (out of the flow), sized by that same space, and paints the bar from the group's
/// signals. A press on it bubbles to the group, so a draggable group is dragged by its gutter.
pub(super) struct MarkerGrip {
    base: Base,
    active: Signal<bool>,
    nav: Signal<bool>,
}

impl MarkerGrip {
    /// A grip painting the bar from the group's `active` and `nav` values.
    pub(super) fn new(active: Signal<bool>, nav: Signal<bool>) -> Self {
        Self {
            base: Base::new(),
            active,
            nav,
        }
    }
}

impl Component for MarkerGrip {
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
        // Theme-driven: accent + glow when active; brighter + thicker when the grip is hovered;
        // a dimmed accent at rest.
        let active = self.active.get_untracked();
        let nav = self.nav.get_untracked();
        let hovered = self.base.hovered();
        // All effect parameters come from the theme (→ config.toml): glow color, plus its strength
        // via `glow_size` — `GlowLevel` is the sole owner of glow (presence + radius + strength);
        // `intensity` no longer feeds glow (it owns scanlines only). Nothing about the *look* is
        // fixed here.
        let (accent, glow_c, glow_strength) = {
            let t = cx.theme();
            (
                cx.accent(),
                t.colors.glow,
                t.colors.glow_size.strength_scale(),
            )
        };
        let b = self.base.bounds;
        let bar_w = if hovered {
            f64::from(
                metrics()
                    .marker_group
                    .bar_width_hover
                    .resolve(self.base.font),
            )
        } else {
            f64::from(metrics().marker_group.bar_width.resolve(self.base.font))
        };
        let bar = Rectangle::new(
            Point::new(
                b.loc.x,
                b.loc.y + f64::from(metrics().marker_group.bar_inset.resolve(self.base.font)),
            ),
            Size::new(
                bar_w,
                (b.size.h
                    - 2.0 * f64::from(metrics().marker_group.bar_inset.resolve(self.base.font)))
                .max(0.0),
            ),
        );
        let (color, glow) = if active {
            let g = Glow {
                color: glow_c,
                radius: (metrics()
                    .marker_group
                    .bar_glow_radius
                    .resolve(self.base.font)
                    * metrics().marker_group.bar_glow),
                intensity: metrics().marker_group.bar_glow_intensity * glow_strength,
            };
            (accent, Some(g))
        } else if nav {
            // Nav cursor: full-opacity accent, but no glow — a "lit but flat" bar, clearly the
            // cursor yet distinct from the active column's glowing bar.
            (accent, None)
        } else if hovered {
            (
                accent.with_alpha(cx.theme().colors.interaction.thumb_hover),
                None,
            )
        } else {
            (
                accent.with_alpha(cx.theme().colors.interaction.thumb_rest),
                None,
            )
        };
        // Radius from the theme token (small-control radius) — not a hardcoded width/2 literal —
        // so `border_radius` in config / `prefix+Shift+r` reflows the bar. The SDF path clamps
        // radius to half the bar width, so default themes still render a pill; a sharp theme
        // (border_radius 0) makes it square.
        cx.rect(bar, color, None, cx.theme().control_radius(), glow);
    }
}

impl LayoutExt for MarkerGrip {}
