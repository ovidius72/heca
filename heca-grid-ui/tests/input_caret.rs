mod common;

use common::{give_keyboard, type_text};
use heca_grid_ui::prelude::*;
use heca_grid_ui::{FrameWalk as _, Size, Theme};

/// **The caret blinks on the library's clock, and the host sleeps between blinks**: on for the
/// first half of the period, off for the second, on again at a keystroke — and no frame is asked
/// for in between, only a wake at the next flip.
#[test]
fn the_caret_blinks_on_the_clock_without_frames_in_between() {
    let theme = Theme::default();
    heca_grid_ui::clock::hold();
    let mut input = Input::new().default_value("hi");
    give_keyboard(&mut input);
    heca_grid_ui::testing::frame(&mut input, Size::new(200.0, 60.0));
    let caret_on = |input: &Input| {
        let caret = heca_grid_ui::area(input, "caret").expect("the caret");
        !common::rects(&common::paint(caret, &theme)).is_empty()
    };
    assert!(caret_on(&input), "on as the field takes the keyboard");
    assert!(
        !input.tick(heca_grid_ui::testing::FRAME_SECONDS),
        "a blinking caret asks for no continuous frames"
    );
    let wake = input.next_redraw().expect("a wake at the next flip");
    assert!(wake > 0.0 && wake <= 0.5, "within half the period: {wake}");

    heca_grid_ui::clock::advance(std::time::Duration::from_millis(600));
    input.tick(heca_grid_ui::testing::FRAME_SECONDS);
    assert!(!caret_on(&input), "off for the second half");

    type_text(&mut input, "!");
    input.tick(heca_grid_ui::testing::FRAME_SECONDS);
    assert!(caret_on(&input), "a keystroke shows it again at once");
    heca_grid_ui::clock::release();
}
