//! [`MarkerGroup`] — a vertical group of rows fronted by a left **marker bar**
//! that brightens to the theme accent when the group is active, and reads as a
//! **grip** (the group's own grab/target surface) when hovered.
//!
//! Domain-neutral and presentation-only: a host composes child rows into the
//! group and flips [`current`](MarkerGroup::current) to indicate the group holds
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
//! sets from this hover state — `heca-grid-ui` only emits the visual.) The bar is a child of the
//! grip, laid out from the theme's measures; only its colour and glow are read from the
//! [`Theme`](crate::theme::Theme) at paint.

use crate::builders::{LayoutExt, Parent, PresenceExt as _};
use crate::component::{Base, Component};
use crate::style::{Direction, Space, Spacing};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

mod bar;
mod grip;
use grip::MarkerGrip;

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A vertical group of rows with a left marker bar. Flip
/// [`current`](MarkerGroup::current) to brighten the bar to the theme accent; the
/// bar also brightens/thickens while its grip gutter is hovered.
pub struct MarkerGroup {
    base: Base,
    /// Whether the marker and its grip show — shared with the grip, which hides with it.
    marker: Signal<bool>,
    /// The space the gutter takes — the group's left padding and the grip's width both follow it,
    /// so they cannot be two answers to one question.
    gutter: Signal<Space>,
    /// Active state: brightens the bar to the accent (+ glow). Bind reactively
    /// via [`state`](MarkerGroup::state).
    active: Signal<bool>,
    /// Sidebar-nav cursor state: a full-opacity bar **without** the active glow,
    /// so the cursor reads distinctly from the active column.
    nav: Signal<bool>,
    /// Pointer is over the left grip gutter — the grip child's own hover, kept by the library.
    hovered: Signal<bool>,
}

#[heca_grid_ui_macros::props]
impl MarkerGroup {
    /// A new (empty) group. Add rows with `.child(...)`.
    pub fn new() -> Self {
        let marker = signal(true);
        let gutter = signal(Space::from(Spacing::S2));
        let active = signal(false);
        let nav = signal(false);
        // Over the gutter, the group's full height, out of the flow: the rows never meet it.
        // As wide as the gutter, whatever it is set to, and shown while the marker is.
        let grip = MarkerGrip::new(active, nav)
            .at_rect(
                crate::style::Length::ZERO,
                crate::style::Length::ZERO,
                crate::style::Length::Auto,
                crate::style::Length::FULL,
            )
            .width(move || crate::style::Length::from(gutter.get()))
            .visible(marker);
        let hovered = grip.base().pointer.hovered;
        Self {
            base: Base::new().child(crate::WidgetModel::new(grip)),
            marker,
            gutter,
            active,
            nav,
            hovered,
        }
        .direction(Direction::Column)
        // The rows stand right of the gutter.
        .reserve_gutter()
    }

    /// Set the active state (brightens the bar).
    ///
    /// No DOM attribute; ARIA `aria-current`.
    #[heca_grid_ui_macros::prop]
    pub fn current(mut self, active: impl crate::builders::IntoLive<bool>) -> Self {
        active.into_live().paint_in(self.active, &mut self.base);
        self
    }

    /// Show the column marker and its grip gutter. Hidden markers reserve no space
    /// and do not intercept pointer input intended for child rows.
    #[heca_grid_ui_macros::prop]
    pub fn marker(self, visible: bool) -> Self {
        self.marker.set(visible);
        self.reserve_gutter()
    }

    /// Space reserved for the group marker and grip — a step of the spacing scale.
    #[heca_grid_ui_macros::prop]
    pub fn gutter(self, space: Spacing) -> Self {
        self.gutter.set(space.into());
        self.reserve_gutter()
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
    pub fn nav_selected(mut self, on: impl crate::builders::IntoLive<bool>) -> Self {
        on.into_live().paint_in(self.nav, &mut self.base);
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

impl MarkerGroup {
    /// Keep the rows right of the gutter while the marker shows, and nothing back when it does not.
    fn reserve_gutter(self) -> Self {
        let marker = self.marker.get_untracked();
        let gutter = self.gutter.get_untracked();
        // syntax-ok: the gutter is the `Spacing` step the caller chose with `.gutter(..)`.
        self.padding_left(if marker {
            gutter
        } else {
            Space::from(Spacing::S0)
        })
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
        use heca_reactive::{SignalGet as _, SignalUpdate as _};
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
}

impl LayoutExt for MarkerGroup {}
impl Parent for MarkerGroup {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::{Component, Event};
    use crate::style::SpaceExt as _;
    use heca_core::layout::{Point, Size};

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
        assert_eq!(
            g.base.style.layout.padding_left,
            Some(g.gutter.get_untracked())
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
            let gap = f64::from(g.gutter.get_untracked().resolve(g.base.font));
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

    /// The bar the group paints: the one rect drawn at its left edge.
    fn bar(g: &MarkerGroup) -> heca_core::layout::Rectangle {
        let theme = crate::theme::Theme::default();
        let mut scene = crate::scene::Scene::new();
        crate::component::paint_widget(g, &mut crate::component::PaintCx::new(&mut scene, &theme));
        scene
            .iter()
            .find_map(|command| match command {
                crate::scene::DrawCommand::Rect(rect) => Some(rect.rect),
                _ => None,
            })
            .expect("the group paints its bar")
    }

    /// **The bar is laid out from the theme**: inset from the group's top and bottom by
    /// `bar_inset`, as wide as `bar_width`, and `bar_width_hover` while the gutter is hovered.
    #[test]
    fn the_bar_is_inset_and_widens_while_its_gutter_is_hovered() {
        let font = 20.0_f32;
        let mut g = laid_out(MarkerGroup::new(), 100.0, 40.0, font);
        let m = crate::layout::metrics();
        let inset = f64::from(m.marker_group.bar_inset.resolve(font));
        let rest = bar(&g);
        assert_eq!(rest.loc.y, inset, "inset from the top");
        assert_eq!(
            rest.size.h,
            g.base().bounds.size.h - 2.0 * inset,
            "and from the bottom"
        );
        assert_eq!(
            rest.size.w,
            f64::from(m.marker_group.bar_width.resolve(font))
        );
        move_to(&mut g, 2.0);
        assert!(
            crate::component::asks_for_layout(&g),
            "hovering the gutter asks for a layout: the bar's width changed"
        );
        crate::layout::LayoutEngine::new().compute(&mut g, Size::new(100.0, 40.0));
        assert_eq!(
            bar(&g).size.w,
            f64::from(m.marker_group.bar_width_hover.resolve(font)),
            "thicker while hovered"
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
