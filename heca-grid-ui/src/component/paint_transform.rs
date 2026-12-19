use super::{Point, Rectangle, Size};
use crate::animation::AnimationFrame;

/// Uniform scale and translation, mapping layout coordinates into the scene.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct PaintTransform {
    pub scale: f32,
    shift: Point,
}

impl PaintTransform {
    pub const IDENTITY: Self = Self {
        scale: 1.0,
        shift: Point { x: 0.0, y: 0.0 },
    };

    pub fn nested(self, frame: AnimationFrame, origin: Point) -> Self {
        let k = frame.scale.max(0.0);
        let parent = f64::from(self.scale);
        let displacement = |pivot: f64, offset: f64| {
            parent * ((1.0 - f64::from(k)) * pivot + f64::from(k) * offset)
        };
        Self {
            scale: self.scale * k,
            shift: Point::new(
                self.shift.x + displacement(origin.x, frame.offset.0),
                self.shift.y + displacement(origin.y, frame.offset.1),
            ),
        }
    }

    pub fn rect(self, r: Rectangle) -> Rectangle {
        if self == Self::IDENTITY {
            return r;
        }
        let k = f64::from(self.scale);
        Rectangle::new(
            Point::new(self.shift.x + r.loc.x * k, self.shift.y + r.loc.y * k),
            Size::new(r.size.w * k, r.size.h * k),
        )
    }

    /// Undo this node's paint transform before descending into its layout boxes.
    pub(crate) fn local_point(node: &dyn super::Component, point: Point) -> Option<Point> {
        let frame = node.base().presence.frame();
        if frame.is_identity() {
            return Some(point);
        }
        let transform = Self::IDENTITY.nested(frame, node.animation_origin());
        let k = f64::from(transform.scale);
        (k > 0.).then(|| {
            Point::new(
                (point.x - transform.shift.x) / k,
                (point.y - transform.shift.y) / k,
            )
        })
    }

    pub fn local_rect(self, r: Rectangle) -> Rectangle {
        let k = f64::from(self.scale);
        if k == 0.0 {
            return Rectangle::from_size(Size::new(0.0, 0.0));
        }
        Rectangle::new(
            Point::new((r.loc.x - self.shift.x) / k, (r.loc.y - self.shift.y) / k),
            Size::new(r.size.w / k, r.size.h / k),
        )
    }
}
