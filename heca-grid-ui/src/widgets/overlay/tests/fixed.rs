//! **A layer is placed on the window wherever it is written** (CSS `position: fixed`, the DOM's
//! top layer): written deep inside a padded, scrolled page, an overlay still covers the window,
//! takes no room from what holds it, and stays put while the page scrolls.

use super::*;
use crate::style::Space;
use crate::widgets::ScrollRegion;

const WINDOW: Size = Size::new(800.0, 600.0);

/// The first box in the tree that is placed on the window — found by what it is, not by where.
fn the_layer(c: &dyn Component) -> Option<Rectangle> {
    if c.base().style.layout.fixed {
        return Some(c.base().bounds);
    }
    c.base()
        .children
        .iter()
        .find_map(|child| the_layer(child.as_ref()))
}

/// A page that is padded, holds a tall block and, after it, an open overlay.
fn page() -> ScrollRegion {
    ScrollRegion::new().height(Length::FULL).child(
        Flex::column()
            .padding(Space::Px(40.0))
            .child(
                Flex::column()
                    .height(Length::Px(1000.0))
                    .child(Label::new("Above")),
            )
            .child(
                Overlay::new()
                    .panel(Label::new("Palette"))
                    .default_open(true),
            ),
    )
}

#[test]
fn an_overlay_written_inside_a_page_covers_the_window() {
    let mut root = page();
    crate::LayoutEngine::new().compute(&mut root, WINDOW);
    assert_eq!(
        the_layer(&root),
        Some(Rectangle::new(Point::new(0.0, 0.0), WINDOW))
    );
}

#[test]
fn an_overlay_takes_no_room_from_what_holds_it() {
    let content = |with_layer: bool| {
        let mut root = ScrollRegion::new().child(
            Flex::column()
                .padding(Space::Px(40.0))
                .child(Label::new("Above"))
                .child((with_layer).then(|| {
                    Overlay::new()
                        .panel(Label::new("Palette"))
                        .default_open(true)
                })),
        );
        crate::LayoutEngine::new().compute(&mut root, WINDOW);
        root.base().content_size()
    };
    assert_eq!(content(true), content(false));
}

#[test]
fn an_overlay_stays_put_while_the_page_scrolls() {
    let mut root = page();
    let mut engine = crate::LayoutEngine::new();
    engine.compute(&mut root, WINDOW);
    assert_eq!(
        root.scroll_to(300.0),
        300.0,
        "the page must scroll for this to test anything"
    );
    assert_eq!(
        the_layer(&root),
        Some(Rectangle::new(Point::new(0.0, 0.0), WINDOW))
    );
}

/// A component whose `render()` is a layer — a dialog or a palette written as a component.
#[crate::view]
#[derive(PartialEq)]
struct Layer {
    open: heca_reactive::Signal<bool>,
}

impl crate::component::View for Layer {
    fn render(&self) -> impl Component + 'static {
        Overlay::new().panel(Label::new("Palette")).open(self.open)
    }
}

#[test]
fn a_component_that_is_a_layer_takes_no_room_either() {
    let content = |with_layer: bool| {
        // The layer is one of the region's own children, as a page's dialog is: what the region
        // scrolls is what its children reach, and a layer reaches nothing.
        let mut root = ScrollRegion::new()
            .both()
            .child(Label::new("Above"))
            .child(with_layer.then(|| Layer::new(heca_reactive::signal(false))));
        crate::LayoutEngine::new().compute(&mut root, WINDOW);
        root.base().content_size()
    };
    assert_eq!(content(true), content(false));
}

/// What the pointer lands on at `pos`, by what it says.
fn pressed(root: &dyn Component, pos: Point) -> Option<String> {
    fn at(c: &dyn Component, path: &[usize]) -> Option<String> {
        match path.split_first() {
            None => c.text_summary(),
            Some((i, rest)) => at(c.base().children[*i].as_ref(), rest),
        }
    }
    at(root, &crate::pointer::hit_test(root, pos)?)
}

#[test]
fn a_closed_layer_written_in_a_page_lets_presses_through() {
    let mut root = Flex::column()
        .child(crate::widgets::Button::from("Save").area("save"))
        .child(crate::widgets::Dialog::new("Delete?"));
    crate::LayoutEngine::new().compute(&mut root, WINDOW);
    let save = crate::component::area(&root, "save")
        .expect("the button")
        .base()
        .bounds;
    let centre = Point::new(
        save.loc.x + save.size.w / 2.0,
        save.loc.y + save.size.h / 2.0,
    );
    assert_eq!(pressed(&root, centre).as_deref(), Some("Save"));
}
