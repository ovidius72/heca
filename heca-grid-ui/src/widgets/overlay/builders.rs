use super::*;

#[heca_grid_ui_macros::props]
impl Overlay {
    /// A new (closed) blocking overlay with an empty panel slot.
    pub fn new() -> Self {
        let mut base = Base::viewport_layer().one_child();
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
            blur: false,
            decorated: heca_reactive::signal(true),
            on_outside_click: None,
            item_keys: false,
            panel_limits: None,
            on_dismiss: None,
            focus: crate::focus::FocusManager::new(),
            default_focus: None,
            position: LiveValue::fixed(OverlayPosition::Center),
            panel_size: None,
            keyboard: true,
            placed_at: Cell::new(None),
            look: PanelLook::default(),
            // No animation until one is declared: a surface that never asked for one is a cut,
            // costs nothing, and needs no special case anywhere.
        }
        .blocking(true)
        .direction(crate::style::Direction::Column)
        // Fill the viewport and center the panel on both axes — real taffy
        // centering, so every descendant gets true bounds.
        .justify(Justify::Center)
        .align(Align::Center)
        // Breathing room between the panel and the window edge. It doubles as the
        // inset for the viewport cap in `apply_panel_size`: the panel's `Percent(1.0)`
        // max resolves against this padded content box, so even a huge panel keeps
        // this margin and its border/glow is never shaved by the window edge.
        .padding(crate::style::Space::theme(crate::measure!(
            widgets.overlay.viewport_margin
        )))
    }

    /// Set the **panel** — the single child this layer centers and decorates; a list becomes one
    /// column. The caller owns the panel's internal layout (padding, gaps, children);
    /// the overlay owns the chrome around it. Replaces any previous panel.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn panel(mut self, panel: impl crate::builders::IntoChildren) -> Self {
        // The panel's edge is the panel's border, inside its box (`box-sizing: border-box`), worn
        // while the overlay is decorated; the layer that holds it wears nothing.
        let decorated = self.decorated;
        let panel = Base::one_of(panel).map(|panel| {
            let mut panel = panel.area(PANEL_AREA);
            let worn = panel.base().outline.without(Edge::Panel).or(Edge::Panel);
            let base = panel.base_mut();
            base.outline = worn.worn_while(decorated);
            base.relayout_on(move || {
                heca_reactive::SignalGet::get(&decorated);
            });
            panel
        });
        self.base.fill_content(None, panel);
        // A new panel brings its own limits.
        self.panel_limits = None;
        self.apply_panel_size();
        self
    }

    /// Give the panel an explicit size instead of letting it hug its content.
    ///
    /// The main reason to want this: **a [`ScrollRegion`](crate::widgets::ScrollRegion)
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
        self.base.panel_input(PANEL_AREA, blocking);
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
        decorated.into_live().show_in(self.decorated, &self.base);
        self
    }

    /// Set the panel placement (default [`OverlayPosition::Center`]). A description says
    /// `"position": "center"` or `"top"`; an anchored placement is native only.
    #[heca_grid_ui_macros::host_only(
        "an anchored placement carries a host-computed trigger rect, which static data cannot \
         supply; a description names \"center\" or \"top\" through realize"
    )]
    pub fn position(self, position: OverlayPosition) -> Self {
        self.with_position(LiveValue::fixed(position))
    }

    /// Anchor the panel to a trigger `rect` (dropdown/popover placement): below,
    /// flipped above when no room, left-edge aligned, clamped into the viewport —
    /// see [`place_anchored`]. Uses the theme's `widgets.overlay.anchor_gap`; pair with a
    /// non-[`blocking`](Overlay::blocking) layer for a light-dismiss popover.
    #[heca_grid_ui_macros::host_only("a host-computed anchor rect, not authorable data")]
    pub fn anchored(self, rect: Rectangle) -> Self {
        self.anchor_panel(LiveValue::fixed(rect))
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

    /// **Put the panel beside `rect`, on `side`** — a tooltip's bubble: flipped to the opposite
    /// side when there is no room, clamped into the window. `gap` is the air between them.
    #[heca_grid_ui_macros::host_only("a host-computed anchor rect, not authorable data")]
    pub fn beside(
        self,
        rect: Rectangle,
        side: BesideSide,
        gap: impl Into<crate::style::Space>,
    ) -> Self {
        self.hug_panel(LiveValue::fixed(OverlayPosition::Beside {
            anchor: rect,
            gap: gap.into(),
            side,
        }))
    }

    /// **Put the panel at `point`** — a menu where it was asked for: its top-left there (centred on
    /// it when `centered`), `inset` in from the window's edges.
    #[heca_grid_ui_macros::host_only("a host-computed point, not authorable data")]
    pub fn at_point(
        self,
        point: Point,
        inset: impl Into<crate::style::Space>,
        centered: bool,
    ) -> Self {
        self.point_panel(LiveValue::fixed(point), inset.into(), centered)
    }

    /// Let the panel contribute its width to the holder without taking up any height.
    /// The panel still draws over the page at its own height and position.
    ///
    /// A select uses this to stay one line tall and as wide as its widest option.
    ///
    /// ```ignore
    /// Overlay::new().blocking(false).keyboard(false).anchored_to(trigger).in_flow().panel(options)
    /// ```
    #[heca_grid_ui_macros::host_only(
        "a seam for a widget that composes an overlay into its own box (a select); a description \
         places a panel by its position"
    )]
    pub fn in_flow(mut self) -> Self {
        crate::builders::clear_rect(&mut self);
        // Its panel's width, never what the holder stretches it to, and no height in the flow. The
        // panel stands across the layer's main axis, so it keeps its own height however short the
        // layer is, and it is placed outside the holder anyway.
        self.align_self(crate::style::Align::Start)
            .direction(crate::style::Direction::Row)
            .align(crate::style::Align::Start)
            .max_height(crate::style::Size::S0)
    }

    /// **Put the panel at a point that moves** — given as a signal of it (viewport coordinates),
    /// followed in place. A menu sets the point before it opens.
    ///
    /// ```ignore
    /// Overlay::new().blocking(false).at_point_to(anchor, inset, false).panel(rows)
    /// ```
    #[heca_grid_ui_macros::host_only("a host-computed point, not authorable data")]
    pub fn at_point_to(
        self,
        point: Signal<Point>,
        inset: impl Into<crate::style::Space>,
        centered: bool,
    ) -> Self {
        self.point_panel(point.into_live(), inset.into(), centered)
    }

    /// **Put the panel in a corner or at an edge of the window** — a stack of notifications. A
    /// corner, or one that changes (a `Signal`, a function reading signals): the panel moves there
    /// on the next layout.
    #[heca_grid_ui_macros::prop]
    pub fn corner(self, corner: impl IntoLive<crate::widgets::ToastPosition>) -> Self {
        self.hug_panel(corner.into_live().map(OverlayPosition::Corner))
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
    pub fn anchored_to(self, rect: Signal<Rectangle>) -> Self {
        self.anchor_panel(rect.into_live())
    }

    /// **Whether opening takes the keyboard** (default `true`).
    ///
    /// A dialog, a menu, a palette take it, and give it back on close. A panel shown beside a
    /// control that keeps the keyboard does not — a field's suggestion list, while you go on typing
    /// in the field: `false` leaves the keyboard where it is and Tab is not held inside the panel.
    #[heca_grid_ui_macros::prop]
    pub fn keyboard(mut self, takes: bool) -> Self {
        self.keyboard = takes;
        if takes {
            self.base.follow_focus_modal(self.base.open);
        } else {
            self.base.stop_focus_follow();
        }
        self
    }

    /// **Whether it starts up.** A surface *born* open is already there and plays no arrival.
    ///
    /// To follow state you already hold, use [`open`](Overlay::open) instead — this one
    /// is a starting value, which is all a description can carry.
    ///
    /// Order-independent: `.default_open(true).animation(..)` and
    /// `.animation(..).default_open(true)` are the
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
    /// A description says `"open": "notes.show"` and uses `default_open` to start visible. Closing
    /// needs no name: the dismiss key, a choice, a click outside, or `close_overlay`. See
    /// [`IntoOpen`](crate::builders::IntoOpen).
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
    /// `item_previous` in `[keys.widgets]` (←/→ and `Ctrl+l`/`Ctrl+h` by default). For a panel
    /// whose controls are a row of buttons (a dialog's actions); off by default, so a panel whose
    /// arrows mean something else (a list, a field) keeps them.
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
    /// Overlay::new().panel(body).animation(Animation::of(MyDrift::new()))// …or one you wrote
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
    pub fn animation(self, animation: Animation) -> Self {
        crate::PresenceExt::animation(self, animation)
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
        self.base.panel_bounds()
    }
}
