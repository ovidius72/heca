//! **The theme's spacing scale** — Tailwind's spacing scale, the steps of space every widget is
//! laid out with and the steps of size a box takes. Configurable in a theme's `[spacing]` table.

use serde::{Deserialize, Serialize};

/// **Tailwind's spacing scale, declared once** — each step's name as a theme file writes it, its
/// Rust name, its pixels at the default UI font (a quarter of the name, at 16 px to the rem) and
/// its unit: `Rem`, a share of the UI font, for every step but `px`, which is one pixel. Hands the
/// list to `$then`, so the space steps and the size steps are the one list.
macro_rules! tailwind_steps {
    ($then:ident) => {
        $then! {
            "0" S0 0.0 Rem, "px" Px 1.0 Px, "0.5" S0_5 2.0 Rem, "1" S1 4.0 Rem,
            "1.5" S1_5 6.0 Rem, "2" S2 8.0 Rem, "2.5" S2_5 10.0 Rem, "3" S3 12.0 Rem,
            "3.5" S3_5 14.0 Rem, "4" S4 16.0 Rem, "5" S5 20.0 Rem, "6" S6 24.0 Rem,
            "7" S7 28.0 Rem, "8" S8 32.0 Rem, "9" S9 36.0 Rem, "10" S10 40.0 Rem,
            "11" S11 44.0 Rem, "12" S12 48.0 Rem, "14" S14 56.0 Rem, "16" S16 64.0 Rem,
            "20" S20 80.0 Rem, "24" S24 96.0 Rem, "28" S28 112.0 Rem, "32" S32 128.0 Rem,
            "36" S36 144.0 Rem, "40" S40 160.0 Rem, "44" S44 176.0 Rem, "48" S48 192.0 Rem,
            "52" S52 208.0 Rem, "56" S56 224.0 Rem, "60" S60 240.0 Rem, "64" S64 256.0 Rem,
            "72" S72 288.0 Rem, "80" S80 320.0 Rem, "96" S96 384.0 Rem,
        }
    };
}
pub(super) use tailwind_steps;

macro_rules! declare_spacing {
    ($( $name:literal $Variant:ident $px:literal $unit:ident, )*) => {
        /// **A step of the theme's spacing scale** — Tailwind's, in rem: what a widget names
        /// instead of a number. `Spacing::S2` is `"2"` in a theme file, half the UI font (8 px at
        /// 16);
        /// `Spacing::S2_5` is `"2.5"`; `Spacing::Px` is `"px"`, one pixel at every font — the gap
        /// between lines that belong to one block. What each step is lives in [`SpacingScale`].
        ///
        /// ```ignore
        /// Flex::row().gap(Spacing::S2).padding_x(Spacing::S3)
        /// ```
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Spacing {
            $(
                #[doc = concat!(
                    "`\"", $name, "\"` — ", stringify!($px), " px at the default UI font."
                )]
                $Variant,
            )*
        }

        impl Spacing {
            /// Every step, smallest first.
            pub const ALL: &'static [Spacing] = &[ $( Spacing::$Variant, )* ];
            /// Each step's name as a theme file writes it, in the order of [`ALL`](Self::ALL).
            pub const STEP_NAMES: &'static [&'static str] = &[ $( $name, )* ];
            /// Each step's default length, in the order of [`ALL`](Self::ALL).
            const DEFAULT: &'static [StepLength] =
                &[ $( StepLength::$unit($px), )* ];
            /// Each step's name where the theme is read by name (`"spacing.2"`), in the order of
            /// [`ALL`](Self::ALL).
            const THEME_NAMES: &'static [&'static str] = &[ $( concat!("spacing.", $name), )* ];
        }

        impl super::Scale for Spacing {
            const NAMES: &'static [(&'static str, Self)] = &[ $( ($name, Spacing::$Variant), )* ];
            const PIXELS_NEED_UNIT: bool = true;
            /// A share of the UI font (rem), as in Tailwind: a small widget's gap is every gap.
            const AT_BASE_FONT: bool = true;

            /// At the theme's root font, whatever font it is asked at.
            fn px(self, _font_px: f32, theme: &super::Theme) -> f32 {
                theme.spacing.px(self, theme.root_font())
            }
        }
    };
}
tailwind_steps!(declare_spacing);

impl Spacing {
    /// Where this step sits in [`ALL`](Self::ALL).
    fn index(self) -> usize {
        self as usize
    }

    /// **This step's name where the theme is read by name** — `"spacing.2"` for `Spacing::S2`, so
    /// a step can stand wherever a theme measure by name does, and follows a retuned theme.
    pub fn theme_name(self) -> &'static str {
        Self::THEME_NAMES[self.index()]
    }
}

/// **What one step of space is** — a share of the UI font, or pixels that do not follow it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum StepLength {
    /// Rem: written as its pixels at the default UI font, so the table reads as Tailwind's.
    Rem(f32),
    /// Pixels at every font — the `px` step, and any step a theme writes in `px`.
    Px(f32),
}

impl StepLength {
    /// The pixels this is at the UI font `root_px`.
    fn at(self, root_px: f32) -> f32 {
        match self {
            StepLength::Rem(px) => px / super::DEFAULT_UI_FONT * root_px,
            StepLength::Px(px) => px,
        }
    }
}

/// **What each step of space is** — Tailwind's spacing scale, in rem: a step is a quarter of its
/// name in UI fonts (`"1"` a quarter of the font, `"2.5"` five eighths, `"96"` 24 fonts), so a
/// larger UI font spaces everything at once and keeps its proportions; `px` is one pixel at every
/// font. A widget names a step (`Spacing::S3`) and never a number; a theme that wants a denser or
/// an airier look retunes steps here, and every gap, padding and size on them follows.
///
/// ```toml
/// [spacing]
/// "3" = "0.625rem"   # tighter than the default 0.75rem, and still following the font
/// "4" = "14px"       # pixels: this step no longer follows the font
/// ```
///
/// A value carries its unit, `rem` or `px`. A bare number is an error that says so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpacingScale {
    steps: [StepLength; Spacing::ALL.len()],
}

impl Default for SpacingScale {
    fn default() -> Self {
        let mut steps = [StepLength::Px(0.0); Spacing::ALL.len()];
        steps.copy_from_slice(Spacing::DEFAULT);
        Self { steps }
    }
}

impl SpacingScale {
    /// The pixels `step` is at the UI font `root_px`.
    pub fn px(&self, step: Spacing, root_px: f32) -> f32 {
        self.steps[step.index()].at(root_px)
    }

    /// Retune `step` to `px` pixels, which do not follow the font.
    pub fn set_px(&mut self, step: Spacing, px: f32) {
        self.steps[step.index()] = StepLength::Px(px);
    }

    /// Retune `step` to `rem` UI fonts, which follow it.
    pub fn set_rem(&mut self, step: Spacing, rem: f32) {
        self.steps[step.index()] = StepLength::Rem(rem * super::DEFAULT_UI_FONT);
    }
}

impl Serialize for SpacingScale {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use super::Scale as _;
        use serde::ser::SerializeMap as _;
        let mut map = s.serialize_map(Some(Spacing::ALL.len()))?;
        for step in Spacing::ALL {
            let written = match self.steps[step.index()] {
                StepLength::Rem(px) => format!("{}rem", px / super::DEFAULT_UI_FONT),
                StepLength::Px(px) => format!("{px}px"),
            };
            map.serialize_entry(step.name(), &written)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for SpacingScale {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use super::Scale as _;
        use serde::de::Error as _;
        let written = std::collections::BTreeMap::<String, super::tokens::Written>::deserialize(
            deserializer,
        )?;
        let mut scale = Self::default();
        for (key, value) in &written {
            let step = Spacing::named(key).ok_or_else(|| {
                D::Error::custom(format!(
                    "spacing.{key} is not a step of the spacing scale — the steps are {}",
                    Spacing::STEP_NAMES.join(", ")
                ))
            })?;
            let key = format!("spacing.{key}");
            match value.rem() {
                Some(rem) => scale.set_rem(step, rem),
                None => scale.set_px(step, value.px(&key).map_err(D::Error::custom)?),
            }
        }
        Ok(scale)
    }
}

/// **A space: a step of the theme's spacing scale, one of the theme's own measures by name, or a
/// number of pixels** — `.gap(Spacing::S2)`, `.gap("2")`, `.gap("8px")`,
/// `[widgets.panel] padding = "2.5"`. One [`Token`](super::Token) like every other measure.
///
/// **Name the step.** A theme retunes every step at once; a number in the code is a space nobody
/// can retune.
pub type Space = super::Token<Spacing>;

/// What a space's `from_str` returns — the error every token shares.
pub type SpaceParseError = super::TokenParseError;

#[cfg(test)]
mod tests {
    use super::{Space, Spacing};

    /// **A space is read back as it was written** — a step, pixels and a theme measure alike. A
    /// style is merged through its written form, so a space that could not be read back lost the
    /// whole merge, a described panel's width with it.
    #[test]
    fn every_kind_of_space_reads_back_as_it_was_written() {
        for space in [
            Space::Step(Spacing::S2),
            Space::Step(Spacing::S2_5),
            Space::Step(Spacing::Px),
            Space::Px(8.0),
            Space::Em(0.5),
            Space::theme(crate::measure!(widgets.panel.padding)),
        ] {
            // As a theme file holds it: a field of a table.
            #[derive(serde::Serialize, serde::Deserialize)]
            struct Held {
                space: Space,
            }
            let written = toml::to_string(&Held { space }).expect("a space is written");
            let read: Held = toml::from_str(&written).expect("and read back");
            assert_eq!(read.space, space, "{written}");
        }
    }

    /// **A step is a share of the UI font, as in Tailwind's rem** — a quarter of its name in fonts,
    /// so a larger font spaces everything at once and keeps its proportions.
    #[test]
    fn a_step_follows_the_ui_font() {
        for font in [8.0, 14.0, 16.0, 40.0] {
            let theme = crate::Theme::default().with_root_font(font);
            // The font a widget asks at does not move it: only the UI font does.
            assert_eq!(
                Space::Step(Spacing::S3).resolve_in(9.0, &theme),
                0.75 * font
            );
            assert_eq!(
                Space::Step(Spacing::S2_5).resolve_in(30.0, &theme),
                0.625 * font
            );
        }
    }

    /// **An `em` is a share of the element's own font, not the UI font** — `"0.5em"` is half of
    /// whatever font it is resolved at, under a theme whose UI font is another: a caption row and a
    /// normal one get their own.
    #[test]
    fn an_em_is_a_share_of_the_elements_own_font() {
        let half: Space = "0.5em".parse().expect("an em");
        assert_eq!(half, Space::Em(0.5));
        let theme = super::super::Theme::default().with_root_font(16.0);
        assert_eq!(
            half.resolve_in(12.0, &theme),
            6.0,
            "half of a 12 px caption"
        );
        assert_eq!(
            half.resolve_in(20.0, &theme),
            10.0,
            "half of a 20 px header"
        );
    }

    /// **`px` is one pixel at every font** — the gap between lines that belong to one block.
    #[test]
    fn the_px_step_is_one_pixel_at_every_font() {
        for font in [8.0, 14.0, 40.0] {
            let theme = crate::Theme::default().with_root_font(font);
            assert_eq!(Space::Step(Spacing::Px).resolve_in(font, &theme), 1.0);
        }
    }

    /// **A theme's own step keeps its unit** — `"14px"` stays fourteen pixels at every font, and
    /// `"0.5rem"` follows it; written back, each says the unit it was read with.
    #[test]
    fn a_theme_step_keeps_the_unit_it_was_written_in() {
        #[derive(Debug, serde::Deserialize, serde::Serialize)]
        struct Held {
            spacing: super::SpacingScale,
        }
        let held: Held =
            toml::from_str("[spacing]\n\"4\" = \"14px\"\n\"2\" = \"0.375rem\"\n").expect("read");
        for font in [8.0, 14.0, 40.0] {
            assert_eq!(held.spacing.px(Spacing::S4, font), 14.0, "pixels at {font}");
            assert_eq!(
                held.spacing.px(Spacing::S2, font),
                0.375 * font,
                "rem at {font}"
            );
        }
        let written = toml::to_string(&held).expect("written");
        assert!(
            written.contains("\n4 = \"14px\"") && written.contains("\n2 = \"0.375rem\""),
            "{written}"
        );
    }

    /// **In a theme file a step is a Tailwind number in a string and pixels carry their unit** — a
    /// bare number is an error that says how to write either, never a guess. (A plugin's
    /// description still sends a number as pixels: that rule is the theme file's.)
    #[test]
    fn a_bare_number_in_a_theme_space_is_an_error_that_says_what_to_write() {
        let read = |text: &str| toml::from_str::<crate::WidgetMetrics>(text);
        let step = read("[panel]\npadding = \"4\"").expect("a step");
        assert_eq!(step.panel.padding, Space::Step(Spacing::S4));
        let px = read("[panel]\npadding = \"4px\"").expect("pixels");
        assert_eq!(px.panel.padding, Space::Px(4.0));
        let told = read("[panel]\npadding = 4")
            .expect_err("a bare number")
            .to_string();
        assert!(
            told.contains("padding") && told.contains("\"4px\"") && told.contains("\"1\""),
            "{told}"
        );
        #[derive(serde::Deserialize)]
        struct Described {
            gap: Space,
        }
        let described: Described = toml::from_str("gap = 4").expect("a described number");
        assert_eq!(described.gap, Space::Px(4.0));
    }

    /// **A `[spacing]` key is a step of the scale, with pixels and their unit** — a name that is
    /// not a step is an error naming the key and the steps there are.
    #[test]
    fn a_spacing_key_that_is_not_a_step_is_an_error_naming_it() {
        #[derive(Debug, serde::Deserialize)]
        struct Held {
            spacing: super::SpacingScale,
        }
        let new: Held = toml::from_str("[spacing]\n\"2.5\" = \"9px\"\n").expect("read");
        assert_eq!(new.spacing.px(Spacing::S2_5, 16.0), 9.0);
        let told = toml::from_str::<Held>("[spacing]\nmd = \"10px\"\n")
            .expect_err("`md` is no step")
            .to_string();
        assert!(
            told.contains("spacing.md") && told.contains("2.5"),
            "{told}"
        );
    }

    /// **A space that names no step is an error that says the steps** — `padding = "md"`.
    #[test]
    fn a_space_that_names_no_step_is_an_error() {
        let told = toml::from_str::<crate::WidgetMetrics>("[panel]\npadding = \"md\"")
            .expect_err("`md` is no step")
            .to_string();
        assert!(told.contains("2.5"), "{told}");
    }

    /// **Only the theme's own measures are names** — anything else is no space, never kept.
    #[test]
    fn a_name_the_theme_does_not_have_is_not_a_space() {
        assert!("widgets.panel.nothing".parse::<Space>().is_err());
    }
}
