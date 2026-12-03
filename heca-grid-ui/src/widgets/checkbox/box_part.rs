//! **The checkbox's box** — the part that is the control, HTML's `<input type="checkbox">` beside
//! its `<label>`: one Tab stop, and its flip is its own click listener (the input's activation
//! behaviour), so a click, the `activate` keys and a pick (the row's letter clicks it) all flip it
//! through the library,
//! which lights its press flash, dims it while disabled and rings it while the keyboard has it — on
//! this box, never on the label beside it.

use super::{ChangeHandler, flip};
use crate::builders::{EventExt, LayoutExt};
use crate::component::{Base, Component, Edge, Outline, PaintCx};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::Length;
use crate::style::SpaceExt as _;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet};

/// The square and the mark that pops in from its centre when it is checked.
pub(super) struct CheckboxBox {
    base: Base,
    /// The indicator's amount, 0.0 (empty) → 1.0 (checked), moving to each new state.
    mark: crate::Animated<f32>,
}

impl CheckboxBox {
    /// A box showing `checked`, flipping it — and telling `on_change` — when it is used.
    pub(super) fn new(checked: Signal<bool>, on_change: ChangeHandler) -> Self {
        let mut base = Base::new()
            .outline(Outline::of(Edge::Theme))
            .radius(heca_theme::RadiusToken::CONTROL)
            .press_strength(Some(|theme| theme.colors.widgets.checkbox.flash))
            .dims_when_disabled(true);
        // An even pace: the mark fills and empties at one speed, from wherever it is.
        let mark = base.animate_flag(
            checked,
            crate::Transition::new(crate::Timing::theme(|theme| {
                theme.widgets.checkbox.anim_duration
            }))
            .easing(crate::Easing::Linear),
        );
        // Read from the theme at every layout, so a reloaded theme re-measures it.
        Self { base, mark }
            .on_click(move |_| flip(checked, &on_change))
            .width(Length::theme(crate::measure!(widgets.checkbox.box_size)))
            .height(Length::theme(crate::measure!(widgets.checkbox.box_size)))
    }
}

impl Component for CheckboxBox {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn is_control(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx) {
        let disabled = self.base.disabled.get_untracked();
        let (surface, accent, glow_c, muted, ia) = {
            let t = cx.theme();
            (
                t.colors.surface,
                cx.accent(),
                t.colors.glow,
                t.colors.muted,
                t.colors.interaction,
            )
        };
        let p = self.mark.get().clamp(0.0, 1.0);
        let bx = self.base.bounds;
        let radius = self.base.corner(cx.theme());

        // Box: dark fill, border firms muted → accent. A faint theme rest glow
        // (`interaction.control_rest_glow`) gives it the shared neon identity at rest;
        // `glow_size` scales it.
        let rest_border = ia.control_rest_border as f32;
        let border_a = rest_border + (255.0 - rest_border) * p;
        let border = cx.edge(
            &self.base,
            Edge::Theme,
            muted.lerp(accent, p).with_alpha(border_a.round() as u8),
        );
        let box_glow = if disabled {
            None
        } else {
            cx.rest_glow(
                metrics().checkbox.glow_radius.resolve(self.base.font) * metrics().checkbox.glow,
            )
        };
        cx.rect(bx, surface, border, radius, box_glow);

        // Checked indicator: an accent square that pops in from the box centre.
        if p > 0.0 {
            let inner = bx.size.w * metrics().checkbox.inner_frac * p as f64;
            let indicator = Rectangle::new(
                Point::new(
                    bx.loc.x + (bx.size.w - inner) / 2.0,
                    bx.loc.y + (bx.size.h - inner) / 2.0,
                ),
                Size::new(inner, inner),
            );
            let glow = (!disabled).then_some(Glow {
                color: glow_c,
                radius: (metrics().checkbox.glow_radius.resolve(self.base.font)
                    * metrics().checkbox.glow),
                intensity: metrics().checkbox.glow_intensity * p,
            });
            cx.rect(
                indicator,
                accent,
                None,
                metrics().checkbox.inner_radius.resolve(self.base.font),
                glow,
            );
        }
    }
}

impl LayoutExt for CheckboxBox {}
