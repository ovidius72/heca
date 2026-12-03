//! [`BadgeButton`] — a clickable badge/chip.
//!
//! A small pill-shaped button that reuses the visual language of [`Badge`](crate::widgets::Badge) but is
//! interactive like a button: hover tint, press flash, keyboard focus ring, and
//! `Enter`/`Space` activation.

use crate::builders::{LayoutExt, Parent};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Align, FontWeight, Justify, Space};
use crate::widgets::Label;
use crate::widgets::badge::BadgeVariant;
use heca_reactive::{Signal, SignalGet, signal};

/// Extra fill alpha while hovered/focused.
const HOVER_FILL_EXTRA: u8 = 22;
// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A clickable badge/chip: its text and the theme's padding.
pub struct BadgeButton {
    base: Base,
    label: Signal<String>,
    variant: BadgeVariant,
}

#[heca_grid_ui_macros::props]
impl BadgeButton {
    /// A new accent badge button showing `label`.
    pub fn new(label: impl Into<String>) -> Self {
        let base = Base::new()
            .outline(Outline::of(Edge::Theme))
            .radius(heca_theme::RadiusToken::ROUND)
            // Its press brightens the pill's own colours (below) rather than a flash laid over it.
            .press_strength(None)
            // A Tab stop with nothing wired to it yet, as a button is.
            .tab_stop(true);
        let label = signal(label.into());
        // The text is a label, measured by the library; the padding is the theme's, at the
        // button's own size and font.
        Self {
            base,
            label,
            variant: BadgeVariant::Accent,
        }
        .justify(Justify::Center)
        .align(Align::Center)
        .padding_x(Space::Theme(crate::measure!(
            widgets.badge_button.padding_x
        )))
        .padding_y(Space::Theme(crate::measure!(
            widgets.badge_button.padding_y
        )))
        // Its text takes the font of what holds the pill (CSS inheritance).
        .child(Label::new(label).font_weight(FontWeight::Bold))
    }

    /// Convenience constructors, one per badge variant.
    pub fn accent(label: impl Into<String>) -> Self {
        Self::new(label)
    }
    pub fn neutral(label: impl Into<String>) -> Self {
        Self::new(label).variant(BadgeVariant::Neutral)
    }
    pub fn success(label: impl Into<String>) -> Self {
        Self::new(label).variant(BadgeVariant::Success)
    }
    pub fn warning(label: impl Into<String>) -> Self {
        Self::new(label).variant(BadgeVariant::Warning)
    }
    pub fn danger(label: impl Into<String>) -> Self {
        Self::new(label).variant(BadgeVariant::Danger)
    }
    pub fn outline(label: impl Into<String>) -> Self {
        Self::new(label).variant(BadgeVariant::Outline)
    }

    /// Set the visual variant.
    #[heca_grid_ui_macros::prop]
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The reactive label signal, so hosts can update the text live.
    pub fn label_signal(&self) -> Signal<String> {
        self.label
    }

    /// The hover-state signal.
    pub fn hovered(&self) -> Signal<bool> {
        self.base.pointer.hovered
    }
}

impl Component for BadgeButton {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// Its [accessible name](Component::text_summary) is its text.
    fn text_summary(&self) -> Option<String> {
        Some(self.label.get_untracked())
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let pill = self.base.bounds;
        // A badge you can press: the badge's own pill.
        let radius = self.base.corner(cx.theme());
        let pulse = self.base.press_amount();
        let (fill, border_c, _, glow) = self.colors(cx);

        // The pulse brightens toward the theme's foreground — the colour the library's own flash
        // uses — never a colour of its own.
        let lift = cx.theme().colors.foreground;
        let border = cx.edge(
            &self.base,
            Edge::Theme,
            border_c.lerp(lift, pulse * metrics().badge_button.pulse_border_mix),
        );
        cx.rect(
            pill,
            fill.lerp(lift, pulse * metrics().badge_button.pulse_fill_mix),
            border,
            radius,
            glow,
        );
    }

    /// The text inside is drawn in the chip's text colour, lifted by a press like the pill.
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        let (_, _, text, _) = self.colors(cx);
        let lift = cx.theme().colors.foreground;
        let pulse = self.base.press_amount();
        let text = text.lerp(lift, pulse * metrics().badge_button.pulse_text_mix);
        cx.with_content_color(text, children);
    }

    fn is_control(&self) -> bool {
        true
    }
}

impl LayoutExt for BadgeButton {}
impl Parent for BadgeButton {}

impl BadgeButton {
    /// The chip's fill, border, text and glow for its variant and hover, from this frame's theme.
    fn colors(&self, cx: &PaintCx) -> (Color, Color, Color, Option<Glow>) {
        let hovered = self.base.hovered() || self.base.focused_by_keyboard();
        let (muted, foreground, danger) = {
            let t = cx.theme();
            (t.colors.muted, t.colors.foreground, t.colors.danger)
        };

        if self.variant == BadgeVariant::Outline {
            let border_c = if hovered {
                cx.accent()
                    .with_alpha(cx.theme().colors.interaction.outline_hover)
            } else {
                muted.with_alpha(cx.theme().colors.interaction.outline_rest)
            };
            let fill = if hovered {
                cx.accent()
                    .with_alpha(cx.theme().colors.interaction.badge_fill / 2)
            } else {
                Color::TRANSPARENT
            };
            let glow = hovered.then_some(Glow {
                color: cx.accent(),
                radius: (metrics().badge_button.glow_radius.resolve(self.base.font)
                    * metrics().badge_button.glow),
                intensity: metrics().badge_button.glow_intensity,
            });
            (fill, border_c, foreground, glow)
        } else {
            let c = match self.variant {
                BadgeVariant::Accent => cx.theme().colors.accent,
                BadgeVariant::Neutral => muted,
                BadgeVariant::Success => cx.theme().colors.success,
                BadgeVariant::Warning => cx.theme().colors.warning,
                BadgeVariant::Danger => danger,
                BadgeVariant::Outline => unreachable!(),
            };
            let fill_alpha = cx
                .theme()
                .colors
                .interaction
                .badge_fill
                .saturating_add(if hovered { HOVER_FILL_EXTRA } else { 0 });
            let glow = Some(Glow {
                color: c,
                radius: (metrics().badge_button.glow_radius.resolve(self.base.font)
                    * metrics().badge_button.glow),
                intensity: if hovered {
                    metrics().badge_button.hover_glow_intensity
                } else {
                    metrics().badge_button.glow_intensity
                },
            });
            (
                c.with_alpha(fill_alpha),
                c,
                c.lerp(
                    foreground,
                    if hovered {
                        metrics().badge_button.hover_text_mix
                    } else {
                        metrics().badge_button.text_mix
                    },
                ),
                glow,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builders::EventExt;
    use crate::component::{Event, Handled};
    use crate::event::PointerButton;
    use heca_reactive::SignalUpdate;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn button_click_fires_callback() {
        let hit = Rc::new(Cell::new(0));
        let out = hit.clone();
        let mut b = BadgeButton::new("LIVE").on_click(move |_| out.set(out.get() + 1));
        b.base_mut().bounds = heca_core::layout::Rectangle::new(
            heca_core::layout::Point::new(0.0, 0.0),
            heca_core::layout::Size::new(80.0, 24.0),
        );
        // A click is a press **and** a release on the same widget — pressing and dragging off
        // cancels, exactly as it does everywhere else on the machine.
        let pos = heca_core::layout::Point::new(10.0, 10.0);
        assert_eq!(
            crate::component::dispatch(&mut b, &Event::pointer_pressed(pos, PointerButton::Left)),
            Handled::Yes
        );
        assert_eq!(hit.get(), 0, "the press alone has not clicked anything yet");
        // The click bubbles on to whatever holds the button, as a mouse click does; what matters
        // is that the button's own handler heard it.
        let _ =
            crate::component::dispatch(&mut b, &Event::pointer_released(pos, PointerButton::Left));
        assert_eq!(hit.get(), 1);
    }

    /// **A new label asks for the layout that widens the pill** — the library follows the label;
    /// nothing checks it every frame.
    #[test]
    fn a_new_label_asks_for_the_layout_that_widens_the_pill() {
        let mut b = BadgeButton::new("A");
        let mut engine = crate::LayoutEngine::new();
        engine.compute(&mut b, crate::Size::new(400.0, 100.0));
        let _ = crate::take_needs_layout(&b);
        let old = b.base().bounds.size.w;
        b.label_signal().set("HELLO".to_string());
        assert!(
            crate::take_needs_layout(&b),
            "the label changed and nobody asked for a layout"
        );
        engine.compute(&mut b, crate::Size::new(400.0, 100.0));
        assert!(
            b.base().bounds.size.w > old,
            "{old} → {}",
            b.base().bounds.size.w
        );
    }
}
