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

use crate::builders::{LayoutExt, Parent, StyleExt};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::effects::Attention;
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Align, Direction, Space, Spacing};
use crate::widgets::ActiveMarker;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

/// Number of flashes a `needs attention` pulse plays.
const ATTENTION_PULSES: u32 = 4;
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
    /// **May this row ask to be scrolled into view?** `None` (the default) means yes, always —
    /// which is right for a list whose cursor only the keyboard moves. See
    /// [`reveal_when`](Row::reveal_when).
    reveal: Option<Signal<bool>>,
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
    /// "Needs attention" pulse + the host-owned request signal that fires it.
    attention: Attention,
    attention_req: Option<Signal<bool>>,
    /// Color of the attention pulse (default: theme warning).
    attention_color: Option<Color>,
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
        self
    }
}

#[heca_grid_ui_macros::props]
impl Row {
    /// A new (horizontal) row. Add content with `.child(...)`; make it
    /// clickable/selectable with [`on_click`](crate::builders::EventExt::on_click).
    pub fn new() -> Self {
        let mut base = Base::new();
        base.style.layout.direction = Direction::Row;
        base.style.layout.align = Align::Center;
        let row = Self {
            base,
            active: signal(false),
            nav: signal(false),
            previous: signal(false),
            reveal: None,
            // No bar by default: the selection outline already identifies the row. A bar adds a
            // second mark for that state; where a container already draws its own (a `MarkerGroup` column in the
            // sidebar) it came out as two lines side by side. A caller that genuinely wants one
            // still asks: `.marker(ActiveMarker::Bar)`.
            marker: ActiveMarker::None,
            border_width: None,
            cursor_look: CursorLook::Ring,
            highlight: None,
            previous_tint: None,
            attention: Attention::new(),
            attention_req: None,
            attention_color: None,
            variant: RowVariant::Plain,
        };
        row.declare_cursor_look()
    }

    /// **Its background at rest**, from the theme ([`RowVariant`]): `Tinted` for a card that lifts
    /// just off a dock, `Filled` for a solid box. Sets the look's padding; anything set by hand
    /// afterwards — or a background or radius set at any point — wins.
    ///
    /// ```ignore
    /// Row::new().variant(RowVariant::Tinted).child(Grid::new() /* icon, name, folder */)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn variant(mut self, variant: RowVariant) -> Self {
        self.variant = variant;
        // A card has a control's corner and a plain row none — the look's own, as its air is; a
        // `.radius(..)` after it wins, as any later builder does.
        let corner = match variant {
            RowVariant::Plain => heca_theme::RadiusToken::default(),
            _ => heca_theme::RadiusToken::CONTROL,
        };
        // syntax-ok: the variant's own theme radius, decided just above.
        let row = self.radius(corner);
        let row = match variant.padding() {
            // syntax-ok: the variant's own theme steps, decided in `RowVariant::padding`.
            Some((x, y)) => row.padding_x(x).padding_y(y),
            None => row,
        };
        match variant {
            RowVariant::List => {
                let active = row.active;
                let mut row = row.gap(Spacing::S2);
                row.base
                    .declare_font_weight(crate::builders::LiveValue::live(move || {
                        match active.get() {
                            true => crate::style::FontWeight::Bold,
                            false => crate::style::FontWeight::Regular,
                        }
                    }));
                row
            }
            _ => row,
        }
    }

    /// Override the hover/active highlight hue. Fill and border strength still follow the theme's
    /// interaction tokens, so choosing a hue cannot turn selection into an opaque panel.
    #[heca_grid_ui_macros::prop]
    pub fn highlight(mut self, c: Color) -> Self {
        self.highlight = Some(c);
        self
    }

    /// The colour of the **"you were just here"** mark, overriding the theme's row-scale
    /// `previous_background`.
    ///
    /// The pair with [`highlight`](Row::highlight), and it exists for the same reason: the theme's
    /// default is tuned for a **row in a list**, and the same tint on a much larger surface reads
    /// differently. A theme lifts a row 0.42 of the way from its surface to its accent and a
    /// *container* only 0.13 — area changes how a lift reads, so a caller drawing something
    /// container-sized says so here rather than living with a mark that shouts.
    #[heca_grid_ui_macros::prop]
    pub fn previous_tint(mut self, c: Color) -> Self {
        self.previous_tint = Some(c);
        self
    }

    /// Bind a **host-owned** "needs attention" request signal. When the host sets
    /// it `true`, the row flashes `ATTENTION_PULSES` times (and the signal is
    /// consumed back to `false`). The matching **sound** is the host's job — it
    /// plays its beep when it sets this signal (grid-ui stays audio-free).
    #[heca_grid_ui_macros::host_only("bound to a live host signal, which static data cannot drive")]
    pub fn attention(mut self, req: Signal<bool>) -> Self {
        self.attention_req = Some(req);
        self
    }

    /// Gate this row's request to be scrolled into view on a live signal.
    ///
    /// **A reveal exists to bring into view something the user cannot see.** That is the keyboard's
    /// case — the cursor moves somewhere possibly off-screen, so the region follows it. It is never
    /// the pointer's: what you are pointing at is visible by definition, and scrolling it moves it
    /// out from under the mouse that asked for it.
    ///
    /// A list whose cursor **only the keyboard moves** needs none of this and should not call it.
    /// One whose cursor also follows the mouse must, or three correct behaviours compose into a
    /// wrong one: hover moves the cursor here → this row asks to be visible → the region centres it
    /// → the card slides away from the pointer, possibly onto another card, which slides again
    /// [`CardGrid::reveal_state`](crate::widgets::CardGrid) is the signal to pass: it is `true`
    /// while the keyboard moved the cursor and `false` while the mouse did.
    #[heca_grid_ui_macros::host_only("bound to a live host signal, which static data cannot drive")]
    pub fn reveal_when(mut self, allowed: Signal<bool>) -> Self {
        self.reveal = Some(allowed);
        self
    }

    /// Color of the attention pulse (default: the theme `warning` hue).
    #[heca_grid_ui_macros::prop]
    pub fn attention_color(mut self, c: Color) -> Self {
        self.attention_color = Some(c);
        self
    }

    /// **Whether this row is the selected one** — a `bool`, or a value that changes (a
    /// `Signal<bool>`, a `Memo<bool>`, a function reading signals), which the row follows in place.
    /// A list hands each row "am I the selected one" once, and moving the selection restyles the
    /// rows with nothing pushed into them and nothing rebuilt:
    ///
    /// ```ignore
    /// Row::new().active(move || selected.get() == Some(index))
    /// ```
    ///
    /// No DOM attribute; ARIA `aria-current`.
    #[heca_grid_ui_macros::prop]
    pub fn current(mut self, active: impl crate::builders::IntoLive<bool>) -> Self {
        active.into_live().paint_in(self.active, &mut self.base);
        self
    }

    /// How the active state is indicated (default [`ActiveMarker::Bar`]).
    #[heca_grid_ui_macros::prop]
    pub fn marker(mut self, marker: ActiveMarker) -> Self {
        self.marker = marker;
        self
    }

    /// **The width of the outline the selected row draws** ([`nav_selected`](Row::nav_selected)),
    /// the same builder [`Pane::border_width`](crate::widgets::Pane::border_width) is.
    ///
    /// Unset (the default), the outline is the theme's glowing ring, bold enough to stand apart
    /// from a filled "active" row beside it (the workspaces dock). Set, it is a flat line of that
    /// width over the selection's fill, with no glow — for a list where the selection is the only
    /// thing marked, so the row reads as highlighted, not boxed (the command palette:
    /// `Row::new().border_width(BorderWidth::Thin)`). A step, a theme measure or pixels, resolved
    /// at every paint. CSS `outline-width`.
    #[heca_grid_ui_macros::prop]
    pub fn border_width(mut self, width: impl Into<crate::style::BorderToken>) -> Self {
        self.border_width = Some(width.into());
        self.declare_cursor_look()
    }

    /// The active-state signal — bind UI to it reactively.
    pub fn state(&self) -> Signal<bool> {
        self.active
    }

    /// Mark this row as the one a **back-and-forth** binding would return to — the pane
    /// `prefix+i` toggles back to, the workspace `prefix+Shift+l` does.
    ///
    /// Drawn as the faintest wash of the selection colour, **under** every other state, so it can
    /// be true at the same time as the cursor and the selection (which it very often is: the pane
    /// you toggle back to is usually the one you just left) without taking anything from either.
    /// You should be able to find it when you look for it and never notice it when you are not.
    ///
    /// A `bool`, or a value that changes, followed in place — the same as
    /// [`current`](Self::current):
    ///
    /// ```ignore
    /// Row::new().previous(move || store.is_previous_pane(id))
    /// ```
    ///
    /// No DOM, Flutter or SwiftUI word: heca's own mark for the one held before.
    ///
    /// No DOM counterpart: ARIA has no "where you were"; the name says it.
    #[heca_grid_ui_macros::prop]
    pub fn previous(mut self, on: impl crate::builders::IntoLive<bool>) -> Self {
        on.into_live().paint_in(self.previous, &mut self.base);
        self
    }

    /// The previous-state signal — bind it so the host flips the mark in place, without a rebuild.
    pub fn previous_state(&self) -> Signal<bool> {
        self.previous
    }

    /// **Mark the cursor with a fill alone** — no outline, no glow: the row under the cursor takes
    /// the theme's `nav_fill`, strong enough to read on its own. For a short pick list where the
    /// cursor is the only thing marked (a field's suggestion list).
    ///
    /// ```ignore
    /// Row::new().nav_selected(chosen).cursor_fill(true)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn cursor_fill(mut self, on: bool) -> Self {
        self.cursor_look = match on {
            true => CursorLook::Fill,
            false => CursorLook::Ring,
        };
        self.declare_cursor_look()
    }

    /// **How the cursor is marked** — the theme's ring (default), a fill alone, or a menu entry's
    /// pill. See [`CursorLook`].
    ///
    /// ```ignore
    /// Row::new().cursor_look(CursorLook::Pill).nav_selected(move || chosen.get() == i)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn cursor_look(mut self, look: CursorLook) -> Self {
        self.cursor_look = look;
        self.declare_cursor_look()
    }

    /// Set the sidebar-nav **cursor** state — a hollow outline shown distinctly
    /// from the filled `active` pill (e.g. the workspaces sidebar highlights the
    /// nav cursor while the real focused pane keeps its pill).
    ///
    /// A `bool`, or a value that changes, followed in place — a list whose keyboard cursor moves
    /// hands each row `move || cursor.get() == Some(index)`, and the row draws the outline and
    /// scrolls itself into view when the cursor reaches it.
    ///
    /// No DOM attribute; ARIA `aria-selected`.
    #[heca_grid_ui_macros::prop]
    pub fn nav_selected(mut self, on: impl crate::builders::IntoLive<bool>) -> Self {
        on.into_live().paint_in(self.nav, &mut self.base);
        self
    }

    /// The row's **hover** signal — `true` while the pointer is over it.
    ///
    /// Read-only for the host: the row sets it from its own hit-testing, which is the one place
    /// that knows where the row is. Wire it into a list's cursor (`GridCell::hovered`) so pointing
    /// at a row is the same act as arrowing onto it, or bind a preview to it.
    pub fn hovered(&self) -> Signal<bool> {
        self.base.pointer.hovered
    }

    /// The nav-cursor signal — bind UI to it reactively.
    pub fn nav_state(&self) -> Signal<bool> {
        self.nav
    }
}

/// **What the row reads to draw itself**, read once per hook from its state and the theme, so the
/// frame, the colour around its content and what it draws over them agree on one reading.
struct RowLook {
    disabled: bool,
    active: bool,
    accent: Color,
    glow: Color,
    foreground: Color,
    muted: Color,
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
            muted: t.colors.muted,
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

    /// The navigation cursor is "the current one" for this list, so an enclosing scroll region
    /// keeps it in view — the keyboard half of scrolling, without the host wiring it per list.
    ///
    /// **Unless the cursor was put here by the mouse** — see [`reveal_when`](Row::reveal_when).
    fn wants_visible(&self) -> bool {
        let cursor = self.nav.get_untracked() || self.base.focused_by_keyboard();
        cursor && self.reveal.is_none_or(|r| r.get_untracked())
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

    /// Selection is carried by the frame; content keeps the readable theme foreground. Explicit
    /// child colours and the fills inside brand artwork remain their own.
    ///
    /// A menu's entries read quiet until chosen: the row's own colour (its tone, or the theme's
    /// text) muted towards the theme's, full on the chosen one, dimmest when disabled.
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        let RowLook {
            disabled,
            foreground,
            muted,
            ia,
            ..
        } = self.look(cx);
        let content = match self.cursor_look {
            CursorLook::Pill => {
                let own = cx.content_color().unwrap_or(foreground);
                if disabled {
                    muted.with_alpha(ia.menu_shortcut_dim)
                } else if self.nav.get_untracked() {
                    own
                } else {
                    muted.lerp(own, metrics().row.pill_idle_text)
                }
            }
            _ => foreground,
        };
        cx.with_content_color(content, children);
    }

    fn paint_over(&self, cx: &mut PaintCx) {
        let RowLook { ctrl_radius, b, .. } = self.look(cx);
        // "Needs attention" pulse — a glowing colored border over the row,
        // intensity following the current pulse. Painted last so it reads over
        // the content/selection.
        let attn = self.attention.amount();
        if attn > 0.0 {
            let c = self
                .attention_color
                .unwrap_or_else(|| cx.theme().colors.warning);
            let radius = ctrl_radius.min((b.size.h / 2.0) as f32);
            cx.rect(
                b,
                c.with_alpha((metrics().row.attention_fill_alpha * attn) as u8),
                cx.edge(
                    &self.base,
                    Edge::Selection,
                    c.with_alpha((metrics().row.attention_border_alpha * attn) as u8),
                ),
                radius,
                Some(Glow {
                    color: c,
                    radius: cx.theme().colors.active_glow_radius * metrics().row.attention_glow,
                    intensity: attn,
                }),
            );
        }
    }

    fn is_control(&self) -> bool {
        true
    }

    // syntax-ok: kept until this widget follows its values through the library
    fn advance(&mut self, dt: f32) -> bool {
        // Consume a host attention request (rising edge): fire the pulse + reset
        // the signal so each `true` triggers exactly one sequence.
        if let Some(req) = self.attention_req
            && req.get_untracked()
        {
            self.attention.trigger(ATTENTION_PULSES);
            req.set(false);
        }
        let animating = self.attention.tick(dt);
        // Damage our own rect (which contains our content) so the attention pulse doesn't force a
        // full redraw.
        if animating {
            self.base.mark_needs_paint();
        }
        animating
    }
}

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutExt for Row {}
impl StyleExt for Row {}
impl Parent for Row {}

#[cfg(test)]
mod attention_tests {
    use super::*;
    use crate::component::{PaintCx, paint_child};
    use crate::scene::{DrawCommand, Scene};
    use crate::widgets::Label;
    use crate::{FlashExt, FlashHandle, LayoutEngine, Parent, Size, Tone};

    /// How many borders in the theme's accent a row draws — the cursor ring is one.
    fn accent_rings(row: &Row) -> usize {
        let theme = crate::theme::Theme::default();
        let mut scene = Scene::new();
        paint_child(row, &mut PaintCx::new(&mut scene, &theme));
        let accent = theme.colors.accent;
        scene
            .iter()
            .filter(|command| {
                matches!(command, DrawCommand::Rect(rect)
                    if rect.border.is_some_and(|b| b.color.r == accent.r && b.color.g == accent.g && b.color.b == accent.b && b.color.a > 0))
            })
            .count()
    }

    /// While a row asks for attention, its flash is its border: the cursor ring is not drawn under
    /// it. When the flash stops asking, the ring is back.
    #[test]
    fn the_cursor_ring_yields_to_a_flash_asking_for_attention() {
        let flash = FlashHandle::new();
        let mut row = Row::new().flash(flash).child(Label::new("bob"));
        row.nav.set(true);
        LayoutEngine::new().compute(&mut row, Size::new(200.0, 40.0));
        assert!(accent_rings(&row) > 0, "the cursor ring shows");
        flash.repeat(Tone::Warning);
        assert_eq!(
            accent_rings(&row),
            0,
            "the flash asking for attention is the only border"
        );
        flash.clear();
        assert!(accent_rings(&row) > 0, "the ring is back");
    }
}
