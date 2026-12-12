//! The bar of a [`MarkerGroup`](super::MarkerGroup): the lit line its grip holds.

use crate::builders::LayoutExt;
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use heca_reactive::{Signal, SignalGet};

/// **The bar** — its box is the layout's (the grip's height less its inset, the theme's width);
/// it paints only its colour and glow inside it: the accent with a glow while the group is active,
/// the accent without one while the cursor is on it, a dimmed accent at rest that brightens while
/// the grip is hovered.
pub(super) struct MarkerBar {
    base: Base,
    active: Signal<bool>,
    nav: Signal<bool>,
    hovered: Signal<bool>,
}

impl MarkerBar {
    /// A bar painted from the group's `active` and `nav` values and its grip's `hovered`.
    pub(super) fn new(active: Signal<bool>, nav: Signal<bool>, hovered: Signal<bool>) -> Self {
        Self {
            base: Base::new(),
            active,
            nav,
            hovered,
        }
    }
}

impl Component for MarkerBar {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        // Every effect comes from the theme (→ config.toml): the glow's colour, and its strength
        // through `glow_size`, which owns glow (presence, radius, strength).
        let accent = cx.accent();
        let (color, glow) = if self.active.get_untracked() {
            let theme = cx.theme();
            let glow = Glow {
                color: theme.colors.glow,
                radius: metrics()
                    .marker_group
                    .bar_glow_radius
                    .resolve(self.base.font)
                    * metrics().marker_group.bar_glow,
                intensity: metrics().marker_group.bar_glow_intensity
                    * theme.colors.glow_size.strength_scale(),
            };
            (accent, Some(glow))
        } else if self.nav.get_untracked() {
            // The cursor: full-opacity accent, no glow — lit but flat, distinct from the active
            // group's glowing bar.
            (accent, None)
        } else if self.hovered.get_untracked() {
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
        // The theme's small-control corner, so `border_radius` reshapes the bar: a pill in the
        // default themes (the corner is clamped to half the width), square in a sharp one.
        cx.rect(
            self.base.bounds,
            color,
            None,
            cx.theme().control_radius(),
            glow,
        );
    }
}

impl LayoutExt for MarkerBar {}
