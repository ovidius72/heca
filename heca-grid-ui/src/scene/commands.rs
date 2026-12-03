//! **The draw vocabulary**: every command a widget can put in a [`Scene`](super::Scene), and what
//! each one carries.

use crate::color::Color;
use crate::style::FontWeight;
use heca_core::layout::{Point, Rectangle};

/// One drawable element. Adding a new effect is one variant here plus one branch
/// in the renderer — component code is untouched.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCommand {
    /// A stroked segment, optionally with arrowheads at either end.
    Line(LineCmd),
    /// Solid or rounded rectangle, with optional border and additive outer glow.
    Rect(RectCmd),
    /// L-shaped corner brackets framing a rectangle (Tron reticle).
    Brackets(BracketCmd),
    /// A positioned text run.
    Text(TextCmd),
    /// A scanline overlay confined to a region.
    Scanline(ScanlineCmd),
    /// Push a clip rectangle; subsequent commands are clipped to it.
    PushClip(Rectangle),
    /// Pop the most recent clip rectangle.
    PopClip,
    /// **Work only the host can do, recorded in scene order.** See [`HostDraw`].
    Host(HostCmd),
}

/// Ends of a segment that carry an open arrowhead.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, heca_grid_ui_macros::PropName)]
pub enum ArrowHeads {
    /// No arrowheads.
    #[default]
    None,
    /// Arrow at the starting point.
    Start,
    /// Arrow at the ending point.
    End,
    /// Arrows at both points.
    Both,
}

/// A line in logical coordinates. A zero-length or non-finite segment draws nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineCmd {
    /// Starting point, including the tip of a starting arrow.
    pub start: Point,
    /// Ending point, including the tip of an ending arrow.
    pub end: Point,
    /// Stroke colour.
    pub color: Color,
    /// Stroke thickness in logical pixels; non-positive means invisible.
    pub width: f32,
    /// Which ends have arrows.
    pub arrows: ArrowHeads,
    /// Arrowhead length; limited to half the segment for short connections.
    pub arrow_size: f32,
}

/// **A request the drawing pass records and the host performs.**
///
/// Some content cannot be expressed as rectangles and text, and must not be forced into them:
///
/// - a **terminal** is rasterised into a texture, because its cell glyphs are the hottest path in
///   the app — drawing them as ordinary commands is rejected;
/// - a **frosted backdrop** is the frame so far, blurred, which is a pass over what is already
///   drawn rather than a shape.
///
/// Neither is a special case in this crate. A widget says *what it wants* and where; the host owns
/// the GPU and does it. That keeps this library free of graphics types — the same bargain
/// [`Text`](DrawCommand::Text) already makes, where the scene names a role and the renderer owns the
/// atlas.
///
/// **Recorded in scene order, with the clip stack resolved**, so a surface inside a scroll region
/// clips like anything else and a backdrop blurs exactly what was drawn before it.
#[derive(Debug, Clone, PartialEq)]
pub enum HostDraw {
    /// A decoded image supplied by a widget. Vectors are rasterised at destination pixel density.
    Image {
        /// A ready shared asset; no host-private registry or surface id is needed.
        image: std::sync::Arc<crate::image::ImageData>,
        /// The picture's fitting inside the widget's box.
        fit: crate::image::ImageFit,
        /// CSS `currentColor`, inherited from the surrounding control or theme.
        color: Color,
    },
    /// **Put the surface `id` here.** The host holds the texture and knows nothing else is needed;
    /// this crate never sees a texture, a format or a device.
    ///
    /// Who allocates the id is the host's business. A plugin rendering its own content places it
    /// with one builder on its own widget — no host-private type, no registry.
    Surface {
        /// Opaque to this crate: the host maps it to whatever it rasterised.
        id: u64,
    },
    /// **Blur whatever has been drawn behind me, here.** `radius` is the blur and `corner` is how
    /// round the blurred box is — the corner radius of the widget that asked, so a frosted rounded
    /// frame is not square under its own border. Both are in logical pixels.
    Backdrop { radius: f32, corner: f32 },
}

/// A [`HostDraw`] and the box it applies to.
#[derive(Debug, Clone, PartialEq)]
pub struct HostCmd {
    pub draw: HostDraw,
    /// Where it goes, in logical pixels, already placed by the paint context.
    pub rect: Rectangle,
    /// How strongly it composites, `0.0..=1.0`. Carries the paint context's
    /// [opacity](crate::PaintCx::with_opacity) like every other command, so a surface inside a
    /// fading overlay fades with it — and a frost fades in with the surface that asked for it,
    /// rather than holding the session out of focus and snapping sharp in one frame.
    pub alpha: f32,
    /// Whether this is **a picture of something that lives elsewhere** — a carried widget's image
    /// under the pointer — rather than the thing itself. The host draws it like any other, but it
    /// is not where the thing *is*, so whoever asks "where was this drawn" must not count it. Set
    /// by [`PaintCx::with_echo`](crate::PaintCx::with_echo).
    pub echo: bool,
    /// The round corners of the nearest container that clips it — see [`Rounded`]. `None` when
    /// nothing round clips it.
    pub rounded: Option<Rounded>,
}

/// **A box with round corners that cuts what is inside it** — a container that clips its children
/// and has a corner radius (CSS `overflow: hidden` with `border-radius`), already placed in the
/// scene. The square part of the cut is in the clip stack; this is what a host adds so content it
/// draws itself — a terminal, an image — follows the corners too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rounded {
    pub rect: Rectangle,
    /// The corner radius, in logical pixels.
    pub radius: f32,
}

/// A filled/rounded rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectCmd {
    pub rect: Rectangle,
    pub fill: Color,
    pub border: Option<Border>,
    /// Corner radius in logical pixels (0.0 = sharp).
    pub radius: f32,
    pub glow: Option<Glow>,
    /// A soft drop shadow cast *behind* this rect (darkens the background).
    /// Independent of [`glow`](RectCmd::glow) (which only adds light).
    pub shadow: Option<Shadow>,
}

/// A soft drop shadow: a dark, blurred, offset halo drawn **behind** a shape to
/// lift it off the background. Unlike [`Glow`] (additive light), it composites a
/// dark color *with alpha* so it reads on dark themes where a glow can't. It is
/// independent of the glow + border tokens, so it shows even when both are off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    /// Shadow color, including its alpha (the umbra strength).
    pub color: Color,
    /// Blur / falloff radius in logical pixels.
    pub radius: f32,
    /// Horizontal offset of the cast shadow (logical px; positive = right).
    pub dx: f32,
    /// Vertical offset of the cast shadow (logical px; positive = down).
    pub dy: f32,
}

/// **A line round a rectangle** — inside its edge, as a CSS `border` is (part of the box), or just
/// outside it, as a CSS `outline` is (a focus ring, a selection edge, a drag's mark).
///
/// Serializable so a description can override it. Its `color` is a
/// [`Color`], whose serde form is a hex string, so a border crosses as
/// `{"color": "#rrggbbaa", "width": 1.0}` — a box's border, inside it, unless it says
/// `"placement": "outside"`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Border {
    pub color: Color,
    pub width: f32,
    /// Which side of the rectangle's edge the line is drawn on.
    #[serde(default)]
    pub placement: BorderPlacement,
}

/// **Which side of a rectangle's edge a [`Border`] is drawn on.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderPlacement {
    /// Inside the edge, part of the box — CSS `border` with `box-sizing: border-box`.
    #[default]
    Inside,
    /// Just outside the edge, taking no layout space — CSS `outline`.
    Outside,
}

impl Border {
    /// **The box's own border** — drawn inside its edge, part of the box (CSS `border`).
    pub const fn inside(color: Color, width: f32) -> Self {
        Self {
            color,
            width,
            placement: BorderPlacement::Inside,
        }
    }

    /// **An outline** — drawn just outside the edge, taking no layout space (CSS `outline`): a focus
    /// ring, a selection edge, a drag's mark.
    pub const fn outside(color: Color, width: f32) -> Self {
        Self {
            color,
            width,
            placement: BorderPlacement::Outside,
        }
    }
}

/// An additive neon glow halo around a shape.
///
/// Serializable for the same reason as [`Border`].
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Glow {
    pub color: Color,
    /// Falloff radius in logical pixels.
    pub radius: f32,
    /// Multiplier on glow strength (driven by theme intensity).
    pub intensity: f32,
}

/// Corner brackets framing a rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BracketCmd {
    pub rect: Rectangle,
    pub color: Color,
    /// Length of each bracket arm in logical pixels.
    pub len: f32,
    pub thickness: f32,
    pub glow: Option<Glow>,
}

/// Horizontal text alignment within the target rect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

/// Which embedded font family a text run is shaped with — **three faces, three jobs**. A widget
/// names the role; the host maps it to a family, so nothing here knows a font's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontRole {
    /// The theme's monospace text family (default).
    #[default]
    Text,
    /// The embedded icon font (Phosphor); the codepoint is a glyph.
    Icon,
    /// The embedded **Nerd Font** ([`NfIcon`](crate::widgets::NfIcon)); the codepoint is one of its
    /// glyphs.
    ///
    /// A third role rather than a variant of `Icon` because it is a different font with a different
    /// job: Phosphor is the app's pictogram set, the Nerd Font supplies the glyphs Phosphor has none
    /// of — keyboard keys above all (`⇧`, `⌘`, `⎋`), which is why a keycap uses it. The alternative
    /// was drawing those as plain text in the UI face, and the UI face has no `⌃ ⌥ ⌘ ⎋`: they render
    /// as tofu. Verified against the embedded font's cmap, not assumed.
    NerdFont,
}

/// The **font style** of a text run: what the shaper does to the glyphs.
///
/// Decorations (underline, strikethrough) are deliberately **not** here — a line is not a glyph
/// attribute, it is a rect. The widget draws them itself, from the theme, like any other chrome (see
/// [`Label`](crate::widgets::Label)). Keeping the two apart is what lets the renderer stay a pure
/// text shaper.
///
/// It is a value rather than a pile of `bool` parameters so that the *next* attribute doesn't break
/// [`PaintCx::text`](crate::component::PaintCx::text)'s signature a second time — which is how the
/// weight and the letter spacing joined it without touching a caller.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextStyle {
    /// How heavy the glyphs are. Each weight is a real face of the embedded family.
    pub weight: FontWeight,
    /// Slanted. Rendered as a **synthesized oblique** (a glyph shear), because the embedded family
    /// has no italic face — see the bridge in `heca-renderer`.
    pub italic: bool,
    /// The air added after every letter, as a fraction of the font size (CSS `em`; `0.0` = the
    /// font's own spacing). A [`LetterSpacing`](crate::style::LetterSpacing) step says how much; the
    /// widget that measured the text with it passes the same value here, so glyphs and box agree.
    pub letter_spacing: f32,
}

impl TextStyle {
    /// Upright, regular weight, the font's own spacing — the default.
    pub const REGULAR: Self = Self {
        weight: FontWeight::Regular,
        italic: false,
        letter_spacing: 0.0,
    };
    /// Bold, upright.
    pub const BOLD: Self = Self {
        weight: FontWeight::Bold,
        ..Self::REGULAR
    };
    /// Regular weight, slanted.
    pub const ITALIC: Self = Self {
        italic: true,
        ..Self::REGULAR
    };

    /// Set the weight (chainable, so a state-derived weight reads straight through:
    /// `TextStyle::REGULAR.weight(row_weight)`).
    pub const fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }

    /// Set the slant.
    pub const fn italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    /// Set the air after every letter, in `em` of the font size.
    pub const fn letter_spacing(mut self, em: f32) -> Self {
        self.letter_spacing = em;
        self
    }
}

/// A run of text positioned within a rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct TextCmd {
    pub rect: Rectangle,
    pub text: String,
    pub color: Color,
    pub size: f32,
    pub align: TextAlign,
    /// Weight + slant (decorations are drawn by the widget, not shaped — see [`TextStyle`]).
    pub style: TextStyle,
    /// Which font family shapes this run (text vs. icon glyph font).
    pub font: FontRole,
    /// Additive halo behind the glyphs, or `None` for flat text (the default, and
    /// what every terminal run uses).
    ///
    /// This is **declarative, exactly like [`RectCmd::glow`]**: the scene says *this
    /// run glows, this colour, this falloff* and the renderer decides how to realize
    /// it. `heca-renderer` currently does so by blurring the glyph's coverage mask
    /// into its own atlas entry and drawing that behind the sharp glyph — but that is
    /// a renderer detail, and replacing it changes no scene code and no widget.
    pub glow: Option<Glow>,
}

/// A scanline overlay confined to a region.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScanlineCmd {
    pub rect: Rectangle,
    pub color: Color,
    /// Vertical spacing between lines in logical pixels.
    pub spacing: f32,
    /// Per-line opacity multiplier (0.0..=1.0).
    pub opacity: f32,
}
