//! The component model's own tests.

use super::*;

#[test]
fn mark_needs_paint_sets_the_flag_and_requests_a_frame() {
    let frames = crate::testing::Frames::count();

    let base = Base::new();
    assert!(base.needs_paint(), "a fresh widget needs its first paint");
    base.clear_needs_paint();
    assert!(!base.needs_paint(), "clearing drops the flag");

    base.mark_needs_paint();
    assert!(base.needs_paint(), "marking re-sets the repaint flag");
    assert_eq!(
        frames.asked(),
        1,
        "marking asks the host for exactly one frame"
    );
}
