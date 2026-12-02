use super::{Parent, Style};
use crate::{
    PropValue, ViewAnimation, ViewMarker, ViewNode, ViewRevealAlign, ViewScrollAxes, WidgetId,
};

builder!(
    /// Parent first, followed by equally shared branches. Nest trees to add levels.
    TreeLayout => TreeLayout
);
builder!(
    /// Composed entries, with scrolling that follows the bottom while the reader is there.
    MessageList => MessageList
);
builder!(
    /// Content with a vertical resize grip. Set min/max height on this container.
    Resizable => Resizable
);

builder!(
    /// A vertical box. Plain arrangement — no focus, no hover, no activation.
    VStack => VStack
);

builder!(
    /// A horizontal box. For the clickable one, see [`Row`].
    HStack => HStack
);

builder!(
    /// A **clickable, selectable** container: hover tint, active state, press flash, focus ring,
    /// activation by mouse and by Enter/Space.
    Row => Row
);

builder!(
    /// A CSS-like grid. Tracks are `columns` / `rows` / `areas`; placement is a property on the
    /// child (`area`, or `col`/`row`).
    Grid => Grid
);

builder!(
    /// A grid of cards with a cursor: arrow keys move it, hovering moves it, Enter activates and
    /// Escape dismisses. Each child is a card, and its own `key` is what activation hands back.
    CardGrid => CardGrid
);

builder_text!(
    /// A titled card.
    Card => Card
);

builder!(
    /// A scroll viewport.
    Scroll => Scroll
);

builder!(
    /// **A long list that builds only what is on screen**, with a selection the arrows and
    /// `Ctrl+j`/`Ctrl+k` move and Enter or a click chooses. Its children are the items, any kind;
    /// `on_activate` gets the chosen item's position as `index`, `on_move` the newly selected one.
    ///
    /// ```
    /// use heca_view::build::*;
    /// use heca_view::Intent;
    ///
    /// let rooms = List::new()
    ///     .selected(0)
    ///     .on_activate(Intent::new("rooms.join"))
    ///     .child(Label::new("lobby"))
    ///     .child(Label::new("kitchen"));
    /// ```
    List => List
);

builder!(
    /// A titled panel: heading, a rule under it, then body.
    Panel => Panel
);

builder!(
    /// A bare styled box.
    Surface => Surface
);

builder!(
    /// A grouped, collapsible list of items.
    ItemGroup => ItemGroup
);

builder!(
    /// A titled, collapsible dock frame.
    DockFrame => DockFrame
);

builder!(
    /// **A surface over the page**: a scrim, a panel holding the children, and how it arrives and
    /// leaves ([`animation`](Overlay::animation)).
    ///
    /// ```ignore
    /// Overlay::new()
    ///     .animation(ViewAnimation::ZoomFade)
    ///     .child(Panel::new().title("MAP").child(Label::new("…")))
    /// ```
    Overlay => Overlay
);

builder!(
    /// A row of column/pane markers.
    MarkerGroup => MarkerGroup
);

builder!(
    /// **A picker over its own children.** Open it and everything pickable beneath wears a letter;
    /// typing one runs that node's `hint`. A transparent wrapper the rest of the time.
    ///
    /// [`open`](KeyHintGroup::open) is the whole of it — see there for why a picker needs no key of
    /// its own and no state from the host.
    KeyHintGroup => KeyHintGroup
);

builder!(
    /// **A thing, said in a line or a few** — status pip, icon, title, suffix, and lines under it.
    ///
    /// ```ignore
    /// Row::new().on_press(Intent::new("docker.open")).child(
    ///     Tile::new()
    ///         .child(StatusDot::new().prop("slot", "status"))
    ///         .child(Icon::new().glyph(ViewGlyph::Terminal).prop("slot", "icon"))
    ///         .child(Label::new("nginx").font_weight(ViewFontWeight::Bold).prop("slot", "title"))
    ///         .child(Label::new("(web)").prop("slot", "suffix"))
    ///         .child(Label::new("up 3 days")),          // no slot: a line under the head
    /// )
    /// ```
    Tile => Tile
);

impl Parent for VStack {}
impl Parent for HStack {}
impl Parent for Row {}
impl Parent for Grid {}
impl Parent for TreeLayout {}
impl Parent for MessageList {}
impl Parent for Resizable {}

impl Resizable {
    /// Replace the default diagonal corner strokes with a glyph. Size and colors follow the theme.
    pub fn grip(self, glyph: crate::ViewGlyph) -> Self {
        self.prop("grip", glyph)
    }
}
impl Parent for Card {}
impl Parent for List {}
impl Parent for Scroll {}
impl Parent for Panel {}
impl Parent for Surface {}

impl Surface {
    /// **Draw it as an outline** in the theme's border, with no fill. Mirrors grid-ui
    /// `Surface::outlined`.
    pub fn outlined(self, outlined: bool) -> Self {
        self.prop("outlined", outlined)
    }

    /// **Wear the panel look** — a menu's material: the theme's surface fill, corner radius, edge and
    /// a drop shadow as deep as `elevation` says. Mirrors grid-ui `Surface::elevation`.
    pub fn elevation(self, elevation: crate::ViewElevation) -> Self {
        self.prop("elevation", elevation)
    }
}
impl Parent for ItemGroup {}
impl Parent for DockFrame {}
impl Parent for Overlay {}
impl Parent for MarkerGroup {}
impl Parent for KeyHintGroup {}
impl Parent for Tile {}

impl Row {
    /// Show as the current one.
    pub fn current(self, on: bool) -> Self {
        self.prop("current", on)
    }
    /// The old name of [`current`](Self::current); `current` is the web name: ARIA `aria-current`.
    #[deprecated(note = "renamed `current`")]
    pub fn active(self, on: bool) -> Self {
        self.current(on)
    }
    /// Mark as the one a **back-and-forth** binding would return to — the faintest of the
    /// selection weights, under every other state.
    ///
    /// No DOM counterpart: ARIA has no "where you were"; the name says it.
    pub fn previous(self, on: bool) -> Self {
        self.prop("previous", on)
    }
    /// How the active state is shown.
    pub fn marker(self, m: ViewMarker) -> Self {
        self.prop("marker", m)
    }
    /// Its background at rest, from the theme: a veil (`Tinted`) or a solid box (`Filled`).
    pub fn variant(self, v: crate::ViewRowVariant) -> Self {
        self.prop("variant", v)
    }
    /// Show the navigation cursor on this row.
    pub fn nav_selected(self, on: bool) -> Self {
        self.prop("nav_selected", on)
    }
    /// **The width of the outline the selected row draws** — mirrors grid-ui `Row::border_width`:
    /// unset, the theme's glowing ring; set, a flat line of that width. CSS `outline-width`.
    pub fn border_width(self, px: f32) -> Self {
        self.prop("border_width", PropValue::Float(f64::from(px)))
    }
    /// Mark the cursor with a fill alone, no outline — mirrors grid-ui `Row::cursor_fill`.
    pub fn cursor_fill(self, on: bool) -> Self {
        self.prop("cursor_fill", on)
    }
    /// How the cursor is marked — mirrors grid-ui `Row::cursor_look`: `Ring` (the default),
    /// `Fill`, or `Pill`, a menu entry's look.
    pub fn cursor_look(self, look: crate::ViewCursorLook) -> Self {
        self.prop("cursor_look", look)
    }
    /// The hover/active highlight colour: a theme token name or a literal.
    pub fn highlight(self, colour: &str) -> Self {
        self.prop("highlight", PropValue::Color(colour.to_string()))
    }
    /// The colour of the **"you were just here"** mark, overriding the theme's row-scale
    /// `previous_background`.
    ///
    /// The pair with [`highlight`](Row::highlight), for the same reason: the theme's default is
    /// tuned for a row in a list, and the same tint on a much larger surface reads differently —
    /// area changes how a lift reads. A token name or a literal.
    pub fn previous_tint(self, colour: &str) -> Self {
        self.prop("previous_tint", PropValue::Color(colour.to_string()))
    }
    /// The colour of the attention pulse.
    pub fn attention_color(self, colour: &str) -> Self {
        self.prop("attention_color", PropValue::Color(colour.to_string()))
    }
}

impl ItemGroup {
    /// Whether the group is open.
    pub fn open(self, on: bool) -> Self {
        self.prop("open", on)
    }
    /// The old name of [`open`](Self::open); `open` is the web name: HTML `<details open>`.
    #[deprecated(note = "renamed `open`")]
    pub fn expanded(self, on: bool) -> Self {
        self.open(on)
    }
}

impl DockFrame {
    /// Mark as the one a **back-and-forth** binding would return to — the faintest of the
    /// selection weights, under every other state.
    ///
    /// No DOM counterpart: ARIA has no "where you were"; the name says it.
    pub fn previous(self, on: bool) -> Self {
        self.prop("previous", on)
    }
    /// **What the fold control's letter means**, for the theme to colour.
    ///
    /// Folding is a real act, so the toggle earns a letter — but which class of target it reads as
    /// belongs to whoever assembles the surface. Unset, it takes the picker's own colour.
    pub fn fold_hint_tone(self, tone: crate::ViewHintTone) -> Self {
        self.prop("fold_hint_tone", tone)
    }

    /// Whether the frame is open.
    pub fn open(self, on: bool) -> Self {
        self.prop("open", on)
    }
    /// The old name of [`open`](Self::open); `open` is the web name: HTML `<details open>`.
    #[deprecated(note = "renamed `open`")]
    pub fn expanded(self, on: bool) -> Self {
        self.open(on)
    }
    /// Drop the frame's own border.
    pub fn frameless(self, on: bool) -> Self {
        self.prop("frameless", on)
    }
    /// The header's shape: a dock's (the default) or a section's.
    pub fn variant(self, v: crate::ViewDockFrameVariant) -> Self {
        self.prop("variant", v)
    }
    /// Whether the user can fold it; `false` keeps it open and hides the chevron.
    pub fn collapsible(self, on: bool) -> Self {
        self.prop("collapsible", on)
    }
    /// Whether a dock-shaped header shows its drag grip.
    pub fn grip(self, on: bool) -> Self {
        self.prop("grip", on)
    }

    /// The text a dock-shaped header's grip shows — a list row's own reorder handle.
    pub fn grip_glyph(self, glyph: impl Into<String>) -> Self {
        self.prop("grip_glyph", glyph.into())
    }
    /// The size of the title row alone — a row of a list nested in a dock, smaller than the dock's
    /// own header, without shrinking what it holds.
    pub fn title_size(self, size: crate::ViewSize) -> Self {
        self.prop("title_size", size)
    }
    /// Show as the current one.
    pub fn current(self, on: bool) -> Self {
        self.prop("current", on)
    }
    /// The old name of [`current`](Self::current); `current` is the web name: ARIA `aria-current`.
    #[deprecated(note = "renamed `current`")]
    pub fn active(self, on: bool) -> Self {
        self.current(on)
    }
    /// Show the navigation cursor.
    pub fn nav_selected(self, on: bool) -> Self {
        self.prop("nav_selected", on)
    }
}

impl MarkerGroup {
    /// Whether to show the group's marker.
    pub fn marker(self, visible: bool) -> Self {
        self.prop("marker", visible)
    }
    /// Reserve a theme spacing step for the marker and grip.
    pub fn gutter(self, spacing: crate::ViewSpacing) -> Self {
        self.prop("gutter", spacing)
    }
    /// Show as the current one.
    pub fn current(self, on: bool) -> Self {
        self.prop("current", on)
    }
    /// The old name of [`current`](Self::current); `current` is the web name: ARIA `aria-current`.
    #[deprecated(note = "renamed `current`")]
    pub fn active(self, on: bool) -> Self {
        self.current(on)
    }
    /// Show the navigation cursor.
    pub fn nav_selected(self, on: bool) -> Self {
        self.prop("nav_selected", on)
    }
}

impl KeyHintGroup {
    /// **The action that opens this picker** — one string, and the picker is yours. The same
    /// `open` every surface that comes and goes takes (natively it also takes a signal).
    ///
    /// ```
    /// use heca_view::build::*;
    /// use heca_view::Intent;
    ///
    /// let panel = KeyHintGroup::new()
    ///     .open("mypanel.pick")
    ///     .child(Row::new().on_hint(Intent::new("docker.restart")));
    /// ```
    ///
    /// ```toml
    /// [[keys.surface]]
    /// name = "mypanel"
    /// pick = "s"          # -> mypanel.pick
    /// ```
    ///
    /// A picker is otherwise the one thing a description could not have: natively it is a signal,
    /// an `open` binding it and an `on_action` closure that flips it — three things static
    /// data cannot carry. The widget owns all three behind this name, so a described picker is the
    /// native one and not a cut-down copy.
    pub fn open(self, action: impl Into<String>) -> Self {
        self.prop("open", PropValue::Text(action.into()))
    }

    /// **Which set of targets this picker letters.** Unset — the default — means the ordinary
    /// set: everything beneath it that named no scope.
    ///
    /// A surface with two verbs over one tree gives each its own picker and its own letters:
    ///
    /// ```
    /// use heca_view::build::*;
    /// use heca_view::Intent;
    ///
    /// // Two pickers over the same cards. The first letters the cards, the second only the ⊠s.
    /// let jump  = KeyHintGroup::new().open("map.jump");
    /// let close = KeyHintGroup::new().open("map.close").scope("close");
    /// ```
    ///
    /// A picker whose scope matches nothing shows **no letters** rather than falling back to
    /// lettering everything — the fallback is the dangerous direction, since a "close" picker that
    /// quietly lettered every card would remove what you meant to go to.
    pub fn scope(self, scope: impl Into<String>) -> Self {
        self.prop("scope", PropValue::Text(scope.into()))
    }
}

impl Panel {
    /// The heading above the rule.
    pub fn title(self, text: impl Into<String>) -> Self {
        self.prop("title", PropValue::Text(text.into()))
    }
}

impl Overlay {
    /// **The action that opens this surface** — a key bound to the name, RPC or a plugin opens it.
    /// The same `open` every surface that comes and goes takes (natively it also takes a signal).
    pub fn open(self, action: impl Into<String>) -> Self {
        self.prop("open", PropValue::Text(action.into()))
    }

    /// **Which control the keyboard starts on**, named by its `key`.
    ///
    /// ```
    /// use heca_view::build::*;
    ///
    /// let confirm = Overlay::new()
    ///     .default_focus("cancel")
    ///     .child(Button::new().key("cancel").text("Cancel"));
    /// ```
    ///
    /// Yours to decide, because only you know which control is safe: a confirm starts on the
    /// button that changes nothing, a form on its first field, a menu on neither. Unset, nothing
    /// is focused.
    pub fn default_focus(self, key: &str) -> Self {
        self.prop("default_focus", PropValue::Text(key.to_string()))
    }

    /// **How it arrives and leaves.** Unset, it cuts.
    ///
    /// These are the built-ins. An animation nobody named is a Rust type handed to
    /// `heca_grid_ui::Overlay::animation`, which is what a plugin writing its own curve uses —
    /// static data cannot carry a live object, so it names one instead.
    pub fn animation(self, animation: ViewAnimation) -> Self {
        self.prop("animation", animation)
    }
    /// **Where the panel goes**: `"center"` (the default) or `"top"` — centred across, in the upper
    /// part of the window, so a list that grows downward has room (a command palette).
    ///
    /// ```
    /// use heca_view::build::*;
    ///
    /// let finder = Overlay::new().position("top").child(Label::new("…"));
    /// ```
    pub fn position(self, position: &str) -> Self {
        self.prop("position", PropValue::Text(position.to_string()))
    }
    /// **Put the panel in a corner or at an edge of the window** — a stack of notifications:
    /// `"top_right"`, `"top_left"`, `"top_center"`, `"bottom_right"`, `"bottom_left"`,
    /// `"bottom_center"`. Mirrors grid-ui `Overlay::corner`.
    pub fn corner(self, corner: &str) -> Self {
        self.prop("corner", PropValue::Text(corner.to_string()))
    }
    /// **How far the panel is lifted off the page** — a full panel, or a bubble just above its
    /// target. Mirrors grid-ui `Overlay::panel_elevation`.
    pub fn panel_elevation(self, elevation: crate::ViewElevation) -> Self {
        self.prop("panel_elevation", elevation)
    }
    /// **The arrows across the panel move the keyboard, as Tab does** — for a panel whose controls
    /// are a row of buttons. Off by default.
    pub fn item_keys(self, on: bool) -> Self {
        self.prop("item_keys", PropValue::Bool(on))
    }
    /// Modal (the default): a dimming scrim, and outside input swallowed. Off, outside input falls
    /// through to the page — a light-dismiss popover.
    pub fn blocking(self, on: bool) -> Self {
        self.prop("blocking", PropValue::Bool(on))
    }
    /// **Whether opening takes the keyboard.** Default `true` (a dialog, a menu); `false` leaves the
    /// keyboard in the control beside it — mirrors grid-ui `Overlay::keyboard`.
    pub fn keyboard(self, takes: bool) -> Self {
        self.prop("keyboard", PropValue::Bool(takes))
    }
    /// Whether it starts up. The starting value only — to follow state you hold, the host binds a
    /// signal with `open`. A surface **born** open is already there and plays no arrival; one
    /// that *becomes* open arrives.
    pub fn default_open(self, on: bool) -> Self {
        self.prop("default_open", PropValue::Bool(on))
    }
    /// **Blur what is behind it.** The scrim's counterpart: a scrim tints what is underneath, a
    /// blur takes its detail away, and a surface may want either, both or neither.
    ///
    /// Strength is the theme's `overlay_frost_radius` — a described surface asks for the effect,
    /// never a number, so a theme that wants a flat backdrop answers for every surface at once.
    pub fn blur(self, on: bool) -> Self {
        self.prop("blur", PropValue::Bool(on))
    }
    /// **Whether the panel is drawn as a panel** (its own fill, border and shadow). Default `true`;
    /// `false` puts the content straight on the backdrop — mirrors grid-ui `Overlay::decorated`.
    pub fn decorated(self, on: bool) -> Self {
        self.prop("decorated", PropValue::Bool(on))
    }
}

impl List {
    /// The item selected to begin with, by position.
    pub fn selected(self, index: usize) -> Self {
        self.prop("selected", PropValue::Int(index as i64))
    }
    /// The width of the selected item's outline; unset, the theme's ring.
    pub fn border_width(self, width: f64) -> Self {
        self.prop("border_width", PropValue::Float(width))
    }
}

impl CardGrid {
    pub fn selected(self, key: impl Into<String>) -> Self {
        self.prop("selected", key.into())
    }
}

impl MessageList {
    /// Bound the viewport to this many text lines, instead of a height from its parent.
    pub fn visible_lines(self, lines: u32) -> Self {
        self.prop("visible_lines", PropValue::Int(i64::from(lines)))
    }

    /// Append a wrapped plain-text entry. Other entries are ordinary children.
    pub fn message(self, text: impl Into<String>) -> Self {
        self.prop("message", PropValue::Text(text.into()))
    }
}

impl Scroll {
    /// **A child that stays put over the content** — not scrolled, out of its flow — such as an
    /// `EdgeHint`. Written as the child's `slot: "pinned"`.
    pub fn pinned(self, child: impl Into<ViewNode>) -> Self {
        let child: ViewNode = child.into();
        self.child(child.prop("slot", crate::PropValue::Text("pinned".into())))
    }

    /// Follow appended content only while the reader is at the bottom (default false).
    pub fn follow_bottom(self, follow: bool) -> Self {
        self.prop("follow_bottom", follow)
    }

    /// Which way it scrolls.
    pub fn axes(self, axes: ViewScrollAxes) -> Self {
        self.prop("axes", axes)
    }
    /// Where it puts the descendant it follows — minimally in view, or centred.
    pub fn reveal_align(self, align: ViewRevealAlign) -> Self {
        self.prop("reveal_align", align)
    }
    /// Whether a scrollbar may appear (default `true`); off also gives back its gutter.
    pub fn scrollbars(self, on: bool) -> Self {
        self.prop("scrollbars", PropValue::Bool(on))
    }
    /// Let the view move past the ends of its content, so a centred target still reaches the
    /// middle when there is nothing on one side of it.
    pub fn overscroll(self, on: bool) -> Self {
        self.prop("overscroll", PropValue::Bool(on))
    }
    /// Ease the view to where it is going over this many seconds; `0` jumps.
    pub fn smooth_scroll(self, seconds: f32) -> Self {
        self.prop("smooth_scroll", PropValue::Float(seconds as f64))
    }
}

impl Grid {
    /// The column track template — CSS-like strings (`"1fr"`, `"22px"`, `"auto"`).
    pub fn columns<S: Into<String>>(self, tracks: impl IntoIterator<Item = S>) -> Self {
        self.prop("columns", track_list(tracks))
    }
    /// The row track template.
    pub fn rows<S: Into<String>>(self, tracks: impl IntoIterator<Item = S>) -> Self {
        self.prop("rows", track_list(tracks))
    }
    /// The named areas, one string per grid row.
    pub fn areas<S: Into<String>>(self, areas: impl IntoIterator<Item = S>) -> Self {
        self.prop("areas", track_list(areas))
    }
}

/// A list of CSS-like track strings as a property value.
fn track_list<S: Into<String>>(items: impl IntoIterator<Item = S>) -> PropValue {
    PropValue::List(
        items
            .into_iter()
            .map(|t| PropValue::Text(t.into()))
            .collect(),
    )
}
