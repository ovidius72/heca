//! Generic wrappers have the same composition, geometry and input on both authoring paths.

use heca_grid_ui::builders::{LayoutExt, Parent, StyleExt};
use heca_grid_ui::{
    Button, ChromeRegion, Component, DrawCommand, Event, Flex, FocusScope, FrameStyle, Label,
    LayoutEngine, PaintCx, Pane, RegionMode, Scene, Size, Theme, WidgetIntent,
};
use heca_view::build::{self as view, Parent as _, Style as _};
use heca_view::{Intent, ViewFrameStyle, ViewNode, ViewRegionMode};
use heca_view_realize::{FormBindings, IntentEmitter, realize};
use std::{cell::RefCell, rc::Rc};

fn scene(widget: &mut dyn Component, size: Size) -> Vec<DrawCommand> {
    LayoutEngine::new().compute(widget, size);
    let theme = Theme::default();
    let mut scene = Scene::new();
    heca_grid_ui::paint_widget(widget, &mut PaintCx::new(&mut scene, &theme));
    scene.iter().cloned().collect()
}

#[test]
fn a_described_pane_composes_mixed_content_with_the_native_frame_and_layout() {
    let mut native = Pane::new()
        .border_style(FrameStyle::Bracketed)
        .padding(4.0)
        .width("100%")
        .height("100%")
        .child(
            Flex::row()
                .child(Label::new("Content"))
                .child(Button::from("Run")),
        );
    let node: ViewNode = view::Pane::new()
        .border_style(ViewFrameStyle::Bracketed)
        .padding(4.0)
        .width("100%")
        .height("100%")
        .child(
            view::HStack::new()
                .child(view::Label::new("Content"))
                .child(view::Button::new().text("Run")),
        )
        .into();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut described = realize(
        &node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .expect("generic pane adapter");
    for size in [Size::new(320.0, 160.0), Size::new(180.0, 80.0)] {
        assert_eq!(scene(&mut native, size), scene(described.as_mut(), size));
        assert_eq!(native.base().bounds, described.base().bounds);
        assert!(described.base().bounds.size.w <= size.w);
        assert!(described.base().bounds.size.h <= size.h);
    }
    assert_eq!(described.base().children[0].base().children.len(), 2);
}

#[test]
fn a_described_focus_scope_paints_the_native_ring_and_routes_activation_to_its_child() {
    let node: ViewNode = view::FocusScope::new()
        .child(
            view::Button::new()
                .text("Run")
                .on_press(Intent::new("example.run")),
        )
        .keeps_keyboard(false)
        .radius(3.0)
        .into();
    let fired = Rc::new(RefCell::new(Vec::new()));
    let seen = fired.clone();
    let emit: IntentEmitter = Rc::new(move |intent| seen.borrow_mut().push(intent));
    let mut described = realize(
        &node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .expect("generic focus scope adapter");
    let mut native = FocusScope::new()
        .child(Button::from("Run"))
        .keeps_keyboard(false)
        .radius(3.0);
    native.base().children[0].base().focus(true);
    let native_scene = scene(&mut native, Size::new(240.0, 100.0));
    described.base().children[0].base().focus(true);
    assert_eq!(
        native_scene,
        scene(described.as_mut(), Size::new(240.0, 100.0))
    );
    heca_grid_ui::component::dispatch(described.as_mut(), &Event::Widget(WidgetIntent::Activate));
    assert_eq!(
        fired
            .borrow()
            .iter()
            .map(|intent| intent.action.as_str())
            .collect::<Vec<_>>(),
        vec!["example.run"]
    );
}

/// **A wrapper given a box lays out its children as that box says**, on both authoring paths: a row
/// with its gap. With no box (its default) the same style would do nothing.
#[test]
fn described_and_native_wrappers_given_a_box_lay_out_as_it_says() {
    use heca_grid_ui::builders::IdentityExt as _;
    use heca_view::PropValue;
    let described_row = |key| view::Label::new(key).key(key);
    let node: ViewNode = view::FocusScope::new()
        .display(heca_view::ViewDisplay::Flex)
        .gap(12.0)
        .child([described_row("first"), described_row("second")])
        .into();
    let node = node.prop("direction", PropValue::Text("row".into()));
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut described = realize(
        &node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .expect("described scope");
    let mut native = FocusScope::new()
        .display(heca_grid_ui::Display::Flex)
        .direction(heca_grid_ui::Direction::Row)
        .gap(heca_grid_ui::style::Space::Px(12.0))
        .child([
            Label::new("first").key("first"),
            Label::new("second").key("second"),
        ]);

    for root in [&mut native as &mut dyn Component, described.as_mut()] {
        LayoutEngine::new().compute(root, Size::new(240.0, 100.0));
        let first = heca_grid_ui::node_with_key(root, "first")
            .expect("first row")
            .base()
            .bounds;
        let second = heca_grid_ui::node_with_key(root, "second")
            .expect("second row")
            .base()
            .bounds;
        assert_eq!(
            (second.loc.x, second.loc.y),
            (first.loc.x + first.size.w + 12.0, first.loc.y)
        );
    }
}

#[test]
fn a_described_wrapper_given_a_box_can_override_child_grow_with_zero() {
    use heca_view::{PropValue, WidgetId};

    let scope: ViewNode = view::FocusScope::new()
        .key("scope")
        .display(heca_view::ViewDisplay::Flex)
        .flex_grow(0.0)
        .child(
            ViewNode::new(WidgetId::HStack)
                .prop("width", PropValue::Int(60))
                .prop("flex_grow", PropValue::Int(1)),
        )
        .into();
    let node = ViewNode::new(WidgetId::HStack)
        .prop("width", PropValue::Int(300))
        .child(scope);
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut described = realize(
        &node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .expect("described scope");
    LayoutEngine::new().compute(described.as_mut(), Size::new(300.0, 100.0));
    let scope = heca_grid_ui::node_with_key(described.as_ref(), "scope").expect("the scope");
    assert_eq!(scope.base().bounds.size.w, 60.0);
}

#[test]
fn a_described_chrome_region_uses_native_orientation_and_collapse_behavior() {
    for horizontal in [false, true] {
        let native = if horizontal {
            ChromeRegion::horizontal()
        } else {
            ChromeRegion::vertical()
        };
        let mut native = native
            .mode(RegionMode::CollapsedRail)
            .rail_size(44.0)
            .child(Label::new("Dock"));
        let described = if horizontal {
            view::ChromeRegion::horizontal()
        } else {
            view::ChromeRegion::vertical()
        };
        let node: ViewNode = described
            .mode(ViewRegionMode::CollapsedRail)
            .rail_size(44.0)
            .child(view::Label::new("Dock"))
            .into();
        let emit: IntentEmitter = Rc::new(|_| {});
        let mut described = realize(
            &node,
            &Theme::default(),
            &emit,
            &mut FormBindings::default(),
        )
        .expect("generic chrome region adapter");
        for size in [Size::new(320.0, 160.0), Size::new(180.0, 80.0)] {
            assert_eq!(scene(&mut native, size), scene(described.as_mut(), size));
            assert_eq!(native.base().bounds, described.base().bounds);
        }
    }
}

/// **A resizable's children are its content on both paths** — several, stacked in one column, in
/// the order given.
#[test]
fn a_described_resizable_stacks_its_children_as_the_native_one_does() {
    use heca_grid_ui::builders::IdentityExt as _;
    use heca_view::WidgetId;
    let label = |key: &str| -> ViewNode { view::Label::new(key).key(key).into() };
    let node = ViewNode::new(WidgetId::Resizable)
        .child(label("first"))
        .child(label("second"));
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut described = realize(
        &node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .expect("described resizable");
    let mut native = heca_grid_ui::Resizable::new()
        .child(Label::new("first").key("first"))
        .child(Label::new("second").key("second"));

    let mut placed = Vec::new();
    for root in [&mut native as &mut dyn Component, described.as_mut()] {
        LayoutEngine::new().compute(root, Size::new(240.0, 200.0));
        let at = |key| {
            heca_grid_ui::node_with_key(root, key)
                .expect(key)
                .base()
                .bounds
        };
        let (first, second) = (at("first"), at("second"));
        assert_eq!(
            second.loc.y,
            first.loc.y + first.size.h,
            "stacked, in order"
        );
        placed.push((first, second));
    }
    assert_eq!(placed[0], placed[1], "the same on both paths");
}
