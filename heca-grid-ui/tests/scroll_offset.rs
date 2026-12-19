//! A scroll region's offset in the caller's signal — shared both ways, as a `value` is.

use heca_grid_ui::prelude::*;
use heca_grid_ui::{Length, Size};
use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};

/// **An offset written into the caller's signal scrolls the region on the next frame**, clamped to
/// what the content allows — and the signal says where it landed.
#[test]
fn writing_the_offset_scrolls_the_region_clamped_to_its_content() {
    let offset = signal(0.0_f32);
    let mut region = ScrollRegion::new()
        .scroll_offset(offset)
        .width(Length::Px(200.0))
        .height(Length::Px(100.0))
        .child(
            Flex::column()
                .key("tall")
                .height(Length::Px(600.0))
                .shrink(0.0),
        );
    let size = Size::new(200.0, 100.0);
    heca_grid_ui::testing::frame(&mut region, size);
    let top = heca_grid_ui::node_with_key(&region, "tall")
        .unwrap()
        .base()
        .bounds
        .loc
        .y;

    region.base().clear_needs_layout();
    offset.set(9999.0);
    assert!(
        region.base().needs_layout(),
        "a written offset asks for a layout"
    );
    heca_grid_ui::testing::frame(&mut region, size);
    let moved = heca_grid_ui::node_with_key(&region, "tall")
        .unwrap()
        .base()
        .bounds
        .loc
        .y;
    assert!(moved < top, "the content moved up: {moved} vs {top}");
    assert!(
        offset.get_untracked() < 9999.0,
        "clamped to the content: {}",
        offset.get_untracked()
    );
}

/// **The same across**: an offset written into the horizontal signal asks for a layout and scrolls
/// a region that scrolls sideways.
#[test]
fn writing_the_offset_across_scrolls_the_region_sideways() {
    let offset = signal(0.0_f32);
    let mut region = ScrollRegion::new()
        .scroll_offset_x(offset)
        .overflow_x(heca_grid_ui::Overflow::Scroll)
        .direction(heca_grid_ui::style::Direction::Row)
        .width(Length::Px(100.0))
        .height(Length::Px(40.0))
        .child(
            Flex::row()
                .key("wide")
                .width(Length::Px(300.0))
                .height(Length::Px(40.0))
                .shrink(0.0),
        );
    let size = Size::new(100.0, 40.0);
    heca_grid_ui::testing::frame(&mut region, size);
    let left = heca_grid_ui::node_with_key(&region, "wide")
        .unwrap()
        .base()
        .bounds
        .loc
        .x;
    region.base().clear_needs_layout();
    offset.set(50.0);
    assert!(
        region.base().needs_layout(),
        "a written offset asks for a layout"
    );
    heca_grid_ui::testing::frame(&mut region, size);
    let moved = heca_grid_ui::node_with_key(&region, "wide")
        .unwrap()
        .base()
        .bounds
        .loc
        .x;
    assert_eq!(moved, left - 50.0, "the content moved left by the offset");
}
