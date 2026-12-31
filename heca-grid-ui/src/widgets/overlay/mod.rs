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
//! specializations. `Select`, `Tooltip` and `ContextMenu` compose their floating panels with this
//! layout.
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

mod builders;
mod chrome;
mod lifecycle;
mod place;
mod placement;

pub use chrome::{PanelChrome, PanelElevation, PanelGlow, PanelLook, paint_panel_chrome};
pub(crate) use place::{Along, place_beside_in};
pub use place::{
    AnchorSide, BesideSide, OverlayPosition, place_anchored, place_anchored_on, place_at_point,
    place_beside, place_top,
};

use crate::animation::Animation;
use crate::builders::{IntoLive, LayoutExt, LiveValue, PlaceExt};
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
/// Build with [`Overlay::new`], hand it the panel via [`panel`](Overlay::panel) (or a
/// mapper-produced `crate::WidgetModel` goes through the same builder), and declare what opens it
/// with [`open`](Overlay::open) or whether it starts open with [`default_open`](Overlay::default_open).
/// [`blocking`](Overlay::blocking) selects the layer policy: blocking (default) = scrim + swallow
/// outside input; non-blocking = outside input falls through (light dismiss).
/// [`animation`](Overlay::animation) says how it arrives and leaves; without one it simply appears
/// and goes. **To show and close it from anywhere** — a closure inside a button — hand it your own
/// signal with [`open`](Overlay::open) and set that: it is copyable, so it goes into any closure.
///
/// ```ignore
/// let confirm = signal(false);
/// Overlay::new().panel(body).open(confirm);
/// Button::from("Delete").on_click(move |_| confirm.set(true))
/// ```
pub struct Overlay {
    base: Base,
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
    position: LiveValue<OverlayPosition>,
    /// Explicit panel size, applied to the panel child's style. `None` (default)
    /// leaves the panel to size itself from its content.
    panel_size: Option<(Length, Length)>,
    /// Whether opening takes the keyboard — see [`keyboard`](Overlay::keyboard).
    keyboard: bool,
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

    /// **An anchored layer wraps its panel** instead of filling what holds it. A centred surface is
    /// mounted over the window and fills it to centre its panel; an anchored one places its panel
    /// itself, against the window, so it can sit inside any widget — a field's suggestion list, a
    /// select's options — without taking that widget's box as its room.
    fn hug_panel(self, position: LiveValue<OverlayPosition>) -> Self {
        let mut this = self.with_position(position);
        let layout = &mut this.base.style.layout;
        layout.width = Length::Auto;
        layout.height = Length::Auto;
        layout.padding = crate::style::Space::default();
        this
    }

    /// Follow `open`: up exactly while it is true, its keyboard following it.
    fn follow_open(mut self, open: Signal<bool>) -> Self {
        self.bind_open(open);
        self
    }

    fn bind_open(&mut self, open: Signal<bool>) {
        self.base.bind_open(open);
        if self.keyboard {
            self.base.follow_focus_modal(open);
        }
    }

    /// **How far a blocking surface reaches** — the whole viewport, or the panel alone before one
    /// has been seen. The scrim and the blurred backdrop are the same reach said twice, so they
    /// read it from one place rather than each deriving it.
    fn scrim_rect(&self, cx: &PaintCx, panel: Rectangle) -> Rectangle {
        self.base
            .paint_viewport(cx)
            .map_or(panel, Rectangle::from_size)
    }

    /// The fixed point an animation's scale works about: the middle of this surface, so it grows
    /// from and shrinks toward its own centre rather than a corner. For a centered layer that is
    /// the middle of the window (it fills it); for an anchored one it is the panel, which is the
    /// only part of it there is.
    fn scale_origin(&self) -> Point {
        let r = if self.placed_at.get().is_some() {
            self.panel_bounds()
        } else {
            self.base.bounds
        };
        Point::new(r.loc.x + r.size.w / 2.0, r.loc.y + r.size.h / 2.0)
    }
}

impl Default for Overlay {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for Overlay {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// Focusable only while open, so a host's overlay scan can route input here
    /// when the `Overlay` is mounted directly (a composing widget like `Dialog`
    /// is found first in pre-order and intercepts instead).
    /// Open, it takes the keyboard — unless it was told to leave it where it is
    /// ([`keyboard(false)`](Overlay::keyboard)): a press on a select's list or a field's
    /// suggestions must not take the keyboard from the control that opened them, or the control
    /// loses focus and closes the list under the press.
    fn focusable(&self) -> bool {
        self.keyboard && self.is_open()
    }

    /// On screen while **present** — open, or dismissed and still leaving. Closed, it keeps its
    /// box for the next showing and is gone to every walk.
    fn is_shown(&self) -> bool {
        self.base.visible.get_untracked() && !self.base.style.layout.hidden && self.is_present()
    }

    /// Layout just reset the panel to its taffy-computed position. A panel narrowed to the room it
    /// has asks for another pass; a top panel is placed against its own box.
    fn on_layout(&mut self) {
        // A panel narrowed to the room lays out again at its new limits, the next pass.
        if self.fit_panel_to_room() {
            self.base.mark_needs_layout();
            crate::component::request_frame();
        }
        let position = self.position.now_untracked();
        if position == OverlayPosition::Top {
            self.place_panel(position);
        }
    }

    /// **An anchored panel is placed once everything has its final place on screen** — after a
    /// scrolled page around it has moved its content — so it lands at its trigger, flipped above
    /// when the window has no room below (idempotent — see `place_panel`).
    fn on_placed(&mut self) {
        let position = self.position.now_untracked();
        if position.places_itself() {
            self.place_panel(position);
        }
        self.settle_placement();
    }

    fn show(&mut self) {
        self.change_open(true);
    }

    /// Named while it is up, the keyboard goes there now; otherwise at its next opening.
    fn set_default_focus(&mut self, name: &str) {
        self.default_focus = Some(name.to_string());
        if self.base.presence.is_open() {
            self.place_default_focus();
        }
    }

    fn follow_open(&mut self, open: Signal<bool>) {
        self.bind_open(open);
    }

    fn advance_focus(&mut self, forward: bool) {
        if let Some(panel) = self.base.child_in_area(PANEL_AREA) {
            self.focus.advance(panel.as_mut(), forward);
        }
    }

    fn focus_first_quiet(&mut self) {
        if let Some(panel) = self.base.child_in_area(PANEL_AREA) {
            self.focus.focus_first_quiet(panel.as_mut());
        }
    }

    fn close(&mut self) {
        self.change_open(false);
    }

    /// Keep the panel's centre fixed during a zoom, including anchored placements.
    fn animation_origin(&self) -> Point {
        self.scale_origin()
    }

    fn paint_backdrop(&self, cx: &mut PaintCx) {
        if !self.is_present() {
            return;
        }
        let frost_radius = cx.theme().colors.overlay_frost_radius;
        let panel = self.panel_bounds();

        // **The frost is recorded here, in the BASE segment, before anything this surface draws.**
        //
        // Two placements matter and neither is arbitrary:
        //
        // - **Not inside `with_overlay`.** Everything this surface draws goes to the deferred
        //   overlay band so it composites above its siblings; a backdrop must sit in the base
        //   segment instead, because the host performs it between flushing the base and flushing
        //   the overlay bands — which is exactly "after everything beneath me, before me".
        // - **Faded by the animation but NOT scaled.** `frame.apply` also scales and translates,
        //   and a blurred *region* that zooms is not what "blur what is behind me" means. The
        //   opacity alone is wanted: it is what makes the backdrop dissolve with the surface that
        //   asked for it.
        //
        // It blurs what it occludes — the viewport when blocking, the panel alone when not —
        // mirroring `overlay_occludes`, so the frost and the input policy can never disagree about
        // this surface's reach.
        if self.blur {
            let reach = match self.base.has_scrim() {
                true => self.scrim_rect(cx, panel),
                false => panel,
            };
            cx.backdrop_blur(reach, frost_radius, 0.0, 1.0);
        }
    }

    /// **The layer itself and what it holds, in the overlay band** — moved and faded by the
    /// animation together: the scrim, the panel's chrome, then the panel's children on top of the
    /// fill. Nothing of it while it is not on screen.
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        if !self.is_present() {
            return;
        }
        let (background, scrim_a) = {
            let t = cx.theme();
            (t.colors.background, t.colors.interaction.scrim)
        };
        let panel = self.panel_bounds();
        cx.with_overlay(|cx| {
            // Scrim over the whole viewport — the visual half of the blocking
            // layer policy (the event half swallows outside input below).
            if self.base.has_scrim() {
                cx.rect(
                    self.scrim_rect(cx, panel),
                    background.with_alpha(scrim_a),
                    None,
                    0.0,
                    None,
                );
            }

            // Lift the panel, fill it, stamp the shared bracket reticle (same
            // visual language as Pane / DockFrame) — the base layer takes the
            // chrome plain; specializations pass their own accents.
            // The edge is the panel's own, read from what it wears.
            if let Some(worn) = self
                .decorated
                .get_untracked()
                .then(|| self.base.child_area(PANEL_AREA))
                .flatten()
            {
                let chrome = self.look.chrome(cx);
                paint_panel_chrome(cx, worn.base(), panel, chrome);
            }

            // The panel's real children on top of the fill. A nested overlay
            // painted in here records a DEEPER scene segment → composites above
            // everything this layer draws (Scene::overlay_segments).
            children(cx);
        })
    }

    /// What the panel did not take. A press here landed on the scrim: it fires
    /// `on_outside_click`, and a **blocking** layer swallows it (and every other pointer event)
    /// so nothing behind the modal is driven through it.
    fn on_event(&mut self, ev: &Event) -> Handled {
        if !self.is_open() {
            return Handled::No;
        }
        match ev {
            Event::PointerDown(p) => {
                if !self.panel_bounds().contains(p.pos)
                    && let Some(f) = &self.on_outside_click
                {
                    f();
                }
                self.swallow()
            }
            Event::PointerUp(_) | Event::PointerMove(_) | Event::Scroll(_) => self.swallow(),
            // **The dismiss key, answered where the keys already arrive.**
            //
            // An open overlay holds the keyboard — it follows `open`, set in the constructor —
            // so this key has always been delivered here and was simply dropped. Every surface
            // built on top wrote its own dismissal instead (`Dialog`, `ContextMenu`,
            // `CommandPalette`: three copies of one sentence), and a surface **composed** rather
            // than built had none at all — a plugin's overlay could not be closed from the
            // keyboard.
            //
            // **Unanswered when nothing was declared**, which is what keeps those three exactly as
            // they were: they set no dismissal on their inner overlay, so the key passes up to
            // them untouched. A surface that declares one closes on it, whoever composed it.
            // **Tab moves through the panel, and stays inside it.**
            //
            // Universal, so it is not gated on anything being declared: an overlay is a place the
            // keyboard is contained, and containment is what makes Tab mean something here rather
            // than wandering into the page behind. `Dialog` did this for itself and nothing else
            // did, which is why a composed surface — a plugin's — had no traversal at all.
            Event::Key {
                key: crate::component::GridKey::Tab,
                pressed: true,
            } if self.keyboard => {
                let forward = !crate::event::modifiers().shift;
                Component::advance_focus(self, forward);
                Handled::Yes
            }
            Event::Widget(WidgetIntent::ItemNext) if self.item_keys && self.keyboard => {
                Component::advance_focus(self, true);
                Handled::Yes
            }
            Event::Widget(WidgetIntent::ItemPrevious) if self.item_keys && self.keyboard => {
                Component::advance_focus(self, false);
                Handled::Yes
            }
            Event::Widget(WidgetIntent::Dismiss) => match &self.on_dismiss {
                Some(f) => {
                    f();
                    Handled::Yes
                }
                None => Handled::No,
            },
            // A **non-blocking** layer is not on the path of a press beside it, so the press
            // reaches it as the outside event instead. Same hook, both shapes.
            Event::PointerDownOutside(_) => {
                if let Some(f) = &self.on_outside_click {
                    f();
                }
                Handled::No
            }
            _ => Handled::No,
        }
    }
}

impl Overlay {
    /// A blocking layer consumes what nothing in it wanted; a non-blocking one lets it through.
    fn swallow(&self) -> Handled {
        if self.base.has_scrim() {
            Handled::Yes
        } else {
            Handled::No
        }
    }
}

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
