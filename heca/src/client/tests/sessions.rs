use super::*;

#[test]
fn selection_sends_the_rpc_answer_before_attach_and_discards_old_terminal_requests() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let incoming = Arc::new(Mutex::new(VecDeque::new()));
    let mut client = client(RecordingLink {
        sent: sent.clone(),
        incoming: incoming.clone(),
    });
    let old_outbox = client.outbox.clone();
    client.switch_session("B".into()).unwrap();
    client.reply_rpc(9, "ok".into());
    old_outbox.send(ClientMsg::Reload);
    client.poll().unwrap();
    let messages = sent.lock().unwrap();
    assert_eq!(messages.len(), 2);
    assert!(
        matches!(&messages[0], ClientMsg::RpcReply { request_id: 9, answer } if answer == "ok")
    );
    assert!(matches!(&messages[1], ClientMsg::AttachTo { name } if name == "B"));
    drop(messages);
    incoming.lock().unwrap().push_back(ServerMsg::Attached {
        session: info(2, "B"),
        client_id: 1,
        window_ordinal: 2,
        content: Session::new(SessionId(2), Default::default()).content(),
        widgets: Default::default(),
    });
    incoming
        .lock()
        .unwrap()
        .push_back(ServerMsg::ProjectionReady {
            session_id: SessionId(2),
        });
    let update = client.poll().unwrap();
    assert!(update.session_attached);
    assert_eq!(client.session.id, SessionId(2));
    old_outbox.send(ClientMsg::Reload);
    assert!(
        old_outbox.check().is_err(),
        "old views must not send into the new session"
    );
    assert!(client.outbox.check().is_ok());
    assert!(!client.switching);
}

#[test]
fn closing_a_window_flushes_its_rpc_answer_before_detaching() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let client = client(RecordingLink {
        sent: sent.clone(),
        incoming: Default::default(),
    });
    client.reply_rpc(17, "ok".into());
    drop(client);
    let messages = sent.lock().unwrap();
    assert!(
        matches!(&messages[0], ClientMsg::RpcReply { request_id: 17, answer } if answer == "ok")
    );
    assert!(matches!(&messages[1], ClientMsg::Detach));
}

#[test]
fn reconnecting_with_the_same_session_id_does_not_keep_old_feedback_acknowledgements() {
    use crate::server::feedback::PaneFeedback;
    use heca_core::layout::PaneId;
    let chrome = crate::chrome::SharedChromeState::headless();
    let agents = heca_config::settings::AgentsConfig::default();
    let feedback = |revision| PaneFeedback {
        pane_id: PaneId(7),
        feedback_revision: revision,
        seen_through_revision: 0,
        status: "error".into(),
    };
    let mut client = client(RecordingLink {
        sent: Default::default(),
        incoming: Default::default(),
    });
    client.feedback.receive(vec![feedback(42)]);
    client.sync_feedback(Some(PaneId(7)), &chrome.panes, &agents, 8000, false);
    client.failed = true;
    let old_outbox = client.outbox.clone();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let link = RecordingLink {
        sent: sent.clone(),
        incoming: Arc::new(Mutex::new(VecDeque::from([
            ServerMsg::Attached {
                session: info(1, "A"),
                client_id: 9,
                window_ordinal: 4,
                content: Session::new(SessionId(1), Default::default()).content(),
                widgets: Default::default(),
            },
            ServerMsg::Feedback {
                session_id: SessionId(1),
                panes: vec![feedback(1)],
            },
            ServerMsg::ProjectionReady {
                session_id: SessionId(1),
            },
        ]))),
    };
    let (_send, ready) = mpsc::sync_channel(1);
    client.reconnect_link(Box::new(link), &ready).unwrap();
    assert!(client.poll().unwrap().session_attached);
    assert_eq!(client.client_id, 9);
    assert_eq!(client.window_ordinal, 4);
    client.sync_feedback(Some(PaneId(7)), &chrome.panes, &agents, 8000, false);
    client.poll().unwrap();
    old_outbox.send(ClientMsg::Reload);
    assert!(old_outbox.check().is_err());
    drop(client);
    let messages = sent.lock().unwrap();
    assert!(matches!(&messages[0], ClientMsg::AttachTo { name } if name == "A"));
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, ClientMsg::AcknowledgeFeedback { revision: 1, .. }))
    );
    assert!(
        !messages
            .iter()
            .any(|m| matches!(m, ClientMsg::AcknowledgeFeedback { revision: 42, .. }))
    );
}

#[test]
fn failed_reconnect_keeps_the_intended_session_without_fallback() {
    for reply in [
        ServerMsg::Sessions {
            request_id: 0,
            result: Err("session not found".into()),
        },
        ServerMsg::Attached {
            session: info(2, "another-session"),
            client_id: 9,
            window_ordinal: 1,
            content: Session::new(SessionId(2), Default::default()).content(),
            widgets: Default::default(),
        },
    ] {
        let mut client = client(RecordingLink {
            sent: Default::default(),
            incoming: Default::default(),
        });
        client.failed = true;
        let sent = Arc::new(Mutex::new(Vec::new()));
        let link = RecordingLink {
            sent: sent.clone(),
            incoming: Arc::new(Mutex::new(VecDeque::from([reply]))),
        };
        let (_send, ready) = mpsc::sync_channel(1);
        assert!(client.reconnect_link(Box::new(link), &ready).is_err());
        assert!(client.failed);
        assert_eq!(client.session, info(1, "A"));
        assert!(client.outbox.check().is_ok());
        assert!(
            matches!(sent.lock().unwrap().as_slice(), [ClientMsg::AttachTo { name }] if name == "A")
        );
    }
}

#[test]
fn session_projection_is_not_presented_between_attach_and_the_last_snapshot() {
    let incoming = Arc::new(Mutex::new(VecDeque::new()));
    let mut client = client(RecordingLink {
        sent: Default::default(),
        incoming: incoming.clone(),
    });
    incoming.lock().unwrap().push_back(ServerMsg::Attached {
        session: info(2, "B"),
        client_id: 1,
        window_ordinal: 2,
        content: Session::new(SessionId(2), Default::default()).content(),
        widgets: Default::default(),
    });
    assert!(client.poll().unwrap().session_attached);
    assert!(
        !client.projection_ready(),
        "an attach alone must not expose an incomplete frame"
    );
    incoming
        .lock()
        .unwrap()
        .push_back(ServerMsg::ProjectionReady {
            session_id: SessionId(1),
        });
    client.poll().unwrap();
    assert!(
        !client.projection_ready(),
        "another session cannot finish this snapshot"
    );
    use heca_core::backend::PaneBackend;
    let owner = TerminalOwner::Pane(heca_core::layout::PaneId(7));
    let backend = heca_core::backend::FakeBackend::new(20, 6);
    let frame = crate::server::wire::terminal::TerminalFrame {
        id: 1,
        owner: owner.clone(),
        title: "shell".into(),
        display_title: None,
        spec: TerminalSpec {
            program: crate::app::backend_store::Program::Shell,
            cwd: None,
            grid: (20, 6),
        },
        screen: backend.terminal_snapshot().unwrap().to_wire(),
        damage: TerminalDamage::Full,
        runtime: Default::default(),
        mouse_grabbed: false,
    };
    incoming
        .lock()
        .unwrap()
        .push_back(ServerMsg::Terminal(Arc::new(frame)));
    client.poll().unwrap();
    assert!(
        !client.projection_ready(),
        "an early terminal snapshot must not end the batch"
    );
    assert!(client.backends.find_owner(&owner).is_some());
    incoming
        .lock()
        .unwrap()
        .push_back(ServerMsg::ProjectionReady {
            session_id: SessionId(2),
        });
    let update = client.poll().unwrap();
    assert!(client.projection_ready());
    assert!(
        update.effects.has_data,
        "completing the snapshot must wake rendering"
    );
}

#[test]
fn incomplete_projection_times_out_instead_of_freezing_rendering_forever() {
    let mut client = client(RecordingLink {
        sent: Default::default(),
        incoming: Default::default(),
    });
    client.reset_projection();
    assert!(!client.projection_ready());
    assert_eq!(client.next_wake(), client.projection_deadline);
    client.projection_deadline = Some(Instant::now());
    assert_eq!(client.poll().err().unwrap().kind(), io::ErrorKind::TimedOut);
    assert!(
        client.projection_ready(),
        "the disconnected-session dialog must still render"
    );
    assert!(client.next_wake().is_none());
}

#[test]
fn terminating_an_incomplete_projection_allows_the_unavailable_dialog_to_render() {
    let incoming = Arc::new(Mutex::new(VecDeque::new()));
    let mut client = client(RecordingLink {
        sent: Default::default(),
        incoming: incoming.clone(),
    });
    client.reset_projection();
    let mut stopped = info(1, "A");
    stopped.status = SessionStatus::Terminated;
    incoming
        .lock()
        .unwrap()
        .push_back(ServerMsg::SessionTerminated { session: stopped });
    assert!(client.poll().unwrap().session_terminated);
    assert!(client.projection_ready());
}

#[test]
fn destination_reload_is_not_lost_while_its_projection_is_loading() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut client = client(RecordingLink {
        sent: sent.clone(),
        incoming: Default::default(),
    });
    client.reset_projection();
    client.reload();
    client.poll().unwrap();
    assert!(!client.projection_ready());
    drop(client);
    assert!(matches!(
        sent.lock().unwrap().first(),
        Some(ClientMsg::Reload)
    ));
}

/// **A window moved off a session that went knows where it came from** — the server's
/// `SessionLeft` is held until the `Attached` that follows it, so the window can say "A terminated,
/// now on B" and is never shown the session dialog.
#[test]
fn a_window_moved_off_a_closed_session_knows_which_one_and_is_not_asked() {
    let incoming = Arc::new(Mutex::new(VecDeque::new()));
    let mut client = client(RecordingLink {
        sent: Default::default(),
        incoming: incoming.clone(),
    });
    {
        let mut queue = incoming.lock().unwrap();
        queue.push_back(ServerMsg::SessionLeft {
            name: "A".into(),
            deleted: false,
        });
        queue.push_back(ServerMsg::Attached {
            session: info(2, "B"),
            client_id: 1,
            window_ordinal: 1,
            content: Session::new(SessionId(2), Default::default()).content(),
            widgets: Default::default(),
        });
    }
    let update = client.poll().unwrap();
    assert!(update.session_attached);
    assert!(!update.session_terminated, "never asked what to do");
    assert_eq!(update.left_session, Some(("A".to_string(), false)));
    assert_eq!(client.session.id, SessionId(2));
    incoming.lock().unwrap().push_back(ServerMsg::Attached {
        session: info(3, "C"),
        client_id: 1,
        window_ordinal: 1,
        content: Session::new(SessionId(3), Default::default()).content(),
        widgets: Default::default(),
    });
    assert_eq!(
        client.poll().unwrap().left_session,
        None,
        "said once: an ordinary switch afterwards says nothing"
    );
}

/// **The title follows a rename** — the session list the server sends after a rename carries the
/// new name, and the window's title (and what it reports to the server) is formatted again from it.
#[test]
fn renaming_the_windows_session_retitles_the_window() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let incoming = Arc::new(Mutex::new(VecDeque::new()));
    let mut client = client(RecordingLink {
        sent: sent.clone(),
        incoming: incoming.clone(),
    });
    client.title_fmt = "{session}".into();
    client.retitle().unwrap();
    assert_eq!(client.title, "A");
    let mut renamed = info(1, "work");
    renamed.status = SessionStatus::Active;
    incoming.lock().unwrap().push_back(ServerMsg::Sessions {
        request_id: 0,
        result: Ok(crate::server::sessions::SessionReply::List(vec![renamed])),
    });
    client.poll().unwrap();
    assert_eq!(client.title, "work");
    assert!(
        sent.lock()
            .unwrap()
            .iter()
            .any(|m| matches!(m, ClientMsg::ReportWindowTitle(t) if t == "work")),
        "the server's window directory hears the new title"
    );
}

/// **A session switch waits for the frame without what the choice closed** — the window holds its
/// last picture while the other session loads, so the selection is sent only once a frame drawn
/// after the choice is on screen (or, if none comes, when a request would time out).
#[test]
fn a_held_switch_is_sent_only_after_a_frame_is_on_screen() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut client = client(RecordingLink {
        sent: sent.clone(),
        incoming: Default::default(),
    });
    let attach_sent = |sent: &Arc<Mutex<Vec<ClientMsg>>>| {
        sent.lock()
            .unwrap()
            .iter()
            .any(|m| matches!(m, ClientMsg::AttachTo { name } if name == "B"))
    };
    client.switch_session("B".into()).unwrap();
    client.hold_selection_for_a_frame();
    client.poll().unwrap();
    assert!(!attach_sent(&sent), "held until a frame is on screen");
    assert!(
        client.next_wake().is_some(),
        "and the window wakes at the latest moment"
    );
    client.frame_presented();
    client.poll().unwrap();
    assert!(attach_sent(&sent), "sent once the frame is shown");
}

/// **`last_session` goes back to the session shown before, by id** — a session this window
/// attached away from is remembered, under its name as it is now (a rename does not lose it), and
/// switching back makes the other one the last.
#[test]
fn the_last_session_is_the_one_shown_before_under_its_current_name() {
    let incoming = Arc::new(Mutex::new(VecDeque::new()));
    let mut client = client(RecordingLink {
        sent: Default::default(),
        incoming: incoming.clone(),
    });
    assert_eq!(client.last_session_name(), None, "nothing visited before");
    incoming.lock().unwrap().push_back(ServerMsg::Attached {
        session: info(2, "B"),
        client_id: 1,
        window_ordinal: 1,
        content: Session::new(SessionId(2), Default::default()).content(),
        widgets: Default::default(),
    });
    client.poll().unwrap();
    client.sessions = vec![info(1, "A renamed"), info(2, "B")];
    assert_eq!(client.last_session_name().as_deref(), Some("A renamed"));
}
