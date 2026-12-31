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
    fn render(&self) -> impl Component {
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

#[test]
fn a_letter_reaches_the_fixed_panel_outside_the_scroll_clip() {
    use crate::runtime::{WindowFrame, WindowTree};
    use crate::{Button, EventExt, KeyHintGroup};
    use heca_reactive::{SignalGet, SignalUpdate, signal};
    let picked = signal(false);
    let open = signal(false);
    let layer_open = signal(false);
    let layer = Overlay::new()
        .overflow_x(crate::Overflow::Clip)
        .open(layer_open)
        .panel(
            ScrollRegion::new()
                .height(Length::Px(70.))
                .width(Length::Px(180.))
                .child(Button::from("Run").on_click(move |_| picked.set(true)))
                .child(Flex::column().height(Length::Px(200.)).shrink(0.))
                .child(Button::from("Below the fold")),
        );
    let root = KeyHintGroup::new()
        .child(
            Flex::column().child(
                ScrollRegion::new()
                    .width(Length::FULL)
                    .height(Length::Px(50.))
                    .child(Label::new("page"))
                    .child(layer),
            ),
        )
        .open(open)
        .letters(['x']);
    let mut window = WindowTree::new(root, crate::Theme::default());
    window.frame(WINDOW, 0.0);
    layer_open.set(true);
    window.frame(WINDOW, 0.0);
    open.set(true);
    let scene = window.frame(WINDOW, 0.0);
    let targets = crate::hint::collect_hints_scoped(window.tree(), None);
    let [(path, bounds)] = targets.as_slice() else {
        panic!("{targets:?}")
    };
    assert!(bounds.loc.y > 50.);
    assert!(
        scene
            .iter()
            .any(|cmd| matches!(cmd, DrawCommand::Text(t) if t.text == "x" && t.rect.loc.y > 50.)),
        "the keycap must be painted beside its button"
    );
    assert_eq!(
        crate::node_at(window.tree(), path)
            .unwrap()
            .base()
            .hint_label
            .get_untracked()
            .as_deref(),
        Some("x")
    );
    assert!(crate::hint::offer_hint(
        window.tree(),
        path,
        Some("x".into())
    ));
    window.handle(&Event::TextInput("x".into()));
    assert!(picked.get_untracked());
}

#[test]
fn the_fixed_layer_still_cuts_its_own_overflow() {
    let count = |overflow| {
        let layer = Overlay::new()
            .anchored(Rectangle::new(Point::new(100., 100.), Size::new(100., 20.)))
            .max_height(Length::Px(200.))
            .overflow(overflow)
            .default_open(true)
            .panel(
                Flex::column()
                    .height(Length::Px(50.))
                    .width(Length::Px(150.))
                    .overflow(crate::Overflow::Visible)
                    .child(crate::Button::from("Inside").shrink(0.))
                    .child(Flex::row().height(Length::Px(100.)).shrink(0.))
                    .child(crate::Button::from("Outside").shrink(0.)),
            );
        let mut root = Flex::column().child(layer);
        crate::LayoutEngine::new().compute(&mut root, WINDOW);
        crate::hint::collect_hints_scoped(&root, None).len()
    };
    assert_eq!(count(crate::Overflow::Visible), 2);
    assert_eq!(count(crate::Overflow::Clip), 1);
}

#[test]
fn the_layer_itself_can_wear_a_letter_outside_its_declaring_region() {
    use crate::builders::{HintExt, IdentityExt};
    let layer = Overlay::new()
        .anchored(Rectangle::from_size(Size::new(40., 10.)))
        .max_height(Length::Px(90.))
        .default_open(true)
        .area("wearer")
        .key("layer")
        .on_hint(|| {})
        .panel(Label::new("Details"));
    check_layer_letter(layer);
}

#[test]
fn a_view_rendering_a_fixed_layer_wears_its_own_letter() {
    use crate::builders::{HintExt, IdentityExt};
    check_layer_letter(
        Layer::new(heca_reactive::signal(true))
            .max_height(Length::Px(90.))
            .area("wearer")
            .key("layer")
            .on_hint(|| {}),
    );
}

fn check_layer_letter(layer: impl Component + 'static) {
    use crate::hint::{collect_hints_scoped, offer_hint, offer_hint_by_key};
    let mut root = Flex::column()
        .child(Flex::row().height(Length::Px(160.)).shrink(0.))
        .child(
            ScrollRegion::new()
                .width(Length::Px(200.))
                .area("holder")
                .height(Length::Px(50.))
                .child(Label::new("page"))
                .child(layer),
        );
    crate::LayoutEngine::new().compute(&mut root, WINDOW);
    let holder = crate::component::area(&root, "holder")
        .unwrap()
        .base()
        .bounds;
    assert!(holder.size.w > 0. && holder.size.h > 0.);
    let wearer = crate::component::area(&root, "wearer")
        .unwrap()
        .base()
        .bounds;
    assert!(
        wearer.intersection(holder).is_none(),
        "{wearer:?} {holder:?}"
    );
    let targets = collect_hints_scoped(&root, None);
    let [(path, _)] = targets.as_slice() else {
        panic!("{targets:?}")
    };
    assert!(offer_hint(&root, path, Some("x".into())));
    assert!(offer_hint_by_key(&root, "layer", Some("y".into())));
    let mut scene = Scene::new();
    crate::component::paint_widget(
        &root,
        &mut PaintCx::new(&mut scene, &crate::Theme::default()).with_viewport(WINDOW),
    );
    assert!(scene.iter().any(
        |cmd| matches!(cmd, DrawCommand::Text(t) if t.text == "y" && t.rect.loc.y < holder.loc.y)
    ));
}
