//! A layout-engine rectangle, read in the coordinates of the parent that places it.

use heca_core::layout::{Point, Rectangle, Size};
use heca_grid_ui::{LayoutExt, Length};
use heca_reactive::{ReadSignal, SignalGet};

/// Read-only placement in one window. Getting a coordinate returns a reader, not its
/// current pixel value, so a `View` can hand it to `at_rect` inside `render()`.
#[derive(Clone, Copy, PartialEq)]
pub struct WorkspaceRect(ReadSignal<Rectangle>);

impl WorkspaceRect {
    pub(super) fn new(source: ReadSignal<Rectangle>) -> Self {
        Self(source)
    }

    /// Distance from the parent's left content edge.
    pub fn left(self) -> impl Fn() -> Length {
        move || self.0.get().loc.x.into()
    }
    /// Distance from the parent's top content edge.
    pub fn top(self) -> impl Fn() -> Length {
        move || self.0.get().loc.y.into()
    }
    /// Width assigned by the layout engine.
    pub fn width(self) -> impl Fn() -> Length {
        move || self.0.get().size.w.into()
    }
    /// Height assigned by the layout engine.
    pub fn height(self) -> impl Fn() -> Length {
        move || self.0.get().size.h.into()
    }

    pub(crate) fn place<W: LayoutExt>(self, widget: W) -> W {
        widget.at_rect(self.left(), self.top(), self.width(), self.height())
    }
}

pub(super) fn relative(rect: Rectangle, origin: Point) -> Rectangle {
    Rectangle::new(
        Point::new(rect.loc.x - origin.x, rect.loc.y - origin.y),
        rect.size,
    )
}

pub(super) fn box_of(x: f32, y: f32, w: f32, h: f32) -> Rectangle {
    Rectangle::new(
        Point::new(x.into(), y.into()),
        Size::new(w.into(), h.into()),
    )
}
