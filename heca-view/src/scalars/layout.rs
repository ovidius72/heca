//! The value sets that say how things are arranged.

use serde::{Deserialize, Serialize};

use crate::PropValue;

value_set! {
    /// The native status dot's semantic state.
    pub enum ViewDotStatus {
        Online => "online",
        Warning => "warning",
        Error => "error",
        Offline => "offline",
        Active => "active",
        Dim => "dim",
    }
    /// Generic pane frame decoration, independent of the pane's content.
    pub enum ViewFrameStyle {
        None => "none",
        Bordered => "bordered",
        Bracketed => "bracketed",
    }
    /// Display mode of a generic chrome region.
    pub enum ViewRegionMode {
        Expanded => "expanded",
        CollapsedRail => "collapsed_rail",
        Hidden => "hidden",
    }
}

/// Semantic cross-axis alignment — mirrors grid-ui `Align` (the plan's `align` prop enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewAlign {
    Start,
    Center,
    End,
    Stretch,
}

value_set! {
    /// Which way a rule runs — mirrors grid-ui `Orientation` (`Separator`).
    pub enum ViewOrientation {
        Horizontal => "horizontal",
        Vertical => "vertical",
    }
}

value_set! {
    /// The main axis of a box (CSS `flex-direction`) — mirrors grid-ui `Direction`. The reversed
    /// ones are visual only: paint, Tab and the picker keep the children's own order.
    pub enum ViewDirection {
        Row => "row",
        Column => "column",
        RowReverse => "row_reverse",
        ColumnReverse => "column_reverse",
    }
}

value_set! {
    /// How a node lays out what it holds (CSS `display`) — mirrors grid-ui `Display`. `contents`
    /// is no box of its own: what it holds is laid out in its parent.
    pub enum ViewDisplay {
        Flex => "flex",
        Grid => "grid",
        Contents => "contents",
    }
}

value_set! {
    /// What a box does with what it holds past its edge on one axis (CSS `overflow-x` /
    /// `overflow-y`) — mirrors grid-ui `Overflow`. On a scroll region, `scroll` is moved by the
    /// user and `hidden` by code alone.
    pub enum ViewOverflow {
        Visible => "visible",
        Clip => "clip",
        Hidden => "hidden",
        Scroll => "scroll",
    }
}

value_set! {
    /// Where a scroll region puts the descendant it follows — mirrors grid-ui `RevealAlign`.
    pub enum ViewRevealAlign {
        /// Scroll the least that makes it visible.
        Minimal => "minimal",
        /// Keep it at the centre of the viewport.
        Center => "center",
    }
}

value_set! {
    /// When a scroll region keeps its scrollbar's room (CSS `scrollbar-gutter`) — mirrors grid-ui
    /// `ScrollbarGutter`.
    pub enum ViewScrollbarGutter {
        /// Only while the bar shows.
        Auto => "auto",
        /// Whether the bar shows or not, on a side the user scrolls.
        Stable => "stable",
    }
}

value_set! {
    /// A step of the theme's spacing scale — Tailwind's, mirrors grid-ui `Spacing`: `S2` is `"2"`,
    /// 8 px by default; `S2_5` is `"2.5"`; `Px` is `"px"`, one pixel.
    ///
    /// **The theme's step, never a pixel count**, so a described tree spaces itself the way the rest
    /// of the app does and follows a theme change with nothing rewritten. It is what an author
    /// reaches for instead of `padding(16.0)`: raw pixels are still there for the rare case that
    /// genuinely needs one, and are the wrong default.
    pub enum ViewSpacing {
        S0 => "0",
        Px => "px",
        S0_5 => "0.5",
        S1 => "1",
        S1_5 => "1.5",
        S2 => "2",
        S2_5 => "2.5",
        S3 => "3",
        S3_5 => "3.5",
        S4 => "4",
        S5 => "5",
        S6 => "6",
        S7 => "7",
        S8 => "8",
        S9 => "9",
        S10 => "10",
        S11 => "11",
        S12 => "12",
        S14 => "14",
        S16 => "16",
        S20 => "20",
        S24 => "24",
        S28 => "28",
        S32 => "32",
        S36 => "36",
        S40 => "40",
        S44 => "44",
        S48 => "48",
        S52 => "52",
        S56 => "56",
        S60 => "60",
        S64 => "64",
        S72 => "72",
        S80 => "80",
        S96 => "96",
    }
}

value_set! {
    /// A text step — mirrors grid-ui `TextSize`: a share of the user's UI font (Tailwind's
    /// `text-3xs … text-5xl`), so described text follows `[font.size] ui` like the rest of the app.
    pub enum ViewTextSize {
        Xs3 => "3xs",
        Xs2 => "2xs",
        Xs => "xs",
        Sm => "sm",
        Base => "base",
        Lg => "lg",
        Xl => "xl",
        Xl2 => "2xl",
        Xl3 => "3xl",
        Xl4 => "4xl",
        Xl5 => "5xl",
    }
}

/// **A font size: a text step, or pixels** — mirrors grid-ui `TextToken`.
///
/// ```ignore
/// Text::new("caption").font_size(ViewTextSize::Sm)   // a step: follows the user's font
/// Text::new("caption").font_size("sm")               // the same step, said as JSON would
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewFontSize {
    /// Logical pixels, fixed whatever the user's font.
    Px(f32),
    /// A text step.
    Step(ViewTextSize),
}

impl From<ViewTextSize> for ViewFontSize {
    fn from(step: ViewTextSize) -> Self {
        ViewFontSize::Step(step)
    }
}

impl From<f32> for ViewFontSize {
    fn from(px: f32) -> Self {
        ViewFontSize::Px(px)
    }
}

impl From<f64> for ViewFontSize {
    /// Rust reads a bare decimal as `f64`.
    fn from(px: f64) -> Self {
        ViewFontSize::Px(px as f32)
    }
}

impl From<ViewFontSize> for PropValue {
    /// A step travels as its name and pixels as a number — what the realizing side reads.
    fn from(size: ViewFontSize) -> Self {
        match size {
            ViewFontSize::Px(px) => PropValue::Float(f64::from(px)),
            ViewFontSize::Step(step) => step.into(),
        }
    }
}

/// **A space: a number of pixels, or a step of the theme's rhythm** — mirrors grid-ui `Space`.
///
/// One authoring type, because spacing is one property. It was two builders on each axis — a px
/// `gap` beside a `gap_spacing` step, `padding` beside `pad_all` — and the docs told everyone to
/// prefer the step while the px name stayed the shorter, more obvious one.
///
/// ```ignore
/// VStack::new().gap(8)                 // eight pixels
/// VStack::new().gap(ViewSpacing::S2)   // a step of the rhythm
/// VStack::new().gap("2")              // the same step, said as JSON would
/// ```
///
/// **Prefer the step.** It is the theme's, so a theme that spaces things differently moves it with
/// nothing rewritten; a pixel count is a space nobody can retune.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewSpace {
    /// Logical pixels, fixed whatever the font does.
    Px(f32),
    /// A share of the node's own font — CSS `em`, written `"0.5em"`.
    Em(f32),
    /// A step of the theme's rhythm.
    Step(ViewSpacing),
}

impl From<ViewSpacing> for ViewSpace {
    fn from(s: ViewSpacing) -> Self {
        ViewSpace::Step(s)
    }
}

impl From<f32> for ViewSpace {
    fn from(v: f32) -> Self {
        ViewSpace::Px(v)
    }
}

impl From<f64> for ViewSpace {
    /// Rust reads a bare decimal as `f64`, so without this `.gap(8.0)` does not compile.
    fn from(v: f64) -> Self {
        ViewSpace::Px(v as f32)
    }
}

impl From<i32> for ViewSpace {
    /// …and a bare integer as `i32`.
    fn from(v: i32) -> Self {
        ViewSpace::Px(v as f32)
    }
}

impl std::str::FromStr for ViewSpace {
    type Err = ViewSpaceParseError;

    /// **The one reader.** `"sm"` for a step, `"8"` / `"8px"` for pixels — the spellings the
    /// described side reads. A step is found by [`name`](ViewSpacing::name) in
    /// [`ViewSpacing::ALL`], so the words are written once, where the set is.
    fn from_str(t: &str) -> Result<Self, Self::Err> {
        let t = t.trim();
        if let Some(step) = ViewSpacing::ALL
            .iter()
            .find(|step| step.name().eq_ignore_ascii_case(t))
        {
            return Ok(ViewSpace::Step(*step));
        }
        if let Some(share) = t.strip_suffix("em") {
            return share
                .trim_end()
                .parse::<f32>()
                .map(ViewSpace::Em)
                .map_err(|_| ViewSpaceParseError);
        }
        // Pixels carry their unit: a bare `"4"` is the step, so `"13"` (no such step) is not a
        // guess at pixels — the rule the widget library's `Space` follows.
        t.strip_suffix("px")
            .and_then(|n| n.trim_end().parse::<f32>().ok())
            .map(ViewSpace::Px)
            .ok_or(ViewSpaceParseError)
    }
}

/// What [`ViewSpace::from_str`](std::str::FromStr::from_str) returns when a string is neither a step
/// name nor a length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewSpaceParseError;

impl std::fmt::Display for ViewSpaceParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "expected a length like \"8px\" or a step of the spacing scale (\"0\", \"px\", \"0.5\", \"1\" … \"96\")",
        )
    }
}

impl std::error::Error for ViewSpaceParseError {}

impl From<&str> for ViewSpace {
    /// `.gap("2")` / `.padding("8px")`.
    ///
    /// Anything unreadable is **no space at all** rather than a panic — the rule the widget
    /// library's own `Space` follows: these arrive from config and from plugins, so a typo costs its
    /// author a gap and not the host. Use [`from_str`](std::str::FromStr::from_str) to be told.
    fn from(t: &str) -> Self {
        t.parse().unwrap_or(ViewSpace::Px(0.0))
    }
}

impl From<ViewSpace> for PropValue {
    /// A step travels as its **name** and a length as a number — the two spellings the layout
    /// setting reads back, so one property name carries either.
    fn from(s: ViewSpace) -> Self {
        match s {
            ViewSpace::Px(v) => PropValue::Float(v as f64),
            ViewSpace::Em(v) => PropValue::Text(format!("{v}em")),
            ViewSpace::Step(step) => step.into(),
        }
    }
}

/// **CSS `order`** for a described node — mirrors grid-ui `Order`: where a node is laid out among
/// its siblings. Lower first; ties and nodes that say nothing (`0`) keep the order they were added.
///
/// A number or a list: `3`, or `[0, 5]` to slot between two siblings at `0` and `1` that you do not
/// own. It travels as a number when it is one place and a list of numbers otherwise, which is what
/// the realizing side's one parser reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewOrder(pub Vec<i64>);

impl From<Vec<i64>> for ViewOrder {
    fn from(places: Vec<i64>) -> Self {
        ViewOrder(places)
    }
}

/// On the wire: a number when it is one place (`3`), a list otherwise (`[0, 5]`) — the spellings
/// the realizing side's one parser reads.
impl serde::Serialize for ViewOrder {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.0.as_slice() {
            [one] => s.serialize_i64(*one),
            places => places.serialize(s),
        }
    }
}

impl<'de> serde::Deserialize<'de> for ViewOrder {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Repr {
            One(i64),
            List(Vec<i64>),
        }
        Ok(match Repr::deserialize(d)? {
            Repr::One(v) => ViewOrder(vec![v]),
            Repr::List(places) => ViewOrder(places),
        })
    }
}

impl From<i32> for ViewOrder {
    fn from(v: i32) -> Self {
        ViewOrder(vec![v as i64])
    }
}

impl From<i64> for ViewOrder {
    fn from(v: i64) -> Self {
        ViewOrder(vec![v])
    }
}

impl<const N: usize> From<[i32; N]> for ViewOrder {
    fn from(places: [i32; N]) -> Self {
        ViewOrder(places.iter().map(|&p| p as i64).collect())
    }
}

impl<const N: usize> From<[i64; N]> for ViewOrder {
    fn from(places: [i64; N]) -> Self {
        ViewOrder(places.to_vec())
    }
}

impl From<ViewOrder> for PropValue {
    fn from(o: ViewOrder) -> Self {
        match o.0.as_slice() {
            [one] => PropValue::Int(*one),
            places => PropValue::List(places.iter().map(|&p| PropValue::Int(p)).collect()),
        }
    }
}

value_set! {
    /// How a [`ButtonGroup`](crate::WidgetId::ButtonGroup) shows its actions — mirrors grid-ui
    /// `DisplayMode`.
    ///
    /// Whatever does not fit collapses into a ⋮ menu whichever of these is chosen; this only decides
    /// how wide each action is before that happens.
    pub enum ViewDisplayMode {
        /// Words while there is room, icons once there is not.
        ///
        /// ⚠️ **Not settled** — at some widths the group alternates between the two on successive
        /// layouts, because taking the words off is what makes the row fit. Prefer the other two.
        Auto => "auto",
        /// Always icons, however much room there is. The labels still say what the hover bubble and the
        /// collapsed menu read. **The default**, because it is the one that is settled.
        IconOnly => "icon_only",
        /// Always words. The group collapses into the menu sooner, because each action is wider.
        Full => "full",
    }
}

value_set! {
    /// How children are distributed along the main axis — mirrors grid-ui `Justify`.
    ///
    /// Missed when the list was taken from the widgets' own properties: this one is a `Layout`
    /// field, so it never appeared there. Found while building the authoring layer on top.
    pub enum ViewJustify {
        Start => "start",
        Center => "center",
        End => "end",
        SpaceBetween => "space_between",
        SpaceAround => "space_around",
        SpaceEvenly => "space_evenly",
    }
}

impl From<ViewAlign> for PropValue {
    fn from(v: ViewAlign) -> Self {
        PropValue::Align(v)
    }
}
