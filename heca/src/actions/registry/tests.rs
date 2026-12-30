use super::*;
use crate::actions::testing::dyn_meta;
use crate::input::WmAction;
use heca_grid_ui::Glyph;

#[test]
fn test_registry_dispatch() {
    let mut registry = ActionRegistry::new();
    fn dummy_handler(
        state: &mut crate::app_state::AppState,
        _action: &WmAction,
    ) -> crate::actions::ActionResult {
        state.needs_redraw = true;
        Ok(())
    }
    registry.register(crate::input::WmActionKind::FocusLeft, dummy_handler);
    assert!(registry.has_handler(&WmAction::FocusLeft));
    assert!(!registry.has_handler(&WmAction::FocusRight));
}

/// A name-keyed action joins the SAME catalog as the built-ins — so it gets a label, an icon and
/// introspection exactly like `close` does. This is the whole point of the owned ripple: before
/// it, a plugin action could only be dispatched, never rendered.
#[test]
fn a_dynamic_action_lives_in_the_same_catalog_as_the_builtins() {
    use crate::app::interaction::ActionPolicy;
    let mut registry = ActionRegistry::new();
    let mut catalog = ActionCatalog::with_builtins();
    let builtins = catalog.all().count();

    let handle = register_dynamic(
        &mut registry,
        &mut catalog,
        dyn_meta("plugin.docker.restart", ActionPolicy::Global),
        Some(std::rc::Rc::new(|_state, _intent| {})),
    );

    assert_eq!(handle.unwrap().name(), "plugin.docker.restart");
    assert_eq!(catalog.all().count(), builtins + 1);
    assert_eq!(
        catalog.label("plugin.docker.restart"),
        Some("Restart Container")
    );
    assert_eq!(catalog.icon("plugin.docker.restart"), Some(Glyph::Trash));
    assert_eq!(
        catalog.policy("plugin.docker.restart"),
        Some(ActionPolicy::Global),
        "the router reads the DECLARED policy"
    );
    assert!(!catalog.is_builtin("plugin.docker.restart"));
    assert!(
        registry.has_dynamic_handler("plugin.docker.restart"),
        "the host can run it"
    );
    // A built-in is still a built-in, beside it in the same catalog.
    assert!(catalog.is_builtin("close"));
    assert!(catalog.find("nope.not.a.thing").is_none());
}

/// **Introspection says whose verb it is**. Without an owner, `list-actions`
/// returns one flat list in which a component's actions are indistinguishable from the app's,
/// and a tool has no way to group or scope them.
#[test]
fn introspection_names_the_component_that_declared_an_action() {
    use crate::app::interaction::ActionPolicy;
    let mut registry = ActionRegistry::new();
    let mut catalog = ActionCatalog::with_builtins();
    let mut meta = dyn_meta("docker.restart_selected", ActionPolicy::ContainerFocused);
    meta.owner = Some("unrelated".to_string());
    register_provider(&mut registry, &mut catalog, meta, "docker", "left").unwrap();

    let info = catalog
        .describe("docker.restart_selected")
        .expect("a declared action is describable");
    assert_eq!(info.owner.as_deref(), Some("docker"));
    assert_eq!(
        catalog.describe("close").and_then(|i| i.owner),
        None,
        "a built-in belongs to the app itself",
    );
    // And it survives the wire form, which is the only reason it exists.
    let json = serde_json::to_string(&info).expect("ActionInfo is serializable");
    assert!(json.contains("\"owner\":\"docker\""), "{json}");
}

/// `unregister` (the provider unmounting and dropping its handle) retires BOTH halves — the
/// handler and the metadata — so the id is no longer dispatchable or renderable.
#[test]
fn unregister_retires_both_the_handler_and_the_metadata() {
    use crate::app::interaction::ActionPolicy;
    let mut registry = ActionRegistry::new();
    let mut catalog = ActionCatalog::with_builtins();
    let handle = register_dynamic(
        &mut registry,
        &mut catalog,
        dyn_meta("plugin.docker.restart", ActionPolicy::TiledOnly),
        Some(std::rc::Rc::new(|_state, _intent| {})),
    )
    .unwrap();

    assert!(unregister_dynamic(&mut registry, &mut catalog, &handle));
    assert!(catalog.find("plugin.docker.restart").is_none());
    assert!(!registry.has_dynamic_handler("plugin.docker.restart"));
    // Idempotent: retiring it twice is not an error.
    assert!(!unregister_dynamic(&mut registry, &mut catalog, &handle));
}

/// A duplicate extension declaration replaces its predecessor, including the retirement token.
#[test]
fn re_registering_an_id_replaces_it() {
    use crate::app::interaction::ActionPolicy;
    let mut registry = ActionRegistry::new();
    let mut catalog = ActionCatalog::with_builtins();
    let before = catalog.all().count();
    let first = register_server_dynamic(
        &mut registry,
        &mut catalog,
        dyn_meta("plugin.x", ActionPolicy::Global),
        std::rc::Rc::new(|_, _| Vec::new()),
    )
    .unwrap();
    let mut second = dyn_meta("plugin.x", ActionPolicy::TiledOnly);
    second.label = "Second".to_string();
    let current = register_server_dynamic(
        &mut registry,
        &mut catalog,
        second,
        std::rc::Rc::new(|_, _| Vec::new()),
    )
    .unwrap();
    assert!(first.replacement().is_none() && current.replacement().is_some());
    assert!(!unregister_dynamic(&mut registry, &mut catalog, &first));

    assert_eq!(
        catalog.all().count(),
        before + 1,
        "replaced, not duplicated"
    );
    assert_eq!(catalog.label("plugin.x"), Some("Second"));
    assert_eq!(catalog.policy("plugin.x"), Some(ActionPolicy::TiledOnly));
    assert!(unregister_dynamic(&mut registry, &mut catalog, &current));
}

/// A DECLARATIVE action (no host handler — its owner is a WASM plugin) is declared and
/// policy-classified, but the host cannot run it. Dispatching it is a no-op, never a crash.
#[test]
fn a_declarative_action_is_declared_but_has_no_host_handler() {
    use crate::app::interaction::ActionPolicy;
    let mut registry = ActionRegistry::new();
    let mut catalog = ActionCatalog::with_builtins();
    register_dynamic(
        &mut registry,
        &mut catalog,
        dyn_meta("plugin.wasm.thing", ActionPolicy::FocusedPaneLocal),
        None, // no host handler
    )
    .unwrap();
    assert!(catalog.find("plugin.wasm.thing").is_some(), "declared");
    assert!(
        !registry.has_dynamic_handler("plugin.wasm.thing"),
        "but the host cannot run it"
    );
    assert_eq!(
        catalog.policy("plugin.wasm.thing"),
        Some(ActionPolicy::FocusedPaneLocal)
    );
}

/// A dynamic action can neither shadow nor retire a built-in.
#[test]
fn a_dynamic_action_cannot_retire_a_builtin() {
    let mut registry = ActionRegistry::new();
    let mut catalog = ActionCatalog::with_builtins();
    assert!(matches!(
        register_dynamic(&mut registry, &mut catalog, ActionMeta::new("close"), None),
        Err(reason) if reason.kept == "the built-in"
    ));
    assert!(catalog.find("close").is_some(), "built-in survives");
}

#[test]
fn workspace_aliases_take_precedence_over_widgets_and_cannot_be_claimed() {
    let mut registry = ActionRegistry::new();
    let mut catalog = ActionCatalog::with_builtins();
    for alias in [
        "focus_workspace_1",
        "focus_workspace_09",
        "focus_workspace_127",
    ] {
        assert!(catalog.is_builtin(alias));
        assert!(matches!(register_provider(&mut registry, &mut catalog,
            ActionMeta::new(alias), "rooms", "left"), Err(reason) if reason.kept == "the built-in"));
        assert!(registry.target(alias, Some("left")).is_none());
        assert!(catalog.find(alias).is_none());
    }
    assert!(!catalog.is_builtin("focus_workspace_0"));
}

#[test]
fn only_live_placements_can_retire_their_own_action() {
    let mut registry = ActionRegistry::new();
    let mut catalog = ActionCatalog::with_builtins();
    let mut mount = |kind, seat| {
        register_provider(
            &mut registry,
            &mut catalog,
            ActionMeta::new("files.open").label(kind),
            kind,
            seat,
        )
    };
    let first = mount("files", "left").unwrap();
    let right = mount("files", "right").unwrap();
    assert!(mount("files", "left").is_err());
    assert!(mount("other", "sidebar").is_err());
    assert_eq!(catalog.label("files.open"), Some("files"));
    assert!(unregister_dynamic(&mut registry, &mut catalog, &first));
    let left = register_provider(
        &mut registry,
        &mut catalog,
        ActionMeta::new("files.open").label("files"),
        "files",
        "left",
    )
    .unwrap();
    assert!(!unregister_dynamic(&mut registry, &mut catalog, &first));
    assert!(unregister_dynamic(&mut registry, &mut catalog, &right));
    assert!(registry.has_dynamic_handler("files.open"));
    assert!(unregister_dynamic(&mut registry, &mut catalog, &left));
    assert!(catalog.find("files.open").is_none());
}

#[test]
fn a_second_placement_cannot_change_the_first_placements_policy_or_confirmation() {
    use crate::ActionPolicy;
    let mut registry = ActionRegistry::new();
    let mut catalog = ActionCatalog::with_builtins();
    let action = ActionMeta::new("files.open")
        .policy(ActionPolicy::TiledOnly)
        .destructive();
    register_provider(&mut registry, &mut catalog, action.clone(), "files", "left").unwrap();
    assert!(
        register_provider(
            &mut registry,
            &mut catalog,
            ActionMeta::new("files.open"),
            "files",
            "left"
        )
        .is_err()
    );
    for (seat, meta) in [
        ("right", action.clone().policy(ActionPolicy::Global)),
        ("other", ActionMeta::new("files.open")),
    ] {
        let handle = register_provider(&mut registry, &mut catalog, meta, "files", seat).unwrap();
        assert_eq!(registry.target("files.open", Some(seat)), Some(&handle));
    }
    assert_eq!(catalog.policy("files.open"), Some(ActionPolicy::TiledOnly));
    assert!(catalog.destructive("files.open"));
}

#[test]
fn a_provider_cannot_claim_a_window_action_even_before_startup() {
    let mut registry = ActionRegistry::new();
    let mut catalog = ActionCatalog::with_builtins();
    for name in ["notify", "trust_project", "expose_cursor_to"] {
        let result = register_provider(
            &mut registry,
            &mut catalog,
            ActionMeta::new(name),
            "files",
            "left",
        );
        assert!(result.is_err(), "{name}");
        assert!(catalog.find(name).is_none());
    }
}

#[test]
fn headless_session_confirmations_fail_closed_and_have_independent_overrides() {
    let mut allow = super::server::AllowLocal;
    let catalog = super::ActionCatalog::with_builtins();
    let registry = super::ActionRegistry::new();
    let store = crate::chrome::SharedChromeState::new(
        heca_grid_ui::Length::ZERO,
        heca_grid_ui::Length::ZERO,
    );
    for (terminate, delete) in [(true, true), (false, true), (true, false), (false, false)] {
        let config = heca_config::loader::config_from_layers(&format!(
            "[confirm]\nterminate_session={terminate}\ndelete_session={delete}\n"
        ))
        .unwrap();
        for (owner, enabled) in [("terminate_session", terminate), ("delete_session", delete)] {
            let intent = crate::chrome::Intent::new(owner).arg(
                "session",
                crate::chrome::PropValue::Text("Project A".into()),
            );
            let mut ran = Vec::new();
            let result = registry.execute_server_with(
                &catalog,
                &config.confirm,
                store.clone(),
                &mut allow,
                &intent,
                &mut |step| {
                    if let super::server::ServerStep::Action(action) = step {
                        ran.push(action);
                    }
                    Ok(Vec::new())
                },
            );
            if enabled {
                assert!(
                    matches!(result, Err(crate::rpc::RpcError::Blocked(name)) if name == owner)
                );
                assert!(
                    ran.is_empty(),
                    "a missing confirmation must not execute the action"
                );
            } else {
                assert!(result.is_ok());
                assert_eq!(
                    ran.len(),
                    1,
                    "disabling one prompt runs its action exactly once"
                );
                assert!(
                    matches!(&ran[0], crate::input::WmAction::TerminateSession { session }
                    | crate::input::WmAction::DeleteSession { session } if session.as_deref() == Some("Project A"))
                );
            }
        }
    }
}

#[test]
fn headless_action_refusals_are_errors_not_successful_rpc_answers() {
    let mut allow = super::server::AllowLocal;
    use crate::server::{Change, Refusal};
    let catalog = ActionCatalog::with_builtins();
    let registry = ActionRegistry::new();
    let store = crate::chrome::SharedChromeState::new(
        heca_grid_ui::Length::ZERO,
        heca_grid_ui::Length::ZERO,
    );
    let intent = crate::chrome::Intent::new("terminal_rename_to")
        .arg(
            "terminal",
            crate::chrome::PropValue::Text("demo.shell".into()),
        )
        .arg("name", crate::chrome::PropValue::Text("Build".into()));
    for reason in [Refusal::TerminalUnavailable, Refusal::OnlyPaneInColumn] {
        let result = registry.execute_server_with(
            &catalog,
            &Default::default(),
            store.clone(),
            &mut allow,
            &intent,
            &mut |_| Ok(vec![Change::Refused(reason)]),
        );
        assert!(matches!(result, Err(crate::rpc::RpcError::Failed(_))));
    }
    let result = registry.execute_server_with(
        &catalog,
        &Default::default(),
        store,
        &mut allow,
        &intent,
        &mut |_| Ok(vec![Change::NamesChanged]),
    );
    assert_eq!(result.unwrap(), vec![Change::NamesChanged]);
}

/// A script's call with an argument the action does not take is told which one, not that something
/// is missing — for every action, built-in or contributed, since all go through the one check.
#[test]
fn a_wrong_argument_is_named_in_the_refusal() {
    let mut allow = super::server::AllowLocal;
    let catalog = ActionCatalog::with_builtins();
    let registry = ActionRegistry::new();
    let store = crate::chrome::SharedChromeState::new(
        heca_grid_ui::Length::ZERO,
        heca_grid_ui::Length::ZERO,
    );
    let text = |value: &str| crate::chrome::PropValue::Text(value.into());
    for (intent, wrong_args) in [
        (crate::chrome::Intent::new("clear_search_history"), false),
        (
            crate::chrome::Intent::new("clear_search_history")
                .arg("scope", heca_view::PropValue::Int(1)),
            true,
        ),
    ] {
        let error = registry
            .execute_server_with(
                &catalog,
                &Default::default(),
                store.clone(),
                &mut allow,
                &intent,
                &mut |_| panic!("a window action ran on the server"),
            )
            .unwrap_err();
        assert!(matches!(
            (error, wrong_args),
            (crate::rpc::RpcError::WrongArgs { .. }, true)
                | (crate::rpc::RpcError::NotRunnable(_), false)
        ));
    }
    let intent = crate::chrome::Intent::new("terminal_rename_to")
        .arg("terminal", text("demo.shell"))
        .arg("name", text("Build"))
        .arg("orchestrator", text("a"));
    let result = registry.execute_server_with(
        &catalog,
        &Default::default(),
        store.clone(),
        &mut allow,
        &intent,
        &mut |_| Ok(Vec::new()),
    );
    let error = result.unwrap_err().to_string();
    assert!(error.contains("unknown argument 'orchestrator'"), "{error}");
    assert!(!error.contains("needs arguments"), "{error}");

    let intent = crate::chrome::Intent::new("terminal_rename_to").arg("name", text("Build"));
    let error = registry
        .execute_server_with(
            &catalog,
            &Default::default(),
            store,
            &mut allow,
            &intent,
            &mut |_| Ok(Vec::new()),
        )
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("missing required argument 'terminal'"),
        "{error}"
    );
}

/// **A service's action receives its arguments in the types it declared**, however the call came
/// in. The window and the RPC line typed them at their own doors and the server did not, so a
/// service still had to read a declared `Int` as text-or-number for itself.
#[test]
fn a_service_action_receives_its_arguments_in_the_declared_types() {
    use heca_view::PropValue;
    let mut allow = super::server::AllowLocal;
    let mut catalog = ActionCatalog::with_builtins();
    let mut registry = ActionRegistry::new();
    let count = crate::args::ArgSpec {
        name: "count".into(),
        kind: crate::args::ArgKind::Int,
        required: true,
        description: String::new(),
        values: Vec::new(),
    };
    super::register_service_dynamic(
        &mut registry,
        &mut catalog,
        crate::actions::ActionMeta::new("demo.place")
            .arg(count)
            .arg(crate::args::ArgSpec {
                name: "id".into(),
                kind: crate::args::ArgKind::Text,
                required: false,
                description: String::new(),
                values: Vec::new(),
            }),
        "demo.counter",
        0,
    )
    .expect("a new service action");
    for service in ["demo.counter", "demo.other"] {
        assert!(matches!(
            register_service_dynamic(&mut registry, &mut catalog, ActionMeta::new("demo.place"), service, 1),
            Err(reason) if reason.kept == "service 'demo.counter' (declaration 1)"
                && reason.rejected == format!("service '{service}' (declaration 2)")
        ));
    }
    let store = crate::chrome::SharedChromeState::new(
        heca_grid_ui::Length::ZERO,
        heca_grid_ui::Length::ZERO,
    );
    let intent = crate::chrome::Intent::new("demo.place").arg("count", PropValue::Text("3".into()));
    let addressed = intent
        .clone()
        .arg(crate::providers::SEAT_ARG, PropValue::Text("rooms".into()));
    assert!(matches!(
        registry.execute_server_with(
            &catalog,
            &Default::default(),
            store.clone(),
            &mut allow,
            &addressed,
            &mut |_| panic!("a window address reached the service"),
        ),
        Err(crate::rpc::RpcError::WrongArgs { .. })
    ));
    let large = crate::chrome::Intent::new("demo.place")
        .arg("count", PropValue::Text(u64::MAX.to_string()))
        .arg("id", PropValue::Text("00042".into()));
    let mut calls = 0;
    registry
        .execute_server_with(
            &catalog,
            &Default::default(),
            store.clone(),
            &mut allow,
            &large,
            &mut |step| {
                let crate::actions::ServerStep::Service(call) = step else {
                    panic!("wrong destination")
                };
                assert_eq!(call.args, large.args);
                calls += 1;
                Ok(Vec::new())
            },
        )
        .unwrap();
    assert_eq!(calls, 1);
    let mut received = None;
    registry
        .execute_server_with(
            &catalog,
            &Default::default(),
            store,
            &mut allow,
            &intent,
            &mut |step| {
                if let crate::actions::ServerStep::Service(intent) = step {
                    received = intent.args.get("count").cloned();
                }
                Ok(Vec::new())
            },
        )
        .expect("the service action runs");
    assert_eq!(
        received,
        Some(PropValue::Int(3)),
        "a declared Int arrives as an Int"
    );
}
