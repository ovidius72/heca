//! Named theme scales and their default steps.

use super::*;

/// **The default UI font, in logical px** (`[font.size] ui`) — what a text step is a share of
/// unless the user sets another, and the one place this number lives. At 16 the text steps land
/// on whole pixels: 8, 10, 12, 14, 16, 18, 20, 24, 30, 36, 48.
pub const DEFAULT_UI_FONT: f32 = 16.0;

/// A step's name in a theme file: its field's, or the one written beside it (`xl2 ("2xl")`).
macro_rules! step_name {
    ($field:ident) => {
        stringify!($field)
    };
    ($field:ident, $name:literal) => {
        $name
    };
}

/// Declare a scale once: its table in a theme file (`[radius] md = 6.0`), its steps, and what each
/// step is in pixels — so a step added here needs nothing else.
macro_rules! scale {
    (
        $(#[$sdoc:meta])* $Scale:ident in $table:ident,
        $(#[$edoc:meta])* $Step:ident, $Token:ident,
        px = |$step:ident, $share:ident, $font:ident| $px:expr,
        at_base_font = $at_base:expr,
        { $( $(#[$fdoc:meta])* $field:ident $(($name:literal))? / $Variant:ident = $default:expr, )* }
    ) => {
        $(#[$sdoc])*
        #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $Scale {
            $( $(#[$fdoc])* $(#[serde(rename = $name)])? pub $field: f32, )*
        }

        impl Default for $Scale {
            fn default() -> Self {
                Self { $( $field: $default, )* }
            }
        }

        impl $Scale {
            /// The step named `field` (`"md"`), or `None`.
            pub fn number_named(&self, field: &str) -> Option<f32> {
                match field {
                    $( step_name!($field $(, $name)?) => Some(self.$field), )*
                    _ => None,
                }
            }
        }

        $(#[$edoc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $Step {
            $( $(#[$fdoc])* $Variant, )*
        }

        impl Scale for $Step {
            const NAMES: &'static [(&'static str, Self)] =
                &[ $( (step_name!($field $(, $name)?), $Step::$Variant), )* ];
            const AT_BASE_FONT: bool = $at_base;

            fn px(self, $font: f32, theme: &crate::theme::Theme) -> f32 {
                let steps = &theme.$table;
                let $step = self;
                let $share = match self { $( $Step::$Variant => steps.$field, )* };
                $px
            }
        }

        #[doc = concat!("A measure on the [`", stringify!($Scale), "`]: a step, a theme measure or pixels.")]
        pub type $Token = Token<$Step>;
    };
}

scale! {
    /// **How round each corner step is, in pixels** — `[radius]` in a theme file. Fixed pixels, not
    /// a share of the font: a corner keeps its shape whatever the text size. CSS `border-radius`;
    /// `full` is the pill (`9999px`), whatever the box.
    RadiusScale in radius,
    /// **A step of corner rounding** — what a widget names instead of a radius.
    Radius, RadiusToken,
    px = |step, share, _font| match step {
        // A pill: more than half of any box, so the corner is the box's own half-height.
        Radius::Full => f32::MAX,
        _ => share,
    },
    at_base_font = false,
    // Tailwind's scale.
    {
        /// A hint of rounding: a check mark's box.
        xs / Xs = 2.0,
        /// A small corner: grid_tron's surfaces.
        sm / Sm = 4.0,
        /// The usual corner: mocha's and latte's surfaces.
        md / Md = 6.0,
        /// A large corner.
        lg / Lg = 8.0,
        /// A card's corner.
        xl / Xl = 12.0,
        /// A sheet's corner.
        xl2 ("2xl") / Xl2 = 16.0,
        /// A pill — its value is not read.
        full / Full = 0.0,
    }
}

impl RadiusToken {
    /// **A small control's corner** — the theme's controls' corner, a share of its surfaces' corner
    /// (`"control_radius"`). What a button, an input or a list option declares.
    pub const CONTROL: Self = Token::Theme(MeasureName::CONTROL_RADIUS);

    /// **The round corner** — the surfaces' corner times the theme's `round_radius_share`
    /// (`"round_radius"`, twice by default), held to half the widget's box: a capsule on a rounded
    /// theme, square on a square one. What a toggle, a badge and a badge button declare.
    /// [`Radius::Full`] is the true pill, whatever the theme.
    pub const ROUND: Self = Token::Theme(MeasureName::ROUND_RADIUS);
}

scale! {
    /// **How big each text step is**, as a multiple of the window's base UI font (`[font.size] ui`)
    /// — `[text]` in a theme file. Text is the one measure that follows the user's font. Tailwind's
    /// `text-xs … text-2xl`; SwiftUI `.font(.caption)`.
    TextScale in text,
    /// **A step of text size** — what a widget names instead of a font size.
    TextSize, TextToken,
    px = |_step, share, font| font * share,
    at_base_font = true,
    // Tailwind's names and ratios, with two small steps below `xs`: at the default UI font, 16,
    // they are 8, 10, 12, 14, 16, 18, 20, 24, 30, 36 and 48 px. `3xs` (8) is below the platforms'
    // legibility floor (11): a symbol, never words.
    {
        /// A symbol too small to read as words: a dot's mark, a tiny glyph.
        xs3 ("3xs") / Xs3 = 0.5,
        /// A badge's count.
        xs2 ("2xs") / Xs2 = 0.625,
        /// A hint's letter; a small button's label.
        xs / Xs = 0.75,
        /// Secondary text: a label in a sidebar, a caption, a check box's text.
        sm / Sm = 0.875,
        /// The base font.
        base / Base = 1.0,
        /// A title over its content.
        lg / Lg = 1.125,
        /// A heading.
        xl / Xl = 1.25,
        /// A letter that has to be found at a glance.
        xl2 ("2xl") / Xl2 = 1.5,
        /// A figure that is the whole point of its tile: a big number.
        xl3 ("3xl") / Xl3 = 1.875,
        /// A display heading.
        xl4 ("4xl") / Xl4 = 2.25,
        /// The largest display text.
        xl5 ("5xl") / Xl5 = 3.0,
    }
}

scale! {
    /// **How wide each line step is, in pixels** — `[border_widths]` in a theme file. Pixels rather
    /// than a share of the font, so a hairline stays one crisp pixel at every size. CSS
    /// `border-width: thin | medium | thick`.
    BorderScale in border_widths,
    /// **A step of line width** — a border, an underline, a bar.
    BorderWidth, BorderToken,
    px = |_step, share, _font| share,
    at_base_font = false,
    {
        /// One crisp line.
        thin / Thin = 1.0,
        /// A line that has to read as a mark: an underline, a band.
        medium / Medium = 2.0,
        /// A bar: the active row's edge, a scroll thumb.
        thick / Thick = 3.0,
        /// A bar under the pointer, wider than at rest; a scroll bar.
        heavy / Heavy = 5.0,
    }
}

scale! {
    /// **How wide each container step is, in rem** — `[container]` in a theme file, each step a
    /// share of the window's base UI font. Tailwind's container scale (`max-w-xl` is `36rem`): the
    /// widths of boxes wider than the spacing scale reaches, a panel or a sheet over the page. In
    /// rem, as the spacing steps are, so a panel grows with the UI font as its content does.
    ContainerScale in container,
    /// **A step of container width** — a box wider than the spacing scale's last step (`96`,
    /// 24rem).
    Container, ContainerToken,
    px = |_step, share, font| font * share,
    at_base_font = true,
    // Tailwind's names and widths in rem: at the default UI font, 16, they are 256, 288, 320, 384,
    // 448, 512, 576, 672, 768, 896, 1024, 1152 and 1280 px.
    {
        /// 16rem.
        xs3 ("3xs") / Xs3 = 16.0,
        /// 18rem.
        xs2 ("2xs") / Xs2 = 18.0,
        /// 20rem.
        xs / Xs = 20.0,
        /// 24rem.
        sm / Sm = 24.0,
        /// 28rem.
        md / Md = 28.0,
        /// 32rem.
        lg / Lg = 32.0,
        /// A panel over the page: the command palette at its smallest. 36rem.
        xl / Xl = 36.0,
        /// A sheet over the page: the command palette at its default size. 42rem.
        xl2 ("2xl") / Xl2 = 42.0,
        /// 48rem.
        xl3 ("3xl") / Xl3 = 48.0,
        /// 56rem.
        xl4 ("4xl") / Xl4 = 56.0,
        /// Most of a page: the command palette at its largest. 64rem.
        xl5 ("5xl") / Xl5 = 64.0,
        /// 72rem.
        xl6 ("6xl") / Xl6 = 72.0,
        /// 80rem.
        xl7 ("7xl") / Xl7 = 80.0,
    }
}

macro_rules! declare_size {
    ($( $name:literal $Variant:ident $px:literal $unit:ident, )*) => {
        /// **A step of size** — what a widget names instead of a width or a height, as in Tailwind:
        /// a step of the spacing scale up to `96` (24rem; `Size::S6` is `"6"`, 1.5rem: an icon),
        /// and a [`Container`] step beyond it (`Size::Container(Container::Xl)` is `"xl"`, 36rem:
        /// a panel over the page). Both are in rem, shares of the UI font. A theme retunes them
        /// through `[spacing]` and `[container]`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Size {
            /// A step of the spacing scale.
            Space(crate::theme::Spacing),
            /// A container width.
            Container(Container),
        }

        // The consts are the steps' names, spelt as the spacing steps' variants are (`Size::S2_5`,
        // `Size::Px`), so one step reads the same as a space and as a size.
        #[allow(
            non_upper_case_globals,
            reason = "each const is a step's name, spelt as the spacing step's variant \
                      (`Size::Px`, `Size::S2_5`)"
        )]
        impl Size {
            $( #[doc = concat!("`\"", $name, "\"` — the spacing step.")]
            pub const $Variant: Size = Size::Space(crate::theme::Spacing::$Variant); )*
        }

        impl Scale for Size {
            const NAMES: &'static [(&'static str, Self)] = &[
                $( ($name, Size::Space(crate::theme::Spacing::$Variant)), )*
                ("3xs", Size::Container(Container::Xs3)),
                ("2xs", Size::Container(Container::Xs2)),
                ("xs", Size::Container(Container::Xs)),
                ("sm", Size::Container(Container::Sm)),
                ("md", Size::Container(Container::Md)),
                ("lg", Size::Container(Container::Lg)),
                ("xl", Size::Container(Container::Xl)),
                ("2xl", Size::Container(Container::Xl2)),
                ("3xl", Size::Container(Container::Xl3)),
                ("4xl", Size::Container(Container::Xl4)),
                ("5xl", Size::Container(Container::Xl5)),
                ("6xl", Size::Container(Container::Xl6)),
                ("7xl", Size::Container(Container::Xl7)),
            ];
            const PIXELS_NEED_UNIT: bool = true;
            /// The font a size is resolved at is the UI font: a spacing step is a share of it; a
            /// container width is fixed pixels and reads no font.
            const AT_BASE_FONT: bool = true;

            fn px(self, font_px: f32, theme: &crate::theme::Theme) -> f32 {
                match self {
                    Size::Space(step) => step.px(font_px, theme),
                    Size::Container(step) => step.px(font_px, theme),
                }
            }
        }
    };
}
crate::theme::spacing::tailwind_steps!(declare_size);

/// A size: a step (of the spacing scale or a container width), a theme measure or pixels.
pub type SizeToken = Token<Size>;
