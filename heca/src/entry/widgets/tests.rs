use super::*;
use heca_grid_ui::Label;
use std::{cell::Cell, rc::Rc};

fn reset() {
    STARTED.set(false);
    REGISTRY.with(|registry| *registry.borrow_mut() = None);
}
fn emitter() -> IntentEmitter {
    Rc::new(|_| {})
}

#[test]
fn a_host_addition_uses_the_apps_actual_entry_point_without_a_dispatcher_edit() {
    reset();
    register_widget(WidgetDefinition::new("custom.readout", |_, _| {
        Ok(Label::new("Registered"))
    }))
    .unwrap();
    let duplicate = register_widget(WidgetDefinition::new("custom.readout", |_, _| {
        Ok(Label::new("Wrong"))
    }));
    assert!(matches!(
        duplicate.unwrap_err().kind,
        RealizeErrorKind::DuplicateWidget(_)
    ));
    freeze();
    let node: ViewNode = serde_json::from_str(r#"{"kind":"custom.readout"}"#).unwrap();
    with_registry(|registry| {
        assert!(registry.ids().any(|id| id == &node.kind));
        assert!(
            registry
                .definitions()
                .any(|definition| definition.metadata().id == node.kind)
        );
        Ok(())
    })
    .unwrap();
    let widget = crate::chrome::realize(
        &node,
        &Theme::default(),
        &emitter(),
        &mut FormBindings::default(),
    )
    .unwrap();
    assert_eq!(widget.text_summary().as_deref(), Some("Registered"));
    assert!(
        register_widget(WidgetDefinition::new("custom.late", |_, _| Ok(Label::new(
            "Late"
        ))))
        .is_err()
    );
}

#[test]
fn described_terminals_reuse_the_native_store_and_owner_cannot_come_from_wire_data() {
    reset();
    let node: ViewNode = heca_view::build::Terminal::new("described-sharing")
        .command("pwd")
        .cwd("/tmp")
        .title("Scratch")
        .into();
    let emit = emitter();
    for _ in 0..2 {
        crate::chrome::realize(
            &node,
            &Theme::default(),
            &emit,
            &mut FormBindings::default(),
        )
        .unwrap();
    }
    assert_eq!(
        crate::Terminal::new("described-sharing")
            .shown_title()
            .as_deref(),
        Some("Scratch")
    );
    let plugin = crate::extension("described_owner_test");
    let plugin_node = node
        .clone()
        .prop("title", "Plugin scratch".into())
        .prop("owner", "heca".into());
    realize(
        plugin.name(),
        &plugin_node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .unwrap();
    assert_eq!(
        plugin
            .terminal("described-sharing")
            .shown_title()
            .as_deref(),
        Some("Plugin scratch")
    );
    assert_eq!(
        crate::Terminal::new("described-sharing")
            .shown_title()
            .as_deref(),
        Some("Scratch")
    );
}

#[test]
fn malformed_terminal_identity_is_rejected_before_any_factory_acquires_resources() {
    reset();
    let called = Rc::new(Cell::new(false));
    let seen = called.clone();
    register_widget(WidgetDefinition::new("observe", move |_, _| {
        seen.set(true);
        Ok(Label::new("Observed"))
    }))
    .unwrap();
    let node = ViewNode::new("v_stack")
        .child(ViewNode::new("observe"))
        .child(ViewNode::new("terminal").prop("name", "another.owner".into()));
    let error = match crate::chrome::realize(
        &node,
        &Theme::default(),
        &emitter(),
        &mut FormBindings::default(),
    ) {
        Err(error) => error,
        Ok(_) => panic!("invalid identity must fail"),
    };
    assert_eq!(error.path, vec![1]);
    assert!(!called.get());
}

#[test]
fn native_and_described_terminal_headers_have_the_same_layout() {
    reset();
    use crate::chrome::panes::terminal::content::{BODY_AREA, HEADER_AREA};
    use heca_grid_ui::{LayoutEngine, Size};
    let node: ViewNode = heca_view::build::Terminal::new("header_parity")
        .title("Build")
        .header(true)
        .into();
    let mut described = crate::chrome::realize(
        &node,
        &Theme::default(),
        &emitter(),
        &mut FormBindings::default(),
    )
    .unwrap();
    let mut native = crate::Terminal::new("header_parity")
        .title("Build")
        .header(true);
    for size in [Size::new(360.0, 240.0), Size::new(120.0, 90.0)] {
        LayoutEngine::new().compute(&mut native, size);
        LayoutEngine::new().compute(described.as_mut(), size);
        for area in [HEADER_AREA, BODY_AREA] {
            let native_bounds = heca_grid_ui::area(&native, area).unwrap().base().bounds;
            let described_bounds = heca_grid_ui::area(described.as_ref(), area)
                .unwrap()
                .base()
                .bounds;
            assert_eq!(native_bounds, described_bounds);
            assert!(native_bounds.loc.y + native_bounds.size.h <= size.h + 0.01);
        }
    }
}
