//! Theme tokens for the Grid look.
//!
//! A [`Theme`] is the palette + effect configuration a component tree reads from.
//! It **composes** [`heca_theme::Theme`] (the single source of truth for colors
//! and effect tokens) and adds the grid-ui-local font + focus-border-width tokens
//! that are system-local and don't belong in the portable theme crate.

use crate::color::Color;
use crate::font::DEFAULT_MONO_FAMILY;

pub use heca_theme::{FrameStyle, GlowLevel, Intensity, Motion, Speed, Timing};

/// **The border styles, nameable from a description.**
///
/// Written by hand rather than derived because [`FrameStyle`] lives in `heca-theme`, which owns the
/// vocabulary precisely so it can be read at paint time without depending on this crate — and a
/// derive here would invert that. The orphan rule allows it: [`PropName`](crate::prop::PropName) is
/// ours.
///
/// It was three enums for one thing until this: the theme's `FrameStyle`, the config's
/// `BorderStyle`, and a `PaneFrame` that existed only so `Pane` could name the same three choices.
/// The `Pane` copy is gone; the config one stays because it is the user-facing spelling and already
/// converts into this.
///
/// ⚠️ A hand-written variant list can fall behind the enum it describes, so
/// `every_border_style_can_be_named` walks it and fails when one is missing.
impl crate::prop::PropName for FrameStyle {
    const VARIANT_NAMES: &'static [&'static str] = &["none", "bordered", "bracketed"];

    fn from_prop_name(name: &str) -> Option<Self> {
        match name {
            "none" => Some(FrameStyle::None),
            "bordered" => Some(FrameStyle::Bordered),
            "bracketed" => Some(FrameStyle::Bracketed),
            _ => None,
        }
    }
}

/// Palette + effect tokens for a component tree.
///
/// Composes `heca_theme::Theme` (the shared color/effect payload, accessed via
/// the explicit [`colors`](Self::colors) field) with grid-ui-local tokens
/// (`font_family`, `font_size`, `hint_color`).
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// Shared color + effect payload from `heca-theme`. Access colors as
    /// `theme.colors.background`, radius as `theme.border_radius()`, etc.
    pub colors: heca_theme::Theme,
    /// UI font family (system-local — not portable across themes).
    pub font_family: String,
    /// **The picker's letter colour — one colour for every letter in the app.**
    ///
    /// Deliberately its own token rather than the theme accent: a pane is drawn with its own theme,
    /// whose accent differs between the active pane and the rest, so letters taken from the ambient
    /// accent came out in two colours at once in a single picker. This one is not replaced when a
    /// pane's theme is derived, so every letter matches.
    pub hint_color: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            colors: heca_theme::Theme::default(),
            font_family: DEFAULT_MONO_FAMILY.to_string(),
            hint_color: heca_theme::Theme::default().accent,
        }
    }
}

impl Theme {
    /// **The UI font, in logical px** — the root font the theme carries
    /// ([`heca_theme::Theme::root_font`]), what every text, space and size step is a share of.
    pub fn font_size(&self) -> f32 {
        self.colors.root_font()
    }

    /// **This theme at the UI font `font`** — the app's font with its zoom; every text, space and
    /// size step follows on the next layout.
    #[must_use]
    pub fn with_font_size(mut self, font: f32) -> Self {
        self.colors = self.colors.with_root_font(font);
        self
    }

    /// **A theme token in pixels at this theme's base font** — a radius, a line width, a text size
    /// or a space. What a painter with no font of its own reads.
    pub fn px<S: heca_theme::Scale>(&self, token: heca_theme::Token<S>) -> f32 {
        token.resolve_in(self.font_size(), &self.colors)
    }

    /// The width of a decorative edge, in pixels — see [`heca_theme::Theme::border_width`].
    pub fn border_width(&self) -> f32 {
        edge_width(&self.colors)
    }

    /// The corner of a surface, in pixels — see [`heca_theme::Theme::border_radius`].
    pub fn border_radius(&self) -> f32 {
        self.px(self.colors.border_radius)
    }

    /// The corner of a small control, in pixels — see [`heca_theme::Theme::control_radius_at`].
    pub fn control_radius(&self) -> f32 {
        self.colors.control_radius_at(self.font_size())
    }

    /// **The width of the affordance outlines** — the keyboard focus ring and the selected row —
    /// in pixels. Apart from [`border_width`](Self::border_width), so focus and selection stay
    /// visible with decorative edges off.
    pub fn focus_border_width(&self) -> f32 {
        selection_edge_width(&self.colors)
    }

    /// **The picker's letter size, in pixels — one size for every letter in the app**, not the
    /// size of the widget a letter sits on. Configurable as `[appearance] hint_font_size`.
    pub fn hint_font_size(&self) -> f32 {
        self.px(self.colors.hint_font_size)
    }

    /// Convenience: the drop-shadow umbra color for elevated/floating surfaces.
    /// Derived from the config-driven `colors.shadow` token (color + alpha),
    /// exposed as a [`Color`] for the renderer boundary.
    pub fn shadow_color(&self) -> Color {
        self.colors
            .shadow
            .color
            .with_alpha_f32(self.colors.shadow.alpha)
    }
}
/// **The width of a decorative edge, in pixels, from the theme alone** — what
/// [`Theme::border_width`] paints with and what a widget framed by it answers as its frame reach,
/// so the two read one value. A line width is pixels at every font, so no font is needed.
pub fn edge_width(colors: &heca_theme::Theme) -> f32 {
    colors
        .border_width
        .resolve_in(heca_theme::DEFAULT_UI_FONT, colors)
}

/// **The width of the selection and focus outlines, in pixels, from the theme alone** — what
/// [`Theme::focus_border_width`] paints with, and what a widget whose selected or flashing edge is
/// drawn with it answers as its frame reach.
pub fn selection_edge_width(colors: &heca_theme::Theme) -> f32 {
    colors.focus_ring_width(heca_theme::DEFAULT_UI_FONT)
}

#[cfg(test)]
mod border_style_vocabulary {
    use super::*;
    use crate::prop::PropName;

    /// **Every border style can be named, and the names round-trip.**
    ///
    /// [`FrameStyle`]'s `PropName` impl is hand-written — the enum lives in `heca-theme`, which
    /// must not depend on this crate — so nothing makes the variant list follow the enum. Add a
    /// fourth style and this fails, which is the only thing standing between a new style and a
    /// description that silently cannot name it.
    #[test]
    fn every_border_style_can_be_named() {
        // Exhaustive on purpose: a new variant makes this match fail to compile, which is the
        // earliest possible warning, and the assertions below catch the rest.
        let all = [
            FrameStyle::None,
            FrameStyle::Bordered,
            FrameStyle::Bracketed,
        ];
        for style in all {
            match style {
                FrameStyle::None | FrameStyle::Bordered | FrameStyle::Bracketed => {}
            }
        }
        assert_eq!(
            FrameStyle::VARIANT_NAMES.len(),
            all.len(),
            "a style with no name cannot be set from a description",
        );
        for name in FrameStyle::VARIANT_NAMES {
            let parsed = FrameStyle::from_prop_name(name)
                .unwrap_or_else(|| panic!("`{name}` is offered but does not resolve"));
            assert!(
                all.contains(&parsed),
                "`{name}` resolved to something not in the enum"
            );
        }
    }

    /// An unknown name is refused rather than guessed at.
    #[test]
    fn a_border_style_nobody_recognises_is_not_invented() {
        assert!(FrameStyle::from_prop_name("dashed").is_none());
        assert!(
            FrameStyle::from_prop_name("Bordered").is_none(),
            "names are snake_case"
        );
    }
}
