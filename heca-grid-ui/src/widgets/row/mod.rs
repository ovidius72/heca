//! [`Row`] — a **focusable, clickable container** for arbitrary composed content.
//!
//! It provides the interactive chrome — hover tint, active (selected) state with an
//! [`ActiveMarker`], press flash, focus ring, and `on_activate` (mouse + Enter/Space) — and holds
//! **any** children (a [`Label`](super::Label) after an [`Icon`](super::Icon), a
//! [`Badge`](super::Badge) at the end, a multi-line card, …). [`RowVariant::List`] is a list's
//! row: the inset, the gap and the bold-while-current text a list asks for.
//!
//! An optional persistent background (via [`StyleExt`]) is painted *under* the
//! interactive hover/active overlay — e.g. a state tint that stays while the
//! selection highlight layers on top.

use crate::builders::{LayoutExt, Parent, StyleExt, ToneExt};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Align, Direction, Space, Spacing};
use crate::widgets::ActiveMarker;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, signal};

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// **Where a list row's content starts and ends**, from its own edges — a
/// [`List`](RowVariant::List) row's room at the sides. A part laid beside list rows (a frame's
/// header actions) ends here too, so it lines up with the rows under it.
pub(crate) const LIST_INSET: Spacing = Spacing::S3;

/// **A row's own background at rest** — a look taken from the theme, so a list of cards is written
/// as `Row::new().variant(RowVariant::Tinted)` instead of a background, a radius and a padding at
/// every call site. Anything set by hand (`.background(..)`, `.radius(..)`, `.padding(..)`) wins
/// over it, so a variant is a starting point, never a cage; a new variant is added only when the
/// same look is wanted in more than one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum RowVariant {
    /// No background: only the states (active, cursor, hover) show. The default.
    #[default]
    Plain,
    /// **A veil**: the theme's text colour at `card_background_alpha`, the controls' corner radius
    /// and `Sm` air inside — a card that lifts just off a dock's background (the workspaces dock's
    /// pane rows).
    Tinted,
    /// **A solid box**: the theme's `surface`, the same corners, `Xs` air inside — a card that has
    /// to read as an object over something busy (the exposé's map of panes).
    ///
    /// A card is the size of a pane, so its three states differ in **kind**: **active** (where you
    /// are) fills the card with the theme's selected colour, the **cursor** (where Enter goes) is
    /// the accent outline every row's cursor wears, and **previous** fills it with the theme's
    /// card-sized neutral mark (`card_previous_background`, a lift towards the text colour) — an
    /// accent fill, an accent outline and a grey fill, never two of the same.
    Filled,
    /// **A row of a list** — a dock's title row, a group's header, an entry: no background, room
    /// at the sides where a list's content starts (`S3`) and a share of its own font above and
    /// below (`widgets.item.padding_y`), its parts `S2` apart, and **its text bold while it is the
    /// current row** — published, so every text inside that declares no weight of its own takes it
    /// (CSS `font-weight` inheritance), measured bold so nothing is cut.
    ///
    /// ```ignore
    /// Row::new().variant(RowVariant::List).current(here).on_click(open).child([
    ///     Icon::new(Glyph::Folder),
    ///     Label::new("src"),
    ///     Badge::new("3"),
    /// ])
    /// ```
    List,
}

impl RowVariant {
    /// The background this look paints, from the theme this frame.
    fn fill(self, theme: &crate::theme::Theme) -> Option<Color> {
        match self {
            RowVariant::Plain | RowVariant::List => None,
            RowVariant::Tinted => Some(
                theme
                    .colors
                    .foreground
                    .with_alpha_f32(theme.colors.card_background_alpha),
            ),
            RowVariant::Filled => Some(theme.colors.surface),
        }
    }

    /// The "last visited" mark this look takes, when it has a scale of its own.
    fn previous_tint(self, theme: &crate::theme::Theme) -> Option<Color> {
        match self {
            RowVariant::Filled => Some(theme.colors.effective_card_previous_background()),
            RowVariant::Plain | RowVariant::Tinted | RowVariant::List => None,
        }
    }

    /// The fill an **active** row of this look takes over its whole box — the theme's selected
    /// colour on a card — or `None` for the looks whose active state is the selection pill.
    fn active_fill(self, theme: &crate::theme::Theme) -> Option<Color> {
        match self {
            RowVariant::Filled => Some(theme.colors.effective_selected_background()),
            RowVariant::Plain | RowVariant::Tinted | RowVariant::List => None,
        }
    }

    /// The air inside this look: at the sides, and above and below.
    fn padding(self) -> Option<(Space, Space)> {
        match self {
            RowVariant::Plain => None,
            RowVariant::Tinted => Some((Spacing::S1_5.into(), Spacing::S1_5.into())),
            RowVariant::Filled => Some((Spacing::S1.into(), Spacing::S1.into())),
            RowVariant::List => Some((
                LIST_INSET.into(),
                Space::Theme(crate::measure!(widgets.item.padding_y)),
            )),
        }
    }
}

/// **How a row marks the cursor** — where Enter goes. See [`Row::cursor_look`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, heca_grid_ui_macros::PropName)]
pub enum CursorLook {
    /// The theme's glowing ring, over whatever the row already shows. The default.
    #[default]
    Ring,
    /// A fill alone, at the theme's stronger `nav_fill` — a short pick list where the cursor is
    /// the only thing marked (a field's suggestion list).
    Fill,
    /// **A menu's chosen entry**: the accent at `panel_row_fill` with its `panel_row_border` edge
    /// and a short accent bar at the leading edge. The pointer moves this cursor, so a row under it
    /// draws no hover wash of its own, and the text reads quiet until the row is the chosen one —
    /// muted towards the row's colour, then the colour itself (the theme's text, or the row's tone:
    /// `.content_tone(Tone::Danger)` for a destructive entry). A disabled row reads dimmest and is
    /// not veiled.
    Pill,
}

/// A focusable, selectable container holding arbitrary child content.
pub struct Row {
    base: Base,
    /// Active (selected/current) state: outline, light wash and optional marker.
    active: Signal<bool>,
    /// Sidebar-nav cursor state: a hollow outline, distinct from `active`.
    nav: Signal<bool>,
    /// **"You were just here"** — the row a back-and-forth binding would return to. A wash fainter
    /// than any other state, under all of them. See [`previous`](Row::previous).
    previous: Signal<bool>,
    marker: ActiveMarker,
    /// The selection outline's width, when set; `None` draws the theme's glowing ring.
    border_width: Option<crate::style::BorderToken>,
    /// How the cursor is marked — see [`cursor_look`](Row::cursor_look).
    cursor_look: CursorLook,
    /// Override for the hover/active highlight color. Otherwise selection follows the theme's
    /// selected background and accent border; hover follows the row's background.
    highlight: Option<Color>,
    /// Overrides the theme's row-scale previous mark — see [`Row::previous_tint`].
    previous_tint: Option<Color>,
    /// Its background at rest — see [`RowVariant`].
    variant: RowVariant,
}

/// **The width of the keyboard cursor's ring round a row** — a touch heavier than the selection
/// edge, never thinner than the row's own floor at its font.
fn ring_width(theme: &heca_theme::Theme, font: f32) -> f32 {
    (crate::theme::selection_edge_width(theme) * metrics().row.selection_border_scale)
        .max(metrics().row.selection_border_floor.resolve(font))
}

impl Row {
    /// **What its cursor look declares on its base**, the one place it is said: what it draws round
    /// its box — its selection edge (the chosen row, a row asking for attention) and the keyboard
    /// cursor's mark: a menu pill's theme border, nothing for a fill, its own width when it names
    /// one, else the theme's ring — and whether it dims while disabled, which a menu pill does not.
    fn declare_cursor_look(mut self) -> Self {
        let dims = self.cursor_look != CursorLook::Pill;
        let cursor = match (self.cursor_look, self.border_width) {
            (CursorLook::Pill, _) => Some(Edge::Theme),
            (CursorLook::Fill, _) => None,
            (CursorLook::Ring, Some(width)) => Some(Edge::Token(width)),
            (CursorLook::Ring, None) => Some(Edge::Measured(ring_width)),
        };
        let selection = Outline::of(Edge::Selection);
        let outline = match cursor {
            Some(edge) => selection.or(edge),
            None => selection,
        };
        self.base = self.base.outline(outline).dims_when_disabled(dims);
        let (look, nav) = (self.cursor_look, self.nav);
        self.content_style(move |base, cx| {
            let theme = &cx.theme().colors;
            let ink = match look {
                CursorLook::Pill if base.disabled.get_untracked() => {
                    theme.muted.with_alpha(theme.interaction.menu_shortcut_dim)
                }
                CursorLook::Pill => {
                    let own = cx.content_color().unwrap_or(theme.foreground);
                    if nav.get_untracked() {
                        own
                    } else {
                        theme.muted.lerp(own, metrics().row.pill_idle_text)
                    }
                }
                _ => theme.foreground,
            };
            crate::component::ContentStyle::new().color(ink)
        })
    }
}

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

impl StyleExt for Row {}
impl Parent for Row {}

mod builders;

/// **What the row reads to draw itself**, read once per hook from its state and the theme, so the
/// frame, the colour around its content and what it draws over them agree on one reading.
struct RowLook {
    disabled: bool,
    active: bool,
    accent: Color,
    glow: Color,
    foreground: Color,
    ctrl_radius: f32,
    ia: heca_theme::theme::InteractionAlphas,
    selected_bg: Color,
    previous_bg: Color,
    b: Rectangle,
}

impl Row {
    fn look(&self, cx: &PaintCx) -> RowLook {
        let t = cx.theme();
        RowLook {
            disabled: self.base.disabled.get_untracked(),
            active: self.active.get_untracked(),
            accent: cx.accent(),
            glow: t.colors.glow,
            foreground: t.colors.foreground,
            ctrl_radius: t.control_radius(),
            ia: t.colors.interaction,
            selected_bg: t.colors.effective_selected_background(),
            previous_bg: t.colors.effective_previous_background(),
            b: self.base.bounds,
        }
    }
}

impl Component for Row {
    /// **A row is the thing a cursor lands on**, so it answers this: the nav signal it already
    /// holds is what its look is bound to. A grid moving a cursor over rows lights the one it is on
    /// through this, and the caller connects nothing.
    fn set_selected(&self, on: bool) -> bool {
        use heca_reactive::{SignalGet as _, SignalUpdate as _};
        if self.nav.get_untracked() != on {
            self.nav.set(on);
        }
        true
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        let RowLook {
            disabled,
            active,
            accent,
            glow: glow_c,
            foreground,
            ctrl_radius,
            ia,
            selected_bg,
            previous_bg,
            b,
            ..
        } = self.look(cx);

        // Persistent background (e.g. a state tint) under the interactive overlay.
        // A FILLED row (a list/pane card) without an explicit `.glow(..)` falls
        // back to the theme rest glow (`PaintCx::rest_glow`), so cards honor the
        // `glow_size` setting at rest; an unfilled row stays surface-less and flat.
        let s = &self.base.style;
        // A background or radius set by hand wins over the variant's.
        let fill = s
            .visual
            .fill_in(cx.theme())
            .or_else(|| self.variant.fill(cx.theme()));
        let radius = self.base.corner(cx.theme());
        let active_fill = active
            .then(|| self.variant.active_fill(cx.theme()))
            .flatten();
        // An active card takes the selected colour over its whole box, in place of its rest fill.
        let fill = active_fill.or(fill);
        if let (Some(fill), None) = (fill, s.visual.glow) {
            cx.rect(
                b,
                fill,
                cx.style_border(&self.base),
                radius,
                cx.rest_glow(cx.theme().colors.active_glow_radius * metrics().row.glow),
            );
        } else {
            cx.paint_base(&self.base);
        }

        // Selection pill: tinted when active, faint on hover. Inset so its rounded corners never
        // contend with a rounded container's — but never past this row's own padding, or the pill
        // would be shorter than the content it is highlighting (`Base::highlight_rect`).
        let sel = self.base.highlight_rect(f64::from(
            metrics().row.selection_inset.resolve(self.base.font),
        ));
        let sel_radius = ctrl_radius.min((sel.size.h / 2.0) as f32);
        // Without an explicit override, derive the highlight from the row's own fill
        // so state-tinted rows stay in-family. With an explicit `highlight`, use the
        // lighter Item-style accent wash instead of a heavy same-hue tint.
        let highlight_base = self.highlight.or(fill);
        // The theme owns this history highlight, including its opacity. It is independent of
        // hover, and yields to the active state so the current pane keeps its quiet outline.
        if self.previous.get_untracked() && !active {
            cx.rect(
                sel,
                self.previous_tint
                    .or_else(|| self.variant.previous_tint(cx.theme()))
                    .unwrap_or(previous_bg),
                None,
                sel_radius,
                None,
            );
        }
        // A look whose active state fills its box (a `Filled` card) needs no selection pill inside.
        if active && active_fill.is_none() {
            // Selection stays quiet behind content. The stronger glowing navigation ring below
            // still identifies the keyboard cursor when it coincides with the selected row.
            let hue = self.highlight.unwrap_or(selected_bg);
            cx.rect(
                sel,
                hue.with_alpha(ia.row_active_fill),
                cx.mark(
                    &self.base,
                    Edge::Selection,
                    self.highlight
                        .unwrap_or(accent)
                        .with_alpha(ia.row_active_border),
                ),
                sel_radius,
                None,
            );
        } else if self.base.hovered() && self.cursor_look != CursorLook::Pill {
            let c = if let Some(highlight) = self.highlight {
                highlight.with_alpha(ia.row_hover_fill)
            } else {
                highlight_base
                    .map(|h| h.with_alpha(ia.row_hover_tint))
                    .unwrap_or(foreground.with_alpha(ia.row_hover_fill))
            };
            cx.rect(sel, c, None, sel_radius, None);
        }

        // Nav-cursor outline: a **distinct-colored** border marking the j/k/arrow cursor. Drawn
        // ALWAYS when nav — even on the active row — so the cursor stays visible when it coincides
        // with the active pill.
        //
        // A stronger glowing ring, without another fill: navigation remains distinct from the
        // quiet selected outline, including when both point at this row.
        //
        // Drawn ALWAYS when nav — even on the active row — for the same reason. **Except while the
        // row asks for attention**: the flash's border is then the row's border, and a cursor ring
        // inside it drew a second, blue outline under the warning one. It comes back as soon as the
        // flash stops asking.
        if self.nav.get_untracked() && crate::flash::attention(&self.base).is_none() {
            match self.border_width {
                // A menu's chosen entry: the whole row, its edge, and a short bar at the leading edge.
                // A disabled entry cannot be chosen, so it never wears it.
                _ if self.cursor_look == CursorLook::Pill && disabled => {}
                _ if self.cursor_look == CursorLook::Pill => {
                    let edge = cx.edge(
                        &self.base,
                        Edge::Theme,
                        accent.with_alpha(ia.panel_row_border),
                    );
                    cx.rect(
                        b,
                        accent.with_alpha(ia.panel_row_fill),
                        edge,
                        ctrl_radius,
                        None,
                    );
                    // Per-widget border width, intended: this mark's own weight.
                    let bar = Rectangle::new(
                        Point::new(b.loc.x, b.loc.y + b.size.h * metrics().row.pill_bar_from),
                        Size::new(
                            f64::from(metrics().row.pill_bar_width.resolve(self.base.font)),
                            b.size.h * metrics().row.pill_bar_frac,
                        ),
                    );
                    cx.rect(
                        bar,
                        accent,
                        None,
                        metrics().row.pill_bar_radius.resolve(self.base.font),
                        None,
                    );
                }
                // The fill alone marks the cursor, at the theme's stronger `nav_fill`.
                _ if self.cursor_look == CursorLook::Fill => cx.rect(
                    sel,
                    selected_bg.with_alpha(ia.nav_fill),
                    None,
                    sel_radius,
                    None,
                ),
                // The theme's ring, drawn over whatever the row already shows.
                None => cx.rect(
                    sel,
                    accent.with_alpha(0),
                    cx.mark(
                        &self.base,
                        Edge::Measured(ring_width),
                        accent.with_alpha(ia.nav_outline),
                    ),
                    sel_radius,
                    Some(Glow {
                        color: glow_c,
                        // Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.
                        radius: metrics().row.selection_glow_radius.resolve(self.base.font)
                            * metrics().row.selection_glow,
                        intensity: metrics().row.selection_glow_intensity,
                    }),
                ),
                // A flat line of the given width at half the ring's strength, over the selection's
                // fill: the selection is the only thing marked.
                Some(width) => cx.rect(
                    sel,
                    selected_bg.with_alpha(ia.row_active_fill),
                    cx.mark(
                        &self.base,
                        Edge::Token(width),
                        accent.with_alpha(ia.nav_outline / 2),
                    ),
                    sel_radius,
                    None,
                ),
            }
        }

        // Active indicator.
        if active {
            match self.marker {
                ActiveMarker::Bar => {
                    let bar_h = b.size.h * metrics().row.bar_frac;
                    let bar_y = b.loc.y + (b.size.h - bar_h) / 2.0;
                    // The bar (and its glow) follow the highlight hue too.
                    let bar_c = highlight_base.map(|h| h.with_alpha(255)).unwrap_or(accent);
                    let bar_glow = highlight_base.map(|h| h.with_alpha(255)).unwrap_or(glow_c);
                    cx.rect(
                        Rectangle::new(
                            Point::new(b.loc.x, bar_y),
                            Size::new(
                                f64::from(metrics().row.bar_width.resolve(self.base.font)),
                                bar_h,
                            ),
                        ),
                        bar_c,
                        None,
                        (f64::from(metrics().row.bar_width.resolve(self.base.font)) / 2.0) as f32,
                        Some(Glow {
                            color: bar_glow,
                            // Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.
                            radius: metrics().row.bar_glow_radius.resolve(self.base.font)
                                * metrics().row.bar_glow,
                            intensity: metrics().row.bar_glow_intensity,
                        }),
                    );
                }
                ActiveMarker::Check => {
                    let pip_x = b.loc.x
                        + f64::from(metrics().row.check_gutter.resolve(self.base.font)) / 2.0
                        - f64::from(metrics().row.check_size.resolve(self.base.font)) / 2.0;
                    let pip_y = b.loc.y
                        + (b.size.h - f64::from(metrics().row.check_size.resolve(self.base.font)))
                            / 2.0;
                    cx.rect(
                        Rectangle::new(
                            Point::new(pip_x, pip_y),
                            Size::new(
                                f64::from(metrics().row.check_size.resolve(self.base.font)),
                                f64::from(metrics().row.check_size.resolve(self.base.font)),
                            ),
                        ),
                        highlight_base.map(|h| h.with_alpha(255)).unwrap_or(accent),
                        None,
                        (f64::from(metrics().row.check_size.resolve(self.base.font)) / 2.0) as f32,
                        None,
                    );
                }
                ActiveMarker::None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
