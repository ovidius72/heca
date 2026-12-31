//! **What every widget can do**: the [`Component`] trait.

use super::*;

/// Behavior shared by all components. Implementors provide access to their
/// [`Base`]; `paint`/`event` have sensible container defaults. A retained component cannot
/// borrow a temporary or its view's properties: the tree owns it until removal, not forever.
pub trait Component: AsAny + 'static {
    /// Borrow this component's base.
    fn base(&self) -> &Base;
    /// Mutably borrow this component's base.
    fn base_mut(&mut self) -> &mut Base;

    /// Resolve slot precedence before the move pass indexes declared children.
    #[doc(hidden)]
    fn prepare_projection(&mut self, _previous: Option<&mut dyn Component>) {}

    /// Materialize the layout that receives projected children.
    #[doc(hidden)]
    fn projected_container(&mut self) -> &mut Base {
        self.base_mut()
    }

    /// Macro bridge for the concrete owner. A component without intrinsic hooks needs no bridge.
    #[doc(hidden)]
    fn intrinsic_hooks(&self) -> super::intrinsic::Declaration<'_> {
        Default::default()
    }

    /// Style addressed by ordinary builders and described properties. Composed surfaces
    /// can expose their visible panel while keeping a viewport-sized runtime/input root.
    fn authored_style(&self) -> &crate::style::Style {
        &self.base().style
    }

    /// Mutable counterpart of [`authored_style`](Self::authored_style), to override. Only builders
    /// call it, with an [`Authoring`](crate::style::Authoring) only they make: each write is noted.
    fn authored_style_mut(&mut self, _: crate::style::Authoring) -> &mut crate::style::Style {
        &mut self.base_mut().style
    }

    /// **Say how many parts of its parent this node takes** — `.flex(n)` for a node that is already
    /// built and, it may be, already in a tree (`&mut dyn Component`, which a builder cannot take).
    /// The one place a share is written: [`LayoutExt::flex`](crate::builders::LayoutExt::flex) calls
    /// it, on a widget and on a [`WidgetModel`] alike.
    fn set_flex(&mut self, parts: f32) {
        crate::style::authored_mut(self, &[crate::style::StyleField::Flex])
            .layout
            .set_flex(parts);
    }

    /// Whether this component participates in keyboard focus traversal
    /// (Tab/Shift+Tab). The default reads the declared [`BaseFields::focusable`](crate::component::BaseFields::focusable) flag and
    /// excludes disabled widgets — so an interactive widget declares
    /// [`Base::tab_stop`] (or listens to a click, which makes a control one)
    /// rather than re-implementing this. Override only for genuinely dynamic
    /// focusability (e.g. an overlay focusable only while open).
    fn focusable(&self) -> bool {
        self.base().focusable && !self.base().disabled.get_untracked()
    }

    /// A single-letter **accelerator** for this component, if any (e.g. a confirm button's
    /// `y` / `n`). The widget renders it (`Label (x)`); a host that owns the keypress activates
    /// the matching component — a confirm [`Dialog`](crate::widgets::Dialog) fires the button
    /// whose `shortcut()` matches a typed letter, but only when it is a confirm (no text field to
    /// steal the key). Default `None`.
    fn shortcut(&self) -> Option<char> {
        None
    }

    /// **This surface's arrival and exit, if it has one** — the seam a host drives.
    ///
    /// A widget that can appear and disappear embeds a [`Presence`](crate::animation::Presence)
    /// and returns it here; everything else keeps the default `None` and is a *cut*, which costs
    /// nothing and needs no special case anywhere.
    ///
    /// It exists beside [`base`](Self::base) because a host that **mounts** surfaces — the layer
    /// stack, a plugin panel host — has to do three things to a surface without knowing which
    /// widget it is: keep it mounted while its exit is still playing
    /// ([`Presence::is_leaving`](crate::animation::Presence::is_leaving)), paint it as its
    /// animation says ([`Presence::frame`](crate::animation::Presence::frame)), and — when the
    /// surface is **rebuilt** with fresh content — carry the gesture across to the new tree by
    /// swapping this value, so an arrival already played does not play again.
    ///
    /// It is deliberately **not** recursive: a surface is the root of what was mounted, not
    /// something to be hunted for in a subtree.
    ///
    /// **Every component answers**, because it lives on [`Base`](crate::component::BaseFields::presence) — so nothing
    /// forwards this, and a widget that composes another is not a special case.
    fn presence(&self) -> Option<&crate::animation::Presence> {
        if self.wraps_surface() {
            return super::wrapped_surface::presence(self.base());
        }
        Some(&self.base().presence)
    }

    /// **Whether this widget's arrival and exit are the surface it wraps** — a dialog or a palette
    /// holding an overlay. Saying `true` is the whole declaration: its presence is that surface's,
    /// and showing or closing it shows or closes that surface now. Default: `false`.
    fn wraps_surface(&self) -> bool {
        false
    }

    /// The mutable half of [`presence`](Self::presence) — see there. Both, for the same reason
    /// [`base`](Self::base) and [`base_mut`](Self::base_mut) are both there.
    fn presence_mut(&mut self) -> Option<&mut crate::animation::Presence> {
        if self.wraps_surface() {
            return super::wrapped_surface::presence_mut(self.base_mut());
        }
        Some(&mut self.base_mut().presence)
    }

    /// Set the animation on the same presence that `show` and `close` drive. The native
    /// builder and the described-widget bridge both come through this door.
    fn set_animation(&mut self, animation: crate::Animation) {
        if let Some(presence) = self.presence_mut() {
            presence.set_animation(animation.build());
        } else {
            crate::defect("an animation was declared on a component that provides no presence");
        }
    }

    /// **Hand over what this surface is doing** — whether it is up and any arrival or exit in
    /// flight — when its tree is about to be replaced by a fresh one. It is left closed and at rest.
    /// The other half is [`carry_presence`](Self::carry_presence); the two are the only way a
    /// presence moves between trees.
    fn take_presence(&mut self) -> Option<crate::animation::Presence> {
        self.presence_mut().map(std::mem::take)
    }

    /// **Carry on what the tree this one replaces was doing** — a rebuilt surface that was up stays
    /// up, one on its way out keeps leaving, one mid-arrival keeps arriving. Nothing is played: the
    /// open flag is set to what the presence says, so the widget's own open rule sees agreement,
    /// and the surface is shown while it is up or leaving. Showing it instead would turn a leaving
    /// surface back.
    ///
    /// ```ignore
    /// let carried = old.take_presence();
    /// // …the fresh tree is built and seated…
    /// if let Some(carried) = carried { fresh.carry_presence(carried) }
    /// ```
    fn carry_presence(&mut self, carried: crate::animation::Presence) {
        let on_screen = carried.is_open() || carried.is_leaving();
        let open = carried.is_open();
        let fresh = self.presence_mut();
        match fresh {
            Some(fresh) => *fresh = carried,
            None => crate::defect("a presence carried into a widget that has none is lost"),
        }
        let base = self.base_mut();
        heca_reactive::SignalUpdate::set(&base.open, open);
        if on_screen {
            heca_reactive::SignalUpdate::set(&base.visible, true);
        }
    }

    /// **Put this surface on screen.**
    ///
    /// Safe to call at any time: a surface already up is not re-arrived, and one on its way out
    /// turns back from where it is. Both rules live in [`Presence`](crate::animation::Presence), so
    /// no caller repeats them. A host replacing a surface's tree hands it over with
    /// [`carry_presence`](Self::carry_presence) instead — showing it would turn a leaving one back. With no animation declared it is simply up.
    ///
    /// **Works on any component**, because the gesture lives on [`Base`](crate::component::BaseFields::presence): a
    /// `Select`, a `Button`, a pane and a dock are shown the same way a dialog is. A widget with
    /// something extra to do on the way up — an `Overlay` places the keyboard where the surface
    /// said — overrides this and does that as well, never instead.
    fn show(&mut self) {
        if self.wraps_surface() {
            super::wrapped_surface::set_open(self.base_mut(), true);
            return;
        }
        let base = self.base_mut();
        // On its way out, this turns it back from where it is — the rule lives in `Presence`.
        base.presence.enter();
        heca_reactive::SignalUpdate::set(&base.open, true);
        heca_reactive::SignalUpdate::set(&base.visible, true);
    }

    /// **Put this surface's keyboard on the control named `key`**, if it holds one.
    ///
    /// Default: nothing. [`Overlay`](crate::widgets::Overlay) implements it, so anything composed
    /// from one — a `Dialog`, a plugin's described surface — places the keyboard by the same rule
    /// instead of each carrying its own. A trait method rather than a downcast, exactly as
    /// [`show`](Component::show) already is.
    fn set_default_focus(&mut self, _key: &str) {}

    /// **Move this surface's keyboard to the next or previous control.**
    ///
    /// Default: nothing. [`Overlay`](crate::widgets::Overlay) implements it, and anything composed
    /// from one calls it rather than keeping a focus manager of its own — two managers over one
    /// panel is two positions that drift, so Tab and the arrow keys end up disagreeing about where
    /// the keyboard is.
    fn advance_focus(&mut self, _forward: bool) {}

    /// **Follow this signal for whether the surface is up.** Default: nothing.
    ///
    /// [`Overlay`](crate::widgets::Overlay) implements it, so anything composed from one hands the
    /// caller's own state down to the widget that actually holds it, rather than keeping a second
    /// copy that has to be kept in step.
    fn follow_open(&mut self, _open: heca_reactive::Signal<bool>) {}

    /// **Put the keyboard on this surface's first control, without showing a ring.**
    ///
    /// What a surface does as it opens so Enter works immediately, while the ring still waits for
    /// the user to actually navigate. Default: nothing.
    fn focus_first_quiet(&mut self) {}

    /// **Dismiss this surface.**
    ///
    /// With an animation declared this *begins* the exit — the surface is gone when
    /// [`Presence::is_leaving`](crate::animation::Presence::is_leaving) says the gesture has played
    /// out, which is what lets a host keep painting it while it goes. With none, it is simply gone.
    ///
    /// **Works on any component**, for the reason [`show`](Self::show) does.
    ///
    /// A component with a declared animation stays on screen, inert, until its exit has played
    /// out; one with none is gone now. The two are the same call — which is the point, because a
    /// caller must never have to know which kind it is holding.
    fn close(&mut self) {
        if self.wraps_surface() {
            super::wrapped_surface::set_open(self.base_mut(), false);
            return;
        }
        let base = self.base_mut();
        base.presence.leave();
        heca_reactive::SignalUpdate::set(&base.open, false);
        if !base.presence.is_leaving() {
            heca_reactive::SignalUpdate::set(&base.visible, false);
        }
    }

    /// Open it if it is closed, dismiss it if it is open. The default reads
    /// [`presence`](Self::presence), so a surface gets it for free.
    fn toggle(&mut self) {
        match self
            .presence()
            .is_some_and(crate::animation::Presence::is_open)
        {
            true => self.close(),
            false => self.show(),
        }
    }

    /// **Is this widget on screen?** The one answer every walk over the tree asks — letters, the
    /// pointer, row navigation, drag targets, the keyboard — so none of them can see a widget the
    /// others treat as gone.
    ///
    /// The default is [`visible`](crate::component::BaseFields::visible) and not [`hidden`](crate::style::Style). A surface
    /// that stays laid out while closed (an [`Overlay`](crate::widgets::Overlay) keeps its box so it
    /// can be shown again without a reflow) answers `false` while it is closed and not leaving —
    /// otherwise its contents keep being lettered and hit under everything you can see.
    fn is_shown(&self) -> bool {
        self.base().visible.get_untracked() && !self.base().style.layout.hidden
    }

    /// Whether this component currently has an **open overlay** (e.g. a `Select`
    /// dropdown). The host routes pointer/key events to an overlay-active widget
    /// first, so it can capture clicks/keys outside its layout bounds. Wrappers
    /// share their surface's open flag, including before its first layout.
    fn overlay_active(&self) -> bool {
        self.base().layer_active() || (self.wraps_surface() && self.base().open.get_untracked())
    }

    /// **Does this widget draw its own mark for a drag over it?** Then the framework does not wash
    /// the whole box. A line along a border is one: the wash would cover the panes beside it.
    fn paints_own_drag_feedback(&self) -> bool {
        false
    }

    /// **The cursor over `point`, when it depends on where the pointer is.** A widget with one
    /// cursor for its whole box declares it ([`cursor`](crate::builders::PresenceExt::cursor));
    /// one that changes across its box — a link inside a terminal, which only counts while a
    /// modifier is held — answers here. It wins over the declared one, and nearer widgets win over
    /// farther. `None` leaves it to the declaration and to what holds this widget.
    fn cursor_over(&self, _point: Point) -> Option<crate::cursor::Cursor> {
        None
    }

    /// Whether this widget's **own box** is something the pointer lands on, where none of its
    /// children is. A leaf is what it draws, so it does. A layout-only widget ([`Base::container`])
    /// does only where it declares something or paints, so a full-size layout box laid over other
    /// things does not take every press that no child wants.
    fn claims_pointer(&self) -> bool {
        let base = self.base();
        !base.layout_only || base.answers_pointer()
    }

    /// Whether this component's **overlay surface geometrically occludes** `pos`
    /// (logical px). A host asks this before synthesizing a page-level action from
    /// a raw input — e.g. right-click → "open the context menu": if the point is
    /// covered by an overlay drawn above the page, the action must not fire
    /// underneath it. Distinct from [`overlay_active`](Self::overlay_active)
    /// (input **grab**): a non-grabbing overlay like a toast card still occludes
    /// the points it covers, while a **modal** overlay (an open `Dialog` scrim)
    /// occludes the whole viewport. A widget whose open overlay deliberately
    /// yields to a fresh trigger (a `ContextMenu`, where a second right-click
    /// re-anchors) keeps the default. Scan a tree with
    /// [`overlay_occluded_at`]. Default `false` (plain widgets never occlude).
    fn overlay_occludes(&self, pos: Point) -> bool {
        if !self.wraps_surface() {
            return self.base().layer_occludes(pos);
        }
        // Until its panel is built, a modal wrapper covers the viewport.
        self.overlay_active()
            && super::wrapped_surface::surface(self.base())
                .is_none_or(|panel| panel.overlay_occludes(pos))
    }

    /// The **plain-text form of this component's content** — its accessible name.
    ///
    /// ⭐ **The one way to know what any widget says** — the DOM's accessible name, Flutter's
    /// `Semantics` label, SwiftUI's `accessibilityLabel`. Never add a reader of its own to a widget
    /// (`label()`, `words()`, …): override this one instead, when the widget renders text it owns.
    ///
    /// A control whose content is *composed* cannot read that content's text: children are
    /// `impl Component`, so their types are erased. But a container sometimes needs that text — to
    /// **say** what it holds as a string. This is the one text it can pull out of an otherwise
    /// opaque subtree. It is the widget's **name**, never its value — a `Select`'s value is which
    /// option is chosen, as in the DOM, where a `<select>`'s name and value are two things.
    ///
    /// The default computes the name **from the contents**, like the web's accessible-name
    /// algorithm: the first child that has one wins. So a
    /// [`Choice`](crate::widgets::Choice) composed of an `Icon` + `Label("HIGH")` summarizes to
    /// `"HIGH"` with no wiring — the `Icon` has no text, the `Label` does.
    /// [`Label`](crate::widgets::Label) is the leaf that supplies it; widgets that render text
    /// they own (not via a child) should override this too.
    fn text_summary(&self) -> Option<String> {
        let base = self.base();
        match &base.accessible_name {
            Some(AccessibleName::Glyph) => {
                self.glyph_summary().map(|glyph| glyph.name().to_owned())
            }
            Some(AccessibleName::Literal(name)) => (!name.is_empty()).then(|| name.to_string()),
            Some(AccessibleName::Text(text)) => Some(heca_reactive::SignalGet::get_untracked(text)),
            None => base.children.iter().find_map(|c| c.text_summary()),
        }
    }

    /// **The glyph this widget shows** — its icon, the way [`text_summary`](Self::text_summary) is
    /// its words, and computed the same way: the first child that has one, unless the widget draws
    /// a glyph it owns ([`Icon`](crate::widgets::Icon) does). The one way to ask any widget what
    /// icon it carries; never a reader of a widget's own.
    fn glyph_summary(&self) -> Option<crate::widgets::Glyph> {
        self.base().children.iter().find_map(|c| c.glyph_summary())
    }

    /// **Draw the widget itself**, under its children — its background, its frame, its own marks.
    /// Default: the base chrome its style asks for.
    ///
    /// Its children are drawn by the framework after it, in stacking order, as a browser draws an
    /// element's content: a widget never paints them. What it draws on top of them goes in
    /// [`paint_over`](Self::paint_over); what it draws them inside of (a colour, an opacity, a
    /// move) goes in [`around_children`](Self::around_children). A widget that is not shown is not
    /// asked at all.
    fn paint(&self, cx: &mut PaintCx) {
        cx.paint_base(self.base());
    }

    /// **Draw over the widget's children** — a focus ring, a dimming veil, an indicator that sits
    /// on the content. Default: nothing.
    fn paint_over(&self, _cx: &mut PaintCx) {}

    /// **Run `children` — the framework drawing this widget's children — inside what this widget
    /// draws them in**: a text colour they inherit, an opacity, a move. Default: as they are.
    ///
    /// ```ignore
    /// fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
    ///     cx.with_opacity(self.fade.get(), children);
    /// }
    /// ```
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        children(cx);
    }

    /// What this surface samples from behind its layout box. The paint walk fades this
    /// pass with the surface, before transforming the surface's own picture. Most widgets
    /// have no backdrop.
    fn paint_backdrop(&self, _cx: &mut PaintCx) {}

    /// Fixed point of this widget's presence transform, in layout coordinates. The
    /// default is its top-left; an anchored panel zooms about the panel it actually shows.
    fn animation_origin(&self) -> Point {
        self.base().bounds.loc
    }

    /// Handle an event **before** this widget's children see it. Default: ignore it.
    ///
    /// This is where a widget takes something away from its subtree: a modal swallowing input
    /// aimed at the page behind it, a control that owns a whole gesture (a scrollbar thumb grab
    /// beats whatever is under the cursor), or state that must be current before anything below is
    /// hit-tested. Returning [`Handled::Yes`] stops the walk — the children never see it.
    ///
    /// Use it only for those. Anything a widget does with an event its children *declined* belongs
    /// in [`on_event`](Component::on_event).
    fn on_event_capture(&mut self, _ev: &Event) -> Handled {
        Handled::No
    }

    /// Handle an event this widget's children did not take. Default: ignore it.
    ///
    /// **A widget never routes to its children.** [`dispatch`](fn@crate::dispatch) does that, always, for every event
    /// — which is the point: forwarding is not a line anyone writes, so it is not a line anyone can
    /// forget. A container that only cared about presses used to be free to handle the press and
    /// return, quietly stranding every child that needed the wheel or the release. That is how a
    /// scroll region ends up mounted, painted, and dead.
    fn on_event(&mut self, _ev: &Event) -> Handled {
        Handled::No
    }

    /// Called on this widget **after its subtree has seen `ev`**, whether or not something in
    /// there consumed it, with `handled` reporting which.
    ///
    /// The hook for a container that **watches what its own subtree did** rather than acting on
    /// the event itself: an [`ItemGroup`](crate::widgets::ItemGroup) reports a toggle when the
    /// header row inside it flips `expanded`, and the header consuming the click is the normal
    /// case, not the exception. [`on_event`](Self::on_event) cannot express that — it runs only
    /// when nothing below wanted the event — and taking over the walk to get it (which is what
    /// these containers used to do) means every event kind now depends on that container
    /// forwarding it correctly forever.
    ///
    /// Observation only: it returns nothing, so it can neither consume the event nor let a
    /// consumed one continue.
    fn after_subtree(&mut self, ev: &Event, handled: Handled) {
        let _ = (ev, handled);
    }

    /// **The cursor is on you** — if you are the kind of widget that shows that.
    ///
    /// `false` by default: a widget with no such state ignores it. A container that moves a cursor
    /// over its children uses this to light the one it is on, addressed by the child's own key —
    /// so a caller wires nothing and the container's answer cannot disagree with the child's look.
    ///
    /// Takes `&self` because the state is a signal: this is a write to reactive state, not a
    /// structural change, so nothing is rebuilt, re-laid-out or re-keyed.
    fn set_selected(&self, _on: bool) -> bool {
        false
    }

    /// **Show these words instead**, if you are the kind of widget that shows words.
    ///
    /// `false` by default: a widget with no text ignores it. A host uses this to change what a
    /// retained tree *says* without rebuilding it — see
    /// [`set_text_by_key`](crate::set_text_by_key).
    ///
    /// Takes `&self` because the text is a signal, so this is a write to reactive state and not a
    /// structural change: nothing above it has to be rebuilt, re-laid-out or re-keyed.
    ///
    /// It is a trait method because a container holds `dyn Component`, so without one the only way
    /// to ask would be to know the child's concrete type.
    fn set_text(&self, _text: String) -> bool {
        false
    }

    /// The rect this widget occupies **for input**, or `None` when it takes none at all.
    ///
    /// The default is [`bounds`](crate::component::BaseFields::bounds), which is right for every widget drawn where it is
    /// laid out. Two kinds are not: one that paints a **floating panel** (a menu, a palette)
    /// reports the panel, and one that is **inert right now** (a closed
    /// [`Overlay`](crate::widgets::Overlay)) reports `None`, which takes its whole subtree out of
    /// the pointer's reach while leaving it laid out.
    fn hit_bounds(&self) -> Option<Rectangle> {
        self.base().input_bounds()
    }

    /// The rect (logical px) to repaint when this widget is flagged
    /// [`needs_paint`](Base::needs_paint) — used by [`collect_damage`] in place of `bounds`.
    /// The framework adds any tooltip extent to this rect.
    fn damage_bounds(&self) -> Rectangle {
        self.base().bounds
    }

    /// **The shape what this widget holds is cut to** when it [cuts](Base::cuts_children) — its
    /// box and its corner radius by default (CSS `overflow: clip` with `border-radius`).
    ///
    /// The framework applies it to each child as it draws it ([`paint_child`]), so it holds
    /// however the widget draws its children — under a colour, translated, in the top layer, only
    /// some of them — and no widget writes the cut itself. A widget whose cut is not its box (a
    /// scroll area keeping its scrollbar lane clear) or whose corners come from elsewhere says so
    /// here.
    fn children_clip(&self, theme: &Theme) -> Option<crate::scene::Rounded> {
        self.children_clip_rect().map(|rect| crate::scene::Rounded {
            rect,
            radius: self.base().corner(theme),
        })
    }

    /// The content clip shared by painting and partial redraws. Override the
    /// rectangle here when the content and layout boxes differ. The corner
    /// radius in [`Self::children_clip`] affects paint only.
    fn children_clip_rect(&self) -> Option<Rectangle> {
        let base = self.base();
        base.cuts_children().then_some(base.bounds)
    }

    /// **This component arranges its children as a grid** — its column and row tracks, and its
    /// named areas as written.
    ///
    /// The layout pass asks each parent this before building its children, because a child says
    /// where it goes in terms only its parent can settle: `1 / -1` is "every column there are", and
    /// `grid-area: title` is a name from this template. Answering here rather than reading a style
    /// field keeps the template with the widget that owns it, and keeps [`Style`] `Copy`.
    ///
    /// `None` — the default — means "not a grid", and a child's grid placement means nothing.
    fn grid_template(&self) -> Option<crate::style::GridTemplate<'_>> {
        self.base()
            .grid
            .as_deref()
            .map(crate::style::GridTracks::template)
    }

    /// Called when this component gains keyboard focus. Default: set the focus
    /// flag (which drives the focus ring). Override to add behaviour.
    /// `visible` is true for keyboard focus (show the ring), false for mouse.
    fn on_focus(&mut self, visible: bool) {
        self.base().focus(visible);
    }

    /// Called when this component loses keyboard focus. Default: clear it.
    fn on_blur(&mut self) {
        self.base().blur();
    }

    /// The container and its children use the same template, even through a wrapper.
    fn taffy_style(&self) -> taffy::Style {
        self.base().layout_style(self.grid_template())
    }

    /// Recompute size from the resolved font ([`BaseFields::font`](crate::component::BaseFields::font)). Widgets whose
    /// dimensions depend on font size override this; the layout pass calls it on
    /// every node after resolving the font, so a global font reflows the tree
    /// without per-widget wiring. Default: no-op.
    fn remeasure(&mut self) {}

    /// **What this node, newly built, hands the node kept in its place** — the one that declared
    /// the same `key` at the same keyed place before its holder rendered again, and stays with its
    /// values, focus, scroll and animation. Native widgets receive the new definition. A
    /// [`View`]'s mount hands its properties, and the kept one renders again if they differ.
    ///
    /// [`View`]: crate::component::View
    fn hand_to(&mut self, kept: &mut dyn Component) {
        crate::reconcile::refresh_native(self, kept);
    }

    /// Natural content size, independent of the caller's layout dimensions. The layout engine
    /// resolves proportions against final constraints rather than overwriting the authored style.
    fn intrinsic_size(&self) -> Option<heca_core::layout::Size> {
        None
    }

    /// Text whose **height depends on the width the engine resolves** — return `Some` and the
    /// layout pass hands this node to taffy's measure path instead of a fixed size.
    ///
    /// [`remeasure`](Self::remeasure) cannot express this: it runs *before* layout, so it has no
    /// width to wrap into and can only report a size it already knows. A wrapping
    /// [`Label`](crate::widgets::Label) is the one widget that needs the difference; everything
    /// else measures itself and returns `None` (the default).
    ///
    /// Only consulted for **leaves** — a widget with children is sized by them.
    fn measure_text(&self) -> Option<crate::layout::TextMeasure> {
        None
    }

    /// Called by the layout engine **after** this node's bounds (and all its
    /// descendants' bounds) have been (re)computed and written to `BaseFields::bounds`.
    /// Post-order: children fire before the parent. Default: no-op. Override to
    /// react to a fresh layout — e.g. a scroll viewport resets any shift it had
    /// baked into its children's bounds (they are now back at their natural
    /// positions), so the next paint re-applies the shift from scratch instead
    /// of compounding. This is what lets an embeddable scroll viewport reuse the
    /// whole-page scroll pattern (shift subtree bounds + clip) without owning the
    /// layout/scroll cycle.
    fn on_layout(&mut self) {}

    /// **Everything is in its final place on screen.** Called once per layout, after the whole
    /// tree is laid out, parent before children. Default: nothing.
    ///
    /// # Why it exists beside `on_layout`
    ///
    /// A layout has two steps. First every widget is placed inside its parent, and
    /// [`on_layout`](Self::on_layout) runs, children before their parent. Then a parent may still
    /// move all its children at once: a [`ScrollRegion`](crate::widgets::ScrollRegion) shifts its
    /// content up by how far it is scrolled. So in `on_layout` a widget knows where it is **inside
    /// its parent**, but not yet where it will be **on screen**.
    ///
    /// That is enough for almost every widget. It is not enough for something that must sit at an
    /// exact point of the screen: a panel hung under a field's caret, flipped above when the window
    /// has no room below. Placed in `on_layout`, such a panel was moved a second time by the
    /// scrolled page around it, and ended up away from the caret by exactly the scroll. Here every
    /// shift has happened, so a rect read now is where it will be drawn.
    ///
    /// # Who needs it
    ///
    /// Almost nobody. A [`Label`](crate::widgets::Label), a `Button`, a `Flex` never look at it.
    /// To put a panel next to something, use an anchored [`Overlay`](crate::widgets::Overlay) —
    /// it uses this itself, so the panel lands right inside any scrolled page with nothing to
    /// write. Implement it only in a new widget that has to measure itself against the screen.
    /// Today: `Overlay` places its anchored panel here, and `Input` tells its suggestion list where
    /// the caret is.
    ///
    /// Do not change sizes here: layout is over, and a size changed now waits for the next one.
    fn on_placed(&mut self) {}

    /// **Can this widget be dragged?** Default reads [`draggable`](crate::component::BaseFields::draggable); a widget whose
    /// draggability changes may override.
    ///
    /// It answers only *whether*, never *what*: what gets dragged is the widget's identity, and an
    /// identity is [`key`](crate::component::BaseFields::key) **when it declared one and derived from its content when it
    /// did not** — the same string the keyboard cursor, the right-click target and a remembered
    /// hint letter are filed under ([`nav::identity_of`](crate::nav::identity_of)). Asking for the
    /// key here instead would make `.draggable()` silently do nothing on every widget that never
    /// needed a name, and put an internal rule in front of the author.
    fn is_drag_source(&self) -> bool {
        self.base().draggable
    }

    /// **Would a press now pick this widget up?** It is a drag source, and its rule (if it set one)
    /// holds for what is held down right now.
    fn may_start_drag(&self) -> bool {
        self.is_drag_source()
            && self
                .base()
                .drag_gate
                .as_ref()
                .is_none_or(|rule| rule(crate::event::modifiers()))
    }

    /// **Does this widget accept drops?** The same shape, reading
    /// [`drop_target`](crate::component::BaseFields::drop_target). Walked by
    /// [`drag::resolve_at`](crate::drag::resolve_at).
    fn is_drop_target(&self) -> bool {
        self.base().drop_target
    }

    /// **Would this widget take what is being dragged?** A target that declared no
    /// [`accepts`](crate::component::BaseFields::accepts) takes anything; one that did takes only what it named, and a
    /// dragged widget that named nothing is taken by anyone.
    ///
    /// Asked during resolution, so a target that would refuse is never offered and never drawn on.
    fn accepts_drag(&self, kind: Option<&str>) -> bool {
        let b = self.base();
        match kind {
            _ if b.accepts.is_empty() && b.accepts_beside.is_empty() => true,
            Some(k) => b.accepts.iter().chain(&b.accepts_beside).any(|w| w == k),
            None => true,
        }
    }

    /// **Does a drop of `kind` have a middle here?** `false` for a kind this widget takes only
    /// [`beside`](crate::component::BaseFields::accepts_beside) itself — two halves, never "onto" — and `true` otherwise.
    fn lands_onto(&self, kind: Option<&str>) -> bool {
        let beside = &self.base().accepts_beside;
        match kind {
            Some(k) => !beside.iter().any(|w| w == k),
            None => beside.is_empty() || !self.base().accepts.is_empty(),
        }
    }
}

/// **The walk the library does every frame, for every widget — one, and nobody else's.**
///
/// Implemented once for every [`Component`], so a widget cannot write its own: a widget that once
/// replaced the walk to follow a value of its own forgot to pass the frame on, and everything it
/// held stopped moving (a sidebar's rows stayed lit). Motion and deadlines belong to
/// the library services registered through [`Base`].
///
/// **Only the code that runs a window calls it** (the host's frame loop, and a test standing in for
/// it, through `heca_grid_ui::FrameWalk`). It is not in the prelude: a widget or component author
/// never steps a frame.
///
/// A component has no per-frame hooks. Both stepping and wake scheduling belong to the walk.
///
/// ```compile_fail,E0599
/// fn step(widget: &mut dyn heca_grid_ui::Component) {
///     widget.advance(0.0);
/// }
/// ```
///
/// ```compile_fail,E0599
/// fn wake(widget: &dyn heca_grid_ui::Component) {
///     let _ = widget.own_redraw();
/// }
/// ```
pub trait FrameWalk {
    /// Advance presence and motion, then descendants, and settle the resulting child lists.
    /// Returns `true` while anything is still moving.
    fn tick(&mut self, dt: f32) -> bool {
        self.tick_shown(dt, true)
    }

    /// [`tick`](Self::tick), knowing whether every ancestor is shown: the values a widget moves
    /// ([`Base::animate`], [`Base::cycle`]) step only where they can be seen, so a value inside a
    /// hidden parent asks for no frame. The walk passes it down; a host calls `tick`.
    #[doc(hidden)]
    fn tick_shown(&mut self, dt: f32, shown: bool) -> bool;

    /// Runtime boundary for a host that must inspect focus or exit motion before the next frame.
    #[doc(hidden)]
    fn sync_open(&mut self);

    /// Seconds until anything in the subtree next needs a timed redraw — a tooltip due, a flash's
    /// next pulse, a widget's own wake — or `None`. The host sleeps until the soonest.
    fn next_redraw(&self) -> Option<f32>;
}

fn apply_open<C: Component + ?Sized>(widget: &mut C, open: bool) {
    if open {
        widget.show();
    } else {
        widget.close();
    }
}

impl<C: Component + ?Sized> FrameWalk for C {
    fn sync_open(&mut self) {
        use heca_reactive::SignalGet as _;
        // A newly seated surface can receive a request before observation starts.
        let _ = self.base().take_open_due();
        apply_open(self, self.base().open.get_untracked());
    }

    fn tick_shown(&mut self, dt: f32, shown: bool) -> bool {
        FramePass::Advance.walk(self, dt, shown)
    }

    fn next_redraw(&self) -> Option<f32> {
        subtree_next_redraw(self.base())
    }
}

#[derive(Clone, Copy)]
pub(crate) enum FramePass {
    Advance,
    BeforePaint,
}

impl FramePass {
    pub(crate) fn walk(self, node: &mut (impl Component + ?Sized), dt: f32, shown: bool) -> bool {
        if node.base().surface {
            node.base_mut().lifetime.surface_parent_shown = shown;
        }
        // Children that follow a value are put in step before anything steps, as the layout pass
        // and the event router do — so a widget opened and stepped before any layout (a dialog
        // raised by its handle) already has the parts its opening acts on.
        crate::builders::apply_bound(node.base_mut());
        // An action after a value changed (`on_change`) runs before anything steps.
        super::reaction::run_due(node);
        // The open flag and the presence it drives agree again: the widget's own show / close, so
        // a surface that does more on the way up (an overlay placing the keyboard) does it here too.
        if let Some(open) = node.base().take_open_due()
            && node
                .presence()
                .is_some_and(crate::animation::Presence::is_open)
                != open
        {
            if open && node.wraps_surface() {
                let shown = shown && !node.base().hidden_before_layout();
                super::wrapped_surface::prepare_focus(node.base_mut(), shown);
            }
            apply_open(node, open);
        }
        let shown = shown && node.is_shown();
        let mut animating = node.base_mut().tick_presence_shown(dt, shown);
        // The values it moves, after presence: an exit that just ended hides them this frame.
        let shown =
            shown && node.base().visible.get_untracked() && !node.base().hidden_before_layout();
        if shown && node.base().lifetime.pending_surface_focus {
            // The placement pass can check final visibility and use the mounted intent route.
            node.base().mark_needs_layout();
        }
        animating |= node.base_mut().step_runs(dt, shown, self);
        // And what the values it moves set off, in the same frame: an action following a moving
        // value acts on this frame's value, before anything is laid out or drawn.
        super::reaction::run_due(node);
        for child in node.base_mut().children.iter_mut() {
            animating |= self.walk(child.as_mut(), dt, shown);
        }
        // And once they have stepped: a child whose exit ended this frame goes in this frame, not a
        // frame later — so the frame it vanishes is the frame what is around it moves up.
        crate::builders::apply_bound(node.base_mut());
        animating
    }
}

/// **Whether `widget` is one click target**: the primary press lands on *it*, not on the content
/// it composes, and the click that press turns into is its own.
///
/// The pointer twin of the keyboard stop, read rather than written: a control that
/// [takes its whole press](Base::takes_whole_press) and is a Tab stop is one, so a `Button`
/// with nothing wired yet owns its press as a `<button>` does, while a row with no listener (no
/// stop) lets its children take theirs. The router applies it during capture, primary button
/// only and only while enabled; no widget writes the claim out.
///
/// ```ignore
/// assert!(heca_grid_ui::is_one_click_target(&Button::primary("Go")));
/// assert!(!heca_grid_ui::is_one_click_target(&Row::new()));
/// ```
pub fn is_one_click_target(widget: &dyn Component) -> bool {
    widget.base().takes_whole_press() && widget.base().focusable
}
