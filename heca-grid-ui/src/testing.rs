//! **Helpers for tests of code built on the library** — a frame walk run until it settles, and the
//! frames a tree asks the host for. Behind the `testing` feature, which only `[dev-dependencies]`
//! turn on, so none of it ships:
//!
//! ```ignore
//! let frames = testing::Frames::count();
//! testing::settle(|| root.tick(0.05));
//! assert_eq!(frames.served(), 0, "at rest it asks for nothing");
//! ```

/// **Every defect reported while `f` runs**, kept instead of stopping the test — see
/// [`heca_defect::defects`].
pub use heca_defect::defects;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// Frames a settling gesture may take before a test calls it stuck.
pub const SETTLE_FRAMES: usize = 1000;

/// **Step until nothing moves** — `step` is one frame and answers whether it is still moving.
/// Bounded by [`SETTLE_FRAMES`]: a defect that keeps it moving fails the test instead of hanging
/// it.
pub fn settle(mut step: impl FnMut() -> bool) {
    assert!(
        (0..SETTLE_FRAMES).any(|_| !step()),
        "still moving after {SETTLE_FRAMES} frames"
    );
}

/// **How long one frame lasts**, in seconds — a 60 Hz display's.
pub const FRAME_SECONDS: f32 = 1.0 / 60.0;

/// **One frame, as a window runs it**: the frame walk steps what moves and runs what a change set
/// off, then the layout at `viewport`. A test that only lays out skips what a running window always
/// does first — an edit typed into a field is acted on in the frame, not by the layout.
pub fn frame(root: &mut dyn crate::Component, viewport: crate::Size) {
    scene(root, viewport, &crate::Theme::default());
}

/// One complete headless window frame, borrowing an existing tree so it remains inspectable.
pub fn scene(
    root: &mut dyn crate::Component,
    viewport: crate::Size,
    theme: &crate::Theme,
) -> crate::Scene {
    use crate::runtime::WindowFrame as _;
    crate::runtime::WindowTree::new(root, theme.clone()).frame(viewport, FRAME_SECONDS)
}

/// **Counts the frames the tree asks the host for**, from the moment it is made — it is the host's
/// frame hook for this thread.
pub struct Frames(Arc<AtomicU32>);

impl Frames {
    /// Start counting.
    pub fn count() -> Self {
        let asked = Arc::new(AtomicU32::new(0));
        let counted = asked.clone();
        crate::install_frame_request(move || {
            counted.fetch_add(1, Ordering::Relaxed);
        });
        Self(asked)
    }

    /// Frames asked for since the last look, the request left pending — a second ask before the
    /// host serves it is not asked again.
    pub fn asked(&self) -> u32 {
        self.0.swap(0, Ordering::Relaxed)
    }

    /// Frames asked for since the last look, the request then served — as the host does after it
    /// draws, so the next change asks again.
    pub fn served(&self) -> u32 {
        crate::frame_served();
        self.asked()
    }
}

/// **The part of `holder` placed in the area `name`** — how a widget names the parts it composes
/// (a card's `"body"`, a field's `"text"`), read without depending on the order they were added in.
pub fn part<'a>(holder: &'a crate::Base, name: &str) -> Option<&'a crate::WidgetModel> {
    holder.child_area(name)
}
