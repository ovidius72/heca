//! Named sessions over the real socket and command line: created, switched, terminated, restarted,
//! deleted and named, each the way a user does it.
#![cfg(unix)]

mod common;
use common::headless::*;
use serde_json::{Value, json};
use std::os::unix::net::UnixStream;

#[test]
fn command_line_termination_requires_explicit_acceptance_and_honors_target_config() {
    let (root, _server, path) = start_server();
    let project = root.path().join("A");
    control(
        &path,
        json!({"Create":{"folder":project,"name":"A","label":null}}),
    );
    control(
        &path,
        json!({"Create":{"folder":root.path().join("B"),"name":"B","label":null}}),
    );
    for answer in ["", "\n", "n\n", "N\n", "no\n", "yes\n", "Terminate\n"] {
        let output = cli_with_input(root.path(), &["--kill", "A"], answer);
        assert!(output.status.success());
        assert!(output.stdout.is_empty());
        let prompt = String::from_utf8(output.stderr).unwrap();
        assert!(
            prompt.contains("session \"A\"") && prompt.contains("Confirm? [y/N]:"),
            "{prompt}"
        );
        let sessions: Value =
            serde_json::from_str(&cli(root.path(), &["--sessions", "--json"])).unwrap();
        assert_eq!(
            sessions[0]["status"], "active",
            "{answer:?} must not terminate the session"
        );
    }
    assert_eq!(confirmed_termination(root.path(), "A"), "ok\n");
    control(&path, json!({"Restart":{"name":"A"}}));
    std::fs::create_dir_all(project.join(".heca")).unwrap();
    std::fs::write(
        project.join(".heca/config.toml"),
        "[confirm]\nterminate_session=false\n",
    )
    .unwrap();
    let trusted = isolated_command(root.path())
        .current_dir(&project)
        .arg("--trust")
        .output()
        .unwrap();
    assert!(trusted.status.success());
    let disabled = cli_with_input(root.path(), &["--kill", "A"], "");
    assert!(
        disabled.status.success(),
        "{}",
        String::from_utf8_lossy(&disabled.stderr)
    );
    assert_eq!(disabled.stdout, b"ok\n");
    assert!(
        !String::from_utf8(disabled.stderr)
            .unwrap()
            .contains("Confirm? [y/N]:")
    );
    let sessions: Value =
        serde_json::from_str(&cli(root.path(), &["--sessions", "--json"])).unwrap();
    assert_eq!(sessions[0]["status"], "terminated");
    assert_eq!(sessions[1]["status"], "active");
}

#[test]
fn session_switch_projection_ends_after_its_terminal_frames_on_the_socket() {
    let (root, _server, path) = start_server();
    for name in ["A", "B"] {
        control(
            &path,
            json!({"Create":{"folder":root.path().join(name),"name":name,"label":null}}),
        );
    }
    let (mut client, first) = attach_named(&path, json!({"AttachTo":{"name":"A"}}));
    let check = |client: &mut UnixStream, attached: &Value| {
        let pane = &attached["content"]["workspaces"][0]["columns"][0]["panes"][0]["id"];
        let mut snapshot = false;
        loop {
            let message = receive(client);
            if message["Terminal"]["owner"]["Pane"] == *pane {
                snapshot = true;
            }
            if let Some(ready) = message.get("ProjectionReady") {
                assert_eq!(ready["session_id"], attached["session"]["id"]);
                assert!(
                    snapshot,
                    "the renderer must have its pane snapshot before presentation resumes"
                );
                break;
            }
        }
    };
    check(&mut client, &first["Attached"]);
    for name in ["B", "A", "B"] {
        send(&mut client, json!({"AttachTo":{"name":name}}));
        let attached = until(&mut client, "Attached");
        assert_eq!(attached["client_id"], first["Attached"]["client_id"]);
        assert_eq!(attached["session"]["name"], name);
        check(&mut client, &attached);
    }
}

#[test]
fn named_sessions_switch_terminate_restart_and_delete_over_the_real_socket() {
    let (root, _server, path) = start_server();
    assert_eq!(
        serde_json::from_str::<Value>(&cli(root.path(), &["--sessions", "--json"])).unwrap(),
        json!([])
    );
    let a_folder = root.path().join("A");
    let b_folder = root.path().join("B");
    control(
        &path,
        json!({"Create":{"folder":a_folder,"name":"A","label":"extension-owned"}}),
    );
    control(
        &path,
        json!({"Create":{"folder":b_folder,"name":"B","label":null}}),
    );
    std::fs::write(a_folder.join("keep.txt"), "project data").unwrap();
    let (mut a, attached) = attach_named(&path, json!({"AttachTo":{"name":"A"}}));
    let (mut mirror, _) = attach_named(&path, json!({"AttachTo":{"name":"A"}}));
    let (mut b, _) = attach_named(&path, json!({"AttachTo":{"name":"B"}}));
    let original = attached["Attached"]["session"]["id"].clone();
    let list: Value = serde_json::from_str(&cli(root.path(), &["--sessions", "--json"])).unwrap();
    assert_eq!(list[0]["windows"], 2);
    assert_eq!(list[1]["windows"], 1);
    assert_eq!(list[0]["label"], "extension-owned");
    let rpc_list: Value =
        serde_json::from_str(&cli(root.path(), &["rpc", "list_sessions"])).unwrap();
    assert_eq!(
        rpc_list, list,
        "RPC queries must not be forwarded to a client window"
    );
    assert_eq!(
        cli(
            root.path(),
            &["rpc", "rename_session_to", "session=B", "name=B-renamed"]
        ),
        "ok\n"
    );
    assert_eq!(
        cli(
            root.path(),
            &["rpc", "rename_session_to", "session=B-renamed", "name=B"]
        ),
        "ok\n"
    );
    let command = "printf '__REPLAY_%s__\\n' 'two words'; sleep 10";
    send(
        &mut a,
        json!({"EnsureTerminal":{"owner":{"Named":"test.original"},
        "spec":{"program":{"Command":command},"cwd":a_folder,"grid":[80,24]},"cell":[8.0,14.0]}}),
    );
    let original_process = until_frame(&mut a, |frame| {
        frame["owner"]["Named"] == "test.original"
            && screen_lines(frame)
                .iter()
                .any(|line| line.contains("__REPLAY_two words__"))
    });
    assert_eq!(confirmed_termination(root.path(), "A"), "ok\n");
    // Both windows on A move to the most recent running session, B, told why first.
    for window in [&mut a, &mut mirror] {
        let left = until(window, "SessionLeft");
        assert_eq!(left["name"], "A");
        assert_eq!(left["deleted"], false);
        assert_eq!(until(window, "Attached")["session"]["name"], "B");
    }
    let list: Value = serde_json::from_str(&cli(root.path(), &["--sessions", "--json"])).unwrap();
    assert_eq!(list[0]["status"], "terminated", "A is kept for Restart");
    control(&path, json!({"Restart":{"name":"A"}}));
    for window in [&mut a, &mut mirror] {
        send(window, json!({"AttachTo":{"name":"A"}}));
        let back = until(window, "Attached");
        assert_eq!(back["session"]["id"], original);
        assert_eq!(back["session"]["status"], "active");
    }
    let restarted_process = until_frame(&mut a, |frame| {
        frame["owner"]["Named"] == "test.original"
            && screen_lines(frame)
                .iter()
                .any(|line| line.contains("__REPLAY_two words__"))
    });
    assert_ne!(
        restarted_process["id"], original_process["id"],
        "restart must launch a new process from the original command"
    );
    send(&mut a, json!({"AttachTo":{"name":"B"}}));
    assert_eq!(until(&mut a, "Attached")["session"]["name"], "B");
    control(&path, json!({"Delete":{"name":"A"}}));
    let left = until(&mut mirror, "SessionLeft");
    assert_eq!(left["name"], "A");
    assert_eq!(left["deleted"], true);
    assert_eq!(until(&mut mirror, "Attached")["session"]["name"], "B");
    send(&mut mirror, json!("Detach"));
    let list: Value = serde_json::from_str(&cli(root.path(), &["--sessions", "--json"])).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["name"], "B");
    assert_eq!(list[0]["windows"], 2);
    assert_eq!(
        std::fs::read_to_string(a_folder.join("keep.txt")).unwrap(),
        "project data"
    );
    send(&mut b, json!({"AttachTo":{"name":"B"}}));
    assert_eq!(until(&mut b, "Attached")["session"]["name"], "B");
}

#[test]
fn automatic_session_names_use_the_selected_projects_trusted_configuration() {
    let (root, _server, path) = start_server_with(
        "/bin/sh",
        "[settings]\nshell_integration=false\nsession_name_format='root-{number}'\n",
    );
    let project = root.path().join("project");
    std::fs::create_dir_all(project.join(".heca")).unwrap();
    std::fs::write(
        project.join(".heca/config.toml"),
        "[settings]\nsession_name_format='project-{number}'\n",
    )
    .unwrap();
    let trusted = isolated_command(root.path())
        .current_dir(&project)
        .arg("--trust")
        .output()
        .unwrap();
    assert!(
        trusted.status.success(),
        "{}",
        String::from_utf8_lossy(&trusted.stderr)
    );
    let created = control(
        &path,
        json!({"Create":{"folder":project,"name":null,"label":null}}),
    );
    assert_eq!(created["Updated"]["name"], "project-1");
    assert_eq!(
        created["Updated"]["folder"],
        project.canonicalize().unwrap().to_str().unwrap()
    );
    let other = control(
        &path,
        json!({"Create":{"folder":root.path().join("other"),"name":null,"label":null}}),
    );
    assert_eq!(
        other["Updated"]["name"], "root-2",
        "a project's override must not leak into another session"
    );
}
