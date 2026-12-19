//! [`DockFrame`] — a titled, collapsible frame for hosting a Dock's content.
//!
//! ```ignore
//! DockFrame::new("FILES")
//!     .open(expanded)                                   // fixed, or followed
//!     .header_actions(Badge::neutral("3"))              // at the right of the title row
//!     .child(files)                                     // the body
//!
//! DockFrame::new("Development")                         // a title row of the caller's own
//!     .variant(DockFrameVariant::Section)
//!     .header(Flex::row().gap(Spacing::S2).child([Avatar::new("dev"), Label::new("Development")]))
//!     .child(members)
//! ```
//!
//! It is the bracket-framed shell an app-side Dock drops its content into: a **title row** (the
//! grip, the fold chevron and the title — or a header of the caller's own — with the header actions
//! at its right) over a **body** that holds the content. The whole frame reuses
//! [`Pane`](super::Pane)'s corner brackets via the shared [`PaintCx::bracket_frame`].
//!
//! Presentation-only and domain-neutral, like [`ItemGroup`](super::ItemGroup): whether it is open
//! is the caller's value ([`open`](DockFrame::open)) — a click on the title row writes the new
//! state into it, and sends [`on_toggle`](DockFrame::on_toggle)'s action with it, for a state an
//! action owns; a folded body leaves the layout (`display: none`).
//!
//! **Every part is made once**, in [`new`](DockFrame::new), and each builder hands a value to the
//! parts that follow it — the variant, the grip, the chevron, the rail — so nothing is made again
//! when one changes.
//!
//! **The grip is the frame's handle.** A frame made draggable (`.draggable_as(..)`) is picked up by
//! its grip and nowhere else ([`DragExt::drag_by_handle`]), so its title row still folds on a click
//! and its body keeps its own presses.
//!
//! **Rail mode.** A Dock hosted in a [`ChromeRegion`](super::ChromeRegion) can collapse to an
//! **icon rail**: bind the region's [`RegionMode`] with [`rail`](DockFrame::rail), and while it is
//! [`RegionMode::CollapsedRail`] the frame shows a single centred [`Icon`] instead of its title row
//! and body. It reads the mode and never writes it.

use crate::builders::{
    DragExt, EventExt, HintExt, IntoLive, LayoutExt, LiveValue, Parent, PlaceExt, PresenceExt,
    StyleExt,
};
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Space, Spacing, Track};
use crate::theme::FrameStyle;
use crate::widgets::{Flex, Glyph, Grid, HintPlacement, Icon, Label, RegionMode, Row, RowVariant};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

/// Chevron glyphs for expanded / collapsed states.
const CHEVRON_OPEN: &str = "▾";
const CHEVRON_CLOSED: &str = "▸";
/// The grip glyph a [`Dock`](DockFrameVariant::Dock)'s title row shows by default — **the handle
/// a row of a reorderable list is dragged by**, the same on every list so one gesture reads one
/// way. Another one is set with [`DockFrame::grip_glyph`].
const GRIP: &str = "⠿";
/// Inset of the header + body from the bracket frame, so content never collides with the corner
/// brackets.
const CONTENT_PAD: Spacing = Spacing::S2;
/// Tighter inset in [`RegionMode::CollapsedRail`], so the centred icon fits a thin rail.
const RAIL_PAD: Spacing = Spacing::S1;
/// Inset when [`frameless`](DockFrame::frameless): no brackets to clear.
const FRAMELESS_PAD: Spacing = Spacing::Px;
/// Gap between the title bar and the body.
const HEADER_BODY_GAP: Spacing = Spacing::S2;
/// Gap between body rows.
const BODY_GAP: Spacing = Spacing::S1;

/// **The frame's parts, named.** Each says which one it is ([`PlaceExt::area`]) and the frame asks
/// by name within its own template — never by its position in `children`.
pub const HEADER_AREA: &str = "header";
/// The dock's content.
pub const BODY_AREA: &str = "body";
/// The single glyph shown instead of everything else in [`RegionMode::CollapsedRail`].
pub const RAIL_AREA: &str = "rail";
/// The title row's fold toggle.
pub const TOGGLE_AREA: &str = "toggle";
/// The title row's slot for a caller's own affordances.
pub const HEADER_ACTIONS_AREA: &str = "header_actions";
/// The title, or a header written by the caller ([`header`](DockFrame::header)) in its place.
const TITLE_AREA: &str = "dock.title";

/// **How a [`DockFrame`]'s title row is laid out.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum DockFrameVariant {
    /// The dock's own frame: a grip and the fold chevron before the title, header actions at the
    /// right, the body under the whole row. The default.
    #[default]
    Dock,
    /// **A section of a list** — a modern sidebar's group: the title first, the fold chevron at
    /// the end of the row, no grip. Only the title row differs: the body is laid out as in a
    /// `Dock`.
    Section,
}

/// A titled, collapsible, bracket-framed container for a Dock.
pub struct DockFrame {
    base: Base,
    expanded: crate::builders::Controlled<bool>,
    /// The action a fold sends, with the new state ([`on_toggle`](DockFrame::on_toggle)).
    toggle: Signal<Option<heca_view::Intent>>,
    /// Active (current) state: a faint **wash** of the theme's workspace colour at
    /// `active_wash_alpha` — a wash, not the panel a selected *row* gets, so a container hint never
    /// cancels out the selection inside it.
    active: Signal<bool>,
    /// Sidebar-nav cursor state: a hollow **accent ring**, which reads over the selected panel
    /// rather than replacing it — an edge and a fill, never two fills.
    nav: Signal<bool>,
    /// **"You were just here"** — the workspace `prefix+Shift+l` would return to. The faintest
    /// of the four weights, painted under the active wash. See [`previous`](DockFrame::previous).
    previous: Signal<bool>,
    /// Whether the hosting region is a rail now ([`rail`](DockFrame::rail)).
    rail: Signal<bool>,
    /// The glyph the rail shows.
    rail_glyph: Signal<Glyph>,
    /// Corner brackets and the inset that clears them; without, for a dock hosted inside an
    /// already-framed container ([`frameless`](DockFrame::frameless)).
    framed: Signal<bool>,
    /// The named rows of [`ROWS`], as a stylesheet writes `grid-template-areas`: the title then
    /// the body. Held because [`grid_template`](Component::grid_template) hands out a borrow.
    areas: Vec<String>,
    /// How the title row is laid out.
    variant: Signal<DockFrameVariant>,
    /// Whether a [`Dock`](DockFrameVariant::Dock)'s title row shows the grip.
    grip: Signal<bool>,
    /// The glyph the grip shows ([`grip_glyph`](Self::grip_glyph)); [`GRIP`] while `None`.
    grip_glyph: Signal<Option<String>>,
    /// Whether the header folds the body; `false` hides the chevron and keeps the body open.
    collapsible: Signal<bool>,
    /// The size of the title row ([`title_size`](Self::title_size)); `None` takes the frame's.
    title_size: Signal<Option<crate::style::WidgetSize>>,
    /// The fold letter's tone ([`fold_hint_tone`](DockFrame::fold_hint_tone)).
    fold_tone: Signal<Option<crate::Tone>>,
}

/// **What a dock draws round its box**: the theme's border in corner brackets while it is `framed`,
/// and the keyboard cursor's ring ([`nav_edge_width`]) always.
fn dock_outline(framed: Signal<bool>) -> Outline {
    Outline::NONE
        .or_while(Edge::Theme, framed)
        .style(FrameStyle::Bracketed)
        .or(Edge::Measured(nav_edge_width))
}

/// **The width of the keyboard cursor's ring round a dock** — a share of the selection edge, never
/// thinner than the dock's own floor at its font.
fn nav_edge_width(theme: &heca_theme::Theme, font: f32) -> f32 {
    (crate::theme::selection_edge_width(theme) * metrics().dock_frame.nav_border_scale).max(
        metrics().dock_frame.nav_border_floor.resolve(font) * metrics().dock_frame.nav_border_share,
    )
}

#[heca_grid_ui_macros::props]
impl DockFrame {
    /// **The name the title row carries** — the toggle and the header actions beside it: what a
    /// letter is anchored to ([`hint_anchor`](crate::builders::HintExt::hint_anchor)) to sit on the
    /// header line.
    pub const HEADER: &'static str = HEADER_AREA;

    /// **The reorder handle's glyph** every reorderable list shares — what a frame's grip shows by
    /// default, and what anything else that is dragged by a handle shows, so one gesture reads one
    /// way everywhere.
    pub const GRIP: &'static str = GRIP;

    /// The slot a title row of the caller's own goes in ([`header`](Self::header)).
    const TITLE: &'static str = "header";
    /// The slot at the right of the title row ([`header_actions`](Self::header_actions)).
    const ACTIONS: &'static str = "header_actions";

    /// A new expanded frame titled `title`. Add body content with `.child(...)` and header
    /// controls with `.header_actions(...)`.
    pub fn new(title: impl Into<String>) -> Self {
        let expanded = crate::builders::Controlled::new(true);
        let shown = expanded.signal();
        let folds = expanded.clone();
        let collapsible = signal(true);
        let variant = signal(DockFrameVariant::Dock);
        let grip = signal(true);
        let grip_glyph = signal(None::<String>);
        let toggle = signal(None::<heca_view::Intent>);
        let title_size = signal(None);
        let fold_tone = signal(None);
        let rail = signal(false);
        let rail_glyph = signal(Glyph::FolderOpen);
        let framed = signal(true);
        let open = move || shown.get() || !collapsible.get();
        let is = move |which: DockFrameVariant| variant.get() == which;
        let chevron = move || {
            Label::new(move || chevron_for(open()).to_string()).hidden(move || !collapsible.get())
        };
        let header =
            Grid::new()
                // The toggle takes what the actions leave; the actions keep their natural width.
                .template_column("1fr auto")
                .template_area(&format!("{TOGGLE_AREA} {HEADER_ACTIONS_AREA}"))
                .align("center")
                // The title and the actions beside it are one size: the title row's.
                .size(title_size)
                .area(HEADER_AREA)
                .hidden(move || rail.get())
                .child([
                    crate::WidgetModel::new(
                        Row::new()
                            .variant(RowVariant::List)
                            .area(TOGGLE_AREA)
                            // A fold is the user's change of the open state, and sends the
                            // caller's action with it.
                            .on_click(move |ev| {
                                if !collapsible.get_untracked() {
                                    return;
                                }
                                let now = folds.flip();
                                if let Some(intent) = toggle.get_untracked() {
                                    ev.dispatch(
                                        intent.arg("expanded", heca_view::PropValue::Bool(now)),
                                    );
                                }
                            })
                            // **Its letter sits on the chevron it folds** — geometry only this
                            // widget knows; what the letter MEANS is the caller's
                            // (`fold_hint_tone`).
                            .hint_placement(move || match variant.get() {
                                DockFrameVariant::Dock => HintPlacement::TopLeft,
                                DockFrameVariant::Section => HintPlacement::TopRight,
                            })
                            .hint_tone(fold_tone)
                            .child([
                                // **The grip is the frame's handle**: a frame that can be dragged
                                // is picked up by it, and nowhere else.
                                crate::WidgetModel::new(
                                    Label::new(move || {
                                        grip_glyph.get().unwrap_or_else(|| GRIP.to_owned())
                                    })
                                    .drag_handle()
                                    .hidden(move || !(grip.get() && is(DockFrameVariant::Dock))),
                                ),
                                crate::WidgetModel::new(chevron().hidden(move || {
                                    !collapsible.get() || !is(DockFrameVariant::Dock)
                                })),
                                crate::WidgetModel::new(
                                    Flex::row()
                                        .align("center")
                                        .grow(1.0)
                                        .area(TITLE_AREA)
                                        .child(Label::new(title.into()).grow(1.0)),
                                ),
                                crate::WidgetModel::new(chevron().hidden(move || {
                                    !collapsible.get() || !is(DockFrameVariant::Section)
                                })),
                            ]),
                    ),
                    // They end where a row's content ends, so a count in the title row lines up
                    // with the badges at the end of the rows under it.
                    crate::WidgetModel::new(
                        Flex::row()
                            .align("center")
                            .justify("end")
                            .padding_right(crate::widgets::row::LIST_INSET)
                            .hidden_while_empty(true)
                            .area(HEADER_ACTIONS_AREA),
                    ),
                ]);
        let body = Flex::column()
            .gap(BODY_GAP)
            .area(BODY_AREA)
            .hidden(move || rail.get() || !open());
        // The rail is what is there instead of the other two: it covers every track, from the
        // first.
        let rail_part = Flex::row()
            .justify("center")
            .area(RAIL_AREA)
            .row_span(crate::style::Span::All)
            .hidden(move || !rail.get())
            .child(Icon::new(Glyph::FolderOpen).glyph(rail_glyph).size(
                crate::style::SizeToken::theme(crate::measure!(widgets.dock_frame.rail_icon_size)),
            ));
        let nav = signal(false);
        let base = Base::new()
            .outline(dock_outline(framed))
            .reveal_while(nav)
            .child([
                crate::WidgetModel::new(header),
                crate::WidgetModel::new(body),
                crate::WidgetModel::new(rail_part),
            ])
            .content_area(BODY_AREA)
            .single_content_area(Self::TITLE, TITLE_AREA)
            .single_content_area(Self::ACTIONS, HEADER_ACTIONS_AREA);
        // Picked up only by the grip while the title row shows one.
        LiveValue::live(move || grip.get() && is(DockFrameVariant::Dock))
            .show_in(base.drag_by_handle, &base);
        Self {
            base,
            expanded,
            toggle,
            active: signal(false),
            nav,
            previous: signal(false),
            rail,
            rail_glyph,
            framed,
            areas: vec![HEADER_AREA.to_string(), BODY_AREA.to_string()],
            variant,
            grip,
            grip_glyph,
            collapsible,
            title_size,
            fold_tone,
        }
        // Inset content from the brackets, tighter in a rail and without brackets.
        .padding(move || {
            Space::from(match (rail.get(), framed.get()) {
                (true, _) => RAIL_PAD,
                (false, false) => FRAMELESS_PAD,
                (false, true) => CONTENT_PAD,
            })
        })
        .gap(HEADER_BODY_GAP)
    }

    /// **How the title row is laid out** ([`DockFrameVariant`]): `Dock` (the default) or `Section`
    /// for a group in a list — title first, chevron at the end. The body is the same in both.
    ///
    /// ```ignore
    /// DockFrame::new("Development").variant(DockFrameVariant::Section).child(members)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn variant(mut self, variant: impl IntoLive<DockFrameVariant>) -> Self {
        variant.into_live().layout_in(self.variant, &mut self.base);
        self
    }

    /// **A title row written by the caller** — any widget, composed as it likes, in the title's
    /// place: the variant still puts the grip and the chevron round it, and the frame still owns
    /// folding — a click on the row folds the body. Controls inside it keep their own input.
    ///
    /// ```ignore
    /// DockFrame::new("Development")
    /// .header(Flex::row().gap(Spacing::S2).child([Avatar::new("dev"), Label::new("Development")]))
    /// ```
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn header(mut self, c: impl crate::builders::IntoComponent) -> Self {
        self.base
            .fill_content(Some(Self::TITLE), c.into_component());
        self
    }

    /// **Whether the header folds the body** (default `true`). `false`: no chevron, the body stays
    /// open and a click on the header folds nothing.
    #[heca_grid_ui_macros::prop]
    pub fn collapsible(mut self, collapsible: impl IntoLive<bool>) -> Self {
        collapsible
            .into_live()
            .layout_in(self.collapsible, &mut self.base);
        self
    }

    /// **Whether a [`Dock`](DockFrameVariant::Dock)'s title row shows the grip** (default `true`).
    /// A [`Section`](DockFrameVariant::Section) has none.
    #[heca_grid_ui_macros::prop]
    pub fn grip(mut self, grip: impl IntoLive<bool>) -> Self {
        grip.into_live().layout_in(self.grip, &mut self.base);
        self
    }

    /// **The glyph the grip shows** (default `⠿`, the reorder handle every reorderable list
    /// shares). Set one only for a handle that genuinely means something else:
    ///
    /// ```ignore
    /// DockFrame::new("Lobby").grip_glyph("≡")
    /// ```
    ///
    /// Takes an `Option` too, and a value that changes: `None` shows the default, so a frame that
    /// is only sometimes a reorderable row needs no branch.
    #[heca_grid_ui_macros::prop]
    pub fn grip_glyph(mut self, glyph: impl IntoLive<Option<String>>) -> Self {
        glyph.into_live().layout_in(self.grip_glyph, &mut self.base);
        self
    }

    /// **The size of the title row alone** — its text, its padding and everything in
    /// [`header_actions`](Self::header_actions); fixed, or a value that changes. The body keeps its
    /// own size.
    ///
    /// ```ignore
    /// DockFrame::new("ws1").title_size(WidgetSize::Caption).header_actions(count).child(panes)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn title_size(mut self, size: impl IntoLive<Option<crate::style::WidgetSize>>) -> Self {
        size.into_live().layout_in(self.title_size, &mut self.base);
        self
    }

    /// Drop the corner-bracket frame (and tighten the content inset) — fixed, or a value that
    /// changes. Use when the dock is hosted inside an already-framed container — e.g. a sidebar
    /// shell.
    #[heca_grid_ui_macros::prop]
    pub fn frameless(mut self, frameless: impl IntoLive<bool>) -> Self {
        let frameless = frameless.into_live();
        LiveValue::live(move || !frameless.now()).layout_in(self.framed, &mut self.base);
        self
    }

    /// **Whether it is open — the caller's value** (React's controlled value; HTML `<details
    /// open>`). A `Signal<bool>` is shared both ways: a fold writes it. A fixed or derived value is
    /// shown as it is: a fold only tells [`on_change`](Self::on_change) and sends
    /// [`on_toggle`](Self::on_toggle)'s action, and it folds when the caller moves the value.
    ///
    /// ```ignore
    /// let open = signal(true);
    /// DockFrame::new("FILES").open(open).child(files)    // `open` follows every fold
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn open(self, open: impl IntoLive<bool>) -> Self {
        self.expanded.control(open, &self.base);
        self
    }

    /// **Whether it starts open, then its own** (React's `defaultValue`): a fold folds it, and
    /// [`on_change`](Self::on_change) hears each one. Without either builder it starts open.
    #[heca_grid_ui_macros::prop]
    pub fn default_open(self, open: bool) -> Self {
        self.expanded.start_at(open, &self.base);
        self
    }

    /// **What to do when the user folds or unfolds it**, with the new state. Not told when the
    /// caller moves the value.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(self, f: impl Fn(bool) + 'static) -> Self {
        self.expanded.on_change(f);
        self
    }

    /// **The action a fold sends**, for an open state an action owns (a workspace folded through
    /// its action, so keys and scripts fold it the same way). Sent with `expanded`, the new state,
    /// to the listener of whatever holds the frame — as `on_press` sends its action.
    ///
    /// ```ignore
    /// DockFrame::new("ws1").open(is_open).on_toggle(Intent::new("toggle_workspace_collapsed"))
    /// ```
    #[heca_grid_ui_macros::host_only("an event — a description binds it with `on(\"toggle\", ..)`")]
    pub fn on_toggle(self, intent: heca_view::Intent) -> Self {
        self.toggle.set(Some(intent));
        self
    }

    /// **The Dock's own affordances at the right of the title row** — a search field, a count.
    /// Controls keep their own input and focus; clicking one does not fold the dock. Given again,
    /// it replaces what was there.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn header_actions(mut self, c: impl crate::builders::IntoComponent) -> Self {
        self.base
            .fill_content(Some(Self::ACTIONS), c.into_component());
        self
    }

    /// **What the fold control's letter means**, for the theme to colour.
    ///
    /// Folding is a real act, so the toggle earns a letter — but which *class* of target it reads
    /// as belongs to whoever is assembling the surface: a domain-neutral widget claiming one of
    /// `accent`, `warning` and the rest would be the library deciding app styling. Unset, the
    /// letter takes the picker's own colour.
    ///
    /// ```ignore
    /// DockFrame::new("Docker").fold_hint_tone(Tone::Muted)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn fold_hint_tone(self, tone: impl IntoLive<Option<crate::Tone>>) -> Self {
        tone.into_live().show_in(self.fold_tone, &self.base);
        self
    }

    /// Mark the frame active (the current one). A state background is painted only when the
    /// theme enables `active_wash_alpha`; it is off by default. Defaults to inactive.
    ///
    /// No DOM attribute; ARIA `aria-current`.
    #[heca_grid_ui_macros::prop]
    pub fn current(mut self, active: impl IntoLive<bool>) -> Self {
        active.into_live().paint_in(self.active, &mut self.base);
        self
    }

    /// Mark this frame as the workspace a **back-and-forth** binding would return to
    /// (`prefix+Shift+l`). The faintest wash of the selection colour, under the active one, so a
    /// frame that is both reads as active.
    ///
    /// No DOM counterpart: ARIA has no "where you were"; the name says it.
    #[heca_grid_ui_macros::prop]
    pub fn previous(mut self, on: impl IntoLive<bool>) -> Self {
        on.into_live().paint_in(self.previous, &mut self.base);
        self
    }

    /// Mark the frame as the sidebar-nav **cursor** — a hollow accent border, shown distinctly
    /// from the active wash. Defaults to off.
    ///
    /// No DOM attribute; ARIA `aria-selected`.
    #[heca_grid_ui_macros::prop]
    pub fn nav_selected(mut self, on: impl IntoLive<bool>) -> Self {
        on.into_live().paint_in(self.nav, &mut self.base);
        self
    }

    /// Make the frame **rail-aware**: while the hosting region's [`RegionMode`] is
    /// [`RegionMode::CollapsedRail`], it shows `glyph` (a centred [`Icon`]) instead of its title
    /// row and body.
    ///
    /// ```ignore
    /// let mode = signal(RegionMode::Expanded);         // the host's; its toggle writes it
    /// ChromeRegion::vertical()
    ///     .mode(mode)
    ///     .dock(DockFrame::new("FILES").rail(mode, Glyph::FolderOpen))
    /// ```
    #[heca_grid_ui_macros::host_only("bound to a live host signal, which static data cannot drive")]
    pub fn rail(mut self, mode: Signal<RegionMode>, glyph: impl IntoLive<Glyph>) -> Self {
        LiveValue::live(move || mode.get() == RegionMode::CollapsedRail)
            .layout_in(self.rail, &mut self.base);
        glyph.into_live().show_in(self.rail_glyph, &self.base);
        self
    }
}

fn chevron_for(open: bool) -> &'static str {
    if open { CHEVRON_OPEN } else { CHEVRON_CLOSED }
}

/// **The frame's shape, as a stylesheet would write it: a title at its own height over a body
/// that takes the rest.**
///
/// It used to be a flex column, which meant the body sized to its rows — so a dock given half a
/// sidebar drew a 914px body inside a 450px frame, its rows ran off the bottom, and its own scroll
/// area, handed more height than it held, had nothing left to scroll. `1fr` is the whole of that:
/// what the title leaves, and no more, whatever is inside it.
const ROWS: [Track; 2] = [Track::Auto, Track::Fr(1.0)];

impl Component for DockFrame {
    crate::builders::retain_value!(expanded);

    /// **The cursor is on this frame**: lights the outline its nav signal is bound to, the way a
    /// [`Row`] does, so a dock's cursor reaches it by key with nothing wired.
    fn set_selected(&self, on: bool) -> bool {
        use heca_reactive::{SignalGet as _, SignalUpdate as _};
        if self.nav.get_untracked() != on {
            self.nav.set(on);
        }
        true
    }

    /// The frame arranges its parts; `ROWS` says how.
    fn taffy_style(&self) -> taffy::Style {
        self.base
            .style
            .layout
            .to_taffy_grid(self.base.font, &[], &ROWS)
    }

    /// **The header and the body are placed by NAME, against this.** The column track is left
    /// unsaid on purpose: an implicit track fills, so the frame's parts are as wide as the frame.
    fn grid_template(&self) -> Option<crate::style::GridTemplate<'_>> {
        Some(crate::style::GridTemplate {
            columns: &[],
            rows: &ROWS,
            areas: &self.areas,
        })
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        let radius = cx.theme().border_radius();
        let b = self.base.bounds;
        let fill = self.base.style.visual.fill_in(cx.theme());

        // Background fill — rounded by theme radius. An explicit `.glow(..)`
        // (StyleExt) wins; otherwise the theme rest glow gives the frame the
        // shared neon identity at rest, scaled by `glow_size`.
        if let Some(f) = fill {
            let glow = self.base.style.visual.glow.or_else(|| {
                cx.rest_glow(cx.theme().colors.active_glow_radius * metrics().dock_frame.glow)
            });
            cx.rect(b, f, None, radius, glow);
        }

        // Container-wide state backgrounds are optional and use the documented theme opacity.
        // Apply it only to these draws: text, badges and the navigation outline stay crisp.
        cx.with_opacity(cx.theme().colors.active_wash_alpha, |cx| {
            if self.previous.get_untracked() && !self.active.get_untracked() {
                cx.rect(
                    b,
                    cx.theme().colors.effective_workspace_previous_background(),
                    None,
                    radius,
                    None,
                );
            }
            if self.active.get_untracked() {
                cx.rect(
                    b,
                    cx.theme().colors.effective_workspace_active_background(),
                    None,
                    radius,
                    None,
                );
            }
        });

        // Nav-cursor outline — a thick border + faint fill marking the cursor on this frame.
        // Drawn ALWAYS when nav, even on the active frame, so it stays visible where it coincides
        // with the active wash.
        //
        // ⚠️ **The cursor is an EDGE; what is selected is a FILL** — the same rule, and the same
        // reason, as `Row`'s nav outline. The two are drawn on the same box, so separating them by
        // hue cannot work (and was tried twice): separating them by *kind* can, because a ring lets
        // whatever is under it show through. So this draws the glowing accent border and only the
        // faintest wash — the selected panel underneath stays visible inside it.
        if self.nav.get_untracked() {
            let (cursor_c, glow, nav_wash, nav_outline) = {
                let t = cx.theme();
                (
                    cx.accent(),
                    t.colors.glow,
                    t.colors.interaction.nav_wash,
                    t.colors.interaction.nav_outline,
                )
            };
            cx.rect(
                b,
                cursor_c.with_alpha(nav_wash),
                cx.edge(
                    &self.base,
                    Edge::Measured(nav_edge_width),
                    cursor_c.with_alpha(nav_outline),
                ),
                radius,
                Some(Glow {
                    color: glow,
                    // Per-widget glow, intended: this widget's own measure, still scaled by
                    // `glow_size`.
                    radius: metrics().dock_frame.nav_glow_radius.resolve(self.base.font)
                        * metrics().dock_frame.nav_glow,
                    intensity: metrics().dock_frame.nav_glow_intensity,
                }),
            );
        }

        // Prominent flat corner-bracket frame (shared with Pane). Its edge is worn only while the
        // frame is framed (`dock_outline`), so a frameless dock draws none.
        cx.bracket_frame(&self.base, b);
    }
}

impl StyleExt for DockFrame {}

/// Its callers' children go in its body, the part its constructor names as its content area.
impl Parent for DockFrame {}
