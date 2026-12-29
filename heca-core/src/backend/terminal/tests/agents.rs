//! Live opt-in must reach the terminal that was already open before project trust.

use super::*;
use crate::agent::{AgentDrivers, AgentOptions, TerminalNotification, tests::ExternalDriver};
use crate::backend::terminal::osc::OscEvent;

fn options(enabled: bool) -> AgentOptions {
    let mut drivers = AgentDrivers::new();
    if enabled {
        drivers.register(ExternalDriver::new("demo")).unwrap();
    }
    AgentOptions {
        drivers,
        max_report_bytes: 1024,
        channel_capacity: 8,
        launch_timeout: Duration::from_secs(5),
        launcher: std::env::current_exe().unwrap(),
        launched_status: String::new(),
    }
}

#[cfg(unix)]
#[test]
fn enabling_reporting_reaches_the_existing_terminal_and_replays_its_latest_status() {
    let _serial = shell_test_guard();
    let mut backend = TerminalBackend::with_command(
        80,
        24,
        8.0,
        16.0,
        "cat",
        TerminalBackendOptions {
            agents: Some(options(false)),
            shell_override: Some(TEST_SHELL.into()),
            ..Default::default()
        },
    )
    .unwrap();
    let process = backend.pty.child_pid();
    let bin = backend.agent_session.as_ref().unwrap().bin();
    backend.apply_osc_event(OscEvent::Program("demo-agent".into()));
    backend.apply_osc_event(OscEvent::Notification(TerminalNotification {
        code: 9,
        payload: "demo:working".into(),
    }));
    assert!(
        backend.runtime().agent.is_none(),
        "disabled reporting remains silent"
    );
    backend.reload_agent_config(Some(options(true))).unwrap();
    assert_eq!(backend.runtime().agent.unwrap().status.as_str(), "working");
    assert_eq!(
        backend.take_agent_updates().len(),
        1,
        "one real transition reaches subscribers"
    );
    assert_eq!(
        backend.pty.child_pid(),
        process,
        "the existing process stays alive"
    );
    assert_eq!(backend.agent_session.as_ref().unwrap().bin(), bin);
    assert!(
        bin.join("demo-agent").exists(),
        "the existing shell's private PATH entry now resolves the enabled launcher"
    );

    backend.reload_agent_config(Some(options(false))).unwrap();
    assert!(backend.runtime().agent.is_none());
    assert_eq!(backend.take_agent_updates(), [None]);
    assert!(
        !bin.join("demo-agent").exists(),
        "disabled integrations leave no launch wrapper"
    );
    backend.apply_osc_event(OscEvent::CommandFinished(0));
    backend.reload_agent_config(Some(options(true))).unwrap();
    assert!(
        backend.runtime().agent.is_none(),
        "a finished command's report must not return on enable"
    );

    backend.apply_osc_event(OscEvent::Program("demo-agent".into()));
    backend.apply_osc_event(OscEvent::Notification(TerminalNotification {
        code: 9,
        payload: "demo:working".into(),
    }));
    backend.process_input(b"\x04");
    assert!(pump_backend_until(&mut backend, |backend| backend.exited));
    backend.reload_agent_config(Some(options(true))).unwrap();
    assert!(
        backend.runtime().agent.is_none(),
        "a reaped process cannot regain an agent status"
    );
}

/// **Input the pane passes on marks the agent's run as typed into** — text, a paste, a key — and the
/// mark outlasts the program's later reports and a reload of reporting, until the run ends.
#[cfg(unix)]
#[test]
fn input_marks_the_agent_s_run_as_typed_into_until_the_run_ends() {
    let _serial = shell_test_guard();
    let mut backend = TerminalBackend::with_command(
        80,
        24,
        8.0,
        16.0,
        "cat",
        TerminalBackendOptions {
            agents: Some(options(true)),
            shell_override: Some(TEST_SHELL.into()),
            ..Default::default()
        },
    )
    .unwrap();
    let report = |backend: &mut TerminalBackend, status: &str| {
        backend.apply_osc_event(OscEvent::Notification(TerminalNotification {
            code: 9,
            payload: format!("demo:{status}"),
        }));
    };
    let typed = |backend: &TerminalBackend| backend.runtime().agent.unwrap().typed_into();
    let key = crate::backend::BackendKeyEvent {
        code: crate::backend::BackendKeyCode::Char('y'),
        modifiers: Default::default(),
    };
    for input in [
        &(|backend: &mut TerminalBackend| backend.process_input(b"x")) as &dyn Fn(&mut _),
        &|backend: &mut TerminalBackend| backend.paste("hello"),
        &|backend: &mut TerminalBackend| assert!(backend.process_key_event(&key)),
    ] {
        backend.apply_osc_event(OscEvent::Program("demo-agent".into()));
        report(&mut backend, "waiting_input");
        assert!(!typed(&backend), "a run starts untouched");
        input(&mut backend);
        assert!(typed(&backend));
        report(&mut backend, "working");
        backend.reload_agent_config(Some(options(true))).unwrap();
        assert!(typed(&backend), "kept across reports and a reload");
        backend.apply_osc_event(OscEvent::CommandFinished(0));
    }
}
