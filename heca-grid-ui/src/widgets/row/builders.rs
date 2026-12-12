//! [`Row`](super::Row)'s builders: what a caller says about a row.

use super::*;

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
