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

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutExt for Row {}
impl StyleExt for Row {}
impl Parent for Row {}

mod builders;
mod component;
#[cfg(test)]
mod tests;
