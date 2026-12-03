//! [`Badge`] — a small pill label for status/metadata. A display widget (no input): a [`Label`]
//! inside the theme's padding, on a neon chip — a translucent fill, a solid coloured border, and
//! the text in the variant's colour — in a [`BadgeVariant`] mapped to theme tokens. The `Outline`
//! variant drops the fill for a quieter look. Never narrower than tall, so a count is a circle.

use crate::builders::{LayoutExt, Parent};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Align, FontWeight, Justify, Space};
use crate::widgets::Label;
use heca_reactive::{Signal, SignalGet, signal};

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

/// A small pill label: its text and the theme's padding, never narrower than tall.
pub struct Badge {
    base: Base,
    label: Signal<String>,
    variant: Signal<BadgeVariant>,
}

#[heca_grid_ui_macros::props]
impl Badge {
    /// A new accent badge showing `label`.
    pub fn new(label: impl Into<String>) -> Self {
        let base = Base::new()
            .outline(Outline::of(Edge::Theme))
            .radius(heca_theme::RadiusToken::ROUND);
        let label = signal(label.into());
        // The text is a label, measured by the library; the padding is the theme's, at the
        // badge's own size and font.
        Self {
            base,
            label,
            variant: signal(BadgeVariant::Accent),
        }
        .justify(Justify::Center)
        .align(Align::Center)
        .padding_x(Space::Theme(crate::measure!(widgets.badge.padding_x)))
        .padding_y(Space::Theme(crate::measure!(widgets.badge.padding_y)))
        .min_width_to_height()
        // Its text takes the font of what holds the pill (CSS inheritance).
        .child(Label::new(label).font_weight(FontWeight::Bold))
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
    pub fn variant(
        mut self,
        variant: impl crate::builders::IntoLive<crate::widgets::BadgeVariant>,
    ) -> Self {
        variant.into_live().paint_in(self.variant, &mut self.base);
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

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let pill = self.base.bounds;
        let radius = self.base.corner(cx.theme());

        let (fill, border_c, _, glow) = self.colors(cx);
        let border = cx.edge(&self.base, Edge::Theme, border_c);
        cx.rect(pill, fill, border, radius, glow);
    }

    /// The text inside is drawn in the variant's text colour (CSS `color` on the chip).
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        let (_, _, text, _) = self.colors(cx);
        cx.with_content_color(text, children);
    }
}

impl LayoutExt for Badge {}
impl Parent for Badge {}

impl Badge {
    /// The chip's fill, border, text and glow for its variant, from this frame's theme.
    fn colors(&self, cx: &PaintCx) -> (Color, Color, Color, Option<Glow>) {
        let (muted, foreground) = {
            let t = cx.theme();
            (t.colors.muted, t.colors.foreground)
        };
        let variant = self.variant.get_untracked();
        if variant == BadgeVariant::Outline {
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
        }
    }
}
