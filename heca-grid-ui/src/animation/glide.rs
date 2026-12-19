//! [`Glide`] — how a value follows a target that keeps moving: it settles toward wherever the
//! target is now, never along a path planned for a target that has moved on.

use heca_theme::Timing;

/// **Below this distance a glide has arrived** — half a device pixel. An exponential settle never
/// truly reaches its target, so without a floor it would ask for frames for ever on a remainder
/// nobody can see; below this it lands exactly and stops. A device fact, not a style: a value that
/// is not in pixels says its own with [`Glide::arrive_within`].
pub const ARRIVED_WITHIN: f64 = 0.5;

/// **A value settling toward its source** — the motion of a view that follows a cursor or a
/// streaming log, handed to [`Base::glide`](crate::component::Base::glide). Unlike a
/// [`Transition`](crate::animation::Transition), which runs a fixed time along a path from where it
/// is, a glide has no path: each frame it covers the same share of what is left to wherever the
/// target is *now*. A target that moves every few milliseconds is followed without a stop at each
/// move, and the value keeps up instead of restarting.
///
/// Its time is the **time constant**: after it, about two thirds of what was left is covered. A
/// step of the theme's motion scale, a time with its unit or a theme field, read at each frame;
/// no time at all is a cut — the value is the target.
///
/// ```ignore
/// let shift = base.glide(target, Glide::new(Speed::Fast));
/// shift.snap(); // a wheel notch: there now, no glide
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Glide {
    pub(crate) timing: Timing,
    pub(crate) arrive_within: f64,
}

impl Glide {
    /// Settling with the time constant `timing`, arriving within [`ARRIVED_WITHIN`].
    pub fn new(timing: impl Into<Timing>) -> Self {
        Self {
            timing: timing.into(),
            arrive_within: ARRIVED_WITHIN,
        }
    }

    /// **Arrived once this close**, in the value's own units — for a value that is not in pixels,
    /// such as an amount between `0` and `1`.
    pub fn arrive_within(mut self, distance: f64) -> Self {
        self.arrive_within = distance.max(f64::EPSILON);
        self
    }
}
