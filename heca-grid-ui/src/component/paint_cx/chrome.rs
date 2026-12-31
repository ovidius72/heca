//! **The shared look**: flashes, drag marks, disabled dimming, bracket frames and a widget's base.

use super::*;
use crate::layout::metrics;
use crate::style::SpaceExt as _;

impl<'a> PaintCx<'a> {
    /// Queue a theme-tinted "press flash" overlay over `rect`. `amount` is the
    /// flash strength in `0.0..=1.0` (see [`crate::FlashHandle`]);
    /// `radius` must match the widget's corner radius so the overlay follows a
    /// rounded shape instead of poking square corners past it.
    pub fn flash(&mut self, rect: Rectangle, amount: f32, radius: f32) {
        if amount <= 0.0 {
            return;
        }
        let a = (amount.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.rect(
            rect,
            self.theme.colors.foreground.with_alpha(a),
            None,
            radius,
            None,
        );
    }

    /// Draw the **drag ghost** — the small labelled chip that follows the cursor
    /// during a drag. Theme-driven: an accent-filled rounded rect with the label in
    /// the background color, painted on the **overlay layer** so it sits above all
    /// chrome. `rect` is the chip's bounds (the app positions it at the cursor). Its
    /// measures are the theme's `widgets.drag`.
    ///
    /// When `swap` is true the chip gains an inset **double frame** — the same motif
    /// as [`swap_indicator`](Self::swap_indicator) — so the cursor-following chip tells
    /// the user this drag is an **exchange**, not a move (there is no OS "swap" cursor).
    pub fn drag_ghost(&mut self, rect: Rectangle, text: &str, swap: bool) {
        let measures = metrics();
        let drag = &measures.drag;
        let (bg, radius, base) = (
            self.theme.colors.background,
            self.theme.border_radius(),
            self.theme.font_size(),
        );
        let font = (rect.size.h as f32 * drag.ghost_font_share).clamp(
            drag.ghost_font_min.resolve(base),
            drag.ghost_font_max.resolve(base),
        );
        self.with_overlay(|cx| {
            let accent = cx.accent();
            cx.rect(
                rect,
                accent.with_alpha(drag.ghost_fill_alpha as u8),
                None,
                radius,
                None,
            );
            cx.outline_mark(rect, accent, drag.mark_width.resolve(base), radius);
            if swap {
                cx.swap_frame(rect, bg.with_alpha(drag.ghost_inner_alpha as u8), radius);
            }
            cx.text(rect, text, bg, font, TextAlign::Center, TextStyle::REGULAR);
        });
    }

    /// Draw a **drop indicator** over a target's `bounds`: an accent insertion line
    /// for [`DropSide::Before`]/[`After`](DropSide), or an accent wash + outline for
    /// [`DropSide::Onto`]. Theme-driven (derives from `accent` and `widgets.drag`).
    ///
    /// The line lies across the way the list runs ([`Flow`](crate::drag::Flow)): along the top or
    /// bottom edge in a column, down the left or right edge in a row.
    pub fn drop_indicator(&mut self, bounds: Rectangle, side: DropSide, flow: crate::drag::Flow) {
        let measures = metrics();
        let drag = &measures.drag;
        let base = self.theme.font_size();
        let accent = self.accent();
        let radius = self.theme.border_radius();
        match side {
            DropSide::Onto => {
                self.rect(
                    bounds,
                    accent.with_alpha(drag.onto_wash_alpha as u8),
                    None,
                    radius,
                    None,
                );
                self.outline_mark(bounds, accent, drag.mark_width.resolve(base), radius);
            }
            DropSide::Before | DropSide::After => {
                use crate::drag::Flow;
                let thickness = f64::from(drag.line_width.resolve(base));
                let half = thickness / 2.0;
                let (right, bottom) = (
                    bounds.loc.x + bounds.size.w - half,
                    bounds.loc.y + bounds.size.h - half,
                );
                let (left, top) = (bounds.loc.x - half, bounds.loc.y - half);
                // The edge *before* sits at the start of the way the list runs.
                let line = match (flow, side == DropSide::Before) {
                    (Flow::Down, true) | (Flow::Up, false) => {
                        (bounds.loc.x, top, bounds.size.w, thickness)
                    }
                    (Flow::Down, false) | (Flow::Up, true) => {
                        (bounds.loc.x, bottom, bounds.size.w, thickness)
                    }
                    (Flow::Right, true) | (Flow::Left, false) => {
                        (left, bounds.loc.y, thickness, bounds.size.h)
                    }
                    (Flow::Right, false) | (Flow::Left, true) => {
                        (right, bounds.loc.y, thickness, bounds.size.h)
                    }
                };
                let (x, y, w, h) = line;
                self.rect(
                    Rectangle::new(Point::new(x, y), Size::new(w, h)),
                    accent,
                    None,
                    drag.line_radius.resolve(base),
                    None,
                );
            }
        }
    }

    /// Draw a **swap indicator** over a target's whole `bounds` — for an *exchange*
    /// gesture (Shift+drag) where the entire target is swapped with the source. There
    /// is no before/after for a swap, so this deliberately draws a whole-item **double
    /// accent frame** (+ faint wash) instead of [`drop_indicator`](Self::drop_indicator)'s
    /// insertion line or `Onto` wash — a distinct cue that the whole item is the target.
    /// Theme-driven (derives from `accent`, `radius`, `border_width` and `widgets.drag`).
    pub fn swap_indicator(&mut self, bounds: Rectangle) {
        let measures = metrics();
        let drag = &measures.drag;
        let base = self.theme.font_size();
        let accent = self.accent();
        let radius = self.theme.border_radius();
        // Faint wash + bold outer frame.
        self.rect(
            bounds,
            accent.with_alpha(drag.swap_wash_alpha as u8),
            None,
            radius,
            None,
        );
        let outer = (self.theme.border_width() * drag.swap_outer_share)
            .max(drag.swap_outer_floor.resolve(base));
        self.outline_mark(bounds, accent, outer, radius);
        // An inset second line reads as a "double frame" (swap the whole item), apart from the
        // single outline of `Onto`.
        self.swap_frame(
            bounds,
            accent.with_alpha(drag.swap_inner_alpha as u8),
            radius,
        );
    }

    /// An outline of `width` in `color` round `rect` — a drag's mark.
    fn outline_mark(&mut self, rect: Rectangle, color: Color, width: f32, radius: f32) {
        self.outlined(rect, Color::TRANSPARENT, color, width, radius, None);
    }

    /// **`rect` filled with `fill` and a line of `width` in `color` just outside it** — CSS
    /// `outline`, taking no room: a mark drawn over a box that is not the box's own frame — a press
    /// flash, a drag mark, a hint's keycap floating over what it names. A widget's own frame is
    /// the edge it declares, built by [`edge`](Self::edge). A width of 0 draws no line.
    pub fn outlined(
        &mut self,
        rect: Rectangle,
        fill: Color,
        color: Color,
        width: f32,
        radius: f32,
        glow: Option<Glow>,
    ) {
        let line = (width > 0.0).then(|| Border::outside(color, width));
        self.rect(rect, fill, line, radius, glow);
    }

    /// The swap's second frame, in `color`, inset in `rect` by the theme's `widgets.drag`.
    fn swap_frame(&mut self, rect: Rectangle, color: Color, radius: f32) {
        let measures = metrics();
        let drag = &measures.drag;
        let base = self.theme.font_size();
        let inset = drag.swap_inset.resolve(base);
        let inner = rect.padded(heca_theme::Padding::uniform(f64::from(inset)));
        self.outlined(
            inner,
            Color::TRANSPARENT,
            color,
            drag.swap_inner_width.resolve(base),
            (radius - inset).max(0.0),
            None,
        );
    }

    /// Dim `rect` with a background-colored scrim — the standard look for a
    /// **disabled** widget. `radius` must match the widget's corner radius so the
    /// scrim follows its rounded shape. DRY: every widget reuses this instead of
    /// dimming each color by hand.
    pub fn dim(&mut self, rect: Rectangle, radius: f32) {
        let a = (DISABLED_SCRIM * 255.0).round() as u8;
        self.rect(
            rect,
            self.theme.colors.background.with_alpha(a),
            None,
            radius,
            None,
        );
    }

    /// Draw the prominent **flat corner-bracket frame** used by container chrome
    /// ([`Pane`](crate::widgets::Pane), [`DockFrame`](crate::widgets::DockFrame)):
    /// a subtle continuous accent line tracing the full rounded perimeter, with
    /// bright thick accent **corners** (rounded arc + a short straight arm along
    /// each edge) layered on top — the Tron reticle. DRY: the frame is defined
    /// once here instead of per-widget.
    ///
    /// The width is the widget's [`Edge::Theme`] — what its
    /// outline declares, so the room kept is the frame drawn — and the radius the theme's: at width
    /// 0 the frame draws **nothing**, consistent with every other widget's border gate. For a
    /// surface that carries its own width/radius (e.g. a self-themed sidebar shell), use
    /// [`bracket_frame_with`](Self::bracket_frame_with).
    pub fn bracket_frame(&mut self, base: &Base, rect: Rectangle) {
        let radius = self.theme.border_radius();
        let border_width = self.edge_width(base, crate::component::Edge::Theme);
        let accent = self.accent();
        self.bracket_frame_with(rect, accent, border_width, radius);
    }

    /// [`bracket_frame`](Self::bracket_frame) with an explicit `color`, `border_width` and
    /// corner `radius`, independent of the theme — so one surface can color and size its own
    /// reticle (the per-widget `Pane::border_color`/`border_width`/radius overrides).
    /// `border_width <= 0.0` ⇒ no frame.
    pub fn bracket_frame_with(
        &mut self,
        rect: Rectangle,
        color: Color,
        border_width: f32,
        radius: f32,
    ) {
        // Borders off (`border_width == 0`) ⇒ no frame at all, like every other
        // widget. A container that needs definition without a border should carry
        // a fill, not a forced hairline.
        if border_width <= 0.0 {
            return;
        }
        let b = rect;

        // Subtle continuous line tracing the whole rounded perimeter — the
        // dimmed "midsection" that the bright corners sit on top of.
        self.rect(
            b,
            Color::TRANSPARENT,
            Some(Border::inside(
                color.with_alpha(BRACKET_DIM_ALPHA),
                border_width,
            )),
            radius,
            None,
        );

        // Bright thick corner brackets. The border is a band just INSIDE the rect
        // edge (the box's own border), carrying the theme corner radius — so
        // redrawing that same border clipped to a corner-sized box yields a bright
        // *rounded* corner plus a short straight arm along each edge, without
        // faking the rounding. `keep` is the bright span from each corner (rounded
        // arc + `BRACKET_ARM_LEN`), inside the box.
        let bracket_width = border_width + crate::component::outline::BRACKET_WIDTH_BOOST;
        let keep = f64::from(radius + BRACKET_ARM_LEN);
        let (x, y, w, h) = (b.loc.x, b.loc.y, b.size.w, b.size.h);
        let bright = Border::inside(color, bracket_width);

        let corners = [
            Point::new(x, y),                       // top-left
            Point::new(x + w - keep, y),            // top-right
            Point::new(x, y + h - keep),            // bottom-left
            Point::new(x + w - keep, y + h - keep), // bottom-right
        ];
        for loc in corners {
            self.with_clip(Rectangle::new(loc, Size::new(keep, keep)), |cx| {
                cx.rect(b, Color::TRANSPARENT, Some(bright), radius, None);
            });
        }
    }

    /// **The border its style carries** (`.border(color, width)`), built by the one door
    /// ([`edge`](Self::edge)) as the widget's [`Edge::Style`] —
    /// `None` without one.
    pub fn style_border(&self, base: &Base) -> Option<Border> {
        let color = base.style.visual.border?.color;
        self.edge(base, crate::component::Edge::Style, color)
    }

    /// Paint the shared chrome for a component's base (background/border/glow).
    pub fn paint_base(&mut self, base: &Base) {
        // No box of its own, nothing of a box to draw (CSS `display: contents`).
        if base.is_contents() {
            return;
        }
        let s = &base.style;
        let fill = s.visual.fill_in(self.theme());
        if fill.is_none() && s.visual.border.is_none() && s.visual.glow.is_none() {
            return;
        }
        self.rect(
            base.bounds,
            fill.unwrap_or(Color::TRANSPARENT),
            self.style_border(base),
            base.corner(self.theme()),
            s.visual.glow,
        );
    }

    /// The theme-driven **rest glow** a widget surface carries before any
    /// hover/focus/active state: color from the theme's `glow` token, intensity
    /// from `interaction.control_rest_glow` (`None` when that token is `0` — the
    /// flat look), halo radius supplied by the caller (each widget scales its own).
    /// This is the single definition every widget shares, so the whole library
    /// honors the `glow_size` setting at rest uniformly (the returned glow runs
    /// through `scaled_glow` in `rect` like every other).
    /// Widgets add their own gates on top (a disabled control never halos); a
    /// tone-following widget (e.g. a destructive button) overrides the color.
    pub fn rest_glow(&self, radius: f32) -> Option<Glow> {
        let i = self.theme.colors.interaction.control_rest_glow;
        (i > 0).then_some(Glow {
            color: self.theme.colors.glow,
            radius,
            intensity: i as f32 / 255.0,
        })
    }

    /// Scale a glow by the theme's `glow_size` token (the **sole** owner of glow:
    /// presence + halo radius). `intensity` is intentionally *not* applied here —
    /// it controls only the scanline/CRT overlay — so the two settings no longer
    /// overlap. `GlowLevel::None` drops the glow entirely.
    ///
    /// **What it scales is each widget's own measure**, and those numbers are intended: one halo
    /// does not suit every surface (a dialog's would swallow a status dot), so a widget keeps its
    /// own radius and strength, marked `// Per-widget glow, intended` where it is written — see
    pub(super) fn scaled_glow(&self, glow: Option<Glow>) -> Option<Glow> {
        // `GlowLevel` (theme/config `glow_size`) owns BOTH dimensions of glow:
        // `radius_scale` (halo size) and `strength_scale` (alpha). Apply both here —
        // the single chokepoint — so every widget's glow tracks the config uniformly
        // instead of baking a fixed intensity. `Medium` (default) is 1.0×, so this is
        // a no-op for the default theme; `none` drops glow entirely.
        let radius = self.theme.colors.glow_size.radius_scale();
        let strength = self.theme.colors.glow_size.strength_scale();
        glow.filter(|_| radius > 0.0).map(|g| Glow {
            radius: g.radius * radius,
            intensity: g.intensity * strength,
            ..g
        })
    }
}
