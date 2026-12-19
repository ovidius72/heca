//! [`Pane`] — a generic container with configurable frame decoration.
//!
//! Supports three frame modes via [`FrameStyle`]:
//!
//! | Mode | Visual |
//! |------|--------|
//! | [`FrameStyle::None`] | Background fill only — no border, no brackets |
//! | [`FrameStyle::Bordered`] | A clean border from `style.border` |
//! | [`FrameStyle::Bracketed`] | The self-contained accent corner-bracket reticle (no `style.border`) |
//!
//! Default mode is [`FrameStyle::Bordered`] — a fill-only container that
//! becomes a bordered panel once `.border(color, width)` is called.
//!
//! Use `.bracketed()` to opt into the decorative corner-accent look.
//!
//! ## Header / info bar
//!
//! A [`Pane`] carries no built-in title. The app's in-pane **info bar** is a
//! separate [`Tag`](super::Tag) chip composed *inside* the pane top (see the
//! showcase demo) — keeping the frame decoration and the
//! header strictly independent.

use crate::builders::ToneExt;
use crate::builders::{LayoutExt, Parent, StyleExt};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::style::Direction;
use crate::style::SpaceExt as _;
use crate::theme::FrameStyle;
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

#[derive(Clone, Copy, Default)]
struct FrameColors {
    idle: Option<Color>,
    active: Option<Color>,
}

impl FrameColors {
    fn for_state(self, active: bool) -> Option<Color> {
        active.then_some(self.active).flatten().or(self.idle)
    }
}

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A generic container with configurable frame decoration.
///
/// Default [`FrameStyle`] is [`FrameStyle::Bordered`] — just a fill until
/// `.border(color, width)` is supplied.
pub struct Pane {
    base: Base,
    /// Optional per-widget [`FrameStyle::Bordered`] border width override (logical
    /// px). `None` → the live `theme.border_width()` (the default, so the global
    /// BORDER control still drives every pane). `Some(w)` lets one pane carry its
    /// own frame width independent of the theme (e.g. a self-themed sidebar shell).
    border_width: Option<f32>,
    /// The frame's color, for every frame style. `None` → a `.border(color, _)` color for
    /// [`FrameStyle::Bordered`], else the theme: `border` for a border, `accent` for brackets.
    frame_colors: Signal<FrameColors>,
    /// Blur what is drawn behind the pane, by this measure at its font, before it draws.
    frost: Option<crate::style::Space>,
    /// Whether the pane is the active one ([`current`](Self::current)), followed in place.
    active: Option<heca_reactive::Signal<bool>>,
    /// The glow (spread radius, intensity) around the frame while active, in the frame's colour.
    active_glow: Option<(f32, f32)>,
}

#[heca_grid_ui_macros::props]
impl Pane {
    /// A new vertical (column) pane with the default [`FrameStyle::Bordered`].
    ///
    /// **A pane is only its frame**: no padding of its own. What it holds keeps its own distance
    /// from the frame — a terminal its `widgets.terminal.padding`, a header its inset — so a
    /// content that declares nothing sits right against the border. `.padding(x)` still sets one.
    pub fn new() -> Self {
        Self {
            base: Base::new().outline(Outline::of(Edge::Theme)),
            border_width: None,
            frame_colors: signal(FrameColors::default()),
            frost: None,
            active: None,
            active_glow: None,
        }
        .direction(Direction::Column)
        // The theme's surfaces' corner, unless it declares its own.
        .radius(heca_theme::RadiusToken::theme(heca_theme::measure!(
            border_radius
        )))
    }

    /// A horizontal (row) pane.
    pub fn row() -> Self {
        Self::new().direction(Direction::Row)
    }

    /// **The kind of border this pane draws** — none, a continuous line, or the corner-bracket
    /// reticle. It is a border *style*, the way CSS `border-style` is, which is why it is not
    /// called `frame`: a caller who reads `.frame(..)` has to go and find out what a frame is.
    ///
    /// It is `border_style` and **not** `border` because
    /// [`StyleExt::border`] already takes the colour and the
    /// width. CSS splits the three for the same reason.
    ///
    /// Takes [`FrameStyle`] — the theme's own vocabulary, which
    /// [`Overlay`](crate::widgets::Overlay) already uses for its edge, and which the app's
    /// `[appearance] border_style` converts into. So a config value goes straight in and no
    /// caller translates:
    ///
    /// The app's `[appearance] border_style` converts into it, so a config value goes in with
    /// nothing to translate:
    ///
    /// ```ignore
    /// Pane::new().border_style(appearance.effective_pane_border_style().into())
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn border_style(mut self, style: FrameStyle) -> Self {
        self.frame_in(style);
        self
    }

    /// Shorthand: set frame to [`FrameStyle::Bordered`].
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub fn bordered(mut self) -> Self {
        self.frame_in(FrameStyle::Bordered);
        self
    }

    /// Shorthand: set frame to [`FrameStyle::Bracketed`].
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub fn bracketed(mut self) -> Self {
        self.frame_in(FrameStyle::Bracketed);
        self
    }

    /// Shorthand: set frame to [`FrameStyle::None`].
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub fn frameless(mut self) -> Self {
        self.frame_in(FrameStyle::None);
        self
    }

    /// **Blur what is behind the pane** by `radius` — a step of the theme's rhythm, a theme
    /// measure by name, or the user's own measure — in scene order, so it blurs what lies under it
    /// and nothing of what comes after, its own content included. A radius of nothing blurs
    /// nothing. The same effect as [`Overlay::blur`](crate::widgets::Overlay::blur), one name for
    /// both. Takes an `Option` too: `None` leaves it as it was, so a pane that is only sometimes
    /// frosted writes `.blur(radius)` with no branch around it. A live radius becoming `None`
    /// clears the frost without replacing the pane or its children.
    ///
    /// ```ignore
    /// Pane::new().blur(Spacing::S3)            // a step, scaled with the font
    /// Pane::new().blur(look.frost())           // Option<Space>: a tiled pane has none
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn blur<M>(
        mut self,
        radius: impl crate::builders::IntoLive<Option<crate::style::Space>, Option<M>>,
    ) -> Self {
        crate::builders::live_option::bind(
            &mut self,
            crate::builders::live_option::Property::Blur,
            radius.into_live(),
            |pane, radius| pane.frost = radius,
        );
        self
    }

    /// **The frame's color**, whatever its style: the border of [`FrameStyle::Bordered`] and the
    /// brackets of [`FrameStyle::Bracketed`]. Unset, a border takes the theme `border` color and
    /// brackets the theme `accent`.
    ///
    /// Takes an `Option` too: `None` leaves the colour as it was, so a frame whose colour may be
    /// unset writes `.border_color(color)` with no branch around it. A live colour becoming
    /// `None` removes this override; the normal frame colour is used again.
    #[heca_grid_ui_macros::prop]
    pub fn border_color<M>(
        mut self,
        color: impl crate::builders::IntoLive<Option<Color>, Option<M>>,
    ) -> Self {
        crate::builders::live_option::bind(
            &mut self,
            crate::builders::live_option::Property::BorderColor,
            color.into_live(),
            |pane, color| pane.frame_colors.update(|colors| colors.idle = color),
        );
        self
    }

    /// **The frame's width** (logical px), whatever its style: the border of
    /// [`FrameStyle::Bordered`] and the line under the brackets of [`FrameStyle::Bracketed`].
    /// Unset, the frame follows the theme's `border_width`. The width in `.border(color, width)` is
    /// not used — this is the builder that sets it.
    ///
    /// ```ignore
    /// Pane::new().bracketed().border_width(2.0)
    /// ```
    #[heca_grid_ui_macros::host_only("unsupported argument type (impl Into<Option<f32>>)")]
    pub fn border_width(mut self, width: impl Into<Option<f32>>) -> Self {
        self.border_width = width.into();
        self.frame_in(self.base.outline.frame_style());
        self
    }

    /// **Whether this is the active pane** — the one the keyboard is in. The pane follows it in
    /// place, nothing rebuilt: its frame takes the `active_*` colour and glow — one width whatever
    /// the state, so a change of focus moves nothing — what it holds is tinted with that colour,
    /// and it is where the keyboard lands when nothing inside holds it.
    ///
    /// ```ignore
    /// Pane::new()
    ///     .border_color(idle).active_border_color(lit)
    ///     .border_width(2.0)
    ///     .active_glow(12.0, 0.6)
    ///     .active(move || focused.get() == Some(id))
    /// ```
    ///
    /// No DOM attribute; ARIA `aria-current`.
    #[heca_grid_ui_macros::host_only("unsupported argument type (impl IntoLive<bool>)")]
    pub fn current(mut self, active: impl crate::builders::IntoLive<bool>) -> Self {
        let active = active.into_live();
        let followed = heca_reactive::signal(active.now_untracked());
        active.paint_in(followed, &mut self.base);
        self.active = Some(followed);
        // The active pane is where the keyboard lands when nothing inside holds it: the same value.
        self.base.focus_fallback = followed;
        let colors = self.frame_colors;
        self.content_style(move |_, _| {
            let style = crate::component::ContentStyle::new();
            match colors.get_untracked().for_state(followed.get_untracked()) {
                Some(color) => style.accent(color),
                None => style,
            }
        })
    }

    /// **The frame's colour while the pane is [`current`](Self::current)**; unset, it keeps
    /// [`border_color`](Self::border_color). `None` leaves it as it was.
    #[heca_grid_ui_macros::host_only("pairs with `active`, which follows a live value")]
    pub fn active_border_color(self, color: impl Into<Option<Color>>) -> Self {
        if let Some(color) = color.into() {
            self.frame_colors
                .update(|colors| colors.active = Some(color));
        }
        self
    }

    /// **A glow around the frame while the pane is [`current`](Self::current)**, in the frame's
    /// colour: its spread `radius` (logical px) and its `intensity`.
    #[heca_grid_ui_macros::host_only("takes two values — a property carries one")]
    pub fn active_glow(mut self, radius: f32, intensity: f32) -> Self {
        self.active_glow = Some((radius, intensity));
        self
    }
}

impl Pane {
    /// Whether it is the active pane now.
    fn is_active(&self) -> bool {
        self.active.is_some_and(|active| active.get_untracked())
    }

    /// The frame colour it names for its state now, if it names one.
    fn named_frame_color(&self) -> Option<Color> {
        self.frame_colors
            .get_untracked()
            .for_state(self.is_active())
    }

    /// **Its frame's edge — one, whatever its state**: the width it names (`.border_width(..)`),
    /// else the theme's. The active pane is told apart by colour and glow, never by width, so a
    /// change of focus moves nothing. The width a `.border(color, width)` carries is not used on
    /// purpose: a number written when the pane is built must not outlive a change of the global
    /// border control.
    fn edge(&self) -> Edge {
        self.border_width.map_or(Edge::Theme, Edge::Px)
    }

    /// Declare its frame: its [`edge`](Self::edge), drawn in `style`.
    fn frame_in(&mut self, style: FrameStyle) {
        self.base.outline = Outline::of(self.edge()).style(style);
    }

    /// The glow around its frame now. A pane that follows [`current`](Self::current) wears the
    /// active glow, in the frame's colour, while it is active and none otherwise; any other pane
    /// its explicit `.glow(..)`. `None` leaves the theme's rest glow, added at paint.
    fn glow(&self) -> Option<crate::scene::Glow> {
        if self.active.is_none() {
            return self.base.style.visual.glow;
        }
        self.is_active()
            .then_some(self.active_glow.zip(self.named_frame_color()))
            .flatten()
            .map(|((radius, intensity), color)| crate::scene::Glow {
                color,
                radius,
                intensity,
            })
    }

    /// Its fill, its frame (border, glow, brackets) and what it holds, in the hue already published.
    fn paint_framed(&self, cx: &mut PaintCx) {
        let b = self.base.bounds;
        let fill = self.base.style.visual.fill_in(cx.theme());

        let radius = self.radius(cx.theme());
        // Surface glow: an explicit `.glow(..)` (StyleExt) wins; otherwise the
        // theme rest glow (`PaintCx::rest_glow`) gives the pane the shared neon
        // identity at rest, scaled by the `glow_size` setting.
        let glow = self.glow().or_else(|| {
            cx.rest_glow(metrics().pane.glow_radius.resolve(self.base.font) * metrics().pane.glow)
        });

        if let Some(frost) = self.frost.map(|frost| frost.resolve(self.base.font))
            && frost > 0.0
        {
            cx.backdrop_blur(b, frost, radius, 1.0);
        }
        // **The fill goes under the children; the frame goes over them.** A pane holds content that
        // paints after it (a terminal), so a border drawn here would sit beneath what it frames.
        // The frame — border, glow, brackets — is asked for now and painted after the children, by
        // `PaintCx::outline`.
        if let Some(f) = fill {
            cx.rect(b, f, None, radius, None);
        }
        // The border is drawn inside the box (`box-sizing: border-box`), so no clip of the box cuts
        // it. The glow is not given room — it may overflow — so no container holding the pane cuts
        // the glow where the pane lies inside it.
        let reach = glow.map_or(0.0, |g| g.radius.max(0.0));
        cx.frame(b, reach, |cx| match self.base.outline.frame_style() {
            FrameStyle::None => {
                // No border, no brackets: only the glow around the fill.
                if fill.is_some() {
                    cx.rect(b, Color::TRANSPARENT, None, radius, glow);
                }
            }
            FrameStyle::Bordered => {
                // A clean border: the colour and width the pane names, else the theme's, read at
                // paint time so a theme change shows at once. Gone at width 0.
                let color = self
                    .named_frame_color()
                    .or(self.base.style.visual.border.map(|bd| bd.color))
                    .unwrap_or(cx.theme().colors.border);
                let border = cx.edge(&self.base, self.edge(), color);
                if fill.is_some() || border.is_some() {
                    cx.rect(b, Color::TRANSPARENT, border, radius, glow);
                }
            }
            FrameStyle::Bracketed => {
                // The frame is the self-contained corner-bracket reticle drawn by
                // `bracket_frame` (bright rounded corners + a dimmed continuous line) — matching
                // Modal/Toast. Drawing a full `style.border` here too would wash the reticle into
                // a plain border (indistinguishable from `Bordered`). The per-widget
                // `.border_width(w)`/`.radius(r)` overrides size the reticle (else the theme
                // drives it), so a self-themed surface (e.g. the sidebar) controls its bracket
                // thickness + corner rounding too.
                if fill.is_some() {
                    cx.rect(b, Color::TRANSPARENT, None, radius, glow);
                }
                let width = cx.edge_width(&self.base, self.edge());
                let color = self.named_frame_color().unwrap_or_else(|| cx.accent());
                cx.bracket_frame_with(b, color, width, radius);
            }
        });
    }

    /// Its corner radius: the theme's surfaces' corner unless it declares its own.
    fn radius(&self, theme: &crate::theme::Theme) -> f32 {
        self.base.corner(theme)
    }
}

impl Component for Pane {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        self.paint_framed(cx);
    }

    /// Cut to its own round corners, the ones its frame is drawn with.
    fn children_clip(&self, theme: &crate::theme::Theme) -> Option<crate::scene::Rounded> {
        self.children_clip_rect().map(|rect| crate::scene::Rounded {
            rect,
            radius: self.radius(theme),
        })
    }
}

impl Default for Pane {
    fn default() -> Self {
        Self::new()
    }
}

impl StyleExt for Pane {}
impl Parent for Pane {}

#[cfg(test)]
mod tests;
