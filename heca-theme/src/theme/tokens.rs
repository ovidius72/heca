//! **The theme's tokens** — every measure a widget names instead of a number: a space, a corner
//! radius, a text size, a border width, a size. One value type ([`Token`]) for all of them, so one
//! parser, one written form and one way to become pixels; each scale says only what its steps are.

use serde::{Deserialize, Serialize};

/// **A scale of named steps** — what a [`Token`] can name besides pixels and a theme measure.
pub trait Scale: Copy + PartialEq + std::fmt::Debug + 'static {
    /// Each step's name, as a theme file and a description write it.
    const NAMES: &'static [(&'static str, Self)];

    /// **Whether a step is a share of the window's base UI font** rather than of the font of the
    /// widget it is used in. A text step is: a label in a small widget is as big as every other
    /// label, so the font a widget is drawn at does not shrink it.
    const AT_BASE_FONT: bool = false;

    /// **Whether pixels must carry their unit** (`"4px"`) — true for the scales whose step names are
    /// numbers (Tailwind's spacing and sizes), where `"4"` is a step. A bare number, in a theme file
    /// or a string, would be a guess between the two, so it is an error that says how to write
    /// either.
    const PIXELS_NEED_UNIT: bool = false;

    /// **The pixels this step is**, at `font_px` in `theme`.
    fn px(self, font_px: f32, theme: &super::Theme) -> f32;

    /// The step written `name` (any case), or `None`.
    fn named(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(written, _)| written.eq_ignore_ascii_case(name))
            .map(|(_, step)| *step)
    }

    /// This step's name.
    fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(_, step)| *step == self)
            .map_or("", |(written, _)| written)
    }
}

/// **A measure: a step of a scale, one of the theme's measures by name, or a number of pixels.**
///
/// CSS: a keyword (`font-size: small`, `border-width: thin`), a `var(--name)`, or a length.
/// Flutter: a `ThemeData` extension's value. Resolved at layout, against the font the widget is
/// laid out with and the theme it is laid out in, so it follows the font and a theme reload.
///
/// ⚠️ `Px` is for a user's config and a theme's deprecated pixel fields. Widget code names a step
/// or a theme measure; the syntax check refuses `Px(` there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Token<S> {
    /// Logical pixels, fixed whatever the font does.
    Px(f32),
    /// A step of the theme's scale, resolved against the font at layout.
    Step(S),
    /// **One of the theme's measures, by name** (`"widgets.panel.padding"`), looked up at every
    /// layout — so a widget that takes its measure from the theme follows a theme reload. Made with
    /// [`Token::theme`].
    Theme(&'static str),
}

impl<S> Token<S> {
    /// **A widget measure of the theme's, by name** — the name it has in a theme file
    /// (`"widgets.panel.padding"`), the same name [`Theme::number_named`] answers to. Read at every
    /// layout, so a reloaded theme re-measures it. It is written and read back by that name, so a
    /// description or a theme file can say it too.
    ///
    /// [`Theme::number_named`]: super::Theme::number_named
    pub const fn theme(name: &'static str) -> Self {
        Token::Theme(name)
    }
}

impl<S: Scale> Token<S> {
    /// **The one place a measure becomes pixels**, given the font it is used at and the theme.
    ///
    /// A pixel count is already what it says and is passed through untouched. A theme name the
    /// theme does not have stops a debug build and every test, naming it; a release build reads it
    /// as nothing.
    pub fn resolve_in(self, font_px: f32, theme: &super::Theme) -> f32 {
        match self {
            Token::Px(v) => v,
            Token::Step(step) => step.px(font_px, theme),
            Token::Theme(name) => theme.px_named(name, font_px).unwrap_or_else(|| {
                // A misspelt name is the author's mistake: told in a debug build and in every
                // test, never a silent nothing — the rule an action's name follows (D12).
                debug_assert!(false, "the theme has no measure named {name:?}");
                0.0
            }),
        }
    }
}

impl<S: Scale> From<S> for Token<S> {
    fn from(step: S) -> Self {
        Token::Step(step)
    }
}

impl<S: Scale> From<f32> for Token<S> {
    fn from(v: f32) -> Self {
        Token::Px(v)
    }
}

impl<S: Scale> From<f64> for Token<S> {
    /// Rust reads a bare decimal as `f64`, so without this `.gap(8.0)` does not compile.
    fn from(v: f64) -> Self {
        Token::Px(v as f32)
    }
}

impl<S: Scale> From<i32> for Token<S> {
    /// …and a bare integer as `i32`.
    fn from(v: i32) -> Self {
        Token::Px(v as f32)
    }
}

impl<S: Scale> std::str::FromStr for Token<S> {
    type Err = TokenParseError;

    /// **The one parser.** A step's name (`"sm"`, `"thin"`), a widget measure's name
    /// (`"widgets.panel.padding"`), or pixels (`"8"`, `"8px"`) — the spellings a description and a
    /// theme file already travel in. [`Deserialize`] calls this, so the wire and native code can
    /// never come to disagree about what a name means.
    fn from_str(t: &str) -> Result<Self, Self::Err> {
        let t = t.trim();
        if let Some(step) = S::named(t) {
            return Ok(Token::Step(step));
        }
        // One of the theme's widget measures by name — what `Token::theme` writes, read back.
        if let Some(name) = super::WidgetMetrics::measure_name(t) {
            return Ok(Token::Theme(name));
        }
        // `px` is optional and means the same as no suffix — the same rule `Length` follows.
        let (t, unit) = t
            .strip_suffix("px")
            .map_or((t, false), |t| (t.trim_end(), true));
        if S::PIXELS_NEED_UNIT && !unit {
            return Err(TokenParseError {
                steps: S::NAMES.iter().map(|(name, _)| *name).collect(),
            });
        }
        t.parse::<f32>()
            .map(Token::Px)
            .map_err(|_| TokenParseError {
                steps: S::NAMES.iter().map(|(name, _)| *name).collect(),
            })
    }
}

/// What a [`Token`]'s `from_str` returns when a string is neither a step, a theme measure nor a
/// length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenParseError {
    steps: Vec<&'static str>,
}

impl std::fmt::Display for TokenParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "expected a number, a length like \"8px\", a step name ({}) or a widget measure \
             (\"widgets.panel.padding\")",
            self.steps.join("/")
        )
    }
}

impl std::error::Error for TokenParseError {}

/// **How a measure is read from a theme file** — the same as everywhere else, except that on a
/// scale whose step names are numbers (spacing, sizes) a bare number is an error: `padding = 4`
/// could mean 4 px or step `4`, so the file must say `"4px"` or `"4"`. Every widget measure is read
/// through this ([`theme_value`]), so no theme key can forget the rule.
pub trait ThemeValue: Sized {
    /// Read the value as a theme file writes it.
    fn from_theme<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error>;
}

impl ThemeValue for f32 {
    fn from_theme<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        f32::deserialize(d)
    }
}

impl ThemeValue for f64 {
    fn from_theme<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        f64::deserialize(d)
    }
}

impl<S: Scale> ThemeValue for Token<S> {
    fn from_theme<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        match Written::deserialize(d)? {
            Written::Num(v) if S::PIXELS_NEED_UNIT => Err(D::Error::custom(format!(
                "a bare number ({v}) is not a space or a size: write \"{v}px\" for pixels or \"1\" \
                 for a step"
            ))),
            Written::Num(v) => Ok(Token::Px(v)),
            Written::Text(t) => t
                .parse()
                .map_err(|e: TokenParseError| D::Error::custom(e.to_string())),
        }
    }
}

/// A value read the theme-file way — what a container of measures (`BySize`) holds while it reads.
#[derive(Clone, Copy)]
pub(super) struct FromTheme<T>(pub(super) T);

impl<'de, T: ThemeValue> Deserialize<'de> for FromTheme<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        T::from_theme(d).map(FromTheme)
    }
}

/// **Read a widget measure the theme-file way** — the `deserialize_with` of every field
/// `widget_metrics!` declares.
pub fn theme_value<'de, D: serde::Deserializer<'de>, T: ThemeValue>(d: D) -> Result<T, D::Error> {
    T::from_theme(d)
}

/// **A value as a theme table writes it** — a number or a string — for a table whose values are
/// pixels (`[spacing] "3" = "10px"`).
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Written {
    Num(f32),
    Text(String),
}

impl Written {
    /// Pixels written with their unit (`"10px"`); a bare number is an error naming `key`.
    pub(super) fn px(&self, key: &str) -> Result<f32, String> {
        let told = || format!("{key}: write pixels with their unit, as \"10px\"");
        match self {
            Written::Num(_) => Err(told()),
            Written::Text(t) => t
                .trim()
                .strip_suffix("px")
                .and_then(|n| n.trim().parse().ok())
                .ok_or_else(told),
        }
    }
}

impl<S: Scale> From<&str> for Token<S> {
    /// `.gap("2")` / `.padding("8px")`.
    ///
    /// ⚠️ Anything unreadable is **nothing at all** rather than a panic: these arrive from config
    /// and from plugins, so a typo costs its author a gap and not the host. Use
    /// [`from_str`](std::str::FromStr::from_str) when you want to be told.
    fn from(t: &str) -> Self {
        t.parse().unwrap_or(Token::Px(0.0))
    }
}

impl<S: Scale> From<&String> for Token<S> {
    fn from(t: &String) -> Self {
        Token::from(t.as_str())
    }
}

impl<S: Scale> Serialize for Token<S> {
    /// A step travels as its **name**, a theme measure as its name and a length as a number — the
    /// spellings [`Deserialize`] reads back.
    fn serialize<Z: serde::Serializer>(&self, s: Z) -> Result<Z::Ok, Z::Error> {
        match *self {
            // Pixels carry their unit where a bare number would read as a step.
            Token::Px(v) if S::PIXELS_NEED_UNIT => s.serialize_str(&format!("{v}px")),
            Token::Px(v) => s.serialize_f32(v),
            Token::Step(step) => s.serialize_str(step.name()),
            Token::Theme(name) => s.serialize_str(name),
        }
    }
}

impl<'de, S: Scale> Deserialize<'de> for Token<S> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Num(f32),
            Text(String),
        }
        match Repr::deserialize(d)? {
            // A number is pixels here — what a plugin's description sends. A THEME file is
            // stricter about the scales whose steps are numbers: see [`ThemeValue`].
            Repr::Num(v) => Ok(Token::Px(v)),
            // **One parser, not a second copy.**
            Repr::Text(t) => t
                .parse::<Token<S>>()
                .map_err(|e| D::Error::custom(e.to_string())),
        }
    }
}

impl<S> Default for Token<S> {
    fn default() -> Self {
        Token::Px(0.0)
    }
}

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

            fn px(self, $font: f32, theme: &super::Theme) -> f32 {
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
    /// **How wide each line step is, in pixels** — `[border_widths]` in a theme file. Pixels rather than a
    /// share of the font, so a hairline stays one crisp pixel at every size. CSS `border-width:
    /// thin | medium | thick`.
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
    /// **How wide each container step is, in pixels** — `[container]` in a theme file. Tailwind's
    /// container scale (`max-w-xl`): the widths of boxes wider than the spacing scale reaches, a
    /// panel or a sheet over the page.
    ContainerScale in container,
    /// **A step of container width** — a box wider than the spacing scale's last step (384 px).
    Container, ContainerToken,
    px = |_step, share, _font| share,
    at_base_font = false,
    // Tailwind's names and widths.
    {
        /// 256 px.
        xs3 ("3xs") / Xs3 = 256.0,
        /// 288 px.
        xs2 ("2xs") / Xs2 = 288.0,
        /// 320 px.
        xs / Xs = 320.0,
        /// 384 px.
        sm / Sm = 384.0,
        /// 448 px.
        md / Md = 448.0,
        /// 512 px.
        lg / Lg = 512.0,
        /// A panel over the page: the command palette at its smallest. 576 px.
        xl / Xl = 576.0,
        /// A sheet over the page: the command palette at its default size. 672 px.
        xl2 ("2xl") / Xl2 = 672.0,
        /// 768 px.
        xl3 ("3xl") / Xl3 = 768.0,
        /// 896 px.
        xl4 ("4xl") / Xl4 = 896.0,
        /// Most of a page: the command palette at its largest. 1024 px.
        xl5 ("5xl") / Xl5 = 1024.0,
        /// 1152 px.
        xl6 ("6xl") / Xl6 = 1152.0,
        /// 1280 px.
        xl7 ("7xl") / Xl7 = 1280.0,
    }
}

macro_rules! declare_size {
    ($( $name:literal $Variant:ident $px:literal, )*) => {
        /// **A step of size** — what a widget names instead of a width or a height, as in Tailwind:
        /// a step of the spacing scale up to 384 px (`Size::S6` is `"6"`, 24 px: an icon), and a
        /// [`Container`] step beyond it (`Size::Container(Container::Xl)` is `"xl"`, 576 px: a
        /// panel over the page). A theme retunes them through `[spacing]` and `[container]`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Size {
            /// A step of the spacing scale.
            Space(super::Spacing),
            /// A container width.
            Container(Container),
        }

        // The consts are the steps' names, spelt as the spacing steps' variants are (`Size::S2_5`,
        // `Size::Px`), so one step reads the same as a space and as a size.
        #[allow(non_upper_case_globals)]
        impl Size {
            $( #[doc = concat!("`\"", $name, "\"` — the spacing step.")]
            pub const $Variant: Size = Size::Space(super::Spacing::$Variant); )*
        }

        impl Scale for Size {
            const NAMES: &'static [(&'static str, Self)] = &[
                $( ($name, Size::Space(super::Spacing::$Variant)), )*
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

            fn px(self, font_px: f32, theme: &super::Theme) -> f32 {
                match self {
                    Size::Space(step) => step.px(font_px, theme),
                    Size::Container(step) => step.px(font_px, theme),
                }
            }
        }
    };
}
super::spacing::tailwind_steps!(declare_size);

/// A size: a step (of the spacing scale or a container width), a theme measure or pixels.
pub type SizeToken = Token<Size>;
