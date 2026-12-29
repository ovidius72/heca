//! Native windows against a real server: prompts kept across session switches, the daemon a plain
//! window starts, and the dialogs of a session's lifecycle. Each opens windows, so each is ignored
//! and run explicitly on a desktop.
#![cfg(unix)]

mod common;
use common::{Server, headless::*};
use serde_json::{Value, json};
use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

struct AutoStartedServer<'a>(&'a Path);
impl Drop for AutoStartedServer<'_> {
    fn drop(&mut self) {
        let _ = isolated_command(self.0).arg("--kill-server").output();
    }
}

#[track_caller]
fn wait_for_sessions(root: &Path, mut accept: impl FnMut(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let output = isolated_command(root)
            .args(["--sessions", "--json"])
            .output()
            .unwrap();
        if output.status.success()
            && let Ok(sessions) = serde_json::from_slice::<Value>(&output.stdout)
            && accept(&sessions)
        {
            return sessions;
        }
        assert!(
            Instant::now() < deadline,
            "session directory did not reach the expected state: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn wait_for_window_exit(window: &mut Server) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = window.0.try_wait().unwrap() {
            assert!(status.success(), "window exited unsuccessfully: {status}");
            return;
        }
        assert!(Instant::now() < deadline, "window did not close");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn native_window(root: &Path, arguments: &[&str]) -> Server {
    Server(
        isolated_command(root)
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    )
}

#[test]
#[ignore = "opens a native window; run explicitly on a desktop"]
fn switching_a_native_session_does_not_move_its_shell_prompt() {
    check_native_prompt(
        |_| "PROMPT='%F{cyan}%~ on branch a-long-session-test-branch%f\n> '\n".into(),
        None,
    );
}

#[test]
#[ignore = "opens a native window and requires Starship; run explicitly on a desktop"]
fn switching_a_starship_session_does_not_add_blank_prompt_rows() {
    let init = Command::new("starship")
        .args(["init", "zsh"])
        .output()
        .expect("Starship must be installed");
    assert!(init.status.success());
    let init = String::from_utf8(init.stdout).unwrap();
    check_native_prompt(
        move |root| {
            std::fs::write(root.join("home/starship.toml"),
            "add_newline = true\nformat = \"project with a long directory on branch session-switch-verification\\n$character\"\n[character]\nsuccess_symbol = '> '\n").unwrap();
            format!("export STARSHIP_CONFIG=$HOME/starship.toml\n{init}\n")
        },
        Some(1),
    );
}

fn check_native_prompt(zshrc: impl FnOnce(&Path) -> String, leading_rows: Option<usize>) {
    let (root, _server, path) = start_server_with(
        "/bin/zsh",
        "[settings]\nshell_integration=true\nwindow_width=900\nwindow_height=900\n[font.size]\nterminal=13\nui=15\n[appearance.pane]\nborder_style='bracketed'\nborder_width=2\nborder_radius=4\n[appearance.terminal]\npadding=0\n",
    );
    std::fs::write(root.path().join("home/.zshrc"), zshrc(root.path())).unwrap();
    for name in ["A", "B"] {
        control(
            &path,
            json!({"Create":{"folder":root.path().join(name),"name":name,"label":null}}),
        );
    }
    let mut window = native_window(root.path(), &["--attach", "A"]);
    wait_for_sessions(root.path(), |sessions| sessions[0]["windows"] == 1);
    std::thread::sleep(Duration::from_secs(2));
    let (mut observer, _) = attach_named(&path, json!({"AttachTo":{"name":"A"}}));
    let frame = until_frame(&mut observer, |frame| {
        screen_lines(frame)
            .iter()
            .any(|line| !line.trim().is_empty())
    });
    send(
        &mut observer,
        json!({"Terminal":{"owner":frame["owner"],"input":{"Bytes":b"uno"}}}),
    );
    let before = until_frame(&mut observer, |frame| {
        screen_lines(frame).iter().any(|line| line.contains("uno"))
    });
    if let Some(expected) = leading_rows {
        assert_eq!(
            screen_lines(&before)
                .iter()
                .position(|line| !line.trim().is_empty()),
            Some(expected),
            "initial attach added blank rows before the prompt"
        );
    }
    send(&mut observer, json!("Detach"));
    drop(observer);
    for name in ["B", "A", "B", "A"] {
        cli(root.path(), &["rpc", "command_palette", "mode=session"]);
        let selected = format!("action=session:{}", if name == "A" { 1 } else { 2 });
        cli(root.path(), &["rpc", "submit_overlay", &selected]);
        wait_for_sessions(root.path(), |sessions| {
            sessions[if name == "A" { 0 } else { 1 }]["windows"] == 1
        });
        std::thread::sleep(Duration::from_millis(200));
        if let Some(expected) = leading_rows {
            let (mut probe, _) = attach_named(&path, json!({"AttachTo":{"name":name}}));
            let frame = until_frame(&mut probe, |_| true);
            assert_eq!(
                screen_lines(&frame)
                    .iter()
                    .position(|line| !line.trim().is_empty()),
                Some(expected),
                "switching to {name} added blank rows"
            );
            send(&mut probe, json!("Detach"));
        }
    }
    let (mut observer, _) = attach_named(&path, json!({"AttachTo":{"name":"A"}}));
    let after = until_frame(&mut observer, |_| true);
    let summary = |frame: &Value| {
        json!({"cols":frame["screen"]["cols"],"rows":frame["screen"]["rows"],
        "cell":[frame["screen"]["cell_w"],frame["screen"]["cell_h"]],"cursor":frame["screen"]["cursor"],
        "text":screen_lines(frame).iter().enumerate().filter(|(_, line)| !line.trim().is_empty()).map(|(row,line)| (row,line.trim_end())).collect::<Vec<_>>()})
    };
    assert_eq!(summary(&after), summary(&before));
    assert_eq!(screen_lines(&after), screen_lines(&before));
    send(&mut observer, json!("Detach"));
    drop(observer);
    cli(root.path(), &["rpc", "detach_session"]);
    wait_for_sessions(root.path(), |sessions| {
        sessions
            .as_array()
            .unwrap()
            .iter()
            .all(|session| session["windows"] == 0)
    });
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", "action=exit"]),
        "ok\n"
    );
    wait_for_window_exit(&mut window);
}

#[test]
#[ignore = "opens native windows; run explicitly on a desktop"]
fn a_plain_window_starts_the_daemon_and_reattaches_then_follows_session_lifecycle() {
    let (root, path) = server_environment(
        "[settings]\nshell_integration=false\nwindow_width=640\nwindow_height=280\nsession_name_format='native-{number}'\n",
    );
    let _daemon = AutoStartedServer(root.path());
    assert!(!path.exists());
    let mut window = native_window(root.path(), &[]);
    let first = wait_for_sessions(root.path(), |sessions| sessions[0]["windows"] == 1);
    assert_eq!(first[0]["name"], "native-1");
    assert_eq!(
        first[0]["folder"],
        root.path()
            .join("home")
            .canonicalize()
            .unwrap()
            .to_str()
            .unwrap()
    );
    let created = control(
        &path,
        json!({"Create":{"folder":root.path().join("B"),"name":"B","label":null}}),
    );
    let duplicate = isolated_command(root.path())
        .args(["--new", "--name", "B"])
        .output()
        .unwrap();
    assert_eq!(duplicate.status.code(), Some(1));
    let error = String::from_utf8(duplicate.stderr).unwrap();
    assert!(error.contains("a session already has that name"), "{error}");
    assert!(
        !error.contains("panicked"),
        "a rejected launch must return an error, not panic: {error}"
    );
    assert_eq!(
        cli(root.path(), &["rpc", "command_palette", "mode=session"]),
        "ok\n"
    );
    let selected = format!("action=session:{}", created["Updated"]["id"]);
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", &selected]),
        "ok\n"
    );
    wait_for_sessions(root.path(), |sessions| {
        sessions[0]["windows"] == 0 && sessions[1]["windows"] == 1
    });
    assert_eq!(cli(root.path(), &["rpc", "detach_session"]), "ok\n");
    wait_for_sessions(root.path(), |sessions| sessions[1]["windows"] == 0);
    assert!(
        window.0.try_wait().unwrap().is_none(),
        "logical detach leaves a usable window"
    );
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", "action=new"]),
        "ok\n"
    );
    assert_eq!(cli(root.path(), &["rpc", "close_overlay"]), "ok\n");
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", "action=select"]),
        "ok\n"
    );
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", &selected]),
        "ok\n"
    );
    wait_for_sessions(root.path(), |sessions| sessions[1]["windows"] == 1);
    cli(root.path(), &["rpc", "detach_session"]);
    wait_for_sessions(root.path(), |sessions| sessions[1]["windows"] == 0);
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", "action=exit"]),
        "ok\n"
    );
    wait_for_window_exit(&mut window);
    let mut window = native_window(root.path(), &[]);
    let resumed = wait_for_sessions(root.path(), |sessions| sessions[1]["windows"] == 1);
    assert_eq!(
        resumed.as_array().unwrap().len(),
        2,
        "plain launch must not create another session"
    );
    let id = resumed[1]["id"].clone();
    confirmed_termination(root.path(), "B");
    wait_for_sessions(root.path(), |sessions| {
        sessions[1]["status"] == "terminated"
    });
    assert!(
        window.0.try_wait().unwrap().is_none(),
        "termination must keep its window open"
    );
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", "action=select"]),
        "ok\n"
    );
    let first_session = format!("action=session:{}", resumed[0]["id"]);
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", &first_session]),
        "ok\n"
    );
    wait_for_sessions(root.path(), |sessions| {
        sessions[0]["windows"] == 1
            && sessions[1]["windows"] == 0
            && sessions[1]["status"] == "terminated"
    });
    assert_eq!(
        cli(root.path(), &["rpc", "switch_session", "name=B"]),
        "ok\n"
    );
    wait_for_sessions(root.path(), |sessions| {
        sessions[1]["windows"] == 1 && sessions[1]["status"] == "terminated"
    });
    cli(root.path(), &["rpc", "restart_session", "session=B"]);
    let restarted = wait_for_sessions(root.path(), |sessions| sessions[1]["status"] == "active");
    assert_eq!(restarted[1]["id"], id);
    assert_eq!(restarted[1]["windows"], 1);
    control(&path, json!({"Delete":{"name":"B"}}));
    let remaining = wait_for_sessions(root.path(), |sessions| {
        sessions
            .as_array()
            .is_some_and(|sessions| sessions.len() == 1)
    });
    assert!(
        window.0.try_wait().unwrap().is_none(),
        "delete leaves the window available"
    );
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", "action=exit"]),
        "ok\n"
    );
    wait_for_window_exit(&mut window);
    assert_eq!(remaining[0]["name"], "native-1");
    assert!(
        root.path().join("B").is_dir(),
        "deletion must not remove the project folder"
    );
}

#[test]
#[ignore = "opens native windows; run explicitly on a desktop"]
fn terminated_session_dialog_restarts_or_exits_without_affecting_another_session() {
    let (root, _server, path) = start_server();
    control(
        &path,
        json!({"Create":{"folder":root.path().join("A"),"name":"A","label":null}}),
    );
    control(
        &path,
        json!({"Create":{"folder":root.path().join("B"),"name":"B","label":null}}),
    );
    let mut other = native_window(root.path(), &["--attach", "A"]);
    wait_for_sessions(root.path(), |sessions| sessions[0]["windows"] == 1);
    let mut first = native_window(root.path(), &["--attach", "B"]);
    wait_for_sessions(root.path(), |sessions| sessions[1]["windows"] == 1);
    let mut second = native_window(root.path(), &["--attach", "B"]);
    let attached = wait_for_sessions(root.path(), |sessions| sessions[1]["windows"] == 2);
    let original = attached[1]["id"].clone();

    confirmed_termination(root.path(), "B");
    let stopped = wait_for_sessions(root.path(), |sessions| {
        sessions[1]["status"] == "terminated"
    });
    assert_eq!(stopped[1]["windows"], 2);
    for window in [&mut first, &mut second, &mut other] {
        assert!(window.0.try_wait().unwrap().is_none());
    }
    // The same named action is submitted by the Dialog button and over RPC.
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", "action=restart"]),
        "ok\n"
    );
    let restarted = wait_for_sessions(root.path(), |sessions| sessions[1]["status"] == "active");
    assert_eq!(restarted[1]["id"], original);
    assert_eq!(restarted[1]["windows"], 2);
    // Close one of the test-owned windows; no untargeted RPC can choose among two clients.
    first.0.kill().unwrap();
    first.0.wait().unwrap();
    wait_for_sessions(root.path(), |sessions| sessions[1]["windows"] == 1);

    confirmed_termination(root.path(), "B");
    wait_for_sessions(root.path(), |sessions| {
        sessions[1]["status"] == "terminated"
    });
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", "action=exit"]),
        "ok\n"
    );
    wait_for_window_exit(&mut second);
    let remaining = wait_for_sessions(root.path(), |sessions| sessions[1]["windows"] == 0);
    assert_eq!(
        remaining[1]["status"], "terminated",
        "Exit detaches; it does not restart or delete"
    );
    assert_eq!(remaining[1]["id"], original);
    assert_eq!(remaining[0]["status"], "active");
    assert_eq!(remaining[0]["windows"], 1);
    assert!(other.0.try_wait().unwrap().is_none());
    control(&path, json!({"Delete":{"name":"A"}}));
    wait_for_sessions(root.path(), |sessions| {
        sessions
            .as_array()
            .is_some_and(|sessions| sessions.len() == 1)
    });
    assert!(other.0.try_wait().unwrap().is_none());
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", "action=exit"]),
        "ok\n"
    );
    wait_for_window_exit(&mut other);
}

#[test]
#[ignore = "opens a native window; run explicitly on a desktop"]
fn session_action_confirmations_cancel_without_changes_and_proceed_only_when_chosen() {
    let (root, _server, path) = start_server();
    let a = root.path().join("A");
    control(
        &path,
        json!({"Create":{"folder":a,"name":"A","label":null}}),
    );
    control(
        &path,
        json!({"Create":{"folder":root.path().join("B"),"name":"B","label":null}}),
    );
    std::fs::write(a.join("keep.txt"), "project data").unwrap();
    let mut window = native_window(root.path(), &["--attach", "A"]);
    wait_for_sessions(root.path(), |sessions| sessions[0]["windows"] == 1);
    for owner in ["terminate_session", "delete_session"] {
        let choose = format!("action={owner}");
        assert_eq!(
            cli(root.path(), &["rpc", "command_palette", "mode=command"]),
            "ok\n"
        );
        assert_eq!(
            cli(root.path(), &["rpc", "submit_overlay", &choose]),
            "ok\n"
        );
        let unchanged: Value =
            serde_json::from_str(&cli(root.path(), &["--sessions", "--json"])).unwrap();
        assert_eq!(
            unchanged[0]["status"], "active",
            "opening a confirmation must not run it"
        );
        assert_eq!(
            cli(root.path(), &["rpc", "submit_overlay", "action=cancel"]),
            "ok\n"
        );
        let canceled: Value =
            serde_json::from_str(&cli(root.path(), &["--sessions", "--json"])).unwrap();
        assert_eq!(
            canceled, unchanged,
            "Cancel must leave the session and its window untouched"
        );
        assert_eq!(
            cli(root.path(), &["rpc", "command_palette", "mode=command"]),
            "ok\n"
        );
        assert_eq!(
            cli(root.path(), &["rpc", "submit_overlay", &choose]),
            "ok\n"
        );
        assert_eq!(
            cli(root.path(), &["rpc", "submit_overlay", "action=confirm"]),
            "ok\n"
        );
        if owner == "terminate_session" {
            let stopped = wait_for_sessions(root.path(), |sessions| {
                sessions[0]["status"] == "terminated"
            });
            assert_eq!(stopped[0]["windows"], 1);
            assert_eq!(stopped[1]["status"], "active");
            assert_eq!(
                cli(root.path(), &["rpc", "submit_overlay", "action=restart"]),
                "ok\n"
            );
            wait_for_sessions(root.path(), |sessions| sessions[0]["status"] == "active");
        } else {
            let remaining = wait_for_sessions(root.path(), |sessions| {
                sessions.as_array().is_some_and(|s| s.len() == 1)
            });
            assert_eq!(remaining[0]["name"], "B");
        }
        assert_eq!(
            std::fs::read_to_string(a.join("keep.txt")).unwrap(),
            "project data"
        );
        assert!(window.0.try_wait().unwrap().is_none());
    }
    assert_eq!(
        cli(root.path(), &["rpc", "submit_overlay", "action=exit"]),
        "ok\n"
    );
    wait_for_window_exit(&mut window);
}

#[test]
#[ignore = "opens a native window; run explicitly on a desktop"]
fn losing_the_server_keeps_the_window_open_without_automatically_starting_another_daemon() {
    let (root, mut server, path) = start_server();
    control(
        &path,
        json!({"Create":{"folder":root.path().join("A"),"name":"A","label":null}}),
    );
    let mut window = native_window(root.path(), &["--attach", "A"]);
    wait_for_sessions(root.path(), |sessions| sessions[0]["windows"] == 1);
    assert_eq!(
        cli(root.path(), &["--kill-server"]).trim(),
        "heca: server stopped"
    );
    let deadline = Instant::now() + Duration::from_secs(8);
    while server.0.try_wait().unwrap().is_none() || path.exists() {
        assert!(Instant::now() < deadline, "server did not shut down");
        std::thread::sleep(Duration::from_millis(10));
    }
    // Let the event loop receive EOF; a disconnected window must not auto-start a daemon.
    std::thread::sleep(Duration::from_millis(
        heca_config::settings::ConnectionConfig::default()
            .request_timeout_ms
            .get(),
    ));
    assert!(window.0.try_wait().unwrap().is_none());
    assert!(!path.exists());
    assert_eq!(
        cli(root.path(), &["--kill-server"]).trim(),
        "heca: no server is running"
    );
}

#[test]
#[ignore = "opens a native window; run explicitly on a desktop"]
fn returning_to_a_session_types_into_its_previously_focused_pane() {
    let (root, _server, path) = start_server();
    for name in ["A", "B"] {
        control(
            &path,
            json!({"Create":{"folder":root.path().join(name),"name":name,"label":null}}),
        );
    }
    let mut window = native_window(root.path(), &["--attach", "A"]);
    wait_for_sessions(root.path(), |sessions| sessions[0]["windows"] == 1);
    for _ in 0..2 {
        assert_eq!(
            cli(root.path(), &["rpc", "spawn_command", "command=/bin/sh"]),
            "ok\n"
        );
    }
    let (mut probe, attached) = attach_named(&path, json!({"AttachTo":{"name":"A"}}));
    let panes: Vec<_> = attached["Attached"]["content"]["workspaces"][0]["columns"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|column| {
            column["panes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pane| pane["id"].clone())
        })
        .collect();
    assert_eq!(panes.len(), 3);
    let focused = panes.last().unwrap().clone();
    send(&mut probe, json!("Detach"));
    drop(probe);
    assert_eq!(
        cli(
            root.path(),
            &["rpc", "focus_pane", &format!("pane_id={focused}")]
        ),
        "ok\n"
    );
    for id in [2, 1] {
        cli(root.path(), &["rpc", "command_palette", "mode=session"]);
        cli(
            root.path(),
            &["rpc", "submit_overlay", &format!("action=session:{id}")],
        );
        wait_for_sessions(root.path(), |sessions| {
            sessions[if id == 1 { 0 } else { 1 }]["windows"] == 1
        });
    }
    let (mut probe, _) = attach_named(&path, json!({"AttachTo":{"name":"A"}}));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        cli(
            root.path(),
            &[
                "rpc",
                "terminal_run",
                "text=echo${IFS}__T522_RESTORED_FOCUS__"
            ]
        ),
        "ok\n"
    );
    let frame = until_frame(&mut probe, |frame| {
        screen_lines(frame)
            .iter()
            .map(|line| line.trim_end())
            .collect::<String>()
            .contains("__T522_RESTORED_FOCUS__")
    });
    assert_eq!(
        frame["owner"],
        json!({"Pane":focused}),
        "returning to A must restore its third pane, not its first"
    );
    send(&mut probe, json!("Detach"));
    drop(probe);
    cli(root.path(), &["rpc", "detach_session"]);
    wait_for_sessions(root.path(), |sessions| {
        sessions
            .as_array()
            .unwrap()
            .iter()
            .all(|session| session["windows"] == 0)
    });
    cli(root.path(), &["rpc", "submit_overlay", "action=exit"]);
    wait_for_window_exit(&mut window);
}
