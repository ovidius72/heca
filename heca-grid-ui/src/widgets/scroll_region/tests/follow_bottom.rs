use super::*;
use crate::style::Length;

#[test]
fn new_content_follows_only_while_the_reader_is_at_the_bottom() {
    let height = heca_reactive::signal(Length::Px(300.0));
    let mut region = sized(
        ScrollRegion::new()
            .follow_bottom(true)
            .child(growing(height)),
    );
    assert_eq!(region.scroll_offset.get_untracked(), 200.0);
    // Each check is the same layout that grew the content: the region reads the new bottom in
    // its own `on_layout`, never the one before.
    height.set(Length::Px(400.0));
    relayout(&mut region);
    assert_eq!(
        region.scroll_offset.get_untracked(),
        300.0,
        "at the bottom: follows"
    );
    region.scroll_to(50.0);
    height.set(Length::Px(500.0));
    relayout(&mut region);
    assert_eq!(
        region.scroll_offset.get_untracked(),
        50.0,
        "scrolled up: stays"
    );
    region.scroll_to(400.0);
    height.set(Length::Px(600.0));
    relayout(&mut region);
    assert_eq!(
        region.scroll_offset.get_untracked(),
        500.0,
        "back at the bottom: follows"
    );
}
