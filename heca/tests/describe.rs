//! Exercise the extension API from outside the application crate.
#[path = "describe/branch_label/mod.rs"]
mod branch_label;

use branch_label::{BranchLabel, BranchLabelProps as _};
use heca_grid_ui::{
    Component, DrawCommand, LayoutEngine, PaintCx, Scene, Size, Theme, paint_child,
};
use heca_view::{PropValue, ViewNode};
use heca_view_realize::{FormBindings, IntentEmitter, RealizeErrorKind, WidgetRegistry};
use std::rc::Rc;

const KIND: &str = "git.branch-label";

fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();
    registry.register(BranchLabel::definition(KIND)).unwrap();
    registry
}

fn scene(widget: &mut dyn Component, theme: &Theme) -> Vec<DrawCommand> {
    LayoutEngine::new().compute(widget, Size::new(300.0, 100.0));
    let mut scene = Scene::new();
    paint_child(widget, &mut PaintCx::new(&mut scene, theme));
    scene.iter().cloned().collect()
}

fn recording_emitter() -> (IntentEmitter, Rc<std::cell::RefCell<Vec<String>>>) {
    use std::cell::RefCell;
    let sent = Rc::new(RefCell::new(Vec::new()));
    let seen = sent.clone();
    let emit: IntentEmitter = Rc::new(move |intent| seen.borrow_mut().push(intent.action));
    (emit, sent)
}

fn large_registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::builtins().unwrap();
    registry
        .register(many_fields::ManyFields::definition("large"))
        .unwrap();
    registry
}

#[test]
fn one_declaration_supports_native_and_registered_use() {
    heca::register_widget(BranchLabel::definition(KIND)).unwrap();
    let registry = registry();
    let definition = registry.get(&KIND.into()).unwrap();
    assert_eq!(
        definition.metadata().properties,
        ["name", "active", "animation"]
    );

    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let node: ViewNode = serde_json::from_str(
        r#"{"kind":"git.branch-label","props":{"name":{"text":"main"},"active":{"bool":true}}}"#,
    )
    .unwrap();
    let mut widget = registry.realize(&node, &theme, &emit, &mut forms).unwrap();
    let active = scene(widget.as_mut(), &theme);
    assert_eq!(
        active,
        scene(&mut BranchLabel::new("main").active(true), &theme)
    );
    assert_ne!(active, scene(&mut BranchLabel::new("main"), &theme));
    let row = widget.base().children.first().unwrap().base().visible;
    assert_eq!(widget.text_summary().as_deref(), Some("main"));

    for (invalid, detail) in [
        (ViewNode::new(KIND), "missing required property"),
        (
            ViewNode::new(KIND).prop("name", PropValue::Bool(false)),
            "expected a string",
        ),
    ] {
        let error = registry
            .update_state(widget.as_mut(), &invalid, &theme)
            .unwrap_err();
        assert!(error.to_string().contains(detail), "{error}");
        assert!(
            matches!(error.kind, RealizeErrorKind::InvalidProperty { property, .. } if property == "name")
        );
        assert_eq!(widget.text_summary().as_deref(), Some("main"));
    }
    let next = ViewNode::new(KIND).prop("name", "develop".into());
    assert!(
        registry
            .update_state(widget.as_mut(), &next, &theme)
            .unwrap()
    );
    assert_eq!(
        scene(widget.as_mut(), &theme),
        scene(&mut BranchLabel::new("develop"), &theme)
    );
    assert_eq!(widget.text_summary().as_deref(), Some("develop"));
    assert_eq!(widget.base().children.first().unwrap().base().visible, row);
}

#[test]
fn replacing_and_removing_an_action_updates_the_mounted_view() {
    use heca_grid_ui::{Event, Point, PointerButton, dispatch};
    use heca_view::{Intent, ViewEvent};
    let (emit, sent) = recording_emitter();
    let theme = Theme::default();
    let registry = registry();
    let mut forms = FormBindings::default();
    let plain = ViewNode::new(KIND).prop("name", "main".into());
    let bound = |action| {
        plain
            .clone()
            .on_press(Intent::new(action))
            .on(ViewEvent::RightClick, Intent::new(format!("{action}.menu")))
    };
    let mut widget = registry
        .realize(&bound("first"), &theme, &emit, &mut forms)
        .unwrap();
    LayoutEngine::new().compute(widget.as_mut(), Size::new(300.0, 100.0));
    let bounds = widget.base().bounds;
    let at = Point::new(
        bounds.loc.x + bounds.size.w / 2.,
        bounds.loc.y + bounds.size.h / 2.,
    );
    for update in [None, Some(bound("second")), Some(plain.clone())] {
        if let Some(node) = update {
            assert!(
                registry
                    .update(widget.as_mut(), &node, &theme, &emit, &mut forms)
                    .unwrap()
            );
        }
        for button in [PointerButton::Left, PointerButton::Right] {
            dispatch(widget.as_mut(), &Event::pointer_pressed(at, button));
            dispatch(widget.as_mut(), &Event::pointer_released(at, button));
        }
    }
    assert_eq!(
        *sent.borrow(),
        ["first", "first.menu", "second", "second.menu"]
    );
    assert!(widget.base().hint.is_none());
}

#[path = "describe/many_fields/mod.rs"]
mod many_fields;

#[test]
fn an_aliased_derive_preserves_optional_fields_beyond_tuple_arity() {
    let registry = large_registry();
    let node = ViewNode::new("large").prop("title", "hello".into());
    registry
        .validate_factory(&node.kind, &node.props, &Theme::default())
        .unwrap();
}

#[test]
fn keyboard_activation_follows_the_described_press() {
    use heca_grid_ui::{Event, FocusManager, WidgetIntent, dispatch};
    use heca_view::Intent;
    let (emit, sent) = recording_emitter();
    let theme = Theme::default();
    let registry = large_registry();
    let mut forms = FormBindings::default();
    let plain = ViewNode::new("large").prop("title", "hello".into());
    let mut widget = registry.realize(&plain, &theme, &emit, &mut forms).unwrap();
    let mut focus = FocusManager::new();
    for action in [Some("first"), Some("second"), None] {
        let mut node = plain.clone();
        if let Some(action) = action {
            node = node.on_press(Intent::new(action));
        }
        registry
            .update(widget.as_mut(), &node, &theme, &emit, &mut forms)
            .unwrap();
        LayoutEngine::new().compute(widget.as_mut(), Size::new(300.0, 100.0));
        focus.advance(widget.as_mut(), true);
        assert_eq!(focus.focused(widget.as_mut()).is_some(), action.is_some());
        dispatch(widget.as_mut(), &Event::Widget(WidgetIntent::Activate));
    }
    assert_eq!(*sent.borrow(), ["first", "second"]);
}

#[test]
fn mounting_and_updating_decode_once_without_copying_unread_fields() {
    let registry = large_registry();
    let node = ViewNode::new("large")
        .prop("title", "hello".into())
        .prop("payload", "unused".into())
        .prop("unrelated", f64::NAN.into())
        .child(
            ViewNode::new("label")
                .text("help")
                .prop("slot", "tooltip".into()),
        );
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    many_fields::counts();
    let mut widget = registry
        .realize(&node, &theme, &emit, &mut FormBindings::default())
        .unwrap();
    scene(widget.as_mut(), &theme);
    assert_eq!(many_fields::counts(), (1, 0));
    let next = node.prop("title", "changed".into());
    registry
        .update_state(widget.as_mut(), &next, &theme)
        .unwrap();
    scene(widget.as_mut(), &theme);
    assert_eq!(widget.text_summary().as_deref(), Some("changed"));
    assert_eq!(many_fields::counts(), (1, 0));
}

#[test]
fn filtered_children_keep_their_own_decoded_properties_and_tooltip() {
    use heca::WidgetDefinition;
    use heca_grid_ui::{Flex, Parent};
    let mut registry = WidgetRegistry::new();
    registry
        .register(
            WidgetDefinition::new("container", |node, cx| {
                Ok(Flex::column().child(cx.children(node)?))
            })
            .children_of(&["kept".into()]),
        )
        .unwrap();
    for kind in ["kept", "removed", "help"] {
        registry
            .register(many_fields::ManyFields::definition(kind))
            .unwrap();
    }
    let item = |kind: &str| {
        ViewNode::new(kind)
            .prop("title", kind.into())
            .prop("payload", "probe".into())
    };
    let emit: IntentEmitter = Rc::new(|_| {});
    let theme = Theme::default();
    for first in [item("removed"), item("help").prop("slot", "tooltip".into())] {
        let node = ViewNode::new("container").child(first).child(item("kept"));
        many_fields::counts();
        let mut widget = registry
            .realize(&node, &theme, &emit, &mut FormBindings::default())
            .unwrap();
        scene(widget.as_mut(), &theme);
        assert_eq!(widget.text_summary().as_deref(), Some("kept"));
        assert_eq!(many_fields::counts(), (2, 0));
    }
}

#[test]
fn an_unrelated_nonfinite_property_cannot_break_an_update() {
    let registry = registry();
    let node = ViewNode::new(KIND).prop("name", "main".into());
    let emit: IntentEmitter = Rc::new(|_| {});
    let theme = Theme::default();
    let mut widget = registry
        .realize(&node, &theme, &emit, &mut FormBindings::default())
        .unwrap();
    let next = node
        .prop("name", "develop".into())
        .prop("unrelated", f64::NAN.into());
    assert!(
        registry
            .update_state(widget.as_mut(), &next, &theme)
            .unwrap()
    );
    scene(widget.as_mut(), &theme);
    assert_eq!(widget.text_summary().as_deref(), Some("develop"));
}

#[test]
fn updating_a_view_replaces_its_tooltip_and_can_remove_it() {
    use heca_reactive::SignalGet;
    let calls = Rc::new(std::cell::Cell::new(0));
    let observed = calls.clone();
    let mut registry = WidgetRegistry::builtins().unwrap();
    registry
        .register(
            BranchLabel::definition(KIND).update(move |component, _, _| {
                component.base_mut().tooltip =
                    Some(heca_grid_ui::widgets::tooltip::Tip::new("native"));
                observed.set(observed.get() + 1);
                Ok(true)
            }),
        )
        .unwrap();
    let plain = ViewNode::new(KIND).prop("name", "main".into());
    let initial = plain.clone().child(
        ViewNode::new("label")
            .text("old")
            .prop("slot", "tooltip".into()),
    );
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let mut widget = registry
        .realize(&initial, &theme, &emit, &mut forms)
        .unwrap();
    let replacement = plain.clone().prop("tooltip", "new".into());
    for (node, expected) in [(replacement, Some("new")), (plain, Some("native"))] {
        registry
            .update(widget.as_mut(), &node, &theme, &emit, &mut forms)
            .unwrap();
        let text = widget.base().tooltip.as_ref().map(|tip| tip.text.get());
        assert_eq!(text.as_deref(), expected);
    }
    assert_eq!(calls.get(), 3);
}

#[test]
fn deferred_list_rows_reuse_validated_inputs() {
    let registry = large_registry();
    let item = ViewNode::new("large")
        .prop("title", "deferred".into())
        .prop("payload", "probe".into());
    let list = ViewNode::new(heca_view::WidgetId::List).child(item);
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    many_fields::counts();
    let mut widget = registry
        .realize(&list, &theme, &emit, &mut FormBindings::default())
        .unwrap();
    scene(widget.as_mut(), &theme);
    assert_eq!(many_fields::counts(), (1, 0));
    assert!(
        widget
            .text_summary()
            .unwrap_or_default()
            .contains("deferred")
    );
}

#[test]
fn tooltip_fields_belong_to_the_current_declaration() {
    use heca_reactive::SignalGet;
    let registry = large_registry();
    let plain = ViewNode::new("large").prop("title", "main".into());
    let with_input = |value: &str| {
        plain.clone().child(
            ViewNode::new("input")
                .prop("slot", "tooltip".into())
                .prop("name", "query".into())
                .text(value),
        )
    };
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let mut widget = registry
        .realize(&with_input("old"), &theme, &emit, &mut forms)
        .unwrap();
    let original = forms.text("query").unwrap();
    let renamed = with_input("old").prop("title", "other".into());
    registry
        .update(widget.as_mut(), &renamed, &theme, &emit, &mut forms)
        .unwrap();
    assert!(forms.text("query").unwrap() == original);
    assert_eq!(
        forms.collect().get("query"),
        Some(&PropValue::Text("old".into()))
    );
    registry
        .update(
            widget.as_mut(),
            &with_input("new"),
            &theme,
            &emit,
            &mut forms,
        )
        .unwrap();
    assert_eq!(forms.text("query").unwrap().get(), "new");
    registry
        .update(widget.as_mut(), &plain, &theme, &emit, &mut forms)
        .unwrap();
    assert!(forms.text("query").is_none());
    assert!(!forms.collect().contains_key("query"));
}

#[test]
fn tooltip_fields_keep_their_place_in_registration_order() {
    use heca_reactive::SignalGet;
    let registry = large_registry();
    let input = |text: &str| {
        ViewNode::new("input")
            .prop("name", "query".into())
            .text(text)
    };
    let first = ViewNode::new("large")
        .prop("title", "main".into())
        .child(input("first").prop("slot", "tooltip".into()));
    let node = ViewNode::new(heca_view::WidgetId::VStack)
        .child(first)
        .child(input("last"));
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let _tree = registry
        .realize(&node, &Theme::default(), &emit, &mut forms)
        .unwrap();
    assert_eq!(forms.text("query").unwrap().get(), "first");
    assert_eq!(forms.collect()["query"], PropValue::Text("last".into()));
}

#[test]
fn view_fields_cannot_also_configure_the_wrapper() {
    use heca_grid_ui::{Label, builders::LiveValue, component::View};
    let mut registry = WidgetRegistry::new();
    macro_rules! rejects {
        ($field:ident) => {{
            #[heca_grid_ui::view]
            #[derive(PartialEq, heca::Describe)]
            struct Collision {
                $field: LiveValue<bool>,
            }

            impl View for Collision {
                fn render(&self) -> impl Component {
                    Label::new("child")
                }
            }

            let error = registry.register(Collision::definition(KIND)).unwrap_err();
            assert!(matches!(error.kind, RealizeErrorKind::InvalidDefinition { detail, .. }
                if detail.contains(stringify!($field))));
        }};
    }
    rejects!(hidden);
    rejects!(animation);
    rejects!(width);
    rejects!(gap_spacing);
    rejects!(tooltip_delay);
    rejects!(key);
    registry.register(BranchLabel::definition(KIND)).unwrap();
}
