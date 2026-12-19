//! **What a widget draws round its box, declared once** — the edges it may paint and the frame style
//! they are drawn in, kept on its [`Base`](super::Base) as data. The CSS box model with
//! `box-sizing: border-box`: a border edge ([`Edge::is_border`]) is drawn inside the box and takes
//! layout space ([`Outline::border`]); an outline edge is drawn just outside it and takes none
//! ([`Outline::reach`]). The paint reads an edge's width from here
//! ([`PaintCx::edge`](super::PaintCx::edge)) and the layout reads the border from here. One
//! declaration, one width, both sides.
//!
//! ```ignore
//! // a control edged with the theme's border
//! base.outline = Outline::of(Edge::Theme);
//! // a row: its selection edge, and its own measured cursor ring
//! base.outline = Outline::of(Edge::Selection).or(Edge::Measured(ring_width));
//! // a pane: its own width, in corner brackets
//! base.outline = Outline::of(Edge::Px(3.0)).style(FrameStyle::Bracketed);
//! ```
//!
//! An edge a widget has not declared is 0 wide, so it cannot be drawn: the room kept and the frame
//! drawn can never drift apart.

use crate::style::SpaceExt as _;
use crate::theme::FrameStyle;

/// How many edges one widget may declare — a row has the most: its selection, its menu pill, its
/// cursor ring and a width of its own.
const MOST_EDGES: usize = 4;

/// Bright corner brackets are drawn a touch thicker than the line they sit on — an **additive**
/// boost, so they do not balloon at large widths.
pub(crate) const BRACKET_WIDTH_BOOST: f32 = 1.0;

/// **One edge a widget may draw round its box**, by where its width comes from.
#[derive(Clone, Copy, Debug)]
pub enum Edge {
    /// The theme's decorative border ([`edge_width`](crate::theme::edge_width)).
    Theme,
    /// The theme's selection and focus outline
    /// ([`selection_edge_width`](crate::theme::selection_edge_width)).
    Selection,
    /// The border the widget's style carries (`.border(color, width)`), none without one — worn by
    /// every outline.
    Style,
    /// A width of the widget's own, in logical pixels.
    Px(f32),
    /// A width of the widget's own as a border step, a theme measure or pixels, resolved at its
    /// font.
    Token(crate::style::BorderToken),
    /// The theme's decorative border, drawn only while the widget's style carries a border (in
    /// that border's colour) — a card edged by `.border(..)` at the theme's width.
    ThemeWhenStyled,
    /// A floating panel's edge, drawn in the theme's `overlay_frame` style: the style's border width
    /// or the theme's line, with the corner brackets when the theme draws them.
    Panel,
    /// A line through the box, half the theme's border on each side of its path.
    Stroke,
    /// A measure of the widget's own, from the theme and the widget's font — a cursor ring a
    /// touch heavier than the selection edge, an edge with a floor.
    Measured(fn(&heca_theme::Theme, f32) -> f32),
}

impl Edge {
    /// **The theme's line, drawn just outside the box** — an outline at the theme's border width,
    /// for a mark a widget draws round a part of itself rather than its own frame.
    pub const THEME_OUTLINE: Edge = Edge::Measured(theme_line);

    /// **Whether it is the box's own border** — CSS `border`, drawn inside the box and taking
    /// layout space (`box-sizing: border-box`) — rather than an outline drawn just outside it and
    /// taking none: a selection edge, a cursor ring, a measure of the widget's own, or a line
    /// through the box.
    pub const fn is_border(self) -> bool {
        matches!(
            self,
            Edge::Theme | Edge::Style | Edge::Px(_) | Edge::ThemeWhenStyled | Edge::Panel
        )
    }

    /// Whether `self` and `other` name the same edge.
    fn same(self, other: Edge) -> bool {
        match (self, other) {
            (Edge::Px(a), Edge::Px(b)) => a == b,
            (Edge::Token(a), Edge::Token(b)) => a == b,
            (Edge::Measured(a), Edge::Measured(b)) => std::ptr::fn_addr_eq(a, b),
            (a, b) => std::mem::discriminant(&a) == std::mem::discriminant(&b),
        }
    }

    /// Its width in logical pixels, for a widget with `base`.
    fn width(self, theme: &heca_theme::Theme, base: &super::Base) -> f32 {
        let width = match self {
            Edge::Theme | Edge::Stroke => crate::theme::edge_width(theme),
            Edge::Selection => crate::theme::selection_edge_width(theme),
            Edge::Style => base.style.visual.border.map_or(0.0, |border| border.width),
            Edge::ThemeWhenStyled => base
                .style
                .visual
                .border
                .map_or(0.0, |_| crate::theme::edge_width(theme)),
            Edge::Px(width) => width,
            Edge::Token(token) => token.resolve(base.font),
            // No edge at all while the theme's `overlay_frame` is `none`.
            Edge::Panel if theme.overlay_frame == FrameStyle::None => 0.0,
            Edge::Panel => base
                .style
                .visual
                .border
                .map_or_else(|| crate::theme::edge_width(theme), |border| border.width),
            Edge::Measured(measure) => measure(theme, base.font),
        };
        width.max(0.0)
    }
}

/// The theme's border width, whatever the font — [`Edge::THEME_OUTLINE`].
fn theme_line(theme: &heca_theme::Theme, _font: f32) -> f32 {
    crate::theme::edge_width(theme)
}

/// **The edges a widget may draw round its box, and the frame style they are drawn in** — see the
/// module. Every outline also wears the border its style carries ([`Edge::Style`]); the default
/// wears nothing else.
#[derive(Clone, Copy, Debug)]
pub struct Outline {
    style: FrameStyle,
    edges: [Option<Edge>; MOST_EDGES],
    /// Worn only while this holds — `None`: always.
    worn: Option<heca_reactive::Signal<bool>>,
    /// Each edge's own condition, beside it in `edges` — `None`: worn whenever the outline is.
    edge_worn: [Option<heca_reactive::Signal<bool>>; MOST_EDGES],
}

impl Default for Outline {
    fn default() -> Self {
        Self::NONE
    }
}

impl Outline {
    /// Nothing drawn round the box.
    pub const NONE: Self = Self {
        style: FrameStyle::Bordered,
        edges: [None; MOST_EDGES],
        worn: None,
        edge_worn: [None; MOST_EDGES],
    };

    /// One edge, plain.
    pub const fn of(edge: Edge) -> Self {
        Self::NONE.or(edge)
    }

    /// And `edge` too — a widget that draws more than one, each in its own state.
    pub const fn or(self, edge: Edge) -> Self {
        self.with_edge(edge, None)
    }
    /// **And `edge` too, worn only while `worn` holds** — a value followed, so that one edge comes
    /// and goes while the others stay: a dock's corner brackets while it is framed, its cursor ring
    /// always.
    ///
    /// ```ignore
    /// Outline::NONE.or_while(Edge::Theme, framed).or(Edge::Measured(ring_width))
    /// ```
    pub const fn or_while(self, edge: Edge, worn: heca_reactive::Signal<bool>) -> Self {
        self.with_edge(edge, Some(worn))
    }
    /// `edge` in the first free place, with its own condition.
    const fn with_edge(mut self, edge: Edge, worn: Option<heca_reactive::Signal<bool>>) -> Self {
        let mut i = 0;
        while i < MOST_EDGES {
            if self.edges[i].is_none() {
                self.edges[i] = Some(edge);
                self.edge_worn[i] = worn;
                return self;
            }
            i += 1;
        }
        panic!("a widget declares at most four edges")
    }

    /// **Worn only while `worn` holds** — a value followed, so the edges come and go with it: a
    /// panel framed while its overlay is decorated. Read where the layout and the paint read the
    /// widths; a widget that follows a live value asks for a layout when it changes.
    pub const fn worn_while(mut self, worn: heca_reactive::Signal<bool>) -> Self {
        self.worn = Some(worn);
        self
    }

    /// Without `edge` — a widget that wears an edge only in some states, the state now one where it
    /// does not.
    pub fn without(mut self, edge: Edge) -> Self {
        for (worn, condition) in self.edges.iter_mut().zip(&mut self.edge_worn) {
            if worn.is_some_and(|worn| worn.same(edge)) {
                *worn = None;
                *condition = None;
            }
        }
        self
    }

    /// The box's own frame ([`Edge::Theme`], [`Edge::Px`], [`Edge::Style`]) drawn in `style`: a
    /// plain line, corner brackets, or nothing (which draws no edge at all).
    pub const fn style(mut self, style: FrameStyle) -> Self {
        self.style = style;
        self
    }

    /// The frame style its edges are drawn in.
    pub fn frame_style(&self) -> FrameStyle {
        self.style
    }

    /// Whether it declares `edge`. Every outline wears [`Edge::Style`]: a border the style carries
    /// is always drawn ([`PaintCx::paint_base`](super::PaintCx::paint_base)).
    pub fn wears(&self, edge: Edge) -> bool {
        matches!(edge, Edge::Style) || self.edges.iter().flatten().any(|worn| worn.same(edge))
    }

    /// **The width of `edge`**, in logical pixels — what the paint draws it with. An edge it does
    /// not declare, or any edge in `FrameStyle::None`, is 0 wide: it cannot be drawn, so nothing is
    /// ever drawn round the box that the layout did not keep room for.
    pub fn width(&self, edge: Edge, theme: &heca_theme::Theme, base: &super::Base) -> f32 {
        if self.style == FrameStyle::None || !self.shows(edge) {
            return 0.0;
        }
        edge.width(theme, base)
    }

    /// Whether `edge` is drawn now: one it declares, while what it is [worn
    /// while](Self::worn_while) holds — the border its style carries is the style's, always.
    fn shows(&self, edge: Edge) -> bool {
        let now =
            |worn: &heca_reactive::Signal<bool>| heca_reactive::SignalGet::get_untracked(worn);
        if matches!(edge, Edge::Style) {
            return true;
        }
        self.worn.as_ref().is_none_or(now)
            && self
                .edges
                .iter()
                .zip(&self.edge_worn)
                .any(|(worn, condition)| {
                    worn.is_some_and(|worn| worn.same(edge)) && condition.as_ref().is_none_or(now)
                })
    }

    /// **How far its outlines reach past the box**, in whole logical pixels — a selection edge, a
    /// cursor ring, a measure of the widget's own, half a line through the box. Like a CSS
    /// `outline` they take no layout space; what repaints the widget reads how far they go. The
    /// box's own border is inside the box ([`border`](Self::border)) and reaches nowhere past it.
    pub fn reach(&self, theme: &heca_theme::Theme, base: &super::Base) -> f32 {
        self.edges
            .iter()
            .flatten()
            .filter(|edge| !edge.is_border())
            .map(|&edge| self.edge_reach(edge, theme, base))
            .fold(0.0, f32::max)
    }

    /// **The width of the box's own border**, in whole logical pixels — CSS `border`: drawn inside
    /// the box and part of it (`box-sizing: border-box`), so the layout lays what the widget holds
    /// out inside it. The widest of its border edges ([`Edge::is_border`]) and the border its style
    /// carries, corner brackets a touch more; 0 in `FrameStyle::None`.
    pub fn border(&self, theme: &heca_theme::Theme, base: &super::Base) -> f32 {
        self.edges
            .iter()
            .flatten()
            .chain(std::iter::once(&Edge::Style))
            .filter(|edge| edge.is_border())
            .map(|&edge| self.edge_reach(edge, theme, base))
            .fold(0.0, f32::max)
    }

    /// How far one `edge` reaches from the box's edge — inward for a border, outward for an
    /// outline.
    fn edge_reach(&self, edge: Edge, theme: &heca_theme::Theme, base: &super::Base) -> f32 {
        if !self.shows(edge) {
            return 0.0;
        }
        let width = edge.width(theme, base);
        match edge {
            Edge::Stroke => width / 2.0,
            Edge::Panel => frame_reach(theme.overlay_frame, width),
            // The box's own frame is drawn in the outline's style; a selection, a cursor ring or a
            // measure of the widget's own is a plain line whatever it is.
            Edge::Theme | Edge::Px(_) | Edge::Style | Edge::ThemeWhenStyled => {
                frame_reach(self.style, width)
            }
            Edge::Selection | Edge::Measured(_) | Edge::Token(_) => {
                frame_reach(FrameStyle::Bordered, width)
            }
        }
    }
}

/// **How wide a frame of `style` at `width` is** — the plain line for `Bordered`, the corner
/// brackets (a touch thicker than the line) for `Bracketed`, nothing for `None` or a width of 0.
/// In whole pixels, rounded up: a border is layout, and a half-pixel border puts boxes on half
/// pixels, which round one way here and the other there. The one formula for a widget's
/// [`Outline`].
pub fn frame_reach(style: FrameStyle, width: f32) -> f32 {
    if width <= 0.0 {
        return 0.0;
    }
    match style {
        FrameStyle::None => 0.0,
        FrameStyle::Bordered => width.ceil(),
        FrameStyle::Bracketed => (width + BRACKET_WIDTH_BOOST).ceil(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> heca_theme::Theme {
        heca_theme::Theme::default()
    }

    /// **An edge a widget did not declare cannot be drawn** — it is 0 wide, so nothing round a box
    /// is ever drawn without the room for it.
    #[test]
    fn an_undeclared_edge_is_no_width() {
        let base = super::super::Base::new().outline(Outline::of(Edge::Theme));
        assert!(base.outline.width(Edge::Theme, &theme(), &base) > 0.0);
        assert_eq!(base.outline.width(Edge::Selection, &theme(), &base), 0.0);
        assert_eq!(base.outline.width(Edge::Px(9.0), &theme(), &base), 0.0);
    }

    /// **The border is the widest border edge declared**, in whole pixels — the same width the
    /// paint reads, so the two never drift — and, inside the box, it reaches nowhere past it.
    #[test]
    fn the_border_is_the_widest_border_edge_it_declares() {
        let base = super::super::Base::new().outline(Outline::of(Edge::Px(2.0)).or(Edge::Px(5.5)));
        assert_eq!(base.border_width(&theme()), 6.0);
        assert_eq!(base.outline_reach(&theme()), 0.0);
        assert_eq!(base.outline.width(Edge::Px(5.5), &theme(), &base), 5.5);
    }

    /// **An outline reaches past the box and is no border** — a selection edge or a ring takes no
    /// layout space.
    #[test]
    fn an_outline_reaches_past_the_box_and_is_no_border() {
        fn ring(_: &heca_theme::Theme, _: f32) -> f32 {
            3.0
        }
        let ringed = super::super::Base::new().outline(Outline::of(Edge::Measured(ring)));
        assert_eq!(ringed.outline_reach(&theme()), 3.0);
        assert_eq!(ringed.border_width(&theme()), 0.0);
    }

    /// **Corner brackets widen the box's own border, and only that** — a cursor ring or a selection
    /// edge is a plain line whatever the style.
    #[test]
    fn brackets_widen_the_border_and_nothing_else() {
        let framed = super::super::Base::new()
            .outline(Outline::of(Edge::Px(3.0)).style(FrameStyle::Bracketed));
        assert_eq!(framed.border_width(&theme()), 3.0 + BRACKET_WIDTH_BOOST);
        fn ring(_: &heca_theme::Theme, _: f32) -> f32 {
            3.0
        }
        let ring_only = super::super::Base::new()
            .outline(Outline::of(Edge::Measured(ring)).style(FrameStyle::Bracketed));
        assert_eq!(ring_only.outline_reach(&theme()), 3.0);
    }

    /// **`FrameStyle::None` draws no edge at all**, and keeps no room.
    #[test]
    fn no_frame_style_draws_nothing() {
        let base =
            super::super::Base::new().outline(Outline::of(Edge::Px(4.0)).style(FrameStyle::None));
        assert_eq!(base.outline.width(Edge::Px(4.0), &theme(), &base), 0.0);
        assert_eq!(base.outline_reach(&theme()), 0.0);
        assert_eq!(base.border_width(&theme()), 0.0);
    }

    /// **One edge follows its own value, the others stay** — a dock's brackets while it is framed,
    /// its cursor ring always.
    #[test]
    fn an_edge_worn_while_a_value_holds_comes_and_goes_alone() {
        let framed = heca_reactive::signal(true);
        let base = super::super::Base::new().outline(
            Outline::NONE
                .or_while(Edge::Px(2.0), framed)
                .or(Edge::Px(5.5)),
        );
        assert_eq!(base.outline.width(Edge::Px(2.0), &theme(), &base), 2.0);
        heca_reactive::SignalUpdate::set(&framed, false);
        assert_eq!(
            base.outline.width(Edge::Px(2.0), &theme(), &base),
            0.0,
            "gone with its value"
        );
        assert_eq!(
            base.outline.width(Edge::Px(5.5), &theme(), &base),
            5.5,
            "the other stays"
        );
    }
}
