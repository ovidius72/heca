//! **The theme's spacing scale** — Tailwind's spacing scale, the steps of space every widget is laid
//! out with and the steps of size a box takes. Configurable in a theme's `[spacing]` table.

use serde::{Deserialize, Serialize};

/// **Tailwind's spacing scale, declared once** — each step's name as a theme file writes it, its
/// Rust name and its default pixels (a quarter of the name, at 16 px to the rem; `px` is one pixel).
/// Hands the list to `$then`, so the space steps and the size steps are the one list.
macro_rules! tailwind_steps {
    ($then:ident) => {
        $then! {
            "0" S0 0.0, "px" Px 1.0, "0.5" S0_5 2.0, "1" S1 4.0, "1.5" S1_5 6.0, "2" S2 8.0,
            "2.5" S2_5 10.0, "3" S3 12.0, "3.5" S3_5 14.0, "4" S4 16.0, "5" S5 20.0, "6" S6 24.0,
            "7" S7 28.0, "8" S8 32.0, "9" S9 36.0, "10" S10 40.0, "11" S11 44.0, "12" S12 48.0,
            "14" S14 56.0, "16" S16 64.0, "20" S20 80.0, "24" S24 96.0, "28" S28 112.0,
            "32" S32 128.0, "36" S36 144.0, "40" S40 160.0, "44" S44 176.0, "48" S48 192.0,
            "52" S52 208.0, "56" S56 224.0, "60" S60 240.0, "64" S64 256.0, "72" S72 288.0,
            "80" S80 320.0, "96" S96 384.0,
        }
    };
}
pub(super) use tailwind_steps;

macro_rules! declare_spacing {
    ($( $name:literal $Variant:ident $px:literal, )*) => {
        /// **A step of the theme's spacing scale** — Tailwind's: what a widget names instead of a
        /// number. `Spacing::S2` is `"2"` in a theme file, 8 px by default; `Spacing::S2_5` is
        /// `"2.5"`; `Spacing::Px` is `"px"`, one pixel — the gap between lines that belong to one
        /// block. How many pixels each step is lives in [`SpacingScale`].
        ///
        /// ```ignore
        /// Flex::row().gap(Spacing::S2).padding_x(Spacing::S3)
        /// ```
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Spacing {
            $( #[doc = concat!("`\"", $name, "\"` — ", stringify!($px), " px by default.")] $Variant, )*
        }

        impl Spacing {
            /// Every step, smallest first.
            pub const ALL: &'static [Spacing] = &[ $( Spacing::$Variant, )* ];
            /// Each step's name as a theme file writes it, in the order of [`ALL`](Self::ALL).
            pub const STEP_NAMES: &'static [&'static str] = &[ $( $name, )* ];
            /// Each step's default pixels, in the order of [`ALL`](Self::ALL).
            const DEFAULT_PX: &'static [f32] = &[ $( $px, )* ];
        }

        impl super::Scale for Spacing {
            const NAMES: &'static [(&'static str, Self)] = &[ $( ($name, Spacing::$Variant), )* ];
            const PIXELS_NEED_UNIT: bool = true;

            /// Fixed pixels: the font a step is used at does not change it.
            fn px(self, _font_px: f32, theme: &super::Theme) -> f32 {
                theme.spacing.px(self)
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
}

/// **How many pixels each step of space is** — Tailwind's spacing scale by default: `"1"` is 4 px,
/// `"2.5"` is 10, `"96"` is 384. A widget names a step (`Spacing::S3`) and never a number; a theme
/// that wants a denser or an airier look retunes steps here, and every gap, padding and size on
/// them follows.
///
/// ```toml
/// [spacing]
/// "3" = "10px"   # tighter than the default 12
/// ```
///
/// A value carries its unit: `"10px"`. A bare number is an error that says so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpacingScale {
    px: [f32; Spacing::ALL.len()],
}

impl Default for SpacingScale {
    fn default() -> Self {
        let mut px = [0.0; Spacing::ALL.len()];
        px.copy_from_slice(Spacing::DEFAULT_PX);
        Self { px }
    }
}

impl SpacingScale {
    /// The pixels `step` is.
    pub fn px(&self, step: Spacing) -> f32 {
        self.px[step.index()]
    }

    /// Retune `step` to `px` pixels.
    pub fn set(&mut self, step: Spacing, px: f32) {
        self.px[step.index()] = px;
    }

    /// The step named `field` (`"3"`, `"2.5"`, `"px"`), or `None`.
    pub fn number_named(&self, field: &str) -> Option<f32> {
        use super::Scale as _;
        Spacing::named(field).map(|step| self.px(step))
    }
}

impl Serialize for SpacingScale {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use super::Scale as _;
        use serde::ser::SerializeMap as _;
        let mut map = s.serialize_map(Some(Spacing::ALL.len()))?;
        for step in Spacing::ALL {
            map.serialize_entry(step.name(), &format!("{}px", self.px(*step)))?;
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
            scale.set(
                step,
                value
                    .px(&format!("spacing.{key}"))
                    .map_err(D::Error::custom)?,
            );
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
            Space::theme("widgets.panel.padding"),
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

    /// **A step is fixed pixels on the scale**, whatever the font it is used at.
    #[test]
    fn a_step_is_the_same_at_every_font() {
        let theme = crate::Theme::default();
        for font in [9.0, 16.0, 40.0] {
            assert_eq!(Space::Step(Spacing::S3).resolve_in(font, &theme), 12.0);
            assert_eq!(Space::Step(Spacing::S2_5).resolve_in(font, &theme), 10.0);
        }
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
        assert_eq!(new.spacing.px(Spacing::S2_5), 9.0);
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
