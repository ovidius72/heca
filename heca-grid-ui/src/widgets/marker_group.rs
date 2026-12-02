//! [`MarkerGroup`] — a vertical group of rows fronted by a left **marker bar**
//! that brightens to the theme accent when the group is active, and reads as a
//! **grip** (the group's own grab/target surface) when hovered.
//!
//! Domain-neutral and presentation-only: a host composes child rows into the
//! group and flips [`active`](MarkerGroup::active) to indicate the group holds
//! the current selection (e.g. a sidebar *column* whose bar lights when it holds
//! the focused pane, a list *section*, …). The widget encodes **no** app concept
//! — never name it for workspace/column/pane.
//!
//! ## The bar as the group's surface (grip + target)
//! A group's only *own* surface is its left **gutter** — the rows fill the rest.
//! That gutter is the seam for the group's universal capabilities, applied by the
//! host, **not** built in here:
//! - **Drag**: mark the group `.draggable(payload)` ([`DragExt`](crate::builders::DragExt)).
//!   A pointer press in the gutter resolves to the *group* (move the whole group);
//!   a press on a child row resolves to the *row* — innermost-first hit-testing
//!   makes the gutter the group's drag handle for free.
//! - **Pick/hint**: wrap the group in [`KeyHint`](super::KeyHint); its keycap is an
//!   overlay anchored at the **top of the bar**, so it can render larger than the
//!   thin gutter.
//!
//! To make the gutter a comfortable, discoverable handle, it is widened to a
//! font-scaled hit zone (the visible bar stays thin) and **brightens +
//! thickens on hover**. The gutter is its own child — the grip — so its hover is
//! the library's, exactly as a DOM element's `:hover`: the group never measures
//! where the pointer is. (The OS grab *cursor* is a windowing concern the host
//! sets from this hover state — `heca-grid-ui` only emits the visual.) All bar
//! styling is read from the [`Theme`](crate::theme::Theme) at paint.

use crate::builders::{LayoutExt, Parent};
use crate::component::{Base, Component, PaintCx, paint_child};
use crate::layout::metrics;
use crate::reactive::{Signal, SignalGet, SignalUpdate, signal};
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Direction, Space, Spacing};
use heca_core::layout::{Point, Rectangle, Size};
use std::cell::Cell;
use std::rc::Rc;

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A vertical group of rows with a left marker bar. Flip
/// [`active`](MarkerGroup::active) to brighten the bar to the theme accent; the
/// bar also brightens/thickens while its grip gutter is hovered.
pub struct MarkerGroup {
    base: Base,
    /// Whether the marker and its grip show — shared with the grip, which hides with it.
    marker: Signal<bool>,
    gutter: Space,
    /// The gutter in px, resolved **once**, by the group, from its own font — the padding and the
    /// grip's width both read it, so they cannot be two answers to one question.
    gutter_px: Rc<Cell<f32>>,
    /// Active state: brightens the bar to the accent (+ glow). Bind reactively
    /// via [`state`](MarkerGroup::state).
    active: Signal<bool>,
    /// Sidebar-nav cursor state: a full-opacity bar **without** the active glow,
    /// so the cursor reads distinctly from the active column.
    nav: Signal<bool>,
    /// Pointer is over the left grip gutter — the grip child's own hover, kept by the library.
    hovered: Signal<bool>,
}

/// **The group's left gutter, as a child** — the bar it draws and the grab surface it is.
///
/// A child of its own so the library hovers it like any widget; it is placed over the gutter the
/// group reserves (out of the flow), sized by that same space, and paints the bar from the group's
/// signals. A press on it bubbles to the group, so a draggable group is dragged by its gutter.
struct MarkerGrip {
    base: Base,
    /// The group's resolved gutter, px.
    width: Rc<Cell<f32>>,
    active: Signal<bool>,
    nav: Signal<bool>,
}

impl Component for MarkerGrip {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn taffy_style(&self) -> taffy::Style {
        let mut s = self.base.style.layout.to_taffy(self.base.font);
        s.size.width = taffy::prelude::length(self.width.get());
        s
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        // Theme-driven: accent + glow when active; brighter + thicker when the grip is hovered;
        // a dimmed accent at rest.
        let active = self.active.get_untracked();
        let nav = self.nav.get_untracked();
        let hovered = self.base.hovered();
        // All effect parameters come from the theme (→ config.toml): glow color, plus its strength
        // via `glow_size` — `GlowLevel` is the sole owner of glow (presence + radius + strength);
        // `intensity` no longer feeds glow (it owns scanlines only). Nothing about the *look* is
        // fixed here.
        let (accent, glow_c, glow_strength) = {
            let t = cx.theme();
            (
                cx.accent(),
                t.colors.glow,
                t.colors.glow_size.strength_scale(),
            )
        };
        let b = self.base.bounds;
        let bar_w = if hovered {
            f64::from(
                metrics()
                    .marker_group
                    .bar_width_hover
                    .resolve(self.base.font),
            )
        } else {
            f64::from(metrics().marker_group.bar_width.resolve(self.base.font))
        };
        let bar = Rectangle::new(
            Point::new(
                b.loc.x,
                b.loc.y + f64::from(metrics().marker_group.bar_inset.resolve(self.base.font)),
            ),
            Size::new(
                bar_w,
                (b.size.h
                    - 2.0 * f64::from(metrics().marker_group.bar_inset.resolve(self.base.font)))
                .max(0.0),
            ),
        );
        let (color, glow) = if active {
            let g = Glow {
                color: glow_c,
                radius: (metrics()
                    .marker_group
                    .bar_glow_radius
                    .resolve(self.base.font)
                    * metrics().marker_group.bar_glow),
                intensity: metrics().marker_group.bar_glow_intensity * glow_strength,
            };
            (accent, Some(g))
        } else if nav {
            // Nav cursor: full-opacity accent, but no glow — a "lit but flat" bar, clearly the
            // cursor yet distinct from the active column's glowing bar.
            (accent, None)
        } else if hovered {
            (
                accent.with_alpha(cx.theme().colors.interaction.thumb_hover),
                None,
            )
        } else {
            (
                accent.with_alpha(cx.theme().colors.interaction.thumb_rest),
                None,
            )
        };
        // Radius from the theme token (small-control radius) — not a hardcoded width/2 literal —
        // so `border_radius` in config / `prefix+Shift+r` reflows the bar. The SDF path clamps
        // radius to half the bar width, so default themes still render a pill; a sharp theme
        // (border_radius 0) makes it square.
        cx.rect(bar, color, None, cx.theme().control_radius(), glow);
    }
}

#[heca_grid_ui_macros::props]
impl MarkerGroup {
    /// A new (empty) group. Add rows with `.child(...)`.
    pub fn new() -> Self {
        let mut base = Base::new();
        base.style.layout.direction = Direction::Column;
        let marker = signal(true);
        let gutter = Space::from(Spacing::S2);
        let gutter_px = Rc::new(Cell::new(gutter.resolve(base.font)));
        let active = signal(false);
        let nav = signal(false);
        // Over the gutter, the group's full height, out of the flow: the rows never meet it.
        let mut grip = MarkerGrip {
            base: Base::new(),
            width: gutter_px.clone(),
            active,
            nav,
        }
        .at_rect(
            crate::style::Length::Px(0.0),
            crate::style::Length::Px(0.0),
            crate::style::Length::Auto,
            crate::style::Length::Percent(1.0),
        );
        grip.base.visible = marker;
        let hovered = grip.base.pointer.hovered;
        base.children.push(crate::WidgetModel::new(grip));
        Self {
            base,
            marker,
            gutter,
            gutter_px,
            active,
            nav,
            hovered,
        }
    }

    /// Set the active state (brightens the bar).
    ///
    /// No DOM attribute; ARIA `aria-current`.
    #[heca_grid_ui_macros::prop]
    pub fn current(mut self, active: impl crate::builders::IntoBoolValue) -> Self {
        active
            .into_bool_value()
            .paint_in(self.active, &mut self.base);
        self
    }

    /// The old name of [`current`](Self::current), kept so code and descriptions written against it
    /// still work. `current` is the web name: ARIA `aria-current`.
    #[deprecated(note = "renamed `current`")]
    #[heca_grid_ui_macros::prop]
    pub fn active(self, active: impl crate::builders::IntoBoolValue) -> Self {
        self.current(active)
    }

    /// Show the column marker and its grip gutter. Hidden markers reserve no space
    /// and do not intercept pointer input intended for child rows.
    #[heca_grid_ui_macros::prop]
    pub fn marker(self, visible: bool) -> Self {
        self.marker.set(visible);
        self
    }

    /// Space reserved for the group marker and grip. Resolves from the inherited font.
    #[heca_grid_ui_macros::prop]
    pub fn gutter(mut self, space: Spacing) -> Self {
        self.gutter = space.into();
        self.remeasure();
        self
    }

    /// The active-state signal — bind UI to it reactively (the host writes it when
    /// the group's selection changes; the bar repaints from it).
    pub fn state(&self) -> Signal<bool> {
        self.active
    }

    /// Set the sidebar-nav **cursor** state (full-opacity bar, no active glow).
    ///
    /// No DOM attribute; ARIA `aria-selected`.
    #[heca_grid_ui_macros::prop]
    pub fn nav_selected(mut self, on: impl crate::builders::IntoBoolValue) -> Self {
        on.into_bool_value().paint_in(self.nav, &mut self.base);
        self
    }

    /// The nav-cursor signal — bind UI to it reactively.
    pub fn nav_state(&self) -> Signal<bool> {
        self.nav
    }

    /// `true` while the pointer is over the left grip gutter. The host reads this
    /// to set the OS grab cursor (a windowing concern outside this crate).
    pub fn hovered(&self) -> Signal<bool> {
        self.hovered
    }
}

impl Default for MarkerGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for MarkerGroup {
    /// **The cursor is on this group**: lights the outline its nav signal is bound to, the way a
    /// [`Row`](crate::widgets::Row) does, so a dock's cursor reaches it by key with nothing wired.
    fn set_selected(&self, on: bool) -> bool {
        use crate::reactive::{SignalGet as _, SignalUpdate as _};
        if self.nav.get_untracked() != on {
            self.nav.set(on);
        }
        true
    }

    /// The navigation cursor is "the current one" for this list, so an enclosing scroll region
    /// keeps it in view — the keyboard half of scrolling, without the host wiring it per list.
    fn wants_visible(&self) -> bool {
        self.nav.get_untracked() || self.base.focused_by_keyboard()
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// The font is resolved: size the gutter from it, once, for the padding and the grip.
    fn remeasure(&mut self) {
        self.gutter_px.set(self.gutter.resolve(self.base.font));
    }

    /// Reserve the left grip gutter so child rows never overlap it. The rest of
    /// the layout is the base column style.
    fn taffy_style(&self) -> taffy::Style {
        use taffy::prelude::length;
        let mut s = self.base.style.layout.to_taffy(self.base.font);
        if self.marker.get_untracked() {
            s.padding.left = length(self.gutter_px.get());
        }
        s
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        cx.paint_base(&self.base);

        // The grip paints the bar over the gutter; the rows paint right of it.
        for child in &self.base.children {
            paint_child(child.as_ref(), cx);
        }
    }
}

impl LayoutExt for MarkerGrip {}
impl LayoutExt for MarkerGroup {}
impl Parent for MarkerGroup {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::{Component, Event};

    #[test]
    fn defaults_inactive_and_unhovered() {
        let g = MarkerGroup::new();
        assert!(!g.state().get_untracked(), "a fresh group is inactive");
        assert!(!g.hovered().get_untracked(), "a fresh group is not hovered");
    }

    #[test]
    fn active_sets_the_signal() {
        let g = MarkerGroup::new().current(true);
        assert!(g.state().get_untracked());
    }

    #[test]
    fn state_handle_drives_the_widget() {
        // The host binds the returned signal; setting it flips the group's state
        // without rebuilding the widget.
        let g = MarkerGroup::new();
        g.state().set(true);
        assert!(
            g.state().get_untracked(),
            "writing the state handle activates the group"
        );
    }

    #[test]
    fn reserves_left_grip_gutter() {
        let g = MarkerGroup::new();
        let s = g.taffy_style();
        assert_eq!(
            s.padding.left,
            taffy::prelude::length(g.gutter.resolve(g.base.font))
        );
    }

    /// A group of one row, laid out in `w` × `h` at `font`.
    fn laid_out(g: MarkerGroup, w: f64, h: f64, font: f32) -> MarkerGroup {
        let mut g = g.child(crate::widgets::Label::new("row"));
        g.base_mut().style.visual.font_size = font;
        crate::layout::LayoutEngine::new().compute(&mut g, Size::new(w, h));
        g
    }

    /// Move the pointer to `x`, halfway down the group.
    fn move_to(g: &mut MarkerGroup, x: f64) {
        let b = g.base().bounds;
        crate::component::dispatch(
            g,
            &Event::pointer_moved(Point::new(x, b.loc.y + b.size.h / 2.0)),
        );
    }

    #[test]
    fn a_hidden_marker_reserves_no_gutter_and_owns_no_grip() {
        let mut g = laid_out(MarkerGroup::new().marker(false), 100.0, 40.0, 20.0);
        assert_eq!(
            g.taffy_style().padding.left,
            taffy::prelude::length(0.0_f32)
        );
        move_to(&mut g, 2.0);
        assert!(
            !g.hovered().get_untracked(),
            "a hidden grip is never hovered"
        );
    }

    #[test]
    fn the_grip_and_the_padding_are_the_same_font_scaled_space() {
        for font in [20.0_f32, 40.0] {
            let mut g = laid_out(MarkerGroup::new().gutter(Spacing::S1), 120.0, 80.0, font);
            let gap = f64::from(g.gutter.resolve(g.base.font));
            assert_eq!(
                g.taffy_style().padding.left,
                taffy::prelude::length(gap as f32)
            );
            move_to(&mut g, gap / 2.0);
            assert!(
                g.hovered().get_untracked(),
                "inside the gutter at font {font}"
            );
            move_to(&mut g, gap + 1.0);
            assert!(
                !g.hovered().get_untracked(),
                "past the gutter at font {font}"
            );
        }
    }

    #[test]
    fn hover_tracks_only_the_left_grip() {
        let mut g = laid_out(MarkerGroup::new(), 100.0, 40.0, 20.0);
        move_to(&mut g, 2.0);
        assert!(
            g.hovered().get_untracked(),
            "pointer in the grip gutter hovers the bar"
        );
        move_to(&mut g, 20.0);
        assert!(
            !g.hovered().get_untracked(),
            "pointer over content does not hover the bar"
        );
    }

    #[test]
    fn hosts_children() {
        let g = MarkerGroup::new()
            .child(crate::widgets::Label::new("a"))
            .child(crate::widgets::Label::new("b"));
        // The grip is the group's own child; the rows come after it.
        assert_eq!(g.base().children.len(), 3);
    }
}
