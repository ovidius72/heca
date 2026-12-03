//! [`Overlay`] — the base overlay surface: scrim + panel chrome + viewport
//! positioning, shared by every overlay widget.
//!
//! **Blocking is a property of this layer, not a per-widget reimplementation**:
//! a *blocking* overlay paints a dimming scrim over
//! the whole viewport and swallows outside input (modal — [`Dialog`](super::Dialog));
//! a non-blocking one lets outside input fall through (light-dismiss popovers).
//! Positioning is a [property](OverlayPosition) of this layer: the default
//! [`Center`](OverlayPosition::Center) fills the viewport (`Percent(1.0)`²) and
//! **centers** its single panel child with real taffy layout, so every
//! descendant gets true bounds (hint picker + pointer hit-testing need them);
//! [`Anchored`](OverlayPosition::Anchored) instead hangs the panel off a trigger
//! rect (below/flip-above/clamp — [`place_anchored`]) for dropdown/popover
//! specializations. (The `Select`/`Tooltip`/`ContextMenu` widgets still own their
//! placement today; converting their panel *presentation* to compose an anchored
//! `Overlay` is the follow-up — the placement authority now lives here.)
//!
//! **Composition, not inheritance.** A specialized overlay widget ([`Dialog`](super::Dialog))
//! *composes* an `Overlay` as its subtree — the `Overlay` owns presentation
//! (scrim, shadow, panel fill, bracket reticle) and geometry
//! ([`overlay_occludes`](Component::overlay_occludes)); the specialization owns
//! its content and behaviour (focus trap, keyboard, dismissal policy) and
//! intercepts events *before* the `Overlay`'s own standalone handling runs.
//! Used directly (a host mounting an arbitrary — e.g. `realize`d — panel), the
//! `Overlay`'s own event handling provides the standard layer semantics:
//! nested-overlay-first routing, outside-click callback, blocking swallow.
//!
//! Paint goes through [`PaintCx::with_overlay`], so an overlay opened *inside*
//! this panel (a `Select` dropdown in a modal body) records a **deeper** scene
//! segment and composites above everything this overlay draws — see
//! [`Scene::overlay_segments`](crate::scene::Scene::overlay_segments).
//!
//! The surface separates construction, lifecycle, component behavior, panel chrome and placement.

mod chrome;
mod component;
mod lifecycle;
mod place;

pub use chrome::{PanelChrome, PanelElevation, PanelGlow, PanelLook, paint_panel_chrome};
pub use place::{
    AnchorSide, BesideSide, OverlayPosition, place_anchored, place_anchored_on, place_at_point,
    place_beside, place_top,
};

use crate::animation::Animation;
use crate::builders::{LayoutExt, PlaceExt};
use crate::component::Edge;
use crate::component::{Base, Component, Event, Handled, PaintCx, place_floating};
use crate::event::WidgetIntent;
use crate::style::{Align, Justify, Length};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate};
use std::cell::Cell;

/// The overlay's one part, found by name: the panel it centers and decorates.
pub(crate) const PANEL_AREA: &str = "panel";

/// The base overlay surface: a viewport-filling, centering layer that paints a panel (its single
/// child) with the shared overlay chrome — optional scrim, drop shadow, theme surface fill, and the
/// bracket reticle.
///
/// Build with [`Overlay::new`], hand it the panel via [`panel`](Overlay::panel) (or
/// a mapper-produced `crate::WidgetModel` goes through the same builder), and raise it
/// with [`show`](Component::show) / [`close`](Overlay::close) / [`toggle`](Overlay::toggle) — or
/// bind
/// [`open_signal`](Overlay::open_signal), which a composing widget does.
/// [`blocking`](Overlay::blocking) selects the layer policy: blocking (default) = scrim + swallow
/// outside input; non-blocking = outside input falls through (light dismiss).
/// [`animation`](Overlay::animation) says how it arrives and leaves; without one it simply appears
/// and goes.
/// **A surface you can show and close from anywhere** — copyable, so it goes into any closure.
///
/// ```ignore
/// let confirm = Dialog::new("Close pane?").body(..).action(..);
/// Button::new("Delete").on_click(move |_| confirm.show())
/// ```
///
/// `show`/`hide` on the widget itself take `&mut self`, so a closure living inside a button can
/// never hold one while the surface sits beside it. That is why every caller reached for the raw
/// signal instead. This is the signal with the two verbs on it, and nothing else.
#[derive(Clone, Copy)]
pub struct SurfaceHandle {
    open: Signal<bool>,
}

impl SurfaceHandle {
    /// Wrap a surface's open signal.
    pub fn new(open: Signal<bool>) -> Self {
        Self { open }
    }

    /// Put it on screen.
    pub fn show(&self) {
        heca_reactive::SignalUpdate::set(&self.open, true);
    }

    /// Take it off screen.
    pub fn close(&self) {
        heca_reactive::SignalUpdate::set(&self.open, false);
    }

    /// Show it if it is closed, close it if it is up.
    pub fn toggle(&self) {
        let now = heca_reactive::SignalGet::get_untracked(&self.open);
        heca_reactive::SignalUpdate::set(&self.open, !now);
    }

    /// Whether it is up.
    pub fn is_open(&self) -> bool {
        heca_reactive::SignalGet::get_untracked(&self.open)
    }

    /// The signal itself, for binding something else to the same state.
    pub fn signal(&self) -> Signal<bool> {
        self.open
    }
}

pub struct Overlay {
    base: Base,
    /// Blocking layer policy: scrim + swallow outside input (modal). `false` ⇒
    /// no scrim; outside input falls through after the outside-click callback.
    blocking: bool,
    /// Whether what is behind this surface is blurred — see [`blur`](Overlay::blur).
    blur: bool,
    /// Whether the panel draws its own fill, border and shadow — see
    /// [`decorated`](Overlay::decorated).
    decorated: heca_reactive::Signal<bool>,
    /// Fired when a press lands outside the panel — the standalone dismissal
    /// hook (a composing widget usually implements its own policy instead).
    on_outside_click: Option<Box<dyn Fn()>>,
    /// Whether `item_next` / `item_previous` move the keyboard through the panel as Tab does.
    item_keys: bool,
    /// The panel's own minimum and maximum width and height, as written, and what the overlay last
    /// narrowed them to — so the room growing again gives them back, and limits the panel changes
    /// itself are taken as its new ones.
    panel_limits: Option<(PanelLimits, PanelLimits)>,
    /// **What the dismiss key means to this surface**, when it means anything.
    ///
    /// An open overlay already holds the keyboard (it follows `open`), so the key arrives here
    /// whatever composes it — it was simply dropped, because this widget answered pointer events
    /// and nothing else. Every surface built on top therefore wrote its own dismissal: `Dialog`,
    /// `ContextMenu` and `CommandPalette` each have one, three copies of the same sentence, and a
    /// surface **composed** rather than built — which is what a plugin writes — had none at all
    /// and could not be closed from the keyboard.
    ///
    /// Unset means unset: the key is left alone and passes to whatever composes this overlay, so
    /// the three widgets above keep answering it exactly as they did.
    on_dismiss: Option<Box<dyn Fn()>>,
    /// **Keyboard focus among the panel's focusable descendants.**
    ///
    /// Tab is the universal focus primitive — not a rebindable binding — and it belongs to
    /// whatever *contains* the focusables. That is this widget: an open overlay already holds the
    /// keyboard, and its panel is the subtree to walk. It lived only in `Dialog`, so a surface
    /// composed rather than built could not be tabbed through at all.
    focus: crate::focus::FocusManager,
    /// **Which of its own controls the keyboard starts on**, by the name that control goes by.
    ///
    /// The author's call, not the framework's: a confirm wants the safe button, a form wants its
    /// first field, and a menu wants nothing at all. Unset means nothing is focused, which is what
    /// every surface did before there was a way to say otherwise.
    default_focus: Option<String>,
    /// How the panel is placed: centered (default) or anchored to a trigger rect.
    position: OverlayPosition,
    /// Explicit panel size, applied to the panel child's style. `None` (default)
    /// leaves the panel to size itself from its content.
    panel_size: Option<(Length, Length)>,
    /// Last-seen viewport, cached during paint (scrim rect + anchored placement).
    viewport: Cell<Size>,
    /// Whether opening takes the keyboard — see [`keyboard`](Overlay::keyboard).
    keyboard: bool,
    /// A trigger that moves, followed in place — see [`anchored_to`](Overlay::anchored_to).
    anchor_source: Option<Signal<Rectangle>>,
    /// The point a panel placed [`at_point_to`](Overlay::at_point_to) follows.
    point_source: Option<Signal<Point>>,
    /// Where the panel was last placed — so putting it back in the same place after a layout asks
    /// for no frame (see `place_panel`).
    placed_at: Cell<Option<Rectangle>>,
    /// How the panel's frame looks — see [`PanelLook`].
    look: PanelLook,
}

impl Overlay {
    /// **The name the panel carries** — the box the overlay places and frames, its edge inside
    /// it: what finds an overlay's panel inside a tree.
    pub const PANEL: &'static str = PANEL_AREA;

    /// Follow `open`: up exactly while it is true, its keyboard following it.
    fn follow_open(mut self, open: Signal<bool>) -> Self {
        self.base.open = open;
        if self.keyboard {
            self.base.follow_focus_modal(open);
        }
        self.base
            .presence
            .assume_open(heca_reactive::SignalGet::get_untracked(&open));
        self
    }
}

#[heca_grid_ui_macros::props]
impl Overlay {
    /// A new (closed) blocking overlay with an empty panel slot.
    pub fn new() -> Self {
        let mut base = Base::viewport_layer();
        base.style.layout.direction = crate::style::Direction::Column;
        // Fill the viewport and center the panel on both axes — real taffy
        // centering, so every descendant gets true bounds.
        base.style.layout.justify = Justify::Center;
        base.style.layout.align = Align::Center;
        // Breathing room between the panel and the window edge. It doubles as the
        // inset for the viewport cap in `apply_panel_size`: the panel's `Percent(1.0)`
        // max resolves against this padded content box, so even a huge panel keeps
        // this margin and its border/glow is never shaved by the window edge.
        base.style.layout.padding =
            crate::style::Space::theme(crate::measure!(widgets.overlay.viewport_margin));
        // The flag every component carries, not one of this widget's own — see `Base::open`.
        let open = base.open;
        // **An open layer holds the keyboard.** Following `open` into `Base::focused`
        // (`Base::follow_focus_modal`) is the whole of how keys and intents reach a panel: the
        // framework delivers them down the focus owner's ancestor chain, so an open overlay is on
        // that path and a closed one is not. It replaces this widget forwarding every key and
        // intent into its panel by hand — the forwarding that had to exist because the overlay had
        // taken over its own subtree's walk in the first place. Modal: closing it gives the
        // keyboard back to the widget that held it when it opened.
        base.follow_focus_modal(open);
        Self {
            base,
            blocking: true,
            blur: false,
            decorated: heca_reactive::signal(true),
            on_outside_click: None,
            item_keys: false,
            panel_limits: None,
            on_dismiss: None,
            focus: crate::focus::FocusManager::new(),
            default_focus: None,
            position: OverlayPosition::Center,
            panel_size: None,
            viewport: Cell::new(Size::new(f64::INFINITY, f64::INFINITY)),
            keyboard: true,
            anchor_source: None,
            point_source: None,
            placed_at: Cell::new(None),
            look: PanelLook::default(),
            // No animation until one is declared: a surface that never asked for one is a cut,
            // costs nothing, and needs no special case anywhere.
        }
    }

    /// Set the **panel** — the single child this layer centers and decorates.
    /// The caller owns the panel's internal layout (padding, gaps, children);
    /// the overlay owns the chrome around it. Replaces any previous panel.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn panel(mut self, panel: impl crate::builders::IntoComponent) -> Self {
        self.base.children.clear();
        // The panel's edge is the panel's border, inside its box (`box-sizing: border-box`), worn
        // while the overlay is decorated; the layer that holds it wears nothing.
        let mut panel = panel.into_component().area(PANEL_AREA);
        let decorated = self.decorated;
        let worn = panel.base().outline.without(Edge::Panel).or(Edge::Panel);
        let base = panel.base_mut();
        base.outline = worn.worn_while(decorated);
        base.relayout_on(move || {
            heca_reactive::SignalGet::get(&decorated);
        });
        self.base.children.push(panel);
        // A new panel brings its own limits.
        self.panel_limits = None;
        self.apply_panel_size();
        self
    }

    /// Like [`panel`](Overlay::panel) but takes an already-boxed component —
    /// for a panel produced by a mapper returning `crate::WidgetModel` (e.g.
    /// `heca`'s `realize(ViewNode)`).
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    /// Give the panel an explicit size instead of letting it hug its content.
    ///
    /// The main reason to want this: **a [`ScrollRegion`](super::ScrollRegion)
    /// only scrolls when its parent bounds it.** A panel that sizes to its content
    /// simply grows with a long body, so nothing ever overflows and no scrollbar
    /// appears. Give the panel a height and the body can scroll inside it.
    ///
    /// `Length::Auto` on an axis means "as before" (hug the content). A
    /// [`Percent`](Length::Percent) resolves against the **viewport**, because the
    /// `Overlay` itself fills it — so `Percent(0.8)` is 80% of the viewport, not 80%
    /// of anything the caller laid out.
    ///
    /// Call order does not matter: this is stored on the overlay and re-applied
    /// whenever the panel is (re)set by [`panel`](Overlay::panel).
    ///
    /// ```ignore
    /// // A modal that is 60% of the viewport wide and 70% tall, whose body scrolls.
    /// Overlay::new()
    ///     .panel_size(Length::Percent(0.6), Length::Percent(0.7))
    ///     .panel(Flex::column().child(ScrollRegion::new().child(long_content)))
    /// ```
    #[heca_grid_ui_macros::host_only(
        "takes more than one value, which a single property cannot carry"
    )]
    pub fn panel_size(mut self, width: Length, height: Length) -> Self {
        self.panel_size = Some((width, height));
        self.apply_panel_size();
        self
    }

    /// Push the configured panel size onto the panel child's style, and **always**
    /// cap the panel at the viewport.
    ///
    /// The cap is unconditional, not part of `panel_size`: the `Overlay` fills the
    /// viewport, so `Percent(1.0)` here *is* the window. Without it a fixed `Px` panel
    /// (or a big content-sized one) draws larger than the window and gets cut off
    /// by the screen edge on both sides — a dialog must never be bigger than the
    /// thing it is centered in.
    fn apply_panel_size(&mut self) {
        let Some(panel) = self.base.child_in_area(PANEL_AREA) else {
            return;
        };
        let style = &mut panel.base_mut().style.layout;
        style.max_width.get_or_insert(Length::Percent(1.0));
        style.max_height.get_or_insert(Length::Percent(1.0));
        if let Some((w, h)) = self.panel_size {
            style.width = w;
            style.height = h;
        }
    }

    /// Layer policy: `true` (default) = modal — dimming scrim + outside input
    /// swallowed; `false` = light layer — no scrim, outside input falls through.
    #[heca_grid_ui_macros::prop]
    pub fn blocking(mut self, blocking: bool) -> Self {
        self.blocking = blocking;
        self
    }

    /// **Blur what is behind this surface.** The counterpart of the scrim: a scrim tints what is
    /// underneath, a frost takes its detail away, and a surface may want either, both or neither.
    ///
    /// ```ignore
    /// Overlay::new().blocking(true).blur(true).panel(map)   // the exposé's backdrop
    /// ```
    ///
    /// **Strength is the theme's**, not the caller's — `overlay_frost_radius`, beside the scrim
    /// alpha it is the counterpart of. A theme that wants a flat backdrop sets it to `0` and every
    /// blurred surface answers together; nothing is decided at a call site. Same bargain as every
    /// other token: the caller picks the semantic, the widget owns the pixels.
    ///
    /// **It blurs exactly what it occludes** — the viewport when [`blocking`](Overlay::blocking),
    /// the panel alone when not — and it **fades with the surface that asked for it**, so a
    /// dissolving overlay's backdrop dissolves with it instead of holding the session out of focus
    /// and snapping sharp in one frame.
    ///
    /// The blur is GPU work, so this widget only **records the request** at its place in the
    /// drawing order and the host performs it. That is why a
    /// blurred surface needs nothing from whoever places it — no registry, no declaration, no host
    /// pass keyed on it.
    #[heca_grid_ui_macros::prop]
    pub fn blur(mut self, blur: bool) -> Self {
        self.blur = blur;
        self
    }

    /// **Whether the panel is drawn as a panel** — its own fill, border and shadow, the material
    /// every dialog and menu wears ([`paint_panel_chrome`]). Default `true`: a dialog is a panel
    /// on the dimmed page.
    ///
    /// `false` draws none of it: the content sits straight on the backdrop (the scrim when
    /// [`blocking`](Overlay::blocking), the blur when [`blur`](Overlay::blur)). That is the shape
    /// of a surface that fills the window — the exposé's map, whose "panel" is the whole screen,
    /// where a panel fill would only lay a second tint over the scrim.
    ///
    /// ```ignore
    /// Overlay::new().blocking(true).panel(dialog)                          // a panel on the page
    /// Overlay::new().blocking(true).blur(true).decorated(false).panel(map) // content on the page
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn decorated(self, decorated: impl crate::builders::IntoLive<bool>) -> Self {
        decorated
            .into_live()
            .show_in_scope(self.decorated, heca_reactive::Scope::current());
        self
    }

    /// Set the panel placement (default [`OverlayPosition::Center`]). A description says
    /// `"position": "center"` or `"top"`; an anchored placement is native only.
    #[heca_grid_ui_macros::host_only(
        "an anchored placement carries a host-computed trigger rect, which static data cannot \
         supply; a description names \"center\" or \"top\" through realize"
    )]
    pub fn position(mut self, position: OverlayPosition) -> Self {
        self.position = position;
        self
    }

    /// Anchor the panel to a trigger `rect` (dropdown/popover placement): below,
    /// flipped above when no room, left-edge aligned, clamped into the viewport —
    /// see [`place_anchored`]. Uses the theme's `widgets.overlay.anchor_gap`; pair with a
    /// non-[`blocking`](Overlay::blocking) layer for a light-dismiss popover.
    #[heca_grid_ui_macros::host_only("a host-computed anchor rect, not authorable data")]
    pub fn anchored(mut self, rect: Rectangle) -> Self {
        self.position = OverlayPosition::Anchored {
            anchor: rect,
            gap: crate::style::Space::theme(crate::measure!(widgets.overlay.anchor_gap)),
        };
        self.hug_panel();
        self
    }

    /// **The colour of the panel's edge**, a theme colour by name at a theme opacity
    /// (`Fill::theme("accent").alpha("panel_border")`) or a plain colour. Unset, the edge is the
    /// theme's neutral border. The user's frame setting still decides whether an edge is drawn.
    #[heca_grid_ui_macros::host_only("a theme fill, resolved at paint")]
    pub fn panel_edge(mut self, edge: impl Into<crate::style::Fill>) -> Self {
        self.look.edge = Some(edge.into());
        self
    }

    /// **A halo round the panel**: the theme's glow scaled by this panel's own multipliers — a
    /// [`GlowLevel`](crate::theme::GlowLevel) for the common pairs, or a [`PanelGlow`] a surface
    /// measured for itself. The user's glow size scales the result.
    #[heca_grid_ui_macros::host_only("a theme glow scale, resolved at paint")]
    pub fn panel_glow(mut self, glow: impl Into<PanelGlow>) -> Self {
        self.look.glow = Some(glow.into());
        self
    }

    /// **How far the panel is lifted off the page** — a full panel, or a bubble just above its
    /// target (a smaller shadow).
    #[heca_grid_ui_macros::prop]
    pub fn panel_elevation(mut self, elevation: PanelElevation) -> Self {
        self.look.elevation = elevation;
        self
    }

    /// **Put the panel beside `rect`, on `side`** — a tooltip's bubble: flipped to the opposite side
    /// when there is no room, clamped into the window. `gap` is the air between them.
    #[heca_grid_ui_macros::host_only("a host-computed anchor rect, not authorable data")]
    pub fn beside(
        mut self,
        rect: Rectangle,
        side: BesideSide,
        gap: impl Into<crate::style::Space>,
    ) -> Self {
        self.position = OverlayPosition::Beside {
            anchor: rect,
            gap: gap.into(),
            side,
        };
        self.hug_panel();
        self
    }

    /// **Put the panel at `point`** — a menu where it was asked for: its top-left there (centred on
    /// it when `centered`), `inset` in from the window's edges.
    #[heca_grid_ui_macros::host_only("a host-computed point, not authorable data")]
    pub fn at_point(
        mut self,
        point: Point,
        inset: impl Into<crate::style::Space>,
        centered: bool,
    ) -> Self {
        self.position = OverlayPosition::AtPoint {
            point,
            inset: inset.into(),
            centered,
        };
        self.hug_panel();
        self
    }

    /// **Keep the layer in its holder's flow, for its width** — it takes its panel's width there and
    /// no height, so the holder is as wide as what the panel holds and as tall as its own content,
    /// while the panel is still drawn over the page at its own height and placed where its position
    /// says. What a dropdown uses: a select is as wide as its widest option and one line tall, and
    /// its options live in the list it opens.
    ///
    /// ```ignore
    /// Overlay::new().blocking(false).keyboard(false).anchored_to(trigger).in_flow().panel(options)
    /// ```
    #[heca_grid_ui_macros::host_only(
        "a seam for a widget that composes an overlay into its own box (a select); a description \
         places a panel by its position"
    )]
    pub fn in_flow(mut self) -> Self {
        self.base.style.layout.placement = None;
        // Its panel's width, never what the holder stretches it to, and no height in the flow. The
        // panel stands across the layer's main axis, so it keeps its own height however short the
        // layer is, and it is placed outside the holder anyway.
        self.align_self(crate::style::Align::Start)
            .direction(crate::style::Direction::Row)
            .align(crate::style::Align::Start)
            .max_height(crate::style::Size::S0)
    }

    /// **Put the panel at a point that moves** — given as a signal of it (viewport coordinates),
    /// read each time the panel is placed. What a menu opened where it was asked for uses: the
    /// point is set before it opens.
    ///
    /// ```ignore
    /// Overlay::new().blocking(false).at_point_to(anchor, inset, false).panel(rows)
    /// ```
    #[heca_grid_ui_macros::host_only("a host-computed point, not authorable data")]
    pub fn at_point_to(
        mut self,
        point: Signal<Point>,
        inset: impl Into<crate::style::Space>,
        centered: bool,
    ) -> Self {
        self.point_source = Some(point);
        self.at_point(point.get_untracked(), inset, centered)
    }

    /// **Put the panel in a corner or at an edge of the window** — a stack of notifications.
    #[heca_grid_ui_macros::prop]
    pub fn corner(mut self, corner: crate::widgets::ToastPosition) -> Self {
        self.position = OverlayPosition::Corner(corner);
        self.hug_panel();
        self
    }

    /// **Anchor the panel to a trigger that moves** — a field's caret, a row that scrolls — given
    /// as a signal of its rect (viewport coordinates). The panel follows it in place, with the same
    /// placement as [`anchored`](Overlay::anchored): below, flipped above when there is no room,
    /// clamped into the window.
    ///
    /// ```ignore
    /// Overlay::new().blocking(false).keyboard(false).anchored_to(caret).panel(list)
    /// ```
    #[heca_grid_ui_macros::host_only("a host-computed anchor rect, not authorable data")]
    pub fn anchored_to(mut self, rect: Signal<Rectangle>) -> Self {
        self.anchor_source = Some(rect);
        self.anchored(rect.get_untracked())
    }

    /// **An anchored layer wraps its panel** instead of filling what holds it. A centred surface is
    /// mounted over the window and fills it to centre its panel; an anchored one places its panel
    /// itself, against the window, so it can sit inside any widget — a field's suggestion list, a
    /// select's options — without taking that widget's box as its room.
    fn hug_panel(&mut self) {
        let layout = &mut self.base.style.layout;
        layout.width = Length::Auto;
        layout.height = Length::Auto;
        layout.padding = crate::style::Space::default();
    }

    /// **Whether opening takes the keyboard** (default `true`).
    ///
    /// A dialog, a menu, a palette take it, and give it back on close. A panel shown beside a
    /// control that keeps the keyboard does not — a field's suggestion list, while you go on typing
    /// in the field: `false` leaves the keyboard where it is and Tab is not held inside the panel.
    #[heca_grid_ui_macros::prop]
    pub fn keyboard(mut self, takes: bool) -> Self {
        self.keyboard = takes;
        if !takes {
            self.base.stop_focus_follow();
        }
        self
    }

    /// Update the anchor rect of an [`Anchored`](OverlayPosition::Anchored)
    /// overlay in place (a host re-anchoring to a moved trigger). No-op in
    /// [`Center`](OverlayPosition::Center) mode.
    pub fn set_anchor(&mut self, rect: Rectangle) {
        self.set_position(self.position.with_anchor(rect));
    }

    /// **Move the panel to `position`** in place — a host following a widget that moved, or a
    /// gap a theme changed. A no-op when nothing changed.
    pub fn set_position(&mut self, position: OverlayPosition) {
        if self.position != position {
            self.position = position;
            self.place_panel();
        }
    }

    /// Place the panel for an anchored overlay by baking the placement offset into
    /// the panel child's bounds (the same subtree-shift trick `Select`/`ScrollRegion`
    /// use). Idempotent: the target is absolute, so re-running never compounds.
    /// A no-op in [`Center`](OverlayPosition::Center) mode (taffy centers there).
    fn place_panel(&mut self) {
        if self.position == OverlayPosition::Center {
            return;
        }
        // The window as layout knows it — right on the first layout after opening; the size the last
        // paint saw only before any layout has run.
        let viewport = match crate::layout::viewport() {
            known if known.w.is_finite() && known.h.is_finite() => known,
            _ => self.viewport.get(),
        };
        if let Some(source) = self.anchor_source {
            self.position = self.position.with_anchor(source.get_untracked());
        }
        if let Some(source) = self.point_source {
            self.position = self.position.with_point(source.get_untracked());
        }
        let position = self.position;
        let area = self.base.bounds;
        let font = self.base.font;
        // Where the placement puts the panel stands, and is only kept inside the window; its edge
        // is inside its box.
        let keep_inside = |mut r: Rectangle, window: Size| {
            let fit = |at: f64, size: f64, room: f64| {
                if room < size {
                    at
                } else {
                    at.clamp(0.0, room - size)
                }
            };
            r.loc.x = fit(r.loc.x, r.size.w, window.w);
            r.loc.y = fit(r.loc.y, r.size.h, window.h);
            r
        };
        let Some(child) = self.base.child_in_area(PANEL_AREA) else {
            return;
        };
        let current = child.base().bounds;
        if current.size == Size::new(0.0, 0.0) {
            return; // Not laid out yet — nothing to place.
        }
        let target = match position {
            // The layer fills the window, so its own box is the window — known at layout, the
            // frame the panel is born in, rather than after a first paint (which drew a newly built
            // panel centred for one frame and then jumped it up).
            OverlayPosition::Top => {
                let mut placed = keep_inside(place::place_top(current, area.size, font), area.size);
                placed.loc.y += area.loc.y;
                placed
            }
            placed => match placed.place(current.size, viewport, font) {
                Some(target) => keep_inside(target, viewport),
                None => return,
            },
        };
        place_floating(child.as_mut(), target.loc);
        // **A frame only when the place changed.** Every layout puts the panel back where the engine
        // lays it out, and this moves it to its place again — usually the same place. Asking for a
        // frame on every such move kept the window drawing without pause whenever anything was laid
        // out each frame (the exposé open), for a notification layer with nothing in it.
        if self.placed_at.replace(Some(target)) != Some(target) {
            self.base.mark_needs_paint();
        }
    }

    /// **Whether it starts up.** A surface *born* open is already there and plays no arrival.
    ///
    /// To follow state you already hold, use [`open`](Overlay::open) instead — this one
    /// is a starting value, which is all a description can carry.
    ///
    /// Order-independent: `.default_open(true).animation(..)` and `.animation(..).default_open(true)` are the
    /// same surface.
    #[heca_grid_ui_macros::prop]
    pub fn default_open(mut self, open: bool) -> Self {
        self.base.open.set(open);
        self.base.presence.assume_open(open);
        self
    }

    /// **What opens this surface** — a signal of your own, or the name of an action that opens it.
    ///
    /// ```ignore
    /// let editing = signal(false);
    /// Overlay::new().panel(body).open(editing);        // up exactly while `editing` is true
    /// editing.set(true);                               // it appears
    ///
    /// Overlay::new().panel(body).open("notes.show");   // a key, RPC or a plugin opens it
    /// ```
    ///
    /// A description says `"open": "notes.show"` (and `opened` for whether it starts up). Closing
    /// needs no name: the dismiss key, a choice, a click outside, or `close_overlay`. See
    /// [`IntoOpen`](crate::builders::IntoOpen).
    ///
    /// This is the direction that was missing. The widget owned a signal and lent it out through
    /// [`open_signal`](Overlay::open_signal), so a caller could drive *its* state but never hand it
    /// *theirs* — backwards from how state is held everywhere else here.
    ///
    /// The overlay's keyboard follows whichever signal is in force — that is the whole of how keys
    /// reach a panel — so adopting yours re-points it rather than leaving it following a signal
    /// nobody writes any more.
    #[heca_grid_ui_macros::prop]
    pub fn open(self, by: impl crate::builders::IntoOpen) -> Self {
        let own = self.base.open;
        by.into_open().apply(own, Self::follow_open, self)
    }

    /// **Which control the keyboard starts on**, by the name that control goes by.
    ///
    /// ```ignore
    /// Overlay::new().panel(body).default_focus("Cancel")
    /// ```
    ///
    /// Yours to decide, because only you know which control is safe: a confirm starts on the
    /// button that changes nothing, a form on its first field, a menu on neither. Unset leaves the
    /// keyboard where it was.
    ///
    /// **No `key` required.** The name is the control's declared `key` when it has one and the
    /// words it reads by when it does not — see
    /// [`FocusManager::focus_named`](crate::focus::FocusManager::focus_named).
    #[heca_grid_ui_macros::prop]
    pub fn default_focus(mut self, name: impl Into<String>) -> Self {
        self.default_focus = Some(name.into());
        self
    }

    /// **The arrows across the panel move the keyboard, as Tab does** — `item_next` /
    /// `item_previous` in `[keys.widgets]` (←/→ and `Ctrl+l`/`Ctrl+h` by default). For a panel whose
    /// controls are a row of buttons (a dialog's actions); off by default, so a panel whose arrows
    /// mean something else (a list, a field) keeps them.
    ///
    /// ```ignore
    /// Overlay::new().item_keys(true).panel(Flex::row().child([cancel, confirm]))
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn item_keys(mut self, on: bool) -> Self {
        self.item_keys = on;
        self
    }

    /// **How this surface arrives and leaves.**
    ///
    /// ```ignore
    /// Overlay::new().panel(body).animation(Animation::Fade)
    /// Overlay::new().panel(body).animation(Animation::ZoomFade)          // the exposé's gesture
    /// Overlay::new().panel(body).animation(Animation::Zoom.from(0.8))    // tuned
    /// Overlay::new().panel(body).animation(Animation::of(MyWhirl::new()))// …or one you wrote
    /// ```
    ///
    /// The `Overlay` owns appearing and disappearing as a **concept** — it already owns the scrim,
    /// the panel chrome, the placement and whether it is open — and hands the *how* to an
    /// [`Animation`]. So [`show`](Component::show) and [`close`](Component::close) stop being
    /// instant: a dismissed overlay stays on screen, inert, until its exit has played out.
    ///
    /// **One builder, both authors.** A description names the same animation, because
    /// [`Animation`]'s variants *are* the vocabulary — `{"kind": "overlay", "props":
    /// {"animation": "zoom_fade"}}`. An unknown name leaves the surface with its default rather
    /// than failing: the model is untrusted input.
    ///
    /// Declared, never decided by whoever dismisses it: whether a surface dissolves or cuts is a
    /// property *of the surface*. A full-screen map that vanishes mid-keystroke reads as a glitch;
    /// a context menu that lingers reads as lag.
    #[heca_grid_ui_macros::prop]
    pub fn animation(mut self, animation: Animation) -> Self {
        self.base.presence.set_animation(animation.build());
        self
    }

    /// **What the dismiss key does to this surface.**
    ///
    /// ```ignore
    /// Overlay::new().panel(my_panel).on_dismiss(move || close())
    /// ```
    ///
    /// The keys already arrive — an open overlay holds them. This is what makes one of them mean
    /// something, and it is on the overlay rather than in each surface built from it, so a
    /// composed surface closes on Escape without its author writing anything.
    #[heca_grid_ui_macros::host_only("a callback, not a scalar — behaviour crosses as an Intent")]
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Box::new(f));
        self
    }

    /// **What a press outside the panel does** — on the scrim of a blocking layer, or beside a
    /// light one. A composed dialog points it at its dismissal.
    #[heca_grid_ui_macros::host_only("a callback, not a scalar")]
    pub fn on_outside_click(mut self, f: impl Fn() + 'static) -> Self {
        self.on_outside_click = Some(Box::new(f));
        self
    }

    /// The panel's laid-out bounds (valid after layout; zero before).
    pub fn panel_bounds(&self) -> Rectangle {
        self.base
            .child_area(PANEL_AREA)
            .map(|c| c.base().bounds)
            .unwrap_or_else(|| Rectangle::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)))
    }

    /// **How far a blocking surface reaches** — the whole viewport, or the panel alone before one
    /// has been seen. The scrim and the blurred backdrop are the same reach said twice, so they
    /// read it from one place rather than each deriving it.
    fn scrim_rect(&self, panel: Rectangle) -> Rectangle {
        let vp = self.viewport.get();
        match vp.w.is_finite() {
            true => Rectangle::new(Point::new(0.0, 0.0), vp),
            false => panel,
        }
    }

    /// The fixed point an animation's scale works about: the middle of this surface, so it grows
    /// from and shrinks toward its own centre rather than a corner. For a centered layer that is
    /// the middle of the window (it fills it); for an anchored one it is the panel, which is the
    /// only part of it there is.
    fn scale_origin(&self) -> Point {
        let r = match self.position {
            OverlayPosition::Center => self.base.bounds,
            _ => self.panel_bounds(),
        };
        Point::new(r.loc.x + r.size.w / 2.0, r.loc.y + r.size.h / 2.0)
    }
}

impl Default for Overlay {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutExt for Overlay {}

#[cfg(test)]
mod tests;

/// A panel's minimum and maximum width and height as its author wrote them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PanelLimits {
    min_width: Option<Length>,
    max_width: Option<Length>,
    min_height: Option<Length>,
    max_height: Option<Length>,
}

impl Overlay {
    /// **The room the panel has.** A centred or top layer fills the window, so it is the layer's box
    /// inside its margin. A panel that places itself has the window, less the air its placement
    /// keeps from the window's edge on both sides — so a long tip or a wide menu wraps inside the
    /// window instead of running off it. `None` before the window is known.
    ///
    /// Returned with what a percentage of the panel's is a share of: the room itself for a layer
    /// that fills the window; the window for a panel that places itself — its layer hugs the panel,
    /// so a share of the layer would be a share of the panel's own size.
    fn panel_room(&self) -> Option<(Size, Size)> {
        if !self.position.places_itself() {
            let layout = &self.base.style.layout;
            let font = self.base.font;
            let room = Size::new(
                (self.base.bounds.size.w
                    - f64::from(layout.pad_left(font) + layout.pad_right(font)))
                .max(0.0),
                (self.base.bounds.size.h
                    - f64::from(layout.pad_top(font) + layout.pad_bottom(font)))
                .max(0.0),
            );
            return Some((room, room));
        }
        let window = crate::layout::viewport();
        if !window.w.is_finite() || !window.h.is_finite() {
            return None;
        }
        let air = 2.0 * self.position.edge_air(self.base.font);
        let room = Size::new((window.w - air).max(0.0), (window.h - air).max(0.0));
        Some((room, window))
    }

    /// **The panel never needs more room than the overlay has** — its minimum and maximum width and
    /// height, in any unit, are narrowed to the room inside the overlay's margin; a panel that asks
    /// for less keeps what it asked for. CSS would write `min(22em, 100%)`; taffy cannot, so the
    /// overlay does it here, once, for every panel — a dialog's, a palette's, a plugin's.
    ///
    /// The author's limits are kept aside and narrowed from each time, so a window growing again
    /// gives the panel back what it asked for. Returns whether the panel changed.
    fn fit_panel_to_room(&mut self) -> bool {
        let Some((room, share)) = self.panel_room() else {
            return false;
        };
        let (room_w, room_h) = (room.w as f32, room.h as f32);
        let (share_w, share_h) = (share.w as f32, share.h as f32);
        if room_w <= 0.0 || room_h <= 0.0 {
            return false;
        }
        let Some(panel) = self.base.child_in_area(PANEL_AREA) else {
            return false;
        };
        let font = panel.base().font;
        let layout = &mut panel.base_mut().style.layout;
        let now = PanelLimits {
            min_width: layout.min_width,
            max_width: layout.max_width,
            min_height: layout.min_height,
            max_height: layout.max_height,
        };
        // What the author wrote: kept from before, unless the panel's limits are no longer the ones
        // this last wrote — then the panel changed them itself, and those are the author's now.
        let authored = match self.panel_limits {
            Some((authored, fitted)) if fitted == now => authored,
            _ => now,
        };
        let px = |length: Length, share: f32| length.resolve(font, share);
        let narrow = |length: Option<Length>, room: f32, share: f32| {
            length.map(|length| match px(length, share) {
                Some(value) if value > room => Length::Px(room),
                _ => length,
            })
        };
        let fitted = PanelLimits {
            min_width: narrow(authored.min_width, room_w, share_w),
            max_width: narrow(authored.max_width, room_w, share_w),
            min_height: narrow(authored.min_height, room_h, share_h),
            max_height: narrow(authored.max_height, room_h, share_h),
        };
        self.panel_limits = Some((authored, fitted));
        if now == fitted {
            return false;
        }
        layout.min_width = fitted.min_width;
        layout.max_width = fitted.max_width;
        layout.min_height = fitted.min_height;
        layout.max_height = fitted.max_height;
        true
    }
}
