use super::Style;
use crate::{
    PropValue, ViewEllipsis, ViewFontWeight, ViewGlyph, ViewLetterSpacing, ViewLineHeight,
    ViewNode, ViewOrientation, ViewSeverity, ViewTextAlign, ViewTextTransform, WidgetId,
};

builder_text!(
    /// A run of text.
    Label => Label
);

builder_text!(
    /// A small caption aligned with a quiet rule. Blank text occupies no space.
    Caption => "caption"
);

builder_text!(
    /// A small status chip.
    Badge => Badge
);

builder_text!(
    /// A coloured tag.
    Tag => Tag
);
impl super::Parent for Tag {}

builder_text!(
    /// **A letter on a coloured box** — the first letter of the text, or a picture, with an
    /// optional ring. Mirrors grid-ui `Avatar`.
    ///
    /// ```ignore
    /// Avatar::new("bob").tone("muted").ring("warning")
    /// Avatar::new("claude").picture("icons/claude.svg")
    /// ```
    Avatar => Avatar
);

impl Avatar {
    /// The fill's tone: `accent`, `muted`, `warning`, `success` or `danger`. Default: `accent`.
    pub fn tone(self, tone: &str) -> Self {
        self.prop("tone", PropValue::Text(tone.to_string()))
    }
    /// A ring round the tile, in a tone (the same names). Default: none.
    pub fn outline(self, tone: &str) -> Self {
        self.prop("outline", PropValue::Text(tone.to_string()))
    }
    /// The old name of [`outline`](Self::outline); `outline` is the web name: CSS `outline`.
    #[deprecated(note = "renamed `outline`")]
    pub fn ring(self, tone: &str) -> Self {
        self.outline(tone)
    }
    /// A picture instead of the letter: an image file. Default: the letter.
    pub fn src(self, path: &str) -> Self {
        self.prop("src", PropValue::Text(path.to_string()))
    }
    /// The old name of [`src`](Self::src); `src` is the web name: HTML `<img src>`.
    #[deprecated(note = "renamed `src`")]
    pub fn picture(self, path: &str) -> Self {
        self.src(path)
    }
}

builder!(
    /// An icon.
    Icon => Icon
);

builder!(
    /// A small state dot.
    StatusDot => StatusDot
);

builder_text!(
    /// **One key, drawn as a chip** — `Keycap::new("K")`. A shortcut is a row of them.
    Keycap => Keycap
);
impl Keycap {
    /// The chip's look: `Filled` (the default) or `Bordered`.
    pub fn variant(self, variant: crate::ViewKeycapVariant) -> Self {
        self.prop("variant", variant)
    }
    /// The chip's hue: `accent` (the default), `muted` for a key that cannot be used right now,
    /// `warning`, `success` or `danger`. The colour it is drawn in — CSS has no one word; `tint`.
    pub fn tint(self, tone: &str) -> Self {
        self.prop("tint", PropValue::Text(tone.to_string()))
    }
    /// The old name of [`tint`](Self::tint).
    #[deprecated(note = "renamed `tint`")]
    pub fn tone(self, tone: &str) -> Self {
        self.tint(tone)
    }
}

builder!(
    /// **How many rows wanting attention are out of sight**, on the edges of a `Scroll` it is
    /// pinned in — `Scroll::new().pinned(EdgeHint::new())`. A click reveals and activates the
    /// nearest one.
    ///
    /// No DOM counterpart: a status pip has no web element; the name says it.
    EdgeHint => EdgeHint
);
impl StatusDot {
    pub fn status(self, status: crate::ViewDotStatus) -> Self {
        self.prop("status", status)
    }
}

builder!(
    /// A value meter.
    Gauge => Gauge
);

builder!(
    /// An indeterminate loading ring — *something is happening, and nobody knows for how long*.
    ///
    /// It takes no properties of its own: it animates itself off the frame clock, and its diameter
    /// is `width`/`height` like any other node's. Reach for [`Progress`] the moment you can say how
    /// far along you are.
    Spinner => Spinner
);

builder!(
    /// A determinate progress bar, `0.0..=1.0`.
    ///
    /// The fill **eases** toward whatever value it is given, so a tree re-sent with a new one
    /// animates rather than jumping — with nothing declared.
    Progress => Progress
);

builder!(
    /// A **keyboard glyph** from the embedded Nerd Font — ⇧ ⌃ ⌥ ⌘, Enter, Escape, the arrows.
    ///
    /// Its own vocabulary ([`ViewNfGlyph`](crate::ViewNfGlyph)), because it is its own font. Draw a
    /// shortcut with it rather than typing a character your user's font may not carry.
    NfIcon => NfIcon
);

builder!(
    /// A message banner.
    Alert => Alert
);

builder!(
    /// A transient notification card. It draws its own card and takes no children.
    Toast => Toast
);

builder!(
    /// A thin themed divider.
    Separator => Separator
);

builder!(
    /// The edge between two things that a drag moves.
    Splitter => Splitter
);

builder!(
    /// A place something can land.
    LandingSlot => LandingSlot
);

impl Label {
    /// Preserve spaces and explicit newlines when wrapping (default false).
    pub fn preserve_whitespace(self, preserve: bool) -> Self {
        self.prop("preserve_whitespace", preserve)
    }

    /// How the text sits in its box.
    pub fn align_text(self, a: ViewTextAlign) -> Self {
        self.prop("align", a)
    }
    /// Cut the text to fit its box, with the ellipsis at this end. Unset ⇒ the text keeps its
    /// natural width and a container too small for it overflows.
    pub fn truncate(self, mode: ViewEllipsis) -> Self {
        self.prop("truncate", mode)
    }
    /// Reflow the text onto as many lines as its width needs, breaking on word boundaries.
    /// Mutually exclusive with [`truncate`](Self::truncate) — a label either cuts or wraps.
    pub fn wrap(self, on: bool) -> Self {
        self.prop("wrap", on)
    }
    /// The most lines a wrapping label may take; text that needs more ends its last line with `…`.
    /// Only meaningful with [`wrap`](Self::wrap). Unset ⇒ as many lines as it needs.
    pub fn max_lines(self, n: usize) -> Self {
        self.prop("max_lines", n)
    }
    /// Text colour: a theme token name or a literal.
    pub fn color(self, colour: &str) -> Self {
        self.prop("color", PropValue::Color(colour.to_string()))
    }
    /// Draw in the theme's muted colour — secondary text, like a description under a title.
    pub fn muted(self, on: bool) -> Self {
        self.prop("muted", on)
    }
    /// The colour matched characters are drawn in. Unset ⇒ the theme accent.
    pub fn mark_color(self, colour: &str) -> Self {
        self.prop("mark_color", PropValue::Color(colour.to_string()))
    }
    /// How heavy the glyphs are — CSS `font-weight`: regular (the default), medium, semi-bold or
    /// bold.
    pub fn font_weight(self, weight: ViewFontWeight) -> Self {
        self.prop("font_weight", weight)
    }
    /// The air after every letter, as a step of the font size — CSS `letter-spacing`. A small
    /// uppercase heading reads best `Wide`.
    pub fn letter_spacing(self, spacing: ViewLetterSpacing) -> Self {
        self.prop("letter_spacing", spacing)
    }
    /// How tall one line is, as a step of the font size — CSS `line-height`.
    pub fn line_height(self, height: ViewLineHeight) -> Self {
        self.prop("line_height", height)
    }
    /// The case the text is shown in — CSS `text-transform`. The text keeps the casing it was
    /// written in; only what is drawn changes.
    pub fn transform(self, transform: ViewTextTransform) -> Self {
        self.prop("transform", transform)
    }
    /// Heavier weight.
    #[deprecated(note = "use `font_weight(ViewFontWeight::Bold)`")]
    pub fn bold(self, on: bool) -> Self {
        self.prop("bold", on)
    }
    /// Slanted.
    pub fn italic(self, on: bool) -> Self {
        self.prop("italic", on)
    }
    /// A line under the text.
    pub fn underline(self, on: bool) -> Self {
        self.prop("underline", on)
    }
    /// A line through the text.
    pub fn strikethrough(self, on: bool) -> Self {
        self.prop("strikethrough", on)
    }
}

impl Badge {
    /// Which visual variant.
    pub fn variant(self, v: impl Into<crate::ViewBadgeVariant>) -> Self {
        self.prop("variant", v.into())
    }
}

impl Tag {
    /// What the first segment says.
    pub fn label(self, label: impl Into<String>) -> Self {
        self.prop("label", crate::PropValue::Text(label.into()))
    }
    /// Whether the text segment can shrink inside the available width.
    pub fn segment_shrink(self, shrink: bool) -> Self {
        self.prop("segment_shrink", shrink)
    }
    /// Tag colour: a theme token name or a literal.
    pub fn color(self, colour: &str) -> Self {
        self.prop("color", PropValue::Color(colour.to_string()))
    }
}

impl Icon {
    /// Which icon.
    ///
    /// No DOM counterpart: an icon font has no attribute for which glyph; Flutter `Icon(icon)`.
    pub fn glyph(self, glyph: ViewGlyph) -> Self {
        self.prop("glyph", glyph)
    }
    /// Size in px.
    pub fn size_px(self, px: f32) -> Self {
        self.prop("size", px)
    }
    /// Primary colour: a theme token name or a literal.
    pub fn color(self, colour: &str) -> Self {
        self.prop("color", PropValue::Color(colour.to_string()))
    }
    /// The second layer's colour, for duotone icons.
    pub fn secondary_color(self, colour: &str) -> Self {
        self.prop("secondary_color", PropValue::Color(colour.to_string()))
    }
    /// A glow halo.
    pub fn glowing(self, on: bool) -> Self {
        self.prop("glow", on)
    }
}

impl Gauge {
    /// The value, 0..=1.
    pub fn value(self, value: f32) -> Self {
        self.prop("value", value)
    }
}

impl NfIcon {
    /// Which key this glyph is.
    ///
    /// No DOM counterpart: an icon font has no attribute for which glyph; Flutter `Icon(icon)`.
    pub fn glyph(self, glyph: crate::ViewNfGlyph) -> Self {
        self.prop("glyph", glyph)
    }
    /// Explicit glyph size in logical px. Unset = the inherited font size, which is what keeps a
    /// key glyph the size of the text beside it.
    pub fn size(self, px: f32) -> Self {
        self.prop("size", px)
    }
    /// Glyph colour **by theme token name**. Unset = the enclosing control's content colour.
    pub fn color(self, colour: &str) -> Self {
        self.prop("color", PropValue::Color(colour.to_string()))
    }
}

impl Progress {
    /// How far along, `0.0..=1.0`. Out-of-range values are clamped rather than refused, because a
    /// description is untrusted input and a bar that renders nothing is worse than a full one.
    pub fn value(self, value: f32) -> Self {
        self.prop("value", value)
    }
}

impl Alert {
    /// How serious the message is.
    pub fn severity(self, s: ViewSeverity) -> Self {
        self.prop("variant", s)
    }
    pub fn variant(self, variant: ViewSeverity) -> Self {
        self.prop("variant", variant)
    }
    /// The supporting line under the title.
    pub fn body(self, text: impl Into<String>) -> Self {
        self.prop("body", PropValue::Text(text.into()))
    }
}

impl Toast {
    /// Countdown presentation; the host owns queue lifetime and removal.
    pub fn countdown_ms(self, millis: u32) -> Self {
        self.prop("countdown_ms", i64::from(millis))
    }
    /// Show the host-driven countdown bar over this toast's lifetime.
    pub fn progress(self, on: bool) -> Self {
        self.prop("progress", PropValue::Bool(on))
    }

    /// How serious the message is.
    pub fn severity(self, s: ViewSeverity) -> Self {
        self.prop("severity", s)
    }
    /// A leading icon.
    pub fn icon(self, glyph: ViewGlyph) -> Self {
        self.prop("icon", glyph)
    }
    /// The supporting line under the title — the common body, said in one string.
    ///
    /// A body that is more than a line of text is composed instead: give the card children in the
    /// `body` slot and they become its body.
    pub fn body_text(self, text: impl Into<String>) -> Self {
        self.prop("body_text", PropValue::Text(text.into()))
    }
    /// The most lines the title and the body text may each take; text that needs more ends its last
    /// line with `…`. Unset ⇒ as many lines as it needs — the text wraps, it is never cut to one.
    pub fn max_lines(self, n: usize) -> Self {
        self.prop("max_lines", n)
    }
    /// Whether it starts on screen. A described card that is closed takes no space until something
    /// opens it.
    pub fn default_open(self, open: bool) -> Self {
        self.prop("default_open", open)
    }
    /// Where the card sits in the box that holds it: `"top-right"` (the default), `"top-left"`,
    /// `"top-center"`, `"bottom-right"`, `"bottom-left"`, `"bottom-center"`.
    pub fn position(self, position: impl Into<String>) -> Self {
        self.prop("position", PropValue::Text(position.into()))
    }
    /// Whether it can be dismissed.
    pub fn dismissible(self, on: bool) -> Self {
        self.prop("dismissible", on)
    }
    /// The label on its inline action.
    pub fn action_text(self, text: impl Into<String>) -> Self {
        self.prop("action_text", PropValue::Text(text.into()))
    }
}

impl Splitter {
    /// Which way the edge runs.
    pub fn orientation(self, o: ViewOrientation) -> Self {
        self.prop("orientation", o)
    }
    /// Draw a thin rule along the edge.
    pub fn line(self, on: bool) -> Self {
        self.prop("line", on)
    }
}

impl LandingSlot {
    /// The letter in the middle — the key that picks this place.
    pub fn label(self, label: impl Into<String>) -> Self {
        self.prop("label", PropValue::Text(label.into()))
    }
    /// Outline something already there instead of marking an empty place.
    pub fn filled(self, on: bool) -> Self {
        self.prop("filled", on)
    }
    /// Draw a thin line along the middle instead of a filled place (a border a drop can land on).
    pub fn edge(self, on: bool) -> Self {
        self.prop("edge", on)
    }
    /// Take drops of this kind, shown from the start.
    pub fn accepting(self, kind: impl Into<String>) -> Self {
        self.prop("accepting", PropValue::Text(kind.into()))
    }
    /// Appear only while a drag of this kind is in flight, and accept it.
    pub fn while_dragging(self, kind: impl Into<String>) -> Self {
        self.prop("while_dragging", PropValue::Text(kind.into()))
    }
}

impl Separator {
    /// Which way the rule runs.
    pub fn orientation(self, o: ViewOrientation) -> Self {
        self.prop("orientation", o)
    }
    /// How long the rule is, in px. Unset, it stretches to its container.
    pub fn length(self, px: f32) -> Self {
        self.prop("length", px)
    }
}

builder!(
    /// SVG or bitmap image, decoded by the shared image service.
    Image => Image
);
impl Image {
    pub fn load(path: impl Into<String>) -> Self {
        Self::new().source(path)
    }
    pub fn source(self, path: impl Into<String>) -> Self {
        self.prop("source", path.into())
    }
    pub fn svg(self, svg: impl Into<String>) -> Self {
        self.prop("svg", svg.into())
    }
    pub fn asset_root(self, root: impl Into<String>) -> Self {
        self.prop("asset_root", root.into())
    }
    pub fn fit(self, fit: crate::ViewImageFit) -> Self {
        self.prop("fit", fit)
    }
    pub fn color(self, color: impl Into<String>) -> Self {
        self.prop("color", color.into())
    }
    pub fn alt(self, alt: impl Into<String>) -> Self {
        self.prop("alt", alt.into())
    }
    pub fn placeholder(mut self, child: impl Into<ViewNode>) -> Self {
        self.0
            .children
            .push(child.into().prop("slot", PropValue::Text("loading".into())));
        self
    }
    pub fn fallback(mut self, child: impl Into<ViewNode>) -> Self {
        self.0
            .children
            .push(child.into().prop("slot", PropValue::Text("error".into())));
        self
    }
}
