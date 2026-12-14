//! [`Interpolate`] — what a value needs to move: a point between two of them.

use heca_core::layout::{Point, Rectangle, Size};

/// **A value that can be part-way between two others** — what [`Base::animate`] and
/// [`Base::cycle`] move. `t` runs `0.0` (all `self`) to `1.0` (all `to`), already eased.
///
/// Implemented for the values a widget draws with: numbers, a colour, a point, a size and a box.
/// A third party's own value implements it the same way and moves through the same door:
///
/// ```ignore
/// #[derive(Clone, PartialEq)]
/// struct Angle(f32);
/// impl Interpolate for Angle {
///     fn interpolate(&self, to: &Self, t: f32) -> Self {
///         Angle(self.0.interpolate(&to.0, t))
///     }
/// }
/// ```
///
/// [`Base::animate`]: crate::component::Base::animate
/// [`Base::cycle`]: crate::component::Base::cycle
pub trait Interpolate: Clone + PartialEq + 'static {
    /// The value `t` of the way from `self` to `to`.
    fn interpolate(&self, to: &Self, t: f32) -> Self;
}

/// **A pair moves as each of its two moves** — an underline's place and width.
impl<A: Interpolate, B: Interpolate> Interpolate for (A, B) {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        (self.0.interpolate(&to.0, t), self.1.interpolate(&to.1, t))
    }
}

/// **A value that may be absent**: between two present values it moves; to or from an absent one
/// it jumps, as a CSS transition from `auto` does — an underline placed for the first time appears
/// where it belongs instead of sliding in from nowhere.
impl<T: Interpolate> Interpolate for Option<T> {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        match (self, to) {
            (Some(from), Some(to)) => Some(from.interpolate(to, t)),
            _ => to.clone(),
        }
    }
}

impl Interpolate for f32 {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        self + (to - self) * t
    }
}

impl Interpolate for f64 {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        self + (to - self) * f64::from(t)
    }
}

impl Interpolate for crate::Color {
    /// Through the library's one colour mixer ([`Color::lerp`](crate::Color::lerp)): the
    /// gamma-encoded sRGB channels and the alpha, each mixed on its own — what CSS does for a
    /// colour transition by default.
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        self.lerp(*to, t)
    }
}

impl Interpolate for Point {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        Point {
            x: self.x.interpolate(&to.x, t),
            y: self.y.interpolate(&to.y, t),
        }
    }
}

impl Interpolate for Size {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        Size {
            w: self.w.interpolate(&to.w, t),
            h: self.h.interpolate(&to.h, t),
        }
    }
}

impl Interpolate for Rectangle {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        Rectangle {
            loc: self.loc.interpolate(&to.loc, t),
            size: self.size.interpolate(&to.size, t),
        }
    }
}

/// **How far apart two values are** — what a [glide](crate::animation::Glide) measures to know it
/// has arrived. In the value's own units; for a value with parts, the largest gap of any part, so
/// it has arrived only once every part has.
pub trait Distance: Interpolate {
    /// How far `self` is from `to`, never negative.
    fn distance(&self, to: &Self) -> f64;
}

impl Distance for f32 {
    fn distance(&self, to: &Self) -> f64 {
        f64::from((to - self).abs())
    }
}

impl Distance for f64 {
    fn distance(&self, to: &Self) -> f64 {
        (to - self).abs()
    }
}

impl Distance for Point {
    fn distance(&self, to: &Self) -> f64 {
        self.x.distance(&to.x).max(self.y.distance(&to.y))
    }
}

impl Distance for Size {
    fn distance(&self, to: &Self) -> f64 {
        self.w.distance(&to.w).max(self.h.distance(&to.h))
    }
}

impl Distance for Rectangle {
    fn distance(&self, to: &Self) -> f64 {
        self.loc.distance(&to.loc).max(self.size.distance(&to.size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A colour moves through the library's one mixer** — the same value `Color::lerp` gives.
    #[test]
    fn a_colour_moves_through_the_one_mixer() {
        let (from, to) = (
            crate::Color::new(0, 0, 0, 255),
            crate::Color::new(200, 100, 50, 0),
        );
        for t in [0.0, 0.25, 0.5, 1.0] {
            assert_eq!(from.interpolate(&to, t), from.lerp(to, t), "at {t}");
        }
    }

    /// **A box moves its corner and its size together.**
    #[test]
    fn a_box_moves_corner_and_size() {
        let from = Rectangle {
            loc: Point { x: 0.0, y: 10.0 },
            size: Size { w: 100.0, h: 20.0 },
        };
        let to = Rectangle {
            loc: Point { x: 50.0, y: 30.0 },
            size: Size { w: 200.0, h: 40.0 },
        };
        let half = from.interpolate(&to, 0.5);
        assert_eq!(half.loc, Point { x: 25.0, y: 20.0 });
        assert_eq!(half.size, Size { w: 150.0, h: 30.0 });
    }
}
