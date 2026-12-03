//! [`Surface`] — a styled box: the proper place for visual decoration
//! (background, border, glow, radius), as opposed to the layout-only
//! [`Flex`](super::Flex).
//!
//! A surface also arranges its own children (it has padding/gap/direction via
//! [`LayoutExt`]), so it is both a decorated panel and a container.
//!
//! [`elevation`](Surface::elevation) gives it the **panel look** every menu, dialog and palette
//! wears — the theme's surface fill, corner radius, edge (`overlay_border_style`) and drop shadow,
//! from the one place that paints them ([`paint_panel_chrome`]).

use crate::builders::{LayoutExt, Parent, StyleExt};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::style::Direction;
use crate::widgets::{PanelChrome, PanelElevation, paint_panel_chrome};

/// A decorated container.
pub struct Surface {
    base: Base,
    /// The panel look, when asked for — see [`elevation`](Self::elevation).
    elevation: Option<PanelElevation>,
    /// Drawn as an outline in the theme's border — see [`outlined`](Self::outlined).
    outlined: bool,
}

#[heca_grid_ui_macros::props]
impl Surface {
    /// A vertical surface (column).
    pub fn new() -> Self {
        let mut base = Base::container();
        base.style.layout.direction = Direction::Column;
        Self {
            base,
            elevation: None,
            outlined: false,
        }
    }

    /// **Look like a panel that sits above the page** — the same material as a menu, a dialog or
    /// the command palette: the theme's `surface` fill, its corner radius, the edge the user's
    /// `overlay_border_style` draws, and a drop shadow as deep as `elevation` says
    /// ([`Panel`](PanelElevation::Panel) for a panel, [`Hover`](PanelElevation::Hover) for
    /// something hovering just above its target). It follows a theme reload.
    ///
    /// A `.border(..)` set on the surface is the edge's colour when the style draws one, and a
    /// `.glow(..)` is kept; the fill, radius and shadow are the theme's.
    ///
    /// ```ignore
    /// Surface::column().elevation(PanelElevation::Panel).padding(Spacing::S2).child(field)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn elevation(mut self, elevation: PanelElevation) -> Self {
        self.elevation = Some(elevation);
        self.base.outline = Outline::of(Edge::Panel);
        self
    }

    /// **Draw it as an outline** — a frame round its content with nothing behind it: the theme's
    /// border colour and border width, and half its corner radius (a frame, not a pill), read when
    /// it is drawn, so a theme reload
    /// repaints it with no rebuild. Where `.border(Color, width)` is a colour and a number chosen
    /// at the call site, this follows the theme.
    ///
    /// Without a fill, it frames what is inside without hiding what is behind. A `.background(..)`
    /// set on the surface is still painted; so is a `.glow(..)`.
    ///
    /// ```ignore
    /// Surface::row().outlined(true).padding(Spacing::S1).child(dots)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn outlined(mut self, outlined: bool) -> Self {
        self.outlined = outlined;
        if self.elevation.is_none() {
            self.base.outline = match outlined {
                true => Outline::of(Edge::Theme),
                false => Outline::default(),
            };
        }
        self
    }

    /// A horizontal surface (row).
    pub fn row() -> Self {
        let mut s = Self::new();
        s.base.style.layout.direction = Direction::Row;
        s
    }

    /// A vertical surface (column). Alias for [`Surface::new`].
    pub fn column() -> Self {
        Self::new()
    }
}

impl Default for Surface {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for Surface {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn paint(&self, cx: &mut PaintCx) {
        match self.elevation {
            Some(elevation) => {
                let visual = &self.base.style.visual;
                let chrome = PanelChrome {
                    edge: visual.border.map(|border| border.color),
                    glow: visual.glow,
                    elevation,
                };
                paint_panel_chrome(cx, &self.base, self.base.bounds, chrome);
            }
            None if self.outlined => {
                let visual = &self.base.style.visual;
                paint_outline(
                    cx,
                    &self.base,
                    self.base.bounds,
                    cx.theme().colors.border,
                    visual.fill_in(cx.theme()).unwrap_or(Color::TRANSPARENT),
                    visual.glow,
                );
            }
            None => cx.paint_base(&self.base),
        }
    }
}

/// **Paint an outline** — a frame in `color` (a surface's is the theme's border), the theme's border
/// width and half its corner radius, round `rect`. The one painter for [`Surface::outlined`] and for any widget that draws its
/// own frame ([`DotStrip`](super::DotStrip)), so a frame looks the same in both.
pub(super) fn paint_outline(
    cx: &mut PaintCx,
    base: &Base,
    rect: heca_core::layout::Rectangle,
    color: Color,
    fill: Color,
    glow: Option<crate::scene::Glow>,
) {
    let radius = cx.theme().border_radius() * metrics().surface.outline_radius_share;
    let edge = cx.edge(base, Edge::Theme, color);
    cx.rect(rect, fill, edge, radius, glow);
}

impl LayoutExt for Surface {}
impl StyleExt for Surface {}
impl Parent for Surface {}
