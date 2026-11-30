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
use crate::component::{Base, Component, PaintCx, paint_child};
use crate::reactive::SignalGet;
use crate::scene::Border;
use crate::style::Direction;
use crate::widgets::{PanelChrome, PanelElevation, paint_panel_chrome};

/// How much of the theme's corner radius an outline keeps — this widget's own measure: a frame
/// round a few small marks reads as a rectangle, where the chips' full radius would make it a pill.
const OUTLINE_RADIUS_SHARE: f32 = 0.5;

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
    /// Surface::column().elevation(PanelElevation::Panel).padding(Spacing::Sm).child(field)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn elevation(mut self, elevation: PanelElevation) -> Self {
        self.elevation = Some(elevation);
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
    /// Surface::row().outlined(true).padding(Spacing::Xs).child(dots)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn outlined(mut self, outlined: bool) -> Self {
        self.outlined = outlined;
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
        if !self.base.visible.get_untracked() {
            return;
        }
        match self.elevation {
            Some(elevation) => {
                let visual = &self.base.style.visual;
                let chrome = PanelChrome {
                    border: visual.border,
                    glow: visual.glow,
                    elevation,
                };
                paint_panel_chrome(cx, self.base.bounds, chrome);
            }
            None if self.outlined => {
                let visual = &self.base.style.visual;
                paint_outline(
                    cx,
                    self.base.bounds,
                    cx.theme().colors.border,
                    visual.fill_in(cx.theme()).unwrap_or(Color::TRANSPARENT),
                    visual.glow,
                );
            }
            None => cx.paint_base(&self.base),
        }
        for child in &self.base.children {
            paint_child(child.as_ref(), cx);
        }
    }
}

/// **Paint an outline** — a frame in `color` (a surface's is the theme's border), the theme's border
/// width and half its corner radius, round `rect`. The one painter for [`Surface::outlined`] and for any widget that draws its
/// own frame ([`DotStrip`](super::DotStrip)), so a frame looks the same in both.
pub(super) fn paint_outline(
    cx: &mut PaintCx,
    rect: heca_core::layout::Rectangle,
    color: Color,
    fill: Color,
    glow: Option<crate::scene::Glow>,
) {
    let theme = &cx.theme().colors;
    let (width, radius) = (
        theme.border_width,
        theme.border_radius * OUTLINE_RADIUS_SHARE,
    );
    cx.rect(rect, fill, Some(Border { color, width }), radius, glow);
}

impl LayoutExt for Surface {}
impl StyleExt for Surface {}
impl Parent for Surface {}
