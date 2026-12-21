//! [`RailCell`] — a focusable **icon cell** for the collapsed chrome rail.
//!
//! Where [`DockFrame::rail`](super::DockFrame::rail) folds a whole *tool* dock to
//! a single icon, a **list** dock (workspaces / columns / panes) must keep one
//! cell **per item** when collapsed — you still need to see, focus, and pick each
//! pane. `RailCell` is that per-item cell: a themed square holding one
//! [`Icon`], with the same interactive chrome as [`Row`](super::Row)
//! (hover tint, active selection + same-hue border/glow, press flash, focus ring,
//! `on_activate` on click / Enter / Space).
//!
//! Items are **icons by default**. The move/swap/focus-select **pick letters**
//! that appear over a cell are not built in here — wrap the cell in the generic
//! [`KeyHint`](super::KeyHint) overlay so the *same* keycap mechanism is reused
//! across the rail, content-area panes, and command palettes.

use crate::builders::{LayoutExt, Parent, StyleExt, ToneExt};
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Align, Direction, Justify, Length};
use crate::widgets::Icon;
use heca_reactive::{Signal, SignalGet, signal};

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A focusable, selectable square icon cell.
///
/// Keep the selection in the caller and pass it to [`Self::current`].
/// The cell never lends out a writable handle to its internal state.
///
/// ```compile_fail,E0599
/// fn selection(cell: &heca_grid_ui::RailCell) {
///     let _ = cell.state();
/// }
/// ```
pub struct RailCell {
    base: Base,
    /// Active (current / selected) state — accent tint + border + glow.
    active: Signal<bool>,
}

#[heca_grid_ui_macros::props]
impl RailCell {
    /// A new cell wrapping `icon`, centered in a square. Make it
    /// clickable/keyboard-activatable with [`on_click`](crate::builders::EventExt::on_click).
    pub fn new(icon: Icon) -> Self {
        // Its name, taken while the icon is still typed — a rail cell IS its glyph. Same reason as
        // `IconButton::new`: without it the cell has no identity at all, and `Icon` must stay
        // silent so it does not shadow a `Label` beside it elsewhere.
        let name = icon.glyph_summary().map_or("", |glyph| glyph.name());
        let active = signal(false);
        let base = Base::new()
            .accessible_name(name)
            .control(true)
            .outline(Outline::of(Edge::Selection))
            .radius(heca_theme::RadiusToken::CONTROL)
            .dims_when_disabled(true)
            .child(crate::WidgetModel::new(icon));
        Self { base, active }
            // Center the single icon child both ways within the square cell.
            .direction(Direction::Row)
            .content_style(move |base, cx| {
                let resting =
                    !active.get_untracked() && !base.hovered() && !base.disabled.get_untracked();
                let halo = resting
                    .then(|| {
                        cx.rest_glow(
                            metrics().rail_cell.icon_halo_radius.resolve(base.font)
                                * metrics().rail_cell.icon_halo,
                        )
                    })
                    .flatten();
                crate::component::ContentStyle::new().glow(halo)
            })
            .align(Align::Center)
            .justify(Justify::Center)
            // A square of the theme's cell, read at the cell's own font at every layout.
            .width(Length::theme(crate::measure!(
                widgets.rail_cell.default_cell
            )))
            .height(Length::theme(crate::measure!(
                widgets.rail_cell.default_cell
            )))
    }

    /// Square cell extent in logical px (default 40).
    #[heca_grid_ui_macros::prop]
    pub fn cell_size(self, px: f32) -> Self {
        self.width(Length::Px(px)).height(Length::Px(px))
    }

    /// Set the active (selected/current) state.
    ///
    /// No DOM attribute; ARIA `aria-current`.
    #[heca_grid_ui_macros::prop]
    pub fn current(mut self, active: impl crate::builders::IntoLive<bool>) -> Self {
        active.into_live().paint_in(self.active, &mut self.base);
        self
    }
}

impl Component for RailCell {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// A fixed square along both axes.
    fn paint(&self, cx: &mut PaintCx) {
        let active = self.active.get_untracked();
        let (accent, glow_c, foreground) = {
            let t = cx.theme();
            (cx.accent(), t.colors.glow, t.colors.foreground)
        };
        let b = self.base.bounds;

        // Optional persistent background under the interactive overlay.
        cx.paint_base(&self.base);

        // Cell chrome — themed radius/border/glow, never literals. Rest = bare
        // icon; hover = faint accent wash; active = accent tint + crisp same-hue
        // border + glow (the "selected pane" cue, readable on dark).
        let cell_radius = self.base.corner(cx.theme());
        if active {
            cx.rect(
                b,
                accent.with_alpha(cx.theme().colors.interaction.row_active_fill),
                cx.edge(
                    &self.base,
                    Edge::Selection,
                    accent.with_alpha(cx.theme().colors.interaction.row_active_border),
                ),
                cell_radius,
                Some(Glow {
                    color: glow_c,
                    radius: (metrics()
                        .rail_cell
                        .active_glow_radius
                        .resolve(self.base.font)
                        * metrics().rail_cell.active_glow),
                    intensity: metrics().rail_cell.active_glow_intensity,
                }),
            );
        } else if self.base.hovered() {
            cx.rect(
                b,
                foreground.with_alpha(cx.theme().colors.interaction.row_hover_fill),
                None,
                cell_radius,
                None,
            );
        }
    }
}

impl StyleExt for RailCell {}
impl Parent for RailCell {}
