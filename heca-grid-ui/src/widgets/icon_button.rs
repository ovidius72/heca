//! [`IconButton`] — a compact, clickable **icon affordance** (toolbar / header
//! button). It is the icon-only cousin of [`Button`](super::Button): a single
//! [`Icon`] with the same interactive chrome — an animated hover
//! tint + border (+ optional glow), a press [`Flash`], a keyboard focus ring, and
//! `on_click` (mouse + Enter/Space). At rest it is just the icon (ghost); the
//! tinted background fades in on hover, so a row of them stays quiet until used.
//!
//! Hugging its icon by default, it sizes to the glyph + padding; pin a square with
//! [`size`](IconButton::size). The hover/press hue is theme-driven (the accent,
//! or an override via [`accent`](crate::builders::ToneExt::accent)), never baked in.

use crate::builders::LayoutExt;
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Align, Direction, Justify, Length};
use crate::widgets::Icon;
use heca_reactive::{Signal, SignalGet};

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A compact, clickable icon button.
pub struct IconButton {
    base: Base,
    /// The glyph's name — this control's accessible name. See [`IconButton::new`].
    name: &'static str,
    /// Hover/press hue (default: theme accent).
    /// Held-on visual: a persistent tone-tinted frame marking the button as a
    /// toggled-on status (e.g. a zoomed column / floating pane). Independent of hover.
    active: bool,
    show_glow: bool,
    /// The hover amount, 0.0 (rest) → 1.0 (hovered), moving to each new state.
    hover: crate::Animated<f32>,
}

#[heca_grid_ui_macros::props]
impl IconButton {
    /// A new icon button wrapping `icon`, centered.
    pub fn new(icon: Icon) -> Self {
        // **Its name, taken while the icon is still typed.** An icon-only control IS its glyph, so
        // this is what it is called — and without it `nav::identity_of` returns `None` and the
        // button has no identity at all: nothing about it can be remembered, not a hint letter, not
        // a cursor position. Only `Label`, `Badge`, `BadgeButton` and `Tag`
        // supplied a name before, so every pane-header action, close button and rail cell was in
        // that state. Read here rather than from the child, because `Icon` must stay silent: the
        // accessible-name walk takes the first child that answers, so an `Icon` naming itself would
        // shadow the `Label` beside it in a `Choice` and `Select` would report "warning" instead of
        // "HIGH".
        let name = icon.glyph_signal().get_untracked().name();
        let mut base = Base::new()
            .outline(Outline::of(Edge::Theme).or(Edge::Selection))
            .radius(heca_theme::RadiusToken::CONTROL)
            .dims_when_disabled(true)
            .child(crate::WidgetModel::new(icon));
        // Center the single icon child; pad it so the hover frame has breathing room.
        base.style.layout.direction = Direction::Row;
        base.style.layout.align = Align::Center;
        base.style.layout.justify = Justify::Center;
        base.style.layout.padding =
            crate::style::Space::theme(crate::measure!(widgets.icon_button.default_padding));
        // **An icon is not negotiable.** The layout makes every child willing to give way once its
        // row is out of room — without that, a long title shoves a caret or a drag handle clean
        // outside its frame — and the escape clause is that a widget which must keep its size says
        // so. An icon-only control has nothing to give: shrink it and there is no label to ellipse,
        // just a smaller and smaller glyph. Unset, a pane's header buttons fell to seven pixels in
        // a narrow pane while the title beside them ellipsed correctly. What happens when a row of
        // them genuinely will not fit is a [`ButtonGroup`](super::ButtonGroup)'s job, not a silent
        // squashing.
        base.style.layout.flex_shrink = Some(0.0);
        // An even pace toward the lit state (`:hover:enabled`), from wherever it is.
        let hover = base.animate_flag(
            base.hover_lit(),
            crate::Transition::new(crate::Timing::theme(|theme| {
                theme.widgets.icon_button.hover_duration
            }))
            .easing(crate::Easing::Linear),
        );
        // The theme's padding, read at the button's own size and font at every layout.
        Self {
            base,
            name,
            active: false,
            show_glow: true,
            hover,
        }
        .padding(crate::style::Space::Theme(crate::measure!(
            widgets.icon_button.default_padding
        )))
    }

    /// **Pin a square button** whose side is `side` — a step (`Size::S6`), a theme measure or an
    /// `em` length, the values every size builder takes — with the icon centred; otherwise it hugs
    /// the icon. Named `cell` (not `size`) so the shared [`LayoutExt::size`] size-variant builder
    /// stays available on `IconButton`.
    ///
    /// ```ignore
    /// IconButton::new("x").cell(Size::S6)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn cell(self, side: impl Into<Length>) -> Self {
        let side = side.into();
        // syntax-ok: the caller's own side (a step or a theme measure), passed through to both axes.
        self.width(side).height(side)
    }

    /// Override the hover/press hue (default: the hue a container published, else theme accent).
    ///
    /// The same property [`ToneExt::accent`](crate::builders::ToneExt::accent) sets on
    /// any widget — one field, so "my hue" and "the hue inside me" cannot drift apart.
    #[heca_grid_ui_macros::prop]
    pub fn accent(self, c: Color) -> Self {
        crate::builders::ToneExt::accent(self, c)
    }

    /// Enable or disable the hover glow (default: enabled).
    #[heca_grid_ui_macros::prop]
    pub fn glow(mut self, enabled: bool) -> Self {
        self.show_glow = enabled;
        self
    }

    /// Mark the button as **held on** (toggled). When `true` it paints a persistent
    /// tone-tinted fill + firm border (the held version of its hover frame, matching
    /// the [`Toggle`](super::Toggle) on-state) so it reads as an active *status*
    /// rather than a passive icon. Hover/press still layer on top.
    #[heca_grid_ui_macros::prop]
    pub fn current(mut self, on: bool) -> Self {
        self.active = on;
        self
    }

    /// The hover-state signal.
    pub fn hovered(&self) -> Signal<bool> {
        self.base.pointer.hovered
    }
}

impl Component for IconButton {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// **An icon-only control is its glyph, so that is its name.** See [`IconButton::new`] for why
    /// it is read there and not delegated to the `Icon` child.
    fn text_summary(&self) -> Option<String> {
        Some(self.name.to_string())
    }

    fn paint(&self, cx: &mut PaintCx) {
        let (glow_c, ia) = {
            let t = cx.theme();
            (t.colors.glow, t.colors.interaction)
        };
        // **Own tone → the tone a container published → the theme accent.** The last two steps are
        // `PaintCx::accent`, so this widget states only the part that is its own.
        let tone = cx.accent();
        let p = self.hover.get().clamp(0.0, 1.0);
        let b = self.base.bounds;
        let radius = self.base.corner(cx.theme());

        // Tone-tinted frame: a persistent wash when `active` (held-on status), the
        // hover frame fading in by `p`, whichever is stronger. Hover layers on top of
        // active so an engaged button still brightens under the cursor.
        let (active_fill, active_border) = if self.active {
            (
                ia.control_active_fill as f32,
                ia.control_active_border as f32,
            )
        } else {
            (0.0, 0.0)
        };
        let fill_a = (ia.control_hover_fill as f32 * p).max(active_fill);
        let border_a = (ia.control_hover_border as f32 * p).max(active_border);
        if fill_a > 0.0 || border_a > 0.0 {
            // Glow holds steady while active, otherwise tracks the hover amount.
            let glow_amt = if self.active { 1.0 } else { p };
            let g = (self.show_glow).then_some(Glow {
                color: glow_c,
                radius: (metrics().icon_button.glow_radius.resolve(self.base.font)
                    * metrics().icon_button.glow),
                intensity: metrics().icon_button.glow_intensity * glow_amt,
            });
            // The frame: when `active` (a held-on *status*, a selection cue) its selection edge,
            // which stays visible even with decorative borders off; a transient hover frame is
            // its border and vanishes at a border width of 0. The tone-tinted fill stays either
            // way.
            let edge = if self.active {
                Edge::Selection
            } else {
                Edge::Theme
            };
            let frame_border = cx.edge(&self.base, edge, tone.with_alpha(border_a as u8));
            cx.rect(b, tone.with_alpha(fill_a as u8), frame_border, radius, g);
        }
    }

    fn is_control(&self) -> bool {
        true
    }
}

impl LayoutExt for IconButton {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FrameWalk as _;
    use heca_reactive::SignalUpdate as _;

    /// How far two hover amounts may differ and still be the same frame's.
    const SAME: f32 = 1e-3;

    /// **The hover lights at an even pace and fades back from wherever it got to.**
    #[test]
    fn the_hover_lights_and_fades_from_where_it_is() {
        let full = {
            let metrics = metrics();
            metrics.seconds(metrics.icon_button.hover_duration)
        };
        let mut button = IconButton::new(Icon::new(crate::widgets::Glyph::Search));
        crate::layout::LayoutEngine::new()
            .compute(&mut button, heca_core::layout::Size::new(100.0, 100.0));
        button.tick(0.0);
        button.base().pointer.hovered.set(true);
        assert!(button.tick(full / 4.0));
        assert!(
            (button.hover.get() - 0.25).abs() < SAME,
            "even pace: {}",
            button.hover.get()
        );
        button.base().pointer.hovered.set(false);
        button.tick(full / 4.0 + SAME);
        assert!(
            button.hover.get().abs() < SAME,
            "at rest after the way it undid"
        );
    }

    /// **A disabled icon button does not light**, hovered or not — as a disabled button does not.
    #[test]
    fn a_disabled_icon_button_does_not_light() {
        let mut button = IconButton::new(Icon::new(crate::widgets::Glyph::Search));
        crate::layout::LayoutEngine::new()
            .compute(&mut button, heca_core::layout::Size::new(100.0, 100.0));
        button.tick(0.0);
        button.base().disabled.set(true);
        button.base().pointer.hovered.set(true);
        assert!(!button.tick(1.0), "nothing moves");
        assert!(button.hover.get().abs() < SAME);
    }
}
