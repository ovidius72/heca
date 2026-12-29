//! Real binary, real socket and real PTY: the session must survive client teardown, and the
//! socket speaks to windows, tools and old clients as it should.
#![cfg(unix)]

mod common;
use common::headless::*;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    time::Duration,
};

#[test]
fn a_real_headless_session_keeps_its_process_and_history_after_detach() {
    let (_dir, mut server, path) = start_server();
    // The text RPC protocol and framed attach protocol share this exact listener.
    let mut rpc = UnixStream::connect(&path).unwrap();
    rpc.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    rpc.write_all(b"describe-action split_horizontal\n")
        .unwrap();
    let mut answer = String::new();
    rpc.read_to_string(&mut answer).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&answer).unwrap()["name"],
        "split_horizontal"
    );

    let (mut client, attached) = attach(&path);
    let pane =
        attached["Attached"]["content"]["workspaces"][0]["columns"][0]["panes"][0]["id"].clone();
    let owner = json!({"Pane": pane});
    // Split the printed markers so terminal echo cannot satisfy these assertions.
    let command = "printf '__T544_%s__%s\\n' PID \"$$\"; sleep 1; i=0; while [ \"$i\" -lt 90 ]; do printf '__T544_ROW_%s__\\n' \"$i\"; i=$((i+1)); done; sleep 1; printf '__T544_%s__\\n' FINISH\r";
    send(
        &mut client,
        json!({"Terminal":{"owner":owner,"input":{"Bytes":command.as_bytes()}}}),
    );
    let first = until_frame(&mut client, |frame| {
        screen_lines(frame)
            .iter()
            .any(|line| line.trim().starts_with("__T544_PID__"))
    });
    let process = screen_lines(&first)
        .into_iter()
        .find_map(|line| {
            line.trim()
                .strip_prefix("__T544_PID__")
                .map(|s| s.trim().to_owned())
        })
        .unwrap();
    assert!(
        process.parse::<u32>().is_ok(),
        "not a process id: {process}"
    );
    let terminal = first["id"].clone();
    send(&mut client, json!("Detach"));
    drop(client);
    assert!(
        server.0.try_wait().unwrap().is_none(),
        "detach ended the server"
    );

    let (mut client, again) = attach(&path);
    assert_eq!(
        again["Attached"]["content"],
        attached["Attached"]["content"]
    );
    let finished = until_frame(&mut client, |frame| {
        screen_lines(frame)
            .iter()
            .any(|line| line.trim() == "__T544_FINISH__")
    });
    assert_eq!(
        finished["id"], terminal,
        "reattach started another terminal"
    );
    assert!(
        finished["screen"]["scrollback_rows"].as_u64().unwrap()
            > finished["screen"]["rows"].as_u64().unwrap()
    );
    send(
        &mut client,
        json!({"Viewport":{"owner":owner,"offset":usize::MAX}}),
    );
    let history = until_frame(&mut client, |frame| {
        frame["screen"]["viewport_offset"].as_u64().unwrap() > 0
    });
    assert!(
        screen_lines(&history)
            .iter()
            .any(|line| line.contains(&format!("__T544_PID__{process}"))),
        "original process output was lost from history"
    );
    assert!(server.0.try_wait().unwrap().is_none());
}

/// A server started like `start_server`, its stderr kept in a file so a test can read what it said.
fn start_logged_server() -> (
    tempfile::TempDir,
    common::Server,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    let (dir, path) = server_environment(
        "[settings]\nshell_integration = false\nwindow_width = 640\nwindow_height = 280\n",
    );
    let log = dir.path().join("server.stderr");
    let mut command = isolated_command(dir.path());
    command
        .env("RUST_BACKTRACE", "1")
        .stderr(std::fs::File::create(&log).unwrap());
    let server = serve(command, &path);
    (dir, server, path, log)
}

/// **Asking for the notification history over the real socket**, as a window does: with nothing in
/// it, and with one notification dismissed and one still on screen. The server answers, stays up and
/// says nothing on stderr; the window is never disconnected.
#[test]
fn the_notification_history_is_answered_over_the_real_socket() {
    let (_dir, mut server, path, log) = start_logged_server();
    let (mut client, _) = attach(&path);

    send(&mut client, json!("NotificationHistory"));
    let empty = until(&mut client, "NotificationHistory");
    assert_eq!(empty, json!([]), "nothing raised yet");

    // Raise two the way a window does (`heca rpc notify` raises through the window, which a headless
    // server has none of), dismiss the first, and ask again.
    let draft = |title: &str| {
        json!({"title": title, "body": "the whole body", "source": {"kind": "app", "id": null},
        "severity": "warning", "lifecycle": {"lifetime": "sticky", "dismissible": true}, "explicit_lifetime": true,
        "dedup_key": null, "actions": [], "audience": "session"})
    };
    send(&mut client, json!({"Notify":{"Raise": draft("first")}}));
    send(&mut client, json!({"Notify":{"Raise": draft("second")}}));
    send(&mut client, json!({"Notify":"DismissLast"}));
    send(&mut client, json!("NotificationHistory"));
    let records = until(&mut client, "NotificationHistory");
    let titles: Vec<(&str, &str)> = records
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["view"]["title"].as_str().unwrap(),
                r["standing"].as_str().map_or("archived", |s| s),
            )
        })
        .collect();
    assert_eq!(
        titles.iter().map(|t| t.0).collect::<Vec<_>>(),
        ["second", "first"],
        "{records}"
    );
    assert_eq!(records[0]["view"]["body"], "the whole body");

    assert!(server.0.try_wait().unwrap().is_none(), "the server ended");
    let stderr = std::fs::read_to_string(&log).unwrap();
    assert!(
        !stderr.contains("panicked"),
        "the server panicked:\n{stderr}"
    );
    // The same window can still talk to it.
    send(&mut client, json!("NotificationHistory"));
    assert_eq!(
        until(&mut client, "NotificationHistory")
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

/// **`heca::socket` talks to a real server**: it attaches with the version this heca speaks and
/// receives the attach answer, and it runs an action line — what a probe or a tool outside heca uses
/// instead of writing the protocol by hand.
#[test]
fn the_public_socket_client_attaches_and_runs_an_action_line() {
    let (_root, _server, path) = start_server();
    let limits = heca_config::settings::ConnectionConfig::default();
    let mut window = heca::socket::Attached::open(&path, &limits).unwrap();
    window.wait_at_most(Some(Duration::from_secs(5))).unwrap();
    window.send(&json!("Attach")).unwrap();
    let attached = window
        .receive()
        .unwrap()
        .expect("the server answers the attach");
    assert!(attached.get("Attached").is_some(), "{attached}");
    let sessions: Value =
        serde_json::from_str(&heca::socket::request(&path, "list_sessions", &limits).unwrap())
            .unwrap();
    assert!(sessions.is_array() || sessions.is_object(), "{sessions}");
}

/// **An old client is told its version is refused**, in a line it can read — not left to read the
/// refusal as a broken frame, which is how a probe that wrote the preface by hand failed.
#[test]
fn an_old_clients_attach_is_refused_by_version() {
    let (_root, _server, path) = start_server();
    let mut old = UnixStream::connect(&path).unwrap();
    old.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    old.write_all(b"@heca-attach 1\n").unwrap();
    let mut answer = String::new();
    let _ = old.read_to_string(&mut answer);
    assert!(answer.starts_with("@heca-attach refused"), "{answer}");
}
