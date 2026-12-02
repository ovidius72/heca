//! **Visual decoration** — surfaces only.

use crate::color::Color;
use crate::component::Component;
use crate::scene::{Border, Glow};

/// Visual decoration builders — **surfaces only**.
pub trait StyleExt: Component + Sized {
    /// **Background fill** — a colour, or a theme colour by name that follows the theme:
    /// `.background(Fill::theme("surface"))`. See [`Fill`](crate::style::Fill).
    fn background(mut self, fill: impl Into<crate::style::Fill>) -> Self {
        let visual = &mut self.authored_style_mut().visual;
        match fill.into() {
            crate::style::Fill::Color(colour) => {
                visual.fill = Some(colour);
                visual.fill_theme = None;
            }
            crate::style::Fill::Theme(fill) => {
                visual.fill = None;
                visual.fill_theme = Some(fill);
            }
        }
        self
    }
    /// Border outline.
    fn border(mut self, c: Color, width: f32) -> Self {
        self.authored_style_mut().visual.border = Some(Border { color: c, width });
        self
    }
    /// Neon outer glow (default radius/intensity).
    fn glow(mut self, c: Color) -> Self {
        self.authored_style_mut().visual.glow = Some(Glow {
            color: c,
            radius: 8.0,
            intensity: 1.0,
        });
        self
    }
    /// Neon outer glow with explicit falloff radius and intensity.
    fn glow_with(mut self, c: Color, radius: f32, intensity: f32) -> Self {
        self.authored_style_mut().visual.glow = Some(Glow {
            color: c,
            radius,
            intensity,
        });
        self
    }
    /// Corner radius.
    fn radius(mut self, r: f32) -> Self {
        self.authored_style_mut().visual.radius = r;
        self
    }

    /// **The font size** — a text step (`TextSize::Sm`, `"sm"`), a theme measure by name
    /// (`TextToken::theme("widgets.card.title_size")`), or pixels. A step is a share of the window's
    /// base UI font, so it follows `[font.size] ui` and is the same in every widget. CSS
    /// `font-size: small`; Tailwind `text-sm`.
    fn font_size(mut self, size: impl Into<heca_theme::TextToken>) -> Self {
        crate::builders::set_font_size(&mut self, size);
        self
    }

    /// Semantic font multiplier relative to the inherited base font — the form before the text
    /// steps.
    #[deprecated(note = "name a text step: `.font_size(TextSize::Sm)`")]
    fn font_scale(mut self, scale: impl crate::builders::IntoNumberValue) -> Self {
        crate::builders::set_font_scale(&mut self, scale);
        self
    }
}
