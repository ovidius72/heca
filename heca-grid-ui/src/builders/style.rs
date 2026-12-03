//! **Visual decoration** — surfaces only.

use crate::color::Color;
use crate::component::Component;
use crate::scene::Glow;

/// Visual decoration builders — **surfaces only**.
pub trait StyleExt: Component + Sized {
    /// **Background fill** — a colour, or a theme colour by name that follows the theme:
    /// `.background(Fill::theme("surface"))`. See [`Fill`](crate::style::Fill). Takes an `Option`
    /// too: `None` leaves the background as it was ([`IntoOption`](super::IntoOption)).
    fn background(mut self, fill: impl super::IntoOption<crate::style::Fill>) -> Self {
        let visual = &mut self.authored_style_mut().visual;
        match fill.into_option() {
            Some(crate::style::Fill::Color(colour)) => {
                visual.fill = Some(colour);
                visual.fill_theme = None;
            }
            Some(crate::style::Fill::Theme(fill)) => {
                visual.fill = None;
                visual.fill_theme = Some(fill);
            }
            None => {}
        }
        self
    }
    /// **Its border** — CSS `border`: drawn inside its box and part of it, so what it holds is laid
    /// out inside the border (`box-sizing: border-box`).
    fn border(mut self, c: Color, width: f32) -> Self {
        self.authored_style_mut().visual.border =
            Some(crate::style::StyleBorder { color: c, width });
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
    /// **Its corner** (CSS `border-radius`) — a step (`Radius::Md`, `"md"`), the pill
    /// (`Radius::Full`, `"full"`), a theme measure (`RadiusToken::theme(MeasureName::CONTROL_RADIUS)`)
    /// or pixels. The framework cuts, flashes, dims and rings the widget with this corner.
    fn radius(mut self, r: impl Into<heca_theme::RadiusToken>) -> Self {
        self.authored_style_mut().visual.radius = r.into();
        self
    }

    /// **The font size** — a text step (`TextSize::Sm`, `"sm"`), a theme measure
    /// (`TextToken::theme(measure!(widgets.card.title_size))`), or pixels. A step is a share of the
    /// window's base UI font, so it follows `[font.size] ui` and is the same in every widget. CSS
    /// `font-size: small`; Tailwind `text-sm`.
    fn font_size(mut self, size: impl Into<heca_theme::TextToken>) -> Self {
        crate::builders::set_font_size(&mut self, size);
        self
    }
}
