//! What a service's factory is told about the server's actions, and that building them once for the
//! server leaves a window in the same process its own.

use super::service_tests::{config, server_as};
use super::*;
use crate::actions::{
    ActionCatalog, ActionCatalogSnapshot, ActionMeta, ActionRegistry, register_provider,
    register_window_actions,
};
use crate::chrome::{Intent, SharedChromeState};
use crate::entry::service::{
    ActionResult, ProjectCx, Projection, Service, ServiceCx, ServiceResult,
};
use crate::server::identity::{ServerIdentity, ServerKind};
use std::cell::{Cell, RefCell};

struct Quiet;

impl Service for Quiet {
    type Message = ();
    type Snapshot = u64;
    type Delta = u64;
    const SCHEMA_VERSION: u32 = 1;

    fn receive(&mut self, _: &mut ServiceCx<'_, ()>, _: ()) -> ServiceResult<()> {
        Ok(())
    }

    fn project(&self, _: &ProjectCx<'_>) -> Option<Projection<u64, u64>> {
        None
    }
}

/// What each start of `demo.probe` was told, and how often the plain action ran.
#[derive(Default)]
struct Seen {
    snapshots: Rc<RefCell<Vec<ActionCatalogSnapshot>>>,
    ran: Rc<Cell<u32>>,
}

/// An extension with a plain action and two services, as a program declares them in `main`.
fn declare() -> Seen {
    crate::entry::service::reset();
    let seen = Seen::default();
    let demo = crate::entry::extension("demo");
    let ran = seen.ran.clone();
    demo.action("plain").run(move |_, _| {
        ran.set(ran.get() + 1);
        heca_grid_ui::Handled::Yes
    });
    let snapshots = seen.snapshots.clone();
    let probe = demo.service("probe", move |cx| {
        snapshots.borrow_mut().push(cx.action_catalog());
        Ok(Quiet)
    });
    probe.action(demo.action("mine"), |_, _, _| ActionResult::Done(None));
    let other = demo.service("other", |_| Ok(Quiet));
    other.action(demo.action("theirs"), |_, _, _| ActionResult::Done(None));
    seen
}

fn started_as(kind: ServerKind) -> ServerLoop {
    server_as(
        &config(""),
        ServerIdentity::for_tests(kind),
        ServerWaker::new(|| {}),
    )
}

fn names(snapshot: &ActionCatalogSnapshot) -> Vec<String> {
    snapshot.names().map(str::to_owned).collect()
}

/// **A factory sees everything the server will have** — heca's own, `kill_server`, an extension's
/// action, its own service's and another service's — and nothing that does not exist.
#[test]
fn a_factory_sees_every_action_the_server_will_have() {
    let seen = declare();
    let _server = started_as(ServerKind::Background);
    let snapshot = seen.snapshots.borrow()[0].clone();
    for name in [
        "split_horizontal",
        "kill_server",
        "demo.plain",
        "demo.mine",
        "demo.theirs",
    ] {
        assert!(snapshot.contains(name), "{name} is in it");
    }
    assert!(!snapshot.contains("demo.unknown"));
    assert!(!snapshot.contains(""));
    let listed = names(&snapshot);
    assert!(
        listed.windows(2).all(|pair| pair[0] < pair[1]),
        "in order, each once"
    );
    assert!(listed.iter().any(|name| name == "demo.theirs"));
}

/// **The snapshot is a value a worker thread can keep and read.**
#[test]
fn the_snapshot_can_be_read_on_another_thread() {
    let seen = declare();
    let _server = started_as(ServerKind::Background);
    let snapshot = seen.snapshots.borrow()[0].clone();
    let (has, missing) =
        std::thread::spawn(move || (snapshot.contains("demo.mine"), snapshot.contains("nope")))
            .join()
            .unwrap();
    assert!(has && !missing);
}

/// **A dock's own action is a window's, so the server does not have it** — and a window that
/// installs its catalog later does not change what a service was told.
#[test]
fn an_action_only_a_window_declares_is_not_in_the_snapshot() {
    let seen = declare();
    let server = started_as(ServerKind::Standalone);
    let told = seen.snapshots.borrow()[0].clone();

    let (mut registry, mut catalog) = (ActionRegistry::new(), ActionCatalog::with_builtins());
    let mut conflicts = crate::app::conflicts::Conflicts::default();
    register_window_actions(&mut registry, &mut catalog, &mut conflicts);
    register_provider(
        &mut registry,
        &mut catalog,
        ActionMeta::new("dock.restart_selected"),
        "dock",
        "left",
    )
    .unwrap();
    assert!(
        register_provider(
            &mut registry,
            &mut catalog,
            ActionMeta::new("demo.mine"),
            "dock",
            "left"
        )
        .is_err()
    );
    for name in [
        "notify",
        "trust_project",
        "expose_cursor_to",
        "dock.restart_selected",
    ] {
        assert!(catalog.find(name).is_some());
        assert!(server.catalog.find(name).is_none());
        assert!(told.names().all(|n| n != name));
    }
    assert!(registry.is_service("demo.mine") && server.registry.is_service("demo.mine"));

    assert!(catalog.snapshot().contains("dock.restart_selected"));
    assert!(
        !told.contains("dock.restart_selected"),
        "what a service was told does not change"
    );
    assert!(!server.catalog.snapshot().contains("demo.unknown"));
}

/// **The standalone server and the background server tell their services the same thing.**
#[test]
fn both_ways_of_starting_a_server_give_a_service_the_same_snapshot() {
    let seen = declare();
    let _background = started_as(ServerKind::Background);
    let _standalone = started_as(ServerKind::Standalone);
    let told = seen.snapshots.borrow();
    assert_eq!(told.len(), 2);
    assert_eq!(names(&told[0]), names(&told[1]));
}

/// **In one process the window still gets the plain extension actions after the server read its
/// own** — one queue, read by both, and the window can run them.
#[test]
fn a_standalone_window_still_registers_and_runs_the_plain_actions_after_the_server() {
    let seen = declare();
    let mut server = started_as(ServerKind::Standalone);
    assert!(server.catalog.snapshot().contains("demo.plain"));

    // What the window does as it starts.
    let (mut registry, mut catalog, mut conflicts) = (
        ActionRegistry::new(),
        ActionCatalog::with_builtins(),
        crate::app::conflicts::Conflicts::default(),
    );
    crate::entry::register_queued_actions(&mut registry, &mut catalog, &mut conflicts);
    assert!(
        conflicts.is_empty(),
        "no conflict from registering again: {conflicts:?}"
    );
    for name in ["demo.plain", "demo.mine", "demo.theirs"] {
        assert!(
            catalog.snapshot().contains(name),
            "{name} reached the window"
        );
    }
    let out = registry.execute_server_dynamic(
        "demo.plain",
        SharedChromeState::new(
            heca_grid_ui::Length::Px(240.0),
            heca_grid_ui::Length::Px(240.0),
        ),
        &Intent::new("demo.plain"),
    );
    assert!(out.is_some());
    assert_eq!(seen.ran.get(), 1);

    assert_eq!(server.rpc("demo.plain"), "ok");
    assert_eq!(
        seen.ran.get(),
        2,
        "and the server runs its own registered handler"
    );
}

/// **Each host builds its own actions from the same declarations and none reports a collision
/// that is not there.**
#[test]
fn two_hosts_reading_the_same_declarations_report_nothing() {
    let _seen = declare();
    assert!(ServerLoop::empty().register_actions().is_empty());
    assert!(ServerLoop::empty().register_actions().is_empty());
}

fn call(server: &mut ServerLoop, name: &str) -> String {
    super::service_tests::rpc(server, name).try_recv().unwrap()
}

#[test]
fn a_duplicate_service_action_runs_the_handler_published_in_the_catalog() {
    crate::entry::service::reset();
    let demo = crate::extension("demo");
    let service = demo.service("probe", |_| Ok(Quiet));
    for label in ["first", "second"] {
        service.action(demo.action("who").label(label), move |_, _, _| {
            ActionResult::Done(Some(label.into()))
        });
    }
    let mut server = started_as(ServerKind::Background);
    assert_eq!(server.catalog.label("demo.who"), Some("first"));
    assert_eq!(call(&mut server, "demo.who"), "first");
}

#[test]
fn factory_failure_does_not_transfer_an_action_to_a_rejected_service() {
    crate::entry::service::reset();
    let demo = crate::extension("demo");
    let first = demo.service::<Quiet>("first", |_| Err("offline".into()));
    first.action(demo.action("who").label("first"), |_, _, _| {
        ActionResult::Done(None)
    });
    let second = demo.service("second", |_| Ok(Quiet));
    second.action(demo.action("who"), |_, _, _| {
        ActionResult::Done(Some("second".into()))
    });
    let mut server = started_as(ServerKind::Background);
    assert_eq!(server.catalog.label("demo.who"), Some("first"));
    let answer = call(&mut server, "demo.who");
    assert!(answer.starts_with("error:"), "{answer}");
}

#[test]
fn window_and_rpc_execute_only_the_accepted_extension_and_report_its_result() {
    use crate::server::wire::ClientLink;
    crate::entry::service::reset();
    let demo = crate::extension("demo");
    let ran = Rc::new(RefCell::new(Vec::new()));
    let extension = ran.clone();
    demo.action("who").run(move |_, _| {
        extension.borrow_mut().push("extension");
        heca_grid_ui::Handled::Yes
    });
    let rejected = ran.clone();
    demo.service("probe", |_| Ok(Quiet))
        .action(demo.action("who"), move |_, _, _| {
            rejected.borrow_mut().push("service");
            ActionResult::Done(None)
        });
    let mut server = started_as(ServerKind::Standalone);
    let reply = call(&mut server, "demo.who");
    let window = super::service_tests::attached(&mut server);
    window
        .send(ClientMsg::Invoke {
            intent: Intent::new("demo.who"),
        })
        .unwrap();
    server.pump(Instant::now());
    assert_eq!(*ran.borrow(), ["extension", "extension"]);
    assert_eq!(reply, "ok");
}

#[test]
fn a_dock_address_cannot_redirect_a_service_to_an_attached_window() {
    let _seen = declare();
    let mut server = started_as(ServerKind::Standalone);
    let _window = super::service_tests::attached(&mut server);
    for line in [
        "demo.mine --dock workspaces",
        "demo.mine @seat=workspaces",
        "demo.plain --dock notes",
    ] {
        let answer = call(&mut server, line);
        assert!(answer.starts_with("error:"), "{line}: {answer}");
    }
}
