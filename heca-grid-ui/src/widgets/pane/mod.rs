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

use crate::builders::{LayoutExt, Parent, StyleExt};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx, paint_child};
use crate::layout::metrics;
use crate::reactive::SignalGet;
use crate::style::Direction;
use crate::style::SpaceExt as _;
use crate::theme::FrameStyle;

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A generic container with configurable frame decoration.
///
/// Default [`FrameStyle`] is [`FrameStyle::Bordered`] — just a fill until
/// `.border(color, width)` is supplied.
pub struct Pane {
    base: Base,
    frame: FrameStyle,
    /// Optional per-widget [`FrameStyle::Bordered`] border width override (logical
    /// px). `None` → the live `theme.border_width()` (the default, so the global
    /// BORDER control still drives every pane). `Some(w)` lets one pane carry its
    /// own frame width independent of the theme (e.g. a self-themed sidebar shell).
    border_width: Option<f32>,
    /// The frame's color, for every frame style. `None` → a `.border(color, _)` color for
    /// [`FrameStyle::Bordered`], else the theme: `border` for a border, `accent` for brackets.
    border_color: Option<Color>,
    /// Blur what is drawn behind the pane, by this many logical px, before it draws.
    frost: Option<f32>,
    /// Whether the pane is the active one ([`active`](Self::active)), followed in place.
    active: Option<crate::reactive::Signal<bool>>,
    /// The frame's colour while active; `None` keeps [`border_color`](Self::border_color).
    active_border_color: Option<Color>,
    /// The frame's width while active; `None` keeps [`border_width`](Self::border_width).
    active_border_width: Option<f32>,
    /// The glow (spread radius, intensity) around the frame while active, in the frame's colour.
    active_glow: Option<(f32, f32)>,
}

#[heca_grid_ui_macros::props]
impl Pane {
    /// A new vertical (column) pane with the default [`FrameStyle::Bordered`].
    /// Content is inset by `widgets.pane.padding` by default — override with `.padding(x)`.
    pub fn new() -> Self {
        let mut base = Base::new();
        base.style.layout.direction = Direction::Column;
        base.style.layout.padding = crate::style::Space::theme("widgets.pane.padding");
        Self {
            base,
            frame: FrameStyle::Bordered,
            border_width: None,
            border_color: None,
            frost: None,
            active: None,
            active_border_color: None,
            active_border_width: None,
            active_glow: None,
        }
    }

    /// A horizontal (row) pane.
    pub fn row() -> Self {
        let mut pane = Self::new();
        pane.base.style.layout.direction = Direction::Row;
        pane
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
        self.frame = style;
        self
    }

    /// Shorthand: set frame to [`FrameStyle::Bordered`].
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub fn bordered(mut self) -> Self {
        self.frame = FrameStyle::Bordered;
        self
    }

    /// Shorthand: set frame to [`FrameStyle::Bracketed`].
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub fn bracketed(mut self) -> Self {
        self.frame = FrameStyle::Bracketed;
        self
    }

    /// Shorthand: set frame to [`FrameStyle::None`].
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub fn frameless(mut self) -> Self {
        self.frame = FrameStyle::None;
        self
    }

    /// **Blur what is behind the pane** by `radius` logical px, in scene order, so it blurs what
    /// lies under it and nothing of what comes after — its own content included. The same effect
    /// as [`Overlay::blur`](crate::widgets::Overlay::blur), one name for both.
    #[heca_grid_ui_macros::prop]
    pub fn blur(mut self, radius: f32) -> Self {
        self.frost = (radius > 0.0).then_some(radius);
        self
    }

    /// **The frame's color**, whatever its style: the border of [`FrameStyle::Bordered`] and the
    /// brackets of [`FrameStyle::Bracketed`]. Unset, a border takes the theme `border` color and
    /// brackets the theme `accent`.
    ///
    /// Takes an `Option` too: `None` leaves the colour as it was, so a frame whose colour may be
    /// unset writes `.border_color(color)` with no branch around it.
    #[heca_grid_ui_macros::prop]
    pub fn border_color(mut self, color: impl Into<Option<Color>>) -> Self {
        if let Some(color) = color.into() {
            self.border_color = Some(color);
        }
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
        self
    }

    /// **Whether this is the active pane** — the one the keyboard is in. The pane follows it in
    /// place, nothing rebuilt: its frame takes the `active_*` colour, width and glow, what it holds
    /// is tinted with that colour, and it is where the keyboard lands when nothing inside holds it.
    ///
    /// ```ignore
    /// Pane::new()
    ///     .border_color(idle).active_border_color(lit)
    ///     .border_width(1.0).active_border_width(2.0)
    ///     .active_glow(12.0, 0.6)
    ///     .active(move || focused.get() == Some(id))
    /// ```
    ///
    /// No DOM attribute; ARIA `aria-current`.
    #[heca_grid_ui_macros::host_only("unsupported argument type (impl IntoBoolValue)")]
    pub fn current(mut self, active: impl crate::builders::IntoBoolValue) -> Self {
        let active = active.into_bool_value();
        let followed = crate::reactive::signal(active.now_untracked());
        active.paint_in(followed, &mut self.base);
        self.active = Some(followed);
        // The active pane is where the keyboard lands when nothing inside holds it: the same value.
        self.base.focus_fallback = followed;
        self
    }

    /// The old name of [`current`](Self::current), kept so code and descriptions written against it
    /// still work. `current` is the web name: ARIA `aria-current`.
    #[deprecated(note = "renamed `current`")]
    #[heca_grid_ui_macros::host_only("unsupported argument type (impl IntoBoolValue)")]
    pub fn active(self, active: impl crate::builders::IntoBoolValue) -> Self {
        self.current(active)
    }

    /// **The frame's colour while the pane is [`active`](Self::active)**; unset, it keeps
    /// [`border_color`](Self::border_color). `None` leaves it as it was.
    #[heca_grid_ui_macros::host_only("pairs with `active`, which follows a live value")]
    pub fn active_border_color(mut self, color: impl Into<Option<Color>>) -> Self {
        if let Some(color) = color.into() {
            self.active_border_color = Some(color);
        }
        self
    }

    /// **The frame's width while the pane is [`active`](Self::active)** (logical px); unset, it
    /// keeps [`border_width`](Self::border_width).
    #[heca_grid_ui_macros::host_only("unsupported argument type (impl Into<Option<f32>>)")]
    pub fn active_border_width(mut self, width: impl Into<Option<f32>>) -> Self {
        self.active_border_width = width.into();
        self
    }

    /// **A glow around the frame while the pane is [`active`](Self::active)**, in the frame's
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
        if self.is_active() {
            self.active_border_color.or(self.border_color)
        } else {
            self.border_color
        }
    }

    /// Its frame's width: the one it names for its state (`.active_border_width(..)` while active,
    /// else `.border_width(..)`), else the theme's. The width a `.border(color, width)` carries is
    /// not used on purpose: a number written when the pane is built must not outlive a change of the
    /// global border control.
    fn frame_width(&self, theme: &crate::theme::Theme) -> f32 {
        self.is_active()
            .then_some(self.active_border_width)
            .flatten()
            .or(self.border_width)
            .unwrap_or(theme.border_width())
    }

    /// The glow around its frame now. A pane that follows [`active`](Self::active) wears the
    /// active glow, in the frame's colour, while it is active and none otherwise; any other pane its
    /// explicit `.glow(..)`. `None` leaves the theme's rest glow, added at paint.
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

        if let Some(frost) = self.frost {
            cx.backdrop_blur(b, frost, radius, 1.0);
        }
        // **The fill goes under the children; the frame goes over them.** A pane holds content that
        // paints after it (a terminal), so a border drawn here would sit beneath what it frames.
        // The frame — border, glow, brackets — is asked for now and painted after the children, by
        // `PaintCx::outline`.
        if let Some(f) = fill {
            cx.rect(b, f, None, radius, None);
        }
        cx.outline(|cx| match self.frame {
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
                let width = self.frame_width(cx.theme());
                let border = (width > 0.0).then_some(crate::scene::Border { color, width });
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
                let width = self.frame_width(cx.theme());
                let color = self.named_frame_color().unwrap_or_else(|| cx.accent());
                cx.bracket_frame_with(b, color, width, radius);
            }
        });

        for child in &self.base.children {
            paint_child(child.as_ref(), cx);
        }
    }

    /// Its corner radius: its own when it sets one, else the theme's.
    fn radius(&self, theme: &crate::theme::Theme) -> f32 {
        if self.base.style.visual.radius > 0.0 {
            self.base.style.visual.radius
        } else {
            theme.border_radius()
        }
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
        if !self.base.visible.get_untracked() {
            return;
        }
        // A pane that follows `active` tints what it holds with its frame's colour for its state
        // now, read here so a change shows on the next frame with nothing stored or rebuilt.
        match self.active.and(self.named_frame_color()) {
            Some(color) => cx.with_accent(color, |cx| self.paint_framed(cx)),
            None => self.paint_framed(cx),
        }
    }

    /// Cut to its own round corners, the ones its frame is drawn with.
    fn children_clip(&self, theme: &crate::theme::Theme) -> Option<crate::scene::Rounded> {
        self.base.clip_children.then(|| crate::scene::Rounded {
            rect: self.base.bounds,
            radius: self.radius(theme),
        })
    }
}

impl Default for Pane {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutExt for Pane {}
impl StyleExt for Pane {}
impl Parent for Pane {}

#[cfg(test)]
mod tests;
