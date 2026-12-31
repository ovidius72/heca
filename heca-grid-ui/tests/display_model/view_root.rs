//! A `View` is its `render()`'s root.

use super::{bounds_of, item};
use heca_grid_ui::component::View;
use heca_grid_ui::prelude::*;
use heca_grid_ui::style::WidgetSize;
use heca_grid_ui::{FocusScope, LayoutEngine, Size};

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct FractionalChild {}

impl View for FractionalChild {
    fn render(&self) -> impl Component {
        Flex::row().flex(0.25).child(Label::new("one part"))
    }
}

#[test]
fn a_wrapped_views_fractional_part_fills_its_parent_on_the_first_layout() {
    let mut root = Flex::row().width(300.0).child(
        FocusScope::new()
            .child(FractionalChild::new())
            .area("wrapper"),
    );
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let wrapper = bounds_of(&root, "wrapper");
    assert_eq!(wrapper.size.w, 300.0);
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct Padded {}

impl View for Padded {
    fn render(&self) -> impl Component {
        Flex::row()
            .padding(8)
            .width(100)
            .gap(4)
            .child(Flex::row().width(10).height(10).area("first"))
            .child(Flex::row().width(10).height(10).area("second"))
            .area("padded")
    }
}

/// **A `View` is its root, property by property** — what is written where it is placed replaces
/// the root's, a side replaces only that side, and every other property keeps the root's value: a
/// width said back to `auto` is `auto`, the gap is the root's.
#[test]
fn a_views_properties_are_laid_on_its_root_property_by_property() {
    let mut root = Flex::column()
        .width(300)
        .align("start")
        .child(Padded::new().padding_x(2).width(Length::Auto).key("placed"));
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let bounds = |area| bounds_of(&root, area);
    let (first, second, padded) = (bounds("first"), bounds("second"), bounds("padded"));
    assert_eq!(
        (first.loc.x, first.loc.y),
        (2.0, 8.0),
        "the sides said here, the rest the root's"
    );
    assert_eq!(second.loc.x, 16.0, "the root's gap");
    assert_eq!(padded.size.w, 28.0, "`auto`, said where it is placed");
    let placed = heca_grid_ui::node_with_key(&root, "placed").expect("the view");
    assert_eq!(
        placed.base().bounds,
        padded,
        "the view is where its root is"
    );
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct Scoped {}

impl View for Scoped {
    fn render(&self) -> impl Component {
        FocusScope::new().child(item())
    }
}

/// **A `View` whose root has no box of its own** passes a box property to nothing — reported,
/// naming the `View`.
#[test]
fn a_box_property_on_a_view_whose_root_has_no_box_is_reported() {
    let said = heca_grid_ui::testing::defects(|| {
        let mut root = Flex::column().width(300).child(Scoped::new().width(100));
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    });
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("`Scoped`") && said[0].contains("`width`"),
        "{}",
        said[0]
    );
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct Narrow {}

impl View for Narrow {
    fn render(&self) -> impl Component {
        Padded::new().width(50)
    }
}

/// **A `View` whose root is another `View` passes what it was given on** — the outer placement
/// winning, the inner one's where the outer says nothing.
#[test]
fn nested_views_pass_their_properties_on_and_the_outer_one_wins() {
    let padded_width = |narrow: heca_grid_ui::component::Mounted<Narrow>| {
        let mut root = Flex::column().width(300).align("start").child(narrow);
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
        bounds_of(&root, "padded").size.w
    };
    assert_eq!(padded_width(Narrow::new()), 50.0, "the inner placement");
    assert_eq!(
        padded_width(Narrow::new().width(80)),
        80.0,
        "the outer wins"
    );
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct Holder {
    wide: bool,
}

impl View for Holder {
    fn render(&self) -> impl Component {
        let padded = Padded::new();
        let padded = if self.wide { padded.width(70) } else { padded };
        Flex::column().width(300).align("start").child(padded)
    }
}

/// **A property no longer written where a `View` is placed is its root's own again.**
#[test]
fn a_property_no_longer_given_is_the_roots_own_again() {
    use heca_grid_ui::WidgetModel;
    let holder = |wide| WidgetModel::new(Holder::new(wide).key("holder"));
    let width = |tree: &WidgetModel| bounds_of(tree.as_ref(), "padded").size.w;
    let room = Size::new(300.0, 100.0);
    let mut tree = holder(true);
    heca_grid_ui::testing::frame(tree.as_mut(), room);
    assert_eq!(width(&tree), 70.0, "given where it is placed");
    let mut next = holder(false);
    heca_grid_ui::reconcile::carry_keyed(tree, &mut next);
    heca_grid_ui::testing::frame(next.as_mut(), room);
    assert_eq!(width(&next), 100.0, "the root's own");
}

thread_local! {
    static RENDERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct Counted {}

impl View for Counted {
    fn render(&self) -> impl Component {
        RENDERS.with(|renders| renders.set(renders.get() + 1));
        Flex::row()
            .width(100)
            .height(10)
            .area("counted")
            .child(Flex::row().width(10).height(10))
    }
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct CountedHolder {
    wide: bool,
}

impl View for CountedHolder {
    fn render(&self) -> impl Component {
        // Keyed, so the next render keeps this one rather than making another.
        let counted = Counted::new().key("counted");
        let counted = if self.wide {
            counted.width(70).area("given")
        } else {
            counted
        };
        Flex::column().width(300).align("start").child(counted)
    }
}

/// **A property no longer given is the root's own again with nothing rendered** — `render()` runs
/// only when a `View` is handed new properties, so its root keeps its private, unkeyed state.
#[test]
fn a_property_no_longer_given_renders_nothing_again() {
    use heca_grid_ui::WidgetModel;
    let holder = |wide| WidgetModel::new(CountedHolder::new(wide).key("holder"));
    let room = Size::new(300.0, 100.0);
    RENDERS.with(|renders| renders.set(0));
    let mut tree = holder(true);
    heca_grid_ui::testing::frame(tree.as_mut(), room);
    assert_eq!(bounds_of(tree.as_ref(), "given").size.w, 70.0, "given");
    for wide in [false, true, false] {
        let mut next = holder(wide);
        heca_grid_ui::reconcile::carry_keyed(tree, &mut next);
        heca_grid_ui::testing::frame(next.as_mut(), room);
        let (area, width) = if wide {
            ("given", 70.0)
        } else {
            ("counted", 100.0)
        };
        assert_eq!(bounds_of(next.as_ref(), area).size.w, width, "wide: {wide}");
        tree = next;
    }
    assert_eq!(RENDERS.with(std::cell::Cell::get), 1, "rendered once");
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct Pair {}

impl View for Pair {
    fn render(&self) -> impl Component {
        FocusScope::new()
            .child(Flex::row().height(10).area("first"))
            .child(Flex::row().height(10).area("second"))
    }
}

/// **A `View` whose root has no box puts both its rows in its parent**, the parent's gap between.
#[test]
fn a_view_whose_root_has_no_box_lays_its_rows_in_the_parent() {
    let mut root = Flex::column().width(300).gap(4).child(Pair::new());
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let bounds = |area| bounds_of(&root, area);
    assert_eq!((bounds("first").loc.y, bounds("second").loc.y), (0.0, 14.0));
    assert_eq!(bounds("second").size.w, 300.0, "stretched by the parent");
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct Tinted {}

impl View for Tinted {
    fn render(&self) -> impl Component {
        Flex::row()
            .accent(heca_grid_ui::Color::rgb(200, 0, 0))
            .area("tinted")
    }
}

/// **An accent written where a `View` is placed replaces its root's own**, as any property does.
#[test]
fn an_accent_given_where_a_view_is_placed_is_its_roots() {
    let blue = heca_grid_ui::Color::rgb(0, 0, 200);
    let mut root = Flex::column().width(300).child(Tinted::new().accent(blue));
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let tinted = heca_grid_ui::area(&root, "tinted").expect("the root");
    assert_eq!(tinted.base().style.visual.accent, Some(blue));
}

/// **An accent named by its meaning where a `View` is placed replaces a colour on its root** — one
/// property, however it is written.
#[test]
fn an_accent_tone_given_where_a_view_is_placed_replaces_its_roots_colour() {
    let mut root = Flex::column()
        .width(300)
        .child(Tinted::new().accent(heca_grid_ui::Tone::Danger));
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let visual = heca_grid_ui::area(&root, "tinted")
        .expect("the root")
        .base()
        .style
        .visual;
    assert_eq!(
        (visual.accent, visual.accent_tone),
        (None, Some(heca_grid_ui::Tone::Danger))
    );
}

/// **A `View` seated as a surface is placed by its root** — the seat is written on the `View`
/// straight, past a builder, and reaches the root all the same: out of the flow, so the row beside
/// it keeps its place.
#[test]
fn a_view_seated_as_a_surface_is_placed_out_of_the_flow() {
    let mut root = Flex::column()
        .width(300)
        .height(100)
        .child(Flex::row().height(10).area("chrome"));
    root.base_mut()
        .seat_surface("layer", heca_grid_ui::WidgetModel::new(Padded::new()));
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    assert_eq!(
        bounds_of(&root, "padded").loc.y,
        0.0,
        "over the row, not below it"
    );
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct SizedRoot {}

impl View for SizedRoot {
    fn render(&self) -> impl Component {
        Flex::row().size(WidgetSize::Small).area("sized")
    }
}

/// **A size variant given where a `View` is placed is its root's** — and one only inherited there
/// is not given: the root keeps the variant it chose.
#[test]
fn a_size_given_where_a_view_is_placed_is_its_roots() {
    let size = |placed: heca_grid_ui::component::Mounted<SizedRoot>| {
        let mut root = Flex::column()
            .size(WidgetSize::Header)
            .width(300)
            .child(placed);
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
        let sized = heca_grid_ui::area(&root, "sized").expect("the root");
        sized.base().style.layout.size
    };
    assert_eq!(
        size(SizedRoot::new()),
        WidgetSize::Small,
        "its own, not the inherited one"
    );
    assert_eq!(
        size(SizedRoot::new().size(WidgetSize::Large)),
        WidgetSize::Large,
        "the one given where it is placed"
    );
}
