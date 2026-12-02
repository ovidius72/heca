//! [`Badge`] — a small pill label for status/metadata. A display widget (no
//! input): it self-measures to its text and paints a neon chip — a translucent
//! fill, a solid colored border, and colored text — in a [`BadgeVariant`] mapped
//! to theme tokens. The `Outline` variant drops the fill for a quieter look.

use crate::builders::LayoutExt;
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::font::{MONO_ADVANCE_RATIO, MONO_LINE_RATIO};
use crate::layout::metrics;
use crate::reactive::{Signal, SignalGet, signal};
use crate::scene::{Glow, TextAlign, TextStyle};
use crate::style::Length;
use crate::style::SpaceExt as _;

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// Visual variant of a [`Badge`], mapped to theme tokens at paint time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum BadgeVariant {
    /// Accent (primary) chip.
    #[default]
    Accent,
    /// Muted/neutral chip.
    Neutral,
    /// Success (positive) chip.
    Success,
    /// Warning chip.
    Warning,
    /// Danger (negative) chip.
    Danger,
    /// Quiet outline: no fill, muted border, foreground text.
    Outline,
}

/// A small pill label. Self-sizes to its text.
pub struct Badge {
    base: Base,
    label: Signal<String>,
    variant: Signal<BadgeVariant>,
}

#[heca_grid_ui_macros::props]
impl Badge {
    /// A new accent badge showing `label`.
    pub fn new(label: impl Into<String>) -> Self {
        let base = Base::new();
        let mut badge = Self {
            base,
            label: signal(label.into()),
            variant: signal(BadgeVariant::Accent),
        };
        // The pill is as wide as its text: a new text is measured again (the library follows it).
        let label = badge.label;
        badge.base.relayout_on(label);
        badge.remeasure();
        // Small chip text: the theme's step, read at every layout.
        crate::builders::set_font_size(
            &mut badge,
            crate::style::TextToken::theme("widgets.badge.font_size"),
        );
        badge
    }

    /// Convenience constructors, one per variant.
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

    /// **Set the variant** — fixed, or one that changes (a `Signal`, a `Memo`, a function reading
    /// signals), followed in place:
    ///
    /// ```ignore
    /// Badge::neutral("3").variant(move || if active.get() { BadgeVariant::Accent } else { BadgeVariant::Neutral })
    /// ```
    ///
    /// No DOM or Flutter word for a badge's colour family; the nearest is SwiftUI `.tint(_:)`.
    #[heca_grid_ui_macros::prop]
    pub fn variant(mut self, variant: impl crate::builders::IntoBadgeVariantValue) -> Self {
        variant
            .into_badge_variant_value()
            .paint_in(self.variant, &mut self.base);
        self
    }

    /// The reactive label signal, so hosts can update the badge text live.
    pub fn label_signal(&self) -> Signal<String> {
        self.label
    }
}

impl Component for Badge {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// The badge renders its own text (it composes no `Label`), so it supplies its
    /// [accessible name](Component::text_summary) itself — the trait's default, which reads the
    /// first child that has one, would report nothing.
    fn text_summary(&self) -> Option<String> {
        Some(self.label.get_untracked())
    }

    /// Pill size tracks the resolved font.
    fn remeasure(&mut self) {
        let label = self.label.get_untracked();
        let chars = label.chars().count() as f32;
        let fs = self.base.font;
        let width =
            chars * fs * MONO_ADVANCE_RATIO + 2.0 * self.base.sized(&metrics().badge.padding_x);
        let height = fs * MONO_LINE_RATIO + 2.0 * self.base.sized(&metrics().badge.padding_y);
        // **Never narrower than tall**: a short label (a count, an initial) is a circle, the rest a
        // pill. Text grows taller than it grows wide, so at a larger font a one-letter badge used to
        // turn into an upright oval.
        self.base.style.layout.width = Length::Px(width.max(height));
        self.base.style.layout.height = Length::Px(height);
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let (muted, foreground) = {
            let t = cx.theme();
            (t.colors.muted, t.colors.foreground)
        };
        let pill = self.base.bounds;
        // Pill widget: round harder than a box (×2), clamped to the capsule max —
        // radius:0 → square, a moderate radius → full pill.
        let radius = (cx.theme().border_radius() * 2.0).min((pill.size.h / 2.0) as f32);

        let variant = self.variant.get_untracked();
        let (fill, border_c, text_c, glow) = if variant == BadgeVariant::Outline {
            (Color::TRANSPARENT, muted, foreground, None)
        } else {
            let c = match variant {
                BadgeVariant::Accent => cx.theme().colors.accent,
                BadgeVariant::Neutral => muted,
                BadgeVariant::Success => cx.theme().colors.success,
                BadgeVariant::Warning => cx.theme().colors.warning,
                BadgeVariant::Danger => cx.theme().colors.danger,
                BadgeVariant::Outline => unreachable!(),
            };
            let glow = Some(Glow {
                color: c,
                radius: (metrics().badge.glow_radius.resolve(self.base.font)
                    * metrics().badge.glow),
                intensity: metrics().badge.glow_intensity,
            });
            (
                c.with_alpha(cx.theme().colors.interaction.badge_fill),
                c,
                c.lerp(foreground, metrics().badge.text_mix),
                glow,
            )
        };

        let border = cx.border(border_c);
        cx.rect(pill, fill, border, radius, glow);
        cx.text(
            pill,
            &self.label.get_untracked(),
            text_c,
            self.base.font,
            TextAlign::Center,
            TextStyle::BOLD,
        );
    }
}

impl LayoutExt for Badge {}

#[cfg(test)]
mod round_tests {
    use super::*;

    /// A one-letter badge is a circle at any font size — never an upright oval.
    #[test]
    fn a_one_letter_badge_is_round_at_any_font_size() {
        for font in [12.0, 15.0, 30.0, 48.0] {
            let mut badge = Badge::neutral("R");
            badge.base_mut().font = font;
            badge.remeasure();
            let layout = &badge.base().style.layout;
            assert!(
                matches!((layout.width, layout.height), (Length::Px(w), Length::Px(h)) if w >= h),
                "at {font}px: {:?} x {:?}",
                layout.width,
                layout.height
            );
        }
    }
}
