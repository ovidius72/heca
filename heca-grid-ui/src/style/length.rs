//! Shared native and serialized size vocabulary.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A size along one axis.
///
/// **Name a step.** `.width(Size::S6)` (`"6"`, 24 px) or `.width(Size::Container(Container::Xl))`
/// (`"xl"`, 576 px) is a size a theme retunes; a number of pixels is a size nobody can.
///
/// Serializes to the spelling an author would reach for rather than to its enum shape:
/// [`Auto`](Self::Auto) is `"auto"`, [`Px`](Self::Px) is a bare number, [`Step`](Self::Step) its
/// name (`"6"`, `"xl"`), [`Percent`](Self::Percent) a percentage string (`"50%"`) and
/// [`Em`](Self::Em) a font-relative string (`"22em"`). So a declarative description writes
/// `"width": 240` or `"width": "50%"`, not `{"px": 240}`. Round-trips, which the layout merge
/// relies on.
///
/// **In a string, a bare number is a step and pixels carry their unit** — the rule every measure
/// follows: `"6"` is step 6, `"200px"` is 200 pixels, and `"200"` is an error naming the steps
/// (there is no step 200). A number that is not a string (`.width(200)`, `"width": 200`) is pixels.
///
/// **Set neither a width nor a height and the widget fills its parent across the cross axis**,
/// exactly as CSS `align-items: stretch` does — so `.width(Length::FULL)` on a child that
/// already fills says nothing, and is better left off.
///
/// ```
/// use heca_grid_ui::builders::LayoutExt;
/// use heca_grid_ui::widgets::Flex;
/// let panel = Flex::column().min_width("22em");
/// ```
/// A described tree uses the identical `"min_width": "22em"` property. The SDK spelling is
/// `VStack::new().min_width("22em")` with `heca_view::build::{Style, VStack}` imported.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Length {
    /// Sized by content / flex rules.
    #[default]
    Auto,
    /// Fixed logical pixels.
    Px(f32),
    /// **A step of size** — of the spacing scale up to 384 px, a container width beyond it — read
    /// from the theme at every layout, so a retuned theme reaches it.
    Step(crate::style::Size),
    /// Multiples of the widget's resolved font size, including its size variant.
    /// Resolved afresh during layout, so a font or zoom change also changes the size.
    Em(f32),
    /// **Shares of one character's width** at the widget's resolved font — CSS `ch`, written
    /// `"1ch"`.
    Ch(f32),
    /// **Shares of one line's height** at the widget's resolved font — CSS `lh`, written `"1lh"`:
    /// what a control one line tall says as its least height.
    Lh(f32),
    /// **Two lengths together** — CSS `calc(a + b)`, written `"calc(2 + 1ch)"`.
    Calc(heca_theme::Calc<crate::style::Size>),
    /// **A fraction of the parent, `0.0..=1.0` — NOT a 0–100 percentage.** Half the parent is
    /// `Percent(0.5)`; `Percent(50.0)` is fifty times it, and nothing warns you.
    ///
    /// The fraction is taffy's own convention, which this sits on, and the wire spelling is the
    /// human one: [`Percent(0.5)`](Self::Percent) serializes to `"50%"` and parses back from it.
    /// That is the mismatch the name has to survive, which is why it is spelled out rather than
    /// abbreviated — an author who reads `Percent` asks what the number means, and this answers.
    Percent(f32),
    /// **One of the theme's measures, by name** (`"widgets.toast.width"`) — a step or a number,
    /// resolved at every layout, so it follows a theme reload. Made with [`Length::theme`]. CSS `var(--toast-width)`.
    Theme(heca_theme::MeasureName),
}

impl crate::prop::PropName for Length {
    // CSS lengths are an open string value rather than a finite list of enum names.
    const VARIANT_NAMES: &'static [&'static str] = &[];
    fn from_prop_name(name: &str) -> Option<Self> {
        name.parse().ok()
    }
}

impl From<f32> for Length {
    /// A bare number is pixels, the way `width(12.0)` already reads — so every existing
    /// `margin_left(8.0)` keeps its meaning now that a margin may also be a percentage.
    fn from(v: f32) -> Self {
        Length::Px(v)
    }
}

impl From<f64> for Length {
    /// `.width(200.0)` — Rust reads a bare decimal as `f64`, so without this the obvious spelling
    /// does not compile and an author has to write `200.0f32` to say two hundred pixels.
    fn from(v: f64) -> Self {
        Length::Px(v as f32)
    }
}

impl From<i32> for Length {
    /// `.width(200)` — a bare integer is `i32`, and pixels are what a whole number means.
    fn from(v: i32) -> Self {
        Length::Px(v as f32)
    }
}

impl From<u32> for Length {
    fn from(v: u32) -> Self {
        Length::Px(v as f32)
    }
}

impl std::str::FromStr for Length {
    type Err = LengthParseError;

    /// **The one parser.** `"auto"`, `"50%"` and `"22em"` are a length's own; everything else — a
    /// step (`"6"`, `"xl"`), pixels with their unit (`"200px"`), a theme measure
    /// (`"widgets.toast.width"`) — is read by the parser every measure shares, so a size and a space
    /// can never come to disagree about what `"6"` means. [`Deserialize`] calls this, so the wire
    /// and native code cannot either.
    fn from_str(t: &str) -> Result<Self, Self::Err> {
        let t = t.trim();
        if t.eq_ignore_ascii_case("auto") {
            return Ok(Length::Auto);
        }
        if let Some(pct) = t.strip_suffix('%') {
            return pct
                .trim()
                .parse::<f32>()
                .map(|v| Length::Percent(v / 100.0))
                .map_err(|_| LengthParseError::Percent);
        }
        if let Some(em) = t.strip_suffix("em") {
            return em
                .trim()
                .parse::<f32>()
                .map(Length::Em)
                .map_err(|_| LengthParseError::Em);
        }
        t.parse::<crate::style::SizeToken>()
            .map(Length::from)
            .map_err(LengthParseError::Measure)
    }
}

/// **Why a string is not a size** — and how to write one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LengthParseError {
    /// It ends in `%` but no number comes before it.
    Percent,
    /// It ends in `em` but no number comes before it.
    Em,
    /// It is no step, no theme measure and no pixels with their unit — `"200"` among them.
    Measure(crate::style::SpaceParseError),
}

impl std::fmt::Display for LengthParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Percent => f.write_str("a percentage is a number before `%`, as \"50%\""),
            Self::Em => f.write_str("a font share is a number before `em`, as \"22em\""),
            Self::Measure(told) => write!(
                f,
                "a size is \"auto\", a percentage (\"50%\"), a font share (\"22em\"), or {told}"
            ),
        }
    }
}

impl std::error::Error for LengthParseError {}

/// **A step of size as a length** — `.width(Size::S6)`.
impl From<crate::style::Size> for Length {
    fn from(step: crate::style::Size) -> Self {
        Length::Step(step)
    }
}

/// **A size measure as a length** — a step, a theme measure or pixels, each as itself.
impl From<crate::style::SizeToken> for Length {
    fn from(size: crate::style::SizeToken) -> Self {
        match size {
            crate::style::Token::Step(step) => Length::Step(step),
            crate::style::Token::Theme(name) => Length::Theme(name),
            crate::style::Token::Px(px) => Length::Px(px),
            crate::style::Token::Em(share) => Length::Em(share),
            crate::style::Token::Ch(share) => Length::Ch(share),
            crate::style::Token::Lh(share) => Length::Lh(share),
            crate::style::Token::Calc(calc) => Length::Calc(calc),
        }
    }
}

/// **A space as a length** — a step of the spacing scale is the same step of size, a theme measure
/// is read by name at every layout; pixels as pixels. What lets a box be as wide as a gap.
impl From<crate::style::Space> for Length {
    fn from(space: crate::style::Space) -> Self {
        match space {
            crate::style::Space::Step(step) => Length::Step(crate::style::Size::Space(step)),
            crate::style::Space::Theme(name) => Length::Theme(name),
            crate::style::Space::Px(px) => Length::Px(px),
            crate::style::Space::Em(share) => Length::Em(share),
            crate::style::Space::Ch(share) => Length::Ch(share),
            crate::style::Space::Lh(share) => Length::Lh(share),
            // Each spacing step is the same step of size.
            crate::style::Space::Calc(calc) => {
                Length::Calc(calc.map_step(crate::style::Size::Space))
            }
        }
    }
}

impl From<&str> for Length {
    /// `.width("6")` / `.width("200px")` / `.width("50%")` / `.min_width("22em")` / `.width("auto")`.
    ///
    /// ⚠️ **A spelling that is no size is a defect, said loudly** — the rule every measure written in
    /// code follows: it stops a debug build and every test, naming it and the steps there are, and a
    /// release build says so on standard error and takes [`Auto`](Length::Auto) for it. Never
    /// silent. Config and descriptions do not come through here: they are read with
    /// [`Deserialize`], which reports the key.
    fn from(t: &str) -> Self {
        t.parse().unwrap_or_else(|told: LengthParseError| {
            crate::defect(format_args!("`{t}` is no size: {told}"));
            Length::Auto
        })
    }
}

impl From<&String> for Length {
    fn from(t: &String) -> Self {
        Length::from(t.as_str())
    }
}

impl Serialize for Length {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match *self {
            Length::Auto => s.serialize_str("auto"),
            Length::Px(v) => s.serialize_f32(v),
            Length::Step(step) => s.serialize_str(heca_theme::Scale::name(step)),
            // A unit of the font is written the one way a theme token is.
            Length::Em(v) => crate::style::SizeToken::Em(v).serialize(s),
            Length::Ch(v) => crate::style::SizeToken::Ch(v).serialize(s),
            Length::Lh(v) => crate::style::SizeToken::Lh(v).serialize(s),
            Length::Calc(calc) => crate::style::SizeToken::Calc(calc).serialize(s),
            Length::Percent(v) => s.serialize_str(&format!("{}%", v * 100.0)),
            Length::Theme(name) => s.serialize_str(name.as_str()),
        }
    }
}

impl<'de> Deserialize<'de> for Length {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Num(f32),
            Text(String),
        }
        match Repr::deserialize(d)? {
            Repr::Num(v) => Ok(Length::Px(v)),
            // **One parser, not a second copy.** This used to spell the rules out again here, so
            // the wire and native code could drift about what `"50%"` meant with nothing failing.
            Repr::Text(t) => t
                .parse::<Length>()
                .map_err(|e| D::Error::custom(e.to_string())),
        }
    }
}

impl Length {
    /// Nothing — CSS `0`: a minimum that lets a box give up all its room, as in
    /// `.min_height(Length::ZERO)`.
    pub const ZERO: Length = Length::Px(0.0);
    /// One line of text at the widget's resolved font, equivalent to `"1lh"`.
    pub const LINE: Length = Length::Lh(1.0);
    /// The whole parent — `"100%"`, said without a number to mistype.
    pub const FULL: Length = Length::Percent(1.0);
    /// Half the parent.
    pub const HALF: Length = Length::Percent(0.5);
    /// A third of the parent.
    pub const THIRD: Length = Length::Percent(1.0 / 3.0);
    /// A quarter of the parent.
    pub const QUARTER: Length = Length::Percent(0.25);

    /// **`part` of `whole`, as a share of the parent** — a CSS `<percentage>` worked out from two
    /// measures (`calc(part / whole * 100%)`), Flutter's `FractionallySizedBox` factor. A column of
    /// the model's width in a strip of the workspace's width:
    ///
    /// ```ignore
    /// column.width(Length::percent_of(col.width, extent))
    /// ```
    ///
    /// Nothing of a `whole` that is not a size (zero, or not finite) is nothing: `Percent(0.0)`.
    pub fn percent_of(part: f64, whole: f64) -> Length {
        let share = part / whole;
        Length::Percent(if share.is_finite() { share as f32 } else { 0.0 })
    }

    /// **This length in pixels**, at the widget's font `font_px`, a percentage taken of `whole` —
    /// `None` for `Auto`, which has no size of its own. The one place a length becomes pixels
    /// outside the layout engine.
    pub fn resolve(self, font_px: f32, whole: f32) -> Option<f32> {
        match self {
            Length::Auto => None,
            Length::Px(v) => Some(v),
            Length::Step(step) => Some(step_px(step, font_px)),
            Length::Em(v) => Some(v * font_px),
            Length::Ch(share) => Some(token_px(crate::style::SizeToken::Ch(share), font_px)),
            Length::Lh(share) => Some(token_px(crate::style::SizeToken::Lh(share), font_px)),
            Length::Calc(calc) => Some(token_px(crate::style::SizeToken::Calc(calc), font_px)),
            Length::Percent(fraction) => Some(fraction * whole),
            Length::Theme(name) => Some(theme_px(name, font_px)),
        }
    }

    /// **This length as the taffy value the field it goes into takes** — a size, a min/max bound or
    /// an edge offset: each admits pixels, a percentage and `auto`, so one conversion serves them
    /// all.
    pub(super) fn to_taffy<T>(self, font_px: f32, size: crate::style::WidgetSize) -> T
    where
        T: taffy::style_helpers::FromLength
            + taffy::style_helpers::FromPercent
            + taffy::style_helpers::TaffyAuto,
    {
        use taffy::prelude::*;
        match self {
            Length::Auto => auto(),
            Length::Px(v) => length(v),
            Length::Step(step) => length(step_px(step, font_px)),
            Length::Em(v) => length(v * font_px),
            Length::Ch(share) => length(token_px(crate::style::SizeToken::Ch(share), font_px)),
            Length::Lh(share) => length(token_px(crate::style::SizeToken::Lh(share), font_px)),
            // A calc naming a measure written per size adds the widget's own size's.
            Length::Calc(calc) => {
                let (_, theme) = crate::layout::laid_out();
                let each = crate::style::SizeToken::Calc(calc).resolve_by_size(font_px, &theme);
                length(size.pick(&each))
            }
            Length::Percent(p) => percent(p),
            // A measure written per size is the one for the size the widget is laid out at.
            Length::Theme(name) => length(size.pick(&theme_px_by_size(name, font_px))),
        }
    }
}

/// **A step of size in pixels at `font_px`**, in the theme the window is laid out with.
fn step_px(step: crate::style::Size, font_px: f32) -> f32 {
    let (_, theme) = crate::layout::laid_out();
    heca_theme::Scale::px(step, font_px, &theme)
}

/// **A theme measure in pixels at `font_px`**, in the theme the window is laid out with.
fn theme_px(name: heca_theme::MeasureName, font_px: f32) -> f32 {
    let (_, theme) = crate::layout::laid_out();
    name.px_in(font_px, &theme)
}

/// **A `ch` or a `calc()` in pixels at `font_px`** — read the size token's way, so a length and a
/// measure written alike are the same pixels.
fn token_px(token: crate::style::SizeToken, font_px: f32) -> f32 {
    let (_, theme) = crate::layout::laid_out();
    token.resolve_in(font_px, &theme)
}

/// **A theme measure at each size variant, in pixels at `font_px`**, in the theme the window is
/// laid out with.
fn theme_px_by_size(name: heca_theme::MeasureName, font_px: f32) -> heca_theme::BySize<f32> {
    let (_, theme) = crate::layout::laid_out();
    name.px_by_size(font_px, &theme)
}

/// **A rect a node is placed at inside its parent**, taking it out of the flow — CSS
/// `position: absolute` plus insets, which is what "put this box *there*" means in a layout
/// engine.
///
/// Set through [`LayoutExt::at_rect`](crate::builders::LayoutExt::at_rect); see that method for
/// what it is for and why a margin cannot do the job.
///
/// All four are [`Length`]s, so a caller may mix units: a chip at a fixed `Px` size over a
/// proportional `Percent` position is as valid as a fully fractional rect. **A percentage resolves
/// against the parent on its own axis** — `left`/`width` against the parent's width, `top`/`height`
/// against its height — which is the difference from a percentage *margin*, where CSS resolves
/// **both** axes against the width.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    /// Distance from the parent's left content edge.
    pub left: Length,
    /// Distance from the parent's top content edge.
    pub top: Length,
    /// The box's own width. [`Auto`](Length::Auto) leaves the question to the widget: whatever
    /// width it set on itself stands, and with nothing set it is sized by its content.
    pub width: Length,
    /// The box's own height. [`Auto`](Length::Auto) leaves the question to the widget — see
    /// [`width`](Placement::width).
    pub height: Length,
}

impl Placement {
    /// **The whole of the parent**: at its top-left content corner, as wide and tall as it. What a
    /// layer over the content takes — a [`ScrollRegion::pinned`](crate::widgets::ScrollRegion::pinned)
    /// child, an overlay's scrim.
    pub const FILL: Placement = Placement {
        left: Length::Px(0.0),
        top: Length::Px(0.0),
        width: Length::FULL,
        height: Length::FULL,
    };
}

#[cfg(test)]
mod length_spellings {
    use super::*;

    /// **A size is written the way it is said**, so nobody reaches for the enum at a call site.
    ///
    /// `Length::Percent` was written by hand 282 times across the workspace, for one reason: the
    /// type already knew every spelling — its `Deserialize` read `"50%"`, `"200px"` and `"auto"`
    /// from descriptions and config — and none of it could reach a builder, because the sizing
    /// builders took `Length` by value.
    #[test]
    fn every_spelling_a_size_is_written_in_means_the_same_size() {
        assert_eq!(
            Length::from(200),
            Length::Px(200.0),
            "a bare integer is pixels"
        );
        assert_eq!(
            Length::from(200.0),
            Length::Px(200.0),
            "a bare decimal is pixels"
        );
        assert_eq!(
            Length::from("200px"),
            Length::Px(200.0),
            "pixels carry their unit"
        );
        assert_eq!(
            Length::from(" 200 px "),
            Length::Px(200.0),
            "and forgiving of spaces"
        );
        assert_eq!(Length::from("auto"), Length::Auto);
        assert_eq!(Length::from("AUTO"), Length::Auto, "case is not a spelling");
        assert_eq!(
            Length::from("50%"),
            Length::Percent(0.5),
            "the wire spelling is a fraction"
        );
        assert_eq!(Length::from("100%"), Length::FULL);
    }

    /// **The named fractions are the same value said without a number to mistype** — which is the
    /// trap `Percent` carries: it takes `0.0..=1.0`, so `Percent(50.0)` is fifty times the parent.
    #[test]
    fn a_named_fraction_is_the_fraction_it_names() {
        assert_eq!(Length::FULL, Length::Percent(1.0));
        assert_eq!(Length::HALF, Length::Percent(0.5));
        assert_eq!(Length::QUARTER, Length::Percent(0.25));
        assert_eq!(Length::HALF, Length::from("50%"));
    }

    /// **In a string a bare number is a step** — the same `"6"` a space means — so a size and a
    /// gap written alike are alike.
    #[test]
    fn a_bare_number_in_a_string_is_a_step_of_size() {
        use crate::style::{Size, Space, Spacing};
        assert_eq!(
            (Length::from("6"), Length::from(Space::Step(Spacing::S6))),
            (Length::Step(Size::S6), Length::Step(Size::S6))
        );
    }

    /// …and a container width is a step too.
    #[test]
    fn a_container_name_is_a_step_of_size() {
        use crate::style::Size;
        use heca_theme::Container;
        assert_eq!(
            Length::from("xl"),
            Length::Step(Size::Container(Container::Xl))
        );
    }

    /// **A bare number that is no step is an error naming the steps** — `"200"` could be meant as
    /// pixels or as a step; there is no step 200, and guessing pixels would make `"6"` and `"200"`
    /// two different kinds of thing.
    #[test]
    fn a_bare_number_that_is_no_step_is_an_error_naming_the_steps() {
        let told = "200".parse::<Length>().map(|_| ()).unwrap_err().to_string();
        assert!(told.contains("\"8px\"") && told.contains("0.5/1"), "{told}");
    }

    /// …and so is every other string that is no size.
    #[test]
    fn a_string_that_is_no_size_is_an_error() {
        for spelling in ["fifty percent", "", "%", "em"] {
            assert!(spelling.parse::<Length>().is_err(), "`{spelling}`");
        }
    }

    /// **A size written in code that is no size stops a debug build** — never a silent `Auto`.
    #[test]
    #[should_panic(expected = "is no size")]
    fn a_size_in_code_that_is_no_size_stops_a_debug_build() {
        let _ = Length::from("200");
    }

    /// **A step is read back as it was written**, so a style merged through its written form keeps
    /// it — a length made from a space used to be written as a name nothing could read back.
    #[test]
    fn a_step_is_read_back_as_it_was_written() {
        use crate::style::{Size, Space, Spacing};
        use heca_theme::Container;
        for length in [
            Length::Step(Size::S2_5),
            Length::Step(Size::Container(Container::Xl2)),
            Length::from(Space::Step(Spacing::S4)),
        ] {
            let written = serde_json::to_string(&length).expect("a step is written");
            let read: Length = serde_json::from_str(&written).expect("and read back");
            assert_eq!(read, length, "{written}");
        }
    }

    /// **One parser, not two.** The deserializer calls `from_str`, so the wire and native code
    /// cannot drift about what `"50%"` means; this holds them to it.
    #[test]
    fn the_wire_and_a_call_site_read_a_size_through_the_same_parser() {
        use serde::de::IntoDeserializer;
        for spelling in ["auto", "50%", "200px", "6", "xl", "0%", "22em", " 1.5 em "] {
            let d: serde::de::value::StrDeserializer<serde::de::value::Error> =
                spelling.into_deserializer();
            let from_wire = Length::deserialize(d).expect("the wire reads every spelling");
            assert_eq!(
                from_wire,
                Length::from(spelling),
                "`{spelling}` must mean one thing, whoever wrote it",
            );
        }
    }

    /// …and a number on the wire is pixels there too, the same as a bare number in Rust.
    #[test]
    fn a_bare_number_is_pixels_on_both_sides() {
        use serde::de::IntoDeserializer;
        let d: serde::de::value::F32Deserializer<serde::de::value::Error> =
            240.0f32.into_deserializer();
        assert_eq!(Length::deserialize(d).unwrap(), Length::from(240));
    }
    #[test]
    fn em_lengths_are_resolved_for_every_length_bearing_layout_field() {
        use crate::style::{Layout, Placement};
        let authored = Layout {
            width: Length::from("4em"),
            height: Length::from("3em"),
            min_width: Some(Length::from("2em")),
            min_height: Some(Length::from("1em")),
            max_width: Some(Length::from("8em")),
            max_height: Some(Length::from("6em")),
            flex_basis: Some(Length::from("5em")),
            margin_left: Some(Length::from("0.5em")),
            ..Layout::default()
        };
        for font in [12.0, 24.0] {
            use taffy::prelude::length;
            let s = authored.to_taffy(font);
            assert_eq!(s.size.width, length(4.0 * font));
            assert_eq!(s.size.height, length(3.0 * font));
            assert_eq!(s.min_size.width, length(2.0 * font));
            assert_eq!(s.min_size.height, length(font));
            assert_eq!(s.max_size.width, length(8.0 * font));
            assert_eq!(s.max_size.height, length(6.0 * font));
            assert_eq!(s.flex_basis, length(5.0 * font));
            assert_eq!(s.margin.left, length(0.5 * font));
            let placed = Layout {
                placement: Some(Placement {
                    left: Length::from("1em"),
                    top: Length::from("2em"),
                    width: Length::from("7em"),
                    height: Length::Auto,
                }),
                ..authored
            }
            .to_taffy(font);
            assert_eq!(placed.inset.left, length(font));
            assert_eq!(placed.inset.top, length(2.0 * font));
            assert_eq!(placed.size.width, length(7.0 * font));
            assert_eq!(placed.size.height, length(3.0 * font));
        }
    }
}

impl Length {
    /// **A measure of the theme's, by name** — one of its numbers in logical pixels
    /// (`"input.suggestions_width"`, `"widgets.terminal.padding"`; see
    /// [`Theme::number_named`](heca_theme::Theme::number_named)), read when the widget is laid out,
    /// so a theme reload resizes it. Any size builder takes it:
    ///
    /// ```ignore
    /// Flex::column().min_width(Length::theme(measure!(input.suggestions_width)))
    /// ```
    ///
    /// [`measure!`](crate::measure) names the field, so a misspelt one does not build.
    pub const fn theme(name: heca_theme::MeasureName) -> Length {
        Length::Theme(name)
    }
}

/// **A count of the theme's** — made with [`Count::theme`], read in the window's theme every time
/// it is read.
#[derive(Debug, Clone, Copy)]
pub struct ThemeCount(fn(&heca_theme::Theme) -> usize);

/// **How many, said by the theme** — the counterpart of [`Length::theme`] for a builder that takes
/// a count (`List::visible_items`, `ScrollRegion::visible_children`). The field is named in code:
///
/// ```ignore
/// List::new(items).visible_items(Count::theme(|t| t.input.suggestions))
/// ```
pub struct Count;

impl Count {
    /// One of the theme's counts, read every time it is read, so a reloaded theme changes it.
    pub const fn theme(read: fn(&heca_theme::Theme) -> usize) -> ThemeCount {
        ThemeCount(read)
    }
}

impl ThemeCount {
    /// The count in the theme the window is laid out with.
    pub fn get(self) -> usize {
        (self.0)(crate::layout::metrics().theme())
    }
}
