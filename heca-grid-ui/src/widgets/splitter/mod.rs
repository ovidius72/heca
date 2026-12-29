//! [`Splitter`] — **the edge between two neighbours that a drag moves.**
//!
//! A grab zone placed over the gap between two things, with an optional line and a resize
//! cursor, that tells whoever placed it how far the pointer has moved while it is held. The owner
//! knows what the two neighbours are and what moving the edge means ([`on_resize`](Splitter::on_resize)
//! hands it the distance and nothing else); the splitter knows nothing of columns, panes or
//! indices, so the line a plugin writes is the same one.
//!
//! Where it sits in the tree is where it is on screen: a widget laid over it covers it, so a
//! floating panel above an edge is not grabbed through, and the cursor over that panel is the
//! panel's.

use crate::component::edge::EdgeTarget;
use crate::component::{Base, Component};
use crate::event::{Event, Handled, PointerButton};
use crate::style::Space;
use crate::style::SpaceExt as _;
use crate::style::Spacing;
use crate::widgets::Orientation;
use heca_core::layout::Point;
use heca_reactive::SignalGet;

/// How far past its own box the grab zone reaches on each side unless [`grab`](Splitter::grab) says
/// otherwise — a spacing step, so a thin gap stays a reachable target and a theme can retune it.
const GRAB: Spacing = Spacing::S1;

/// What is told how far the edge moved, in logical px along the drag axis.
type Moved = dyn FnMut(f32);

/// A grab zone that resizes. See the module docs.
pub struct Splitter {
    base: Base,
    orientation: Orientation,
    /// Where the pointer was at the last move of the drag in flight, along the drag axis.
    last: Option<f64>,
    on_resize: Option<Box<Moved>>,
    /// Whether it draws a thin rule along the edge. Off by default: an edge laid over a gap that
    /// something else already draws needs no line of its own.
    line: bool,
}

#[heca_grid_ui_macros::props]
impl Splitter {
    fn with(orientation: Orientation) -> Self {
        Self {
            base: Base::new(),
            orientation,
            last: None,
            on_resize: None,
            line: false,
        }
        .orientation(orientation)
    }

    /// An edge that runs **up and down** — between two things side by side. It moves left and
    /// right.
    pub fn vertical() -> Self {
        Self::with(Orientation::Vertical)
    }

    /// An edge that runs **left and right** — between two things stacked. It moves up and down.
    pub fn horizontal() -> Self {
        Self::with(Orientation::Horizontal)
    }

    /// Which way the edge runs — the builder behind [`vertical`](Self::vertical) /
    /// [`horizontal`](Self::horizontal), so a described splitter can choose without two kinds.
    #[heca_grid_ui_macros::prop]
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self.base
            .edge_input(Some(EdgeTarget::Sides(orientation)), GRAB);
        self
    }

    /// Draw a thin rule along the edge, in the theme's border colour.
    #[heca_grid_ui_macros::prop]
    pub fn line(mut self, line: bool) -> Self {
        self.line = line;
        self
    }

    /// **Told how far it was dragged**, in logical px along the axis it moves, each time the
    /// pointer moves while it is held. What moving the edge means is the owner's.
    #[heca_grid_ui_macros::host_only(
        "takes a closure; a description says what a drag means with a `resize` intent"
    )]
    pub fn on_resize(mut self, f: impl FnMut(f32) + 'static) -> Self {
        self.on_resize = Some(Box::new(f));
        self
    }

    /// **How far the grab zone reaches past the box** on each side — a step of the theme's spacing
    /// (or pixels), retuned by a theme like every other space.
    #[heca_grid_ui_macros::host_only(
        "a spacing step or pixels, not a scalar a description carries"
    )]
    pub fn grab(mut self, reach: impl Into<Space>) -> Self {
        self.base.edge_reach(reach.into());
        self
    }

    fn along(&self, p: Point) -> f64 {
        match self.orientation {
            Orientation::Vertical => p.x,
            Orientation::Horizontal => p.y,
        }
    }
}

impl Component for Splitter {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// The same rule as a separator, centered on the axis that can be dragged.
    fn paint(&self, cx: &mut crate::component::PaintCx) {
        if !self.line || !self.base.visible.get_untracked() {
            return;
        }
        let thickness = crate::layout::metrics()
            .separator
            .thickness
            .resolve(self.base.font);
        let rule = self
            .orientation
            .middle()
            .rect(self.base.bounds, f64::from(thickness));
        let color = cx.theme().colors.border;
        cx.fill(rule, color);
    }

    /// A press takes the edge and consumes it, which captures the pointer: every move and the
    /// release come here wherever the pointer goes, so the drag cannot outlive the button.
    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        match ev {
            Event::PointerDown(p) if p.button == PointerButton::Left => {
                self.last = Some(self.along(p.pos));
                Handled::Yes
            }
            Event::PointerMove(p) => {
                let Some(last) = self.last else {
                    return Handled::No;
                };
                let now = self.along(p.pos);
                self.last = Some(now);
                let moved = (now - last) as f32;
                if moved != 0.0
                    && let Some(f) = self.on_resize.as_mut()
                {
                    f(moved);
                }
                Handled::Yes
            }
            Event::PointerUp(_) if self.last.take().is_some() => Handled::Yes,
            _ => Handled::No,
        }
    }
}

#[cfg(test)]
mod tests;
