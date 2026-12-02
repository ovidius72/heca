//! **The keyboard moved** — one value that changes whenever any widget takes or lets go of the
//! keyboard, so a widget whose look depends on where the keyboard is (CSS `:focus-within`: a
//! region's ring) follows it like any other value instead of asking every frame.

use crate::reactive::{Signal, SignalUpdate, signal};

thread_local! {
    static MOVED: Signal<u64> = signal(0);
}

/// **Changes whenever the keyboard moves**, in this window's thread. Follow it
/// (`base.repaint_on(keyboard_moved())`) and ask [`contains_keyboard`](super::contains_keyboard)
/// when drawing.
pub fn keyboard_moved() -> Signal<u64> {
    MOVED.with(|moved| *moved)
}

/// Raised by the focus door, the only writer of a widget's `focused`.
pub(super) fn tell() {
    MOVED.with(|moved| moved.update(|n| *n = n.wrapping_add(1)));
}
