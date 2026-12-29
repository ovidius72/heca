//! A real shell's command feedback — completions, their sound and their acknowledgement — shared by
//! every window attached to the server.
#![cfg(unix)]

mod common;
use common::headless::*;
use serde_json::{Value, json};
use std::{
    os::unix::net::UnixStream,
    time::{Duration, Instant},
};

fn until_feedback(stream: &mut UnixStream, mut accept: impl FnMut(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        assert!(
            Instant::now() < deadline,
            "feedback did not reach the expected revision"
        );
        let message = receive(stream);
        if let Some(feedback) = message.get("Feedback")
            && accept(feedback)
        {
            return feedback.clone();
        }
    }
}

#[test]
fn real_shell_completions_and_acknowledgements_are_shared_by_all_clients() {
    let (_root, _server, path) =
        start_server_with("/bin/bash", "[settings]\nshell_integration = true\n");
    let (mut first, attached) = attach(&path);
    let session = attached["Attached"]["session"]["id"].clone();
    let pane =
        attached["Attached"]["content"]["workspaces"][0]["columns"][0]["panes"][0]["id"].clone();
    let input = |command: &str| {
        json!({"Terminal": {
            "owner": {"Pane": pane}, "input": {"Bytes": command.as_bytes()}
        }})
    };
    // The split marker cannot be satisfied by the terminal's input echo.
    send(&mut first, input("printf '__FEEDBACK_%s__\\n' READY\r"));
    until_frame(&mut first, |frame| {
        screen_lines(frame)
            .iter()
            .any(|line| line.trim() == "__FEEDBACK_READY__")
    });
    let (mut second, _) = attach(&path);
    let baseline = until(&mut second, "Feedback")["panes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|pane| pane["feedback_revision"].as_u64())
        .max()
        .unwrap_or(0);
    send(&mut first, input("sleep 0.05; false\r"));
    let latest = until_feedback(&mut first, |feedback| {
        feedback["panes"].as_array().unwrap().iter().any(|pane| {
            pane["feedback_revision"].as_u64().unwrap() > baseline && pane["status"] == "error"
        })
    });
    let event = latest["panes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["pane_id"] == pane)
        .unwrap();
    let revision = event["feedback_revision"].as_u64().unwrap();
    let mirrored = until_feedback(&mut second, |feedback| {
        feedback["panes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|pane| pane["feedback_revision"] == revision)
    });
    assert_eq!(mirrored, latest);
    send(
        &mut first,
        json!({"RequestFeedbackSound": {
            "session_id": session, "pane_id": pane, "revision": revision
        }}),
    );
    assert_eq!(until(&mut first, "FeedbackSound")["revision"], revision);
    send(
        &mut second,
        json!({"RequestFeedbackSound": {
            "session_id": session, "pane_id": pane, "revision": revision
        }}),
    );
    send(
        &mut second,
        json!({"Session": {"request_id": 55, "command": "List"}}),
    );
    loop {
        let message = receive(&mut second);
        assert!(
            message.get("FeedbackSound").is_none(),
            "another window must not repeat the sound"
        );
        if message["Sessions"]["request_id"] == 55 {
            break;
        }
    }
    send(
        &mut first,
        json!({"AcknowledgeFeedback": {
            "session_id": session, "pane_id": pane, "revision": revision
        }}),
    );
    for client in [&mut first, &mut second] {
        let seen = until_feedback(client, |feedback| {
            feedback["panes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|pane| pane["seen_through_revision"] == revision)
        });
        assert_eq!(seen["panes"][0]["feedback_revision"], revision);
    }
    let (mut third, _) = attach(&path);
    assert_eq!(
        until(&mut third, "Feedback")["panes"][0]["seen_through_revision"],
        revision
    );
    send(&mut first, input("false\r"));
    let repeated = until_feedback(&mut first, |feedback| {
        feedback["panes"][0]["feedback_revision"].as_u64().unwrap() > revision
    });
    assert_eq!(repeated["panes"][0]["status"], "error");
}
