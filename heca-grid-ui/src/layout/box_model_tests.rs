//! **The CSS box model, `box-sizing: border-box`** — a widget's own border is drawn inside its box
//! and takes layout space; a focus ring or a selection edge is an outline, drawn outside the box,
//! taking none.

use crate::builders::{LayoutExt, Parent, PlaceExt};
use crate::component::{Base, Component, Edge, Outline};
use crate::scene::BorderPlacement;
use crate::style::Length;
use crate::widgets::{Flex, Pane};
use crate::{LayoutEngine, Size};

/// A widget that only declares what it draws round its box, and holds what it is given.
struct Framed {
    base: Base,
}

impl Framed {
    fn new(outline: Outline) -> Self {
        Self {
            base: Base::new().outline(outline),
        }
    }
}

impl Component for Framed {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl LayoutExt for Framed {}
impl Parent for Framed {}

/// Where the child that fills `framed` lands, with `framed` 100 × 60.
fn filled(framed: Framed) -> crate::Rectangle {
    let mut root = Flex::row().child(
        framed.width(100.0).height(60.0).child(
            Flex::column()
                .width(Length::FULL)
                .height(Length::FULL)
                .area("inside"),
        ),
    );
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    crate::area(&root, "inside")
        .expect("laid out")
        .base()
        .bounds
}

/// **A border takes layout space** — what the widget holds is laid out inside it, and the widget
/// keeps the size it was given.
#[test]
fn a_border_takes_layout_space() {
    let inside = filled(Framed::new(Outline::of(Edge::Px(3.0))));
    assert_eq!(
        (inside.loc.x, inside.loc.y),
        (3.0, 3.0),
        "inside the border"
    );
    assert_eq!(
        (inside.size.w, inside.size.h),
        (94.0, 54.0),
        "the box less the border"
    );
}

/// **An outline takes no layout space** — a selection edge or a ring is drawn outside the box.
#[test]
fn an_outline_takes_no_layout_space() {
    fn ring(_: &heca_theme::Theme, _: f32) -> f32 {
        3.0
    }
    let inside = filled(Framed::new(
        Outline::of(Edge::Selection).or(Edge::Measured(ring)),
    ));
    assert_eq!((inside.loc.x, inside.loc.y), (0.0, 0.0));
    assert_eq!((inside.size.w, inside.size.h), (100.0, 60.0));
}

/// **A pane's frame is its border** — what it holds starts inside the frame.
#[test]
fn a_panes_frame_is_its_border() {
    let mut root = Flex::row().child(
        Pane::new()
            .border_width(4.0)
            .width(100.0)
            .height(60.0)
            .child(
                Flex::column()
                    .width(Length::FULL)
                    .height(Length::FULL)
                    .area("inside"),
            ),
    );
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let inside = crate::area(&root, "inside")
        .expect("laid out")
        .base()
        .bounds;
    assert_eq!((inside.loc.x, inside.size.w), (4.0, 92.0));
}

/// **The paint draws a border inside the box and an outline outside it** — the one way a widget
/// builds the line round its box says which by the edge.
#[test]
fn a_border_is_drawn_inside_and_an_outline_outside() {
    let theme = crate::theme::Theme::default();
    let mut scene = crate::scene::Scene::new();
    let cx = crate::component::PaintCx::new(&mut scene, &theme);
    let base = Base::new().outline(Outline::of(Edge::Theme).or(Edge::Selection));
    let colour = crate::Color::rgb(1, 2, 3);
    let placement = |edge| cx.edge(&base, edge, colour).map(|b| b.placement);
    assert_eq!(placement(Edge::Theme), Some(BorderPlacement::Inside));
    assert_eq!(placement(Edge::Selection), Some(BorderPlacement::Outside));
}

/// **Content goes inside the border and the padding** — the CSS content box.
#[test]
fn the_content_box_is_inside_the_border_and_the_padding() {
    let mut root = Flex::row().child(
        Framed::new(Outline::of(Edge::Px(3.0)))
            .width(100.0)
            .height(60.0)
            .padding(5.0)
            .area("framed"),
    );
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let content = crate::area(&root, "framed")
        .expect("laid out")
        .base()
        .content_rect();
    assert_eq!((content.loc.x, content.loc.y), (8.0, 8.0));
    assert_eq!((content.size.w, content.size.h), (84.0, 44.0));
}
