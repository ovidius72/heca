//! **What is drawn on top is what the pointer reaches** — one stacking order for paint and input.

use crate::builders::{LayoutExt, Parent, StyleExt};
use crate::color::Color;
use crate::component::{PaintCx, paint_widget};
use crate::scene::{DrawCommand, Scene};
use crate::theme::Theme;
use crate::widgets::{Flex, Surface};
use crate::{LayoutEngine, Point, Size, hit_test};

/// The colour of the placed child, and of the in-flow sibling under it.
const PLACED: Color = Color::rgb(200, 10, 10);
const IN_FLOW: Color = Color::rgb(10, 10, 200);

/// A box holding, **in this order**, a child placed over the whole box and then an in-flow sibling
/// filling the same box — CSS stacks the placed one on top, whatever the order it was declared in.
fn placed_first() -> Flex {
    Flex::column()
        .width(100.0)
        .height(100.0)
        .child(Surface::new().background(PLACED).fill_parent())
        .child(
            Surface::new()
                .background(IN_FLOW)
                .width(100.0)
                .height(100.0),
        )
}

fn fills(root: &Flex) -> Vec<Color> {
    let theme = Theme::default();
    let mut scene = Scene::new();
    paint_widget(root, &mut PaintCx::new(&mut scene, &theme));
    scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Rect(r) if r.fill == PLACED || r.fill == IN_FLOW => Some(r.fill),
            _ => None,
        })
        .collect()
}

#[test]
fn a_placed_child_declared_first_is_drawn_on_top() {
    let mut root = placed_first();
    LayoutEngine::new().compute(&mut root, Size::new(400.0, 400.0));
    assert_eq!(
        fills(&root),
        vec![IN_FLOW, PLACED],
        "the placed child is drawn last"
    );
}

#[test]
fn a_placed_child_declared_first_is_what_the_pointer_reaches() {
    let mut root = placed_first();
    LayoutEngine::new().compute(&mut root, Size::new(400.0, 400.0));
    let path = hit_test(&root, Point::new(50.0, 50.0)).expect("something is under the pointer");
    assert_eq!(
        path.first().copied(),
        Some(0),
        "the click reaches the placed child, drawn on top: {path:?}"
    );
}
