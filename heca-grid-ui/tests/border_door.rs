//! A widget's frame is built in one place: the border its style asks for is drawn inside its box.

mod common;

use heca_grid_ui::builders::StyleExt as _;
use heca_grid_ui::prelude::*;
use heca_grid_ui::scene::BorderPlacement;
use heca_grid_ui::{DrawCommand, LayoutEngine, Size, Theme};

/// **The border a style asks for is drawn inside the box, at its width** — the style says the
/// colour and width; the paint's door says where, so no widget places it by hand.
#[test]
fn a_style_border_is_drawn_inside_the_box_at_its_width() {
    let theme = Theme::default();
    let mut root = Flex::column().child(
        Row::new()
            .background(theme.colors.surface)
            .border(theme.colors.accent, 3.0)
            .child(Label::new("framed")),
    );
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let scene = common::paint_via_child(&root, &theme);
    let line = scene
        .iter()
        .find_map(|cmd| match cmd {
            DrawCommand::Rect(r) => r.border,
            _ => None,
        })
        .expect("the framed box draws its border");
    assert_eq!(
        (line.color, line.width, line.placement),
        (theme.colors.accent, 3.0, BorderPlacement::Inside)
    );
}
