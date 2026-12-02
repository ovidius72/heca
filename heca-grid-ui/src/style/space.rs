//! **Spacing** — the theme's spacing steps and a space written as a step, a theme measure or in
//! pixels. The vocabulary is the theme's ([`heca_theme::Space`], [`heca_theme::Spacing`]), so a
//! builder and a theme file say a space the same way; this module resolves it against the theme
//! the window is laid out with.

pub use heca_theme::{
    BorderToken, BorderWidth, BySize, Radius, RadiusToken, Scale, Size, SizeToken, Space,
    SpaceParseError, Spacing, TextSize, TextToken, Token,
};

/// **A token in pixels, at the font it is used at** — a space, a radius, a text size, a line width
/// or a size — against the theme the window is laid out with: what every layout and paint reads.
/// Imported with the prelude.
pub trait SpaceExt {
    /// The pixels this token is at `font_px` — see [`Token::resolve_in`].
    fn resolve(self, font_px: f32) -> f32;
}

impl<S: heca_theme::Scale> SpaceExt for Token<S> {
    fn resolve(self, font_px: f32) -> f32 {
        let (_, theme) = crate::layout::laid_out();
        let font = if S::AT_BASE_FONT {
            crate::layout::base_font()
        } else {
            font_px
        };
        self.resolve_in(font, &theme)
    }
}

/// A step travels in a description by its name on the scale (`"2"`, `"2.5"`, `"px"`), like every other enum a
/// property takes.
impl crate::PropName for Spacing {
    const VARIANT_NAMES: &'static [&'static str] = Spacing::STEP_NAMES;
    fn from_prop_name(name: &str) -> Option<Self> {
        <Spacing as heca_theme::Scale>::named(name)
    }
}

#[cfg(test)]
mod one_spacing_builder {
    use super::*;

    /// **A space is written either way through one builder.**
    ///
    /// `.gap(8.0)` and `.gap("2")` are one builder over one property, so there is no second name
    /// for a caller to choose between.
    #[test]
    fn a_space_is_pixels_or_a_step_and_one_builder_takes_both() {
        assert_eq!(Space::from(8), Space::Px(8.0), "a bare integer is pixels");
        assert_eq!(Space::from(8.0), Space::Px(8.0), "and a bare decimal");
        assert_eq!(Space::from("8px"), Space::Px(8.0), "the suffix is optional");
        assert_eq!(Space::from(Spacing::S2), Space::Step(Spacing::S2));
        assert_eq!(
            Space::from("2"),
            Space::Step(Spacing::S2),
            "the wire spelling"
        );
        assert_eq!(
            Space::from("PX"),
            Space::Step(Spacing::Px),
            "case is not a spelling"
        );
    }

    /// **A space nobody can read is none, not a panic** — these arrive from `config.toml` and from
    /// a plugin's description as well as from Rust, the same rule the grid's tracks follow.
    #[test]
    fn an_unreadable_space_is_no_space() {
        assert_eq!(Space::from("roomy"), Space::Px(0.0));
        assert_eq!(Space::from(""), Space::Px(0.0));
    }
}

#[cfg(test)]
mod theme_rhythm_tests {
    use crate::builders::{LayoutExt, Parent};
    use crate::component::Component;
    use crate::style::Spacing;
    use crate::widgets::{Flex, Label};

    /// **A step of space is the theme's**: a theme that doubles step `"2"` doubles every `S2` gap,
    /// with nothing in the widget changed.
    #[test]
    fn a_gap_follows_the_themes_rhythm() {
        let gap_with = |sm: f32| {
            let mut theme = crate::Theme::default();
            theme.colors.spacing.set(Spacing::S2, sm);
            let mut row = Flex::row()
                .gap(Spacing::S2)
                .child(Label::new("a"))
                .child(Label::new("b"));
            crate::LayoutEngine::new()
                .theme(&theme)
                .compute(&mut row, heca_core::layout::Size::new(400.0, 100.0));
            let (a, b) = (
                row.base().children[0].base().bounds,
                row.base().children[1].base().bounds,
            );
            b.loc.x - (a.loc.x + a.size.w)
        };
        let (normal, double) = (gap_with(0.5), gap_with(1.0));
        assert!(normal > 0.0, "a gap at all: {normal}");
        assert!(
            (double - 2.0 * normal).abs() <= 1.0,
            "doubled: {normal} → {double}"
        );
    }
}

#[cfg(test)]
mod text_steps_follow_the_base_font {
    use super::*;

    /// **A text step is a share of the window's base UI font, not of the widget's**: a label in a
    /// small widget is as big as every other and grows with `[font.size] ui`. A space step is
    /// fixed pixels on the grid.
    #[test]
    fn a_text_step_reads_the_base_font_and_a_space_step_the_widgets() {
        crate::layout::set_base_font(16.0);
        let label = TextToken::Step(TextSize::Sm);
        assert!(
            (label.resolve(9.0) - 14.0).abs() < 1e-4,
            "14 at the default 16"
        );
        crate::layout::set_base_font(32.0);
        assert!(
            (label.resolve(9.0) - 28.0).abs() < 1e-4,
            "grows with the UI font"
        );
        assert_eq!(
            Space::Step(Spacing::S2).resolve(10.0),
            8.0,
            "a space is fixed pixels"
        );
        crate::layout::set_base_font(crate::layout::DEFAULT_BASE_FONT);
    }
}
