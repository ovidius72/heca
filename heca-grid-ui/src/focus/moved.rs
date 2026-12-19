//! **The keyboard moved** — one value that changes whenever any widget takes or lets go of the
//! keyboard, so a widget whose look depends on where the keyboard is (CSS `:focus-within`: a
//! region's ring) follows it like any other value instead of asking every frame.

use heca_reactive::{Scope, Signal, SignalUpdate, signal, with_scope};

thread_local! {
    // The first reader may be a short-lived render; subsequent trees use the same thread clock.
    static MOVED: Signal<u64> = with_scope(Scope::new(), || signal(0));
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

#[cfg(test)]
mod tests {
    use super::*;
    use heca_reactive::SignalGet;

    #[test]
    fn the_keyboard_clock_outlives_the_first_view_that_reads_it() {
        std::thread::spawn(|| {
            let first = Scope::new();
            let clock = with_scope(first, keyboard_moved);
            first.dispose();
            tell();
            assert_eq!(clock.try_get(), Some(1));
        })
        .join()
        .unwrap();
    }
}
