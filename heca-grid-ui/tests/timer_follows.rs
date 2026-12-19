//! **A timer follows what it reads** — a deadline said after the timer was made, or moved, is
//! worked out again, so the moment it names is not missed.

use heca_grid_ui::prelude::*;
use heca_grid_ui::{FrameWalk as _, LayoutEngine, Size};
use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};
use std::time::{Duration, Instant};

#[test]
fn a_deadline_said_after_the_timer_was_made_still_fires() {
    heca_grid_ui::clock::hold();
    let deadline = signal(None::<Instant>);
    let mut flex = Flex::row();
    let passed = flex.base_mut().timer(move || match deadline.get() {
        None => (false, None),
        Some(at) => {
            let now = heca_grid_ui::clock::now();
            match now >= at {
                true => (true, None),
                false => (false, Some(at - now)),
            }
        }
    });
    LayoutEngine::new().compute(&mut flex, Size::new(100.0, 20.0));
    flex.tick(0.0);
    assert!(!passed.get(), "no deadline, nothing passed");
    assert_eq!(flex.next_redraw(), None, "and no wake asked");

    deadline.set(Some(heca_grid_ui::clock::now() + Duration::from_secs(1)));
    flex.tick(0.0);
    assert!(!passed.get(), "not yet");
    let wake = flex
        .next_redraw()
        .expect("a wake at the deadline it now reads");
    assert!((wake - 1.0).abs() < 0.05, "woken at the deadline: {wake}");

    heca_grid_ui::clock::advance(Duration::from_secs(1));
    flex.tick(0.0);
    assert!(passed.get(), "the deadline it read later has passed");
}
