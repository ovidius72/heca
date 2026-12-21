//! Described input updates reach the same native controls and form readers.

use heca_grid_ui::{Label, Theme};
use heca_view::{PropValue, ViewNode, WidgetId};
use heca_view_realize::{
    FormBindings, IntentEmitter, RealizeErrorKind, WidgetDefinition, WidgetRegistry,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn emitter() -> IntentEmitter {
    Rc::new(|_| {})
}

#[test]
fn a_described_scrollbar_updates_its_existing_native_state_and_form_value() {
    let registry = WidgetRegistry::builtins().expect("library registry");
    let node = ViewNode::new(WidgetId::ScrollBar)
        .prop("name", PropValue::Text("position".into()))
        .prop("scroll_height", 1000.0.into())
        .prop("client_height", 100.0.into())
        .prop("value", 50.0.into());
    let mut forms = FormBindings::default();
    let mut widget = registry
        .realize(&node, &Theme::default(), &emitter(), &mut forms)
        .expect("state adapter");
    assert_eq!(
        forms.collect().get("position"),
        Some(&PropValue::Float(50.0))
    );
    let update = node.prop("value", 150.0.into());
    assert!(
        registry
            .update_state(widget.as_mut(), &update, &Theme::default())
            .expect("in-place props")
    );
    assert_eq!(
        forms.collect().get("position"),
        Some(&PropValue::Float(150.0)),
        "the original native signal and form reader must survive the update"
    );
}

#[test]
fn a_convenience_realized_widget_can_be_updated_by_a_fresh_registry() {
    let node = ViewNode::new(WidgetId::ScrollBar)
        .prop("name", "position".into())
        .prop("scroll_height", 1000.0.into())
        .prop("client_height", 100.0.into())
        .prop("value", 50.0.into());
    let theme = Theme::default();
    let mut form = FormBindings::default();
    let mut widget = heca_view_realize::realize(&node, &theme, &emitter(), &mut form).unwrap();
    let registry = WidgetRegistry::builtins().unwrap();
    assert!(
        registry
            .update_state(widget.as_mut(), &node.prop("value", 130.0.into()), &theme)
            .unwrap()
    );
    assert_eq!(form.collect().get("position"), Some(&130.0.into()));
}

#[test]
fn a_reconciled_native_control_updates_the_replacement_declarations_inputs() {
    let registry = WidgetRegistry::builtins().unwrap();
    let node = ViewNode::new(WidgetId::ScrollBar)
        .prop("key", "named-bar".into())
        .prop("name", "position".into())
        .prop("scroll_height", 1000.0.into())
        .prop("client_height", 100.0.into())
        .prop("value", 50.0.into());
    let theme = Theme::default();
    let mut old_form = FormBindings::default();
    let old = registry
        .realize(&node, &theme, &emitter(), &mut old_form)
        .unwrap();
    let id = old.base().focus_id();
    let mut new_form = FormBindings::default();
    let mut new = registry
        .realize(&node, &theme, &emitter(), &mut new_form)
        .unwrap();
    assert!(heca_grid_ui::reconcile::carry_keyed(old, &mut new));
    assert_eq!(new.base().focus_id(), id);

    let update = node.prop("value", 150.0.into());
    registry
        .clone()
        .update_state(new.as_mut(), &update, &theme)
        .unwrap();
    assert_eq!(new_form.collect().get("position"), Some(&150.0.into()));
    assert_eq!(old_form.collect().get("position"), Some(&50.0.into()));
}

/// **The DOM names drive the bar** — `scroll_height`, `client_height`, `scroll_top`.
#[test]
fn a_described_scrollbar_takes_the_dom_names() {
    let registry = WidgetRegistry::builtins().expect("library registry");
    let node = ViewNode::new(WidgetId::ScrollBar)
        .prop("name", PropValue::Text("position".into()))
        .prop("scroll_height", 1000.0.into())
        .prop("client_height", 100.0.into())
        .prop("value", 70.0.into());
    let mut forms = FormBindings::default();
    registry
        .realize(&node, &Theme::default(), &emitter(), &mut forms)
        .expect("state adapter");
    assert_eq!(
        forms.collect().get("position"),
        Some(&PropValue::Float(70.0))
    );
}

#[test]
fn invalid_state_data_reports_the_property_and_node_path() {
    let node = ViewNode::new(WidgetId::VStack).child(
        ViewNode::new(WidgetId::ScrollBar)
            .prop("scroll_height", true.into())
            .prop("name", "position".into())
            .prop("value", 42.0.into()),
    );
    let diagnostics = Rc::new(RefCell::new(Vec::new()));
    let seen = diagnostics.clone();
    let registry = WidgetRegistry::builtins()
        .expect("library registry")
        .on_diagnostic(move |error| seen.borrow_mut().push(error.clone()));
    let mut forms = FormBindings::default();
    let widget = registry
        .realize(&node, &Theme::default(), &emitter(), &mut forms)
        .expect("bad input keeps the default and the live control");
    assert_eq!(widget.base().children.len(), 1);
    assert_eq!(
        forms.collect().get("position"),
        Some(&PropValue::Float(42.0))
    );
    let diagnostics = diagnostics.borrow();
    assert_eq!(diagnostics.len(), 1);
    assert!(
        matches!(&diagnostics[0].kind, RealizeErrorKind::InvalidProperty { property, .. } if property == "scroll_height")
    );
    assert_eq!(diagnostics[0].path, vec![0]);
}

#[test]
fn a_unsupported_widget_version_is_reported_before_building_the_tree() {
    let node =
        ViewNode::new(WidgetId::VStack).child(ViewNode::new(WidgetId::Label).schema_version(2));
    let registry = WidgetRegistry::builtins().expect("library registry");
    let Err(error) = registry.realize(
        &node,
        &Theme::default(),
        &emitter(),
        &mut FormBindings::default(),
    ) else {
        panic!("unsupported contract version must be refused")
    };
    assert_eq!(
        error.kind,
        RealizeErrorKind::UnsupportedVersion {
            widget: WidgetId::Label,
            requested: 2,
            minimum: 1,
            maximum: 1,
        }
    );
    assert_eq!(error.path, vec![0]);
}

#[test]
fn a_bad_description_never_runs_an_earlier_siblings_factory() {
    let called = Rc::new(Cell::new(0));
    let seen = called.clone();
    let mut registry = WidgetRegistry::builtins().expect("library registry");
    registry
        .register(WidgetDefinition::new("test.observed", move |_node, _cx| {
            seen.set(seen.get() + 1);
            Ok(Label::new("Called"))
        }))
        .expect("host factory");
    let node = ViewNode::new(WidgetId::VStack)
        .child(ViewNode::new("test.observed"))
        .child(ViewNode::new("test.unknown"));
    assert!(
        registry
            .realize(
                &node,
                &Theme::default(),
                &emitter(),
                &mut FormBindings::default()
            )
            .is_err()
    );
    assert_eq!(
        called.get(),
        0,
        "validate the complete tree before acquiring resources"
    );
}
