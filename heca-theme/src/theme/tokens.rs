//! **The theme's tokens** — every measure a widget names instead of a number: a space, a corner
//! radius, a text size, a border width, a size. One value type ([`Token`]) for all of them, so one
//! parser, one written form and one way to become pixels; each scale says only what its steps are.

use serde::{Deserialize, Serialize};

/// **A scale of named steps** — what a [`Token`] can name besides pixels and a theme measure.
pub trait Scale: Copy + PartialEq + std::fmt::Debug + 'static {
    /// Each step's name, as a theme file and a description write it.
    const NAMES: &'static [(&'static str, Self)];

    /// **Whether a step is a share of the UI font** (CSS rem) rather than of the font of the widget
    /// it is used in (em). Text, space and size steps are: a label in a small widget is as big as
    /// every other label and its gap is every gap. [`Token::resolve_in`] reads the theme's
    /// [`root_font`](super::Theme::root_font) for them, so the font a caller passes does not
    /// change them.
    const AT_BASE_FONT: bool = false;

    /// **Whether pixels must carry their unit** (`"4px"`) — true for the scales whose step names
    /// are numbers (Tailwind's spacing and sizes), where `"4"` is a step. A bare number, in a theme
    /// file or a string, would be a guess between the two, so it is an error that says how to write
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
    /// **A share of the element's OWN font** — CSS `em`: `Em(0.5)` is half the font the widget
    /// is drawn at, so a caption-size row gets less than a normal one by itself, with no table per
    /// size. Written `"0.5em"`.
    Em(f32),
    /// **A share of one character's width at the element's own font** — CSS `ch`: `Ch(1.0)` is
    /// one monospace advance ([`MONO_ADVANCE_RATIO`](crate::font::MONO_ADVANCE_RATIO) of the font).
    /// Written `"1ch"`.
    Ch(f32),
    /// **A share of one line's height at the element's own font** — CSS `lh`: `Lh(1.0)` is one
    /// line of text ([`MONO_LINE_RATIO`](crate::font::MONO_LINE_RATIO) of the font). Written
    /// `"1lh"`.
    Lh(f32),
    /// **Two lengths added or taken apart, or a length taken a number of times** — CSS
    /// `calc(..)`, in one of three shapes: `"calc(2 + 1ch)"` (a step and a share of the font
    /// together, which no single unit says), `"calc(9 * 1em)"` and `"calc(9 * (0.8em + 2))"`
    /// (nine of a pitch). Never a general expression: see [`Calc`].
    Calc(Calc<S>),
    /// A step of the theme's scale, resolved against the font at layout.
    Step(S),
    /// **One of the theme's measures, by name** (`"widgets.panel.padding"`), looked up at every
    /// layout — so a widget that takes its measure from the theme follows a theme reload. Made with
    /// [`Token::theme`] and [`measure!`](crate::measure).
    Theme(MeasureName),
}

/// **What a [`Token::Calc`] holds** — CSS `calc()`, kept to the three shapes a measure needs:
///
/// - `calc(a + b)` / `calc(a - b)` — two lengths;
/// - `calc(n * a)` — a length taken `n` times;
/// - `calc(n * (a + b))` / `calc(n * (a - b))` — a sum taken `n` times (nine dots and their gaps).
///
/// `n` is a plain number and comes first; `a` and `b` are plain lengths or theme measures. A calc
/// holds no other calc, and nothing else nests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calc<S> {
    /// How many times the length is taken — the `n` of `calc(n * …)`; `1.0` for a plain sum.
    pub times: f32,
    /// The first length.
    pub left: Term<S>,
    /// `true` for `left - right`, `false` for `left + right`.
    pub minus: bool,
    /// The second length of a sum; `None` for `calc(n * a)`.
    pub right: Option<Term<S>>,
}

/// **One length inside a `calc()`** — a plain unit or a theme measure by name (CSS `var()`); a
/// calc holds no other calc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Term<S> {
    /// Logical pixels.
    Px(f32),
    /// A share of the element's own font.
    Em(f32),
    /// A share of one character's width at the element's own font.
    Ch(f32),
    /// A share of one line's height at the element's own font.
    Lh(f32),
    /// A step of the theme's scale.
    Step(S),
    /// One of the theme's measures, by name.
    Theme(MeasureName),
}

impl<S: Scale> Term<S> {
    /// The term as the token it stands for, so it is resolved, read and written the token's way.
    fn token(self) -> Token<S> {
        match self {
            Term::Px(v) => Token::Px(v),
            Term::Em(v) => Token::Em(v),
            Term::Ch(v) => Token::Ch(v),
            Term::Lh(v) => Token::Lh(v),
            Term::Step(step) => Token::Step(step),
            Term::Theme(name) => Token::Theme(name),
        }
    }

    /// **The term as a theme file writes it**, with its unit — the one spelling of a length, read
    /// back by the token's parser.
    fn written(self) -> String {
        match self {
            Term::Px(v) => format!("{v}px"),
            Term::Em(v) => format!("{v}em"),
            Term::Ch(v) => format!("{v}ch"),
            Term::Lh(v) => format!("{v}lh"),
            Term::Step(step) => step.name().to_string(),
            Term::Theme(name) => name.as_str().to_string(),
        }
    }

    /// **The same term on another scale** — a step mapped by `step`, every other unit as it is.
    pub fn map_step<T>(self, step: impl Fn(S) -> T) -> Term<T> {
        match self {
            Term::Px(v) => Term::Px(v),
            Term::Em(v) => Term::Em(v),
            Term::Ch(v) => Term::Ch(v),
            Term::Lh(v) => Term::Lh(v),
            Term::Step(s) => Term::Step(step(s)),
            Term::Theme(name) => Term::Theme(name),
        }
    }

    /// The token as a term, when it is one of the plain units.
    fn of(token: Token<S>) -> Option<Self> {
        match token {
            Token::Px(v) => Some(Term::Px(v)),
            Token::Em(v) => Some(Term::Em(v)),
            Token::Ch(v) => Some(Term::Ch(v)),
            Token::Lh(v) => Some(Term::Lh(v)),
            Token::Step(step) => Some(Term::Step(step)),
            Token::Theme(name) => Some(Term::Theme(name)),
            Token::Calc(_) => None,
        }
    }
}

impl<S: Scale> Calc<S> {
    /// `left + right` — what `"calc(left + right)"` reads as.
    pub const fn add(left: Term<S>, right: Term<S>) -> Self {
        Self {
            times: 1.0,
            left,
            minus: false,
            right: Some(right),
        }
    }

    /// One length, to be taken a number of times with [`times`](Self::times) — `calc(n * a)`.
    pub const fn of(length: Term<S>) -> Self {
        Self {
            times: 1.0,
            left: length,
            minus: false,
            right: None,
        }
    }

    /// **This length taken `n` times** — `calc(n * (a + b))` from `calc(a + b)`.
    ///
    /// ```ignore
    /// Calc::add(Term::Em(0.8), Term::Step(Spacing::S2)).times(9.0) // "calc(9 * (0.8em + 2))"
    /// ```
    pub const fn times(self, n: f32) -> Self {
        Self { times: n, ..self }
    }

    /// **The same calc on another scale** — each step mapped by `step`.
    pub fn map_step<T>(self, step: impl Fn(S) -> T) -> Calc<T> {
        Calc {
            times: self.times,
            left: self.left.map_step(&step),
            minus: self.minus,
            right: self.right.map(|right| right.map_step(&step)),
        }
    }

    /// `left ± right`, then taken `times` times — the one place the shapes meet.
    fn join(&self, left: f32, right: Option<f32>) -> f32 {
        let sum = match (right, self.minus) {
            (None, _) => left,
            (Some(right), false) => left + right,
            (Some(right), true) => left - right,
        };
        sum * self.times
    }
}

/// **The name of one of the theme's measures, known to exist** — what a theme measure holds. Made
/// in Rust only by [`measure!`](crate::measure), which names the field so a misspelt one does not
/// compile, and by the one token parser, which keeps a name only when the theme has that measure.
/// It travels and is compared as its text, the name a theme file and a description write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeasureName(&'static str);

impl MeasureName {
    /// What [`measure!`](crate::measure) expands to, after the compiler has checked the field.
    /// Not for calling by hand — THE SYNTAX check refuses it anywhere else.
    #[doc(hidden)]
    pub const fn __checked_by_measure_macro(name: &'static str) -> Self {
        Self(name)
    }

    /// **A small control's corner** — a share of the theme's `border_radius`, so it follows the
    /// theme's corners. Not a field of the theme, so [`measure!`](crate::measure) cannot name it.
    pub const CONTROL_RADIUS: Self = Self("control_radius");

    /// **The round corner** — the theme's surfaces' corner times its `round_radius_share`. Not a
    /// field of the theme, so [`measure!`](crate::measure) cannot name it.
    pub const ROUND_RADIUS: Self = Self("round_radius");

    /// The name, as a theme file writes it (`"widgets.panel.padding"`).
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// **The pixels this measure is at `font_px` in `theme`** — the one place a measure's name
    /// becomes pixels.
    ///
    /// A name always answers: `measure!` checked the field when it was written, the parser kept
    /// only names the theme has, and the test `every_number_answers_to_its_own_name` proves every
    /// measure answers to its name. If a change to the theme ever broke that link, it is reported
    /// as a defect — never a silent nothing — and the measure is nothing.
    pub fn px_in(self, font_px: f32, theme: &super::Theme) -> f32 {
        theme
            .px_named(self.0, font_px)
            .unwrap_or_else(|| self.no_value())
    }

    /// **This measure at each size variant** — see [`px_in`](Self::px_in); a measure written per
    /// size gives each size its own.
    pub fn px_by_size(self, font_px: f32, theme: &super::Theme) -> super::BySize<f32> {
        theme
            .px_named_by_size(self.0, font_px)
            .unwrap_or_else(|| super::BySize::all(self.no_value()))
    }

    /// A name that answers nothing: said out loud, and the measure is nothing.
    fn no_value(self) -> f32 {
        eprintln!(
            "[heca] theme: the measure {:?} has no value — a defect in the theme's names",
            self.0
        );
        0.0
    }
}

impl<S> Token<S> {
    /// **A widget measure of the theme's** — written with [`measure!`](crate::measure), which names
    /// the field: `Token::theme(measure!(widgets.panel.padding))`. Read at every layout, so a
    /// reloaded theme re-measures it. It is written and read back by its name, so a description or
    /// a theme file can say it too.
    pub const fn theme(name: MeasureName) -> Self {
        Token::Theme(name)
    }
}

/// **A measure of the theme's, named by its field** — `measure!(widgets.toggle.track_width)`,
/// `measure!(input.suggestions_width)`. The compiler checks the field exists **and is a measure**,
/// so a misspelt name, or a field that is a time, does not build; what it gives is the field's
/// name, the one a theme file writes, for [`Token::theme`] and every `Length::theme`.
///
/// ```
/// use heca_theme::{measure, SizeToken, Token};
/// let width: SizeToken = Token::theme(measure!(widgets.toggle.track_width));
/// # let _ = width;
/// ```
///
/// A misspelt field does not build:
///
/// ```compile_fail
/// let _ = heca_theme::measure!(widgets.toggle.track_widht);
/// ```
///
/// Nor does a field that is a time, not a measure:
///
/// ```compile_fail
/// let _ = heca_theme::measure!(widgets.button.hover_duration);
/// ```
#[macro_export]
macro_rules! measure {
    ($first:ident $(. $rest:ident)*) => {{
        // The field, named once: a misspelt one, or one that is not a measure (a time), is a
        // compile error here.
        const _: fn(&$crate::Theme) = |theme| {
            let _: &dyn $crate::theme::Measure = &theme.$first $(.$rest)*;
        };
        $crate::MeasureName::__checked_by_measure_macro(
            concat!(stringify!($first) $(, ".", stringify!($rest))*)
        )
    }};
}

impl<S: Scale> Token<S> {
    /// **The one place a measure becomes pixels**, given the font it is used at and the theme.
    ///
    /// A pixel count is already what it says and is passed through untouched; a theme measure is
    /// read by its name ([`MeasureName::px_in`]). A step of a scale that is a share of the UI font
    /// ([`Scale::AT_BASE_FONT`]) is read at the theme's root font, whatever `font_px` says.
    pub fn resolve_in(self, font_px: f32, theme: &super::Theme) -> f32 {
        // An `em` is a share of the element's own font — what it is resolved at — whatever the
        // scale's steps are resolved against.
        let own_font = font_px;
        let font_px = if S::AT_BASE_FONT {
            theme.root_font()
        } else {
            font_px
        };
        match self {
            Token::Px(v) => v,
            Token::Em(share) => share * own_font,
            Token::Ch(share) => share * crate::font::MONO_ADVANCE_RATIO * own_font,
            Token::Lh(share) => share * crate::font::MONO_LINE_RATIO * own_font,
            Token::Calc(calc) => calc.join(
                calc.left.token().resolve_in(own_font, theme),
                calc.right
                    .map(|right| right.token().resolve_in(own_font, theme)),
            ),
            Token::Step(step) => step.px(font_px, theme),
            // The measure's own value decides which font it reads: a step there swaps to the UI
            // font itself, an `em` keeps the element's.
            Token::Theme(name) => name.px_in(own_font, theme),
        }
    }

    /// **The pixels at each size variant** — what [`resolve_in`](Self::resolve_in) gives, except
    /// that a theme measure written per size ([`BySize`](super::BySize)) gives each size its own. A
    /// widget picks the one for the size it is laid out at, as it reads an `em` at its own font.
    pub fn resolve_by_size(self, font_px: f32, theme: &super::Theme) -> super::BySize<f32> {
        match self {
            Token::Theme(name) => name.px_by_size(font_px, theme),
            // Each size adds its own terms.
            Token::Calc(calc) => {
                let left = calc.left.token().resolve_by_size(font_px, theme);
                let right = calc
                    .right
                    .map(|right| right.token().resolve_by_size(font_px, theme));
                let at = |pick: fn(&super::BySize<f32>) -> f32| {
                    calc.join(pick(&left), right.as_ref().map(pick))
                };
                super::BySize::each(
                    at(|s| s.caption),
                    at(|s| s.small),
                    at(|s| s.normal),
                    at(|s| s.large),
                    at(|s| s.header),
                )
            }
            token => super::BySize::all(token.resolve_in(font_px, theme)),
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
        // One of the theme's measures by name — what `Token::theme` writes, read back.
        if let Some(name) =
            super::WidgetMetrics::measure_name(t).or_else(|| super::Theme::own_measure_name(t))
        {
            return Ok(Token::Theme(MeasureName(name)));
        }
        // Two lengths together: `"calc(2 + 1ch)"`.
        if let Some(inner) = t.strip_prefix("calc(").and_then(|t| t.strip_suffix(')')) {
            return Calc::parse(inner)
                .map(Token::Calc)
                .ok_or_else(TokenParseError::of::<S>);
        }
        // A share of one line's height: `"1lh"`.
        if let Some(share) = t.strip_suffix("lh") {
            return share
                .trim_end()
                .parse::<f32>()
                .map(Token::Lh)
                .map_err(|_| TokenParseError::of::<S>());
        }
        // A share of one character's width: `"1ch"`.
        if let Some(share) = t.strip_suffix("ch") {
            return share
                .trim_end()
                .parse::<f32>()
                .map(Token::Ch)
                .map_err(|_| TokenParseError::of::<S>());
        }
        // A share of the element's own font: `"0.5em"`.
        if let Some(share) = t.strip_suffix("em") {
            return share
                .trim_end()
                .parse::<f32>()
                .map(Token::Em)
                .map_err(|_| TokenParseError::of::<S>());
        }
        // Pixels: `"8px"`. A bare number is pixels too, except on a scale whose step names are
        // numbers (spacing, sizes), where it would be a guess between a step and pixels.
        let (t, unit) = t
            .strip_suffix("px")
            .map_or((t, false), |t| (t.trim_end(), true));
        if S::PIXELS_NEED_UNIT && !unit {
            return Err(TokenParseError::of::<S>());
        }
        t.parse::<f32>()
            .map(Token::Px)
            .map_err(|_| TokenParseError::of::<S>())
    }
}

impl<S: Scale> Calc<S> {
    /// What is inside `calc( … )`: `"a ± b"`, `"n * a"` or `"n * (a ± b)"` — see [`Calc`].
    fn parse(inner: &str) -> Option<Self> {
        let Some((n, length)) = inner.split_once(" * ") else {
            return Self::sum(inner);
        };
        let n = n.trim().parse::<f32>().ok()?;
        let length = length.trim();
        let calc = match length.strip_prefix('(').and_then(|l| l.strip_suffix(')')) {
            Some(sum) => Self::sum(sum)?,
            None => Self::of(Self::term(length)?),
        };
        Some(calc.times(n))
    }

    /// One plain length or theme measure inside a calc.
    fn term(t: &str) -> Option<Term<S>> {
        t.parse::<Token<S>>().ok().and_then(Term::of)
    }

    /// `"a + b"` / `"a - b"` — two plain lengths around one sign, spaces round it as CSS wants
    /// (so `-` is never read as a negative number's sign).
    fn sum(inner: &str) -> Option<Self> {
        let (left, minus, right) = match inner.split_once(" + ") {
            Some((left, right)) => (left, false, right),
            None => {
                let (left, right) = inner.split_once(" - ")?;
                (left, true, right)
            }
        };
        Some(Self {
            times: 1.0,
            left: Self::term(left)?,
            minus,
            right: Some(Self::term(right)?),
        })
    }

    /// The CSS spelling — `"calc(a + b)"`, `"calc(n * a)"` or `"calc(n * (a + b))"` — what
    /// [`parse`](Self::parse) reads back.
    fn written(&self) -> String {
        let sign = if self.minus { "-" } else { "+" };
        let length = match self.right {
            Some(right) => format!("{} {sign} {}", self.left.written(), right.written()),
            None => self.left.written(),
        };
        match (self.times == 1.0, self.right.is_some()) {
            (true, true) => format!("calc({length})"),
            (_, false) => format!("calc({} * {length})", self.times),
            (false, true) => format!("calc({} * ({length}))", self.times),
        }
    }
}

/// What a [`Token`]'s `from_str` returns when a string is neither a step, a theme measure nor a
/// length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenParseError {
    names: Vec<&'static str>,
    pixels_need_unit: bool,
}

impl TokenParseError {
    /// The error for scale `S`: its step names, and whether its pixels must carry their unit.
    fn of<S: Scale>() -> Self {
        Self {
            names: S::NAMES.iter().map(|(name, _)| *name).collect(),
            pixels_need_unit: S::PIXELS_NEED_UNIT,
        }
    }
}

impl std::fmt::Display for TokenParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let pixels = if self.pixels_need_unit {
            "pixels with their unit (\"8px\")"
        } else {
            "a number or pixels (\"8px\")"
        };
        write!(
            f,
            "expected {pixels}, a step ({}) or a widget measure (\"widgets.panel.padding\")",
            self.names.join("/")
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

impl ThemeValue for usize {
    /// A count — how many of something a widget draws.
    fn from_theme<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        usize::deserialize(d)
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
    /// UI fonts written with their unit (`"0.5rem"`), or `None` for anything else.
    pub(super) fn rem(&self) -> Option<f32> {
        match self {
            Written::Num(_) => None,
            Written::Text(t) => t.trim().strip_suffix("rem")?.trim().parse().ok(),
        }
    }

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
    /// `.gap("2")` / `.padding("8px")` — a spelling written in code.
    ///
    /// ⚠️ **A spelling that is no step, no theme measure and no length is a defect, said loudly**:
    /// it stops a debug build and every test, naming it and the steps there are, and a release
    /// build says so on standard error and takes nothing for it. Never a silent zero. Config and
    /// plugins do not come through here: they are read with [`Deserialize`], which reports the key.
    fn from(t: &str) -> Self {
        t.parse().unwrap_or_else(|told: TokenParseError| {
            heca_defect::defect(format_args!(
                "`{t}` is no step, theme measure or length ({told}); it is ignored"
            ));
            Token::Px(0.0)
        })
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
            // Pixels carry their unit only where a bare number would read as a step.
            Token::Px(v) if !S::PIXELS_NEED_UNIT => s.serialize_f32(v),
            Token::Calc(calc) => s.serialize_str(&calc.written()),
            // Every other length is written the one way a term is.
            Token::Px(v) => s.serialize_str(&Term::<S>::Px(v).written()),
            Token::Em(v) => s.serialize_str(&Term::<S>::Em(v).written()),
            Token::Ch(v) => s.serialize_str(&Term::<S>::Ch(v).written()),
            Token::Lh(v) => s.serialize_str(&Term::<S>::Lh(v).written()),
            Token::Step(step) => s.serialize_str(&Term::Step(step).written()),
            Token::Theme(name) => s.serialize_str(&Term::<S>::Theme(name).written()),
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

impl RadiusToken {
    /// **A small control's corner** — the theme's controls' corner, a share of its surfaces' corner
    /// (`"control_radius"`). What a button, an input or a list option declares.
    pub const CONTROL: Self = Token::Theme(MeasureName::CONTROL_RADIUS);

    /// **The round corner** — the surfaces' corner times the theme's `round_radius_share`
    /// (`"round_radius"`, twice by default), held to half the widget's box: a capsule on a rounded
    /// theme, square on a square one. What a toggle, a badge and a badge button declare.
    /// [`Radius::Full`](super::Radius::Full) is the true pill, whatever the theme.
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
            Space(super::Spacing),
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
            /// The font a size is resolved at is the UI font: a spacing step is a share of it; a
            /// container width is fixed pixels and reads no font.
            const AT_BASE_FONT: bool = true;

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
