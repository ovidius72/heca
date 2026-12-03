use super::*;
use crate::server::sessions::{SessionInfo, SessionStatus};
use heca_core::layout::{Session, SessionId};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

struct RecordingLink {
    sent: Arc<Mutex<Vec<ClientMsg>>>,
    incoming: Arc<Mutex<VecDeque<ServerMsg>>>,
}

impl ClientLink for RecordingLink {
    fn send(&self, message: ClientMsg) -> io::Result<()> {
        self.sent.lock().unwrap().push(message);
        Ok(())
    }
    fn poll(&self) -> io::Result<Option<ServerMsg>> {
        Ok(self.incoming.lock().unwrap().pop_front())
    }
}

fn info(id: u64, name: &str) -> SessionInfo {
    SessionInfo {
        key: None,
        id: SessionId(id),
        name: name.into(),
        folder: None,
        label: None,
        status: SessionStatus::Active,
        windows: 1,
        agents: 0,
    }
}

#[test]
fn terminal_title_snapshots_peer_changes_and_own_replies_use_owner_identity() {
    use crate::app::backend_store::Program;
    use crate::server::wire::terminal::TerminalFrame;
    use heca_core::backend::PaneBackend;
    let incoming = Arc::new(Mutex::new(VecDeque::new()));
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut client = client(RecordingLink {
        incoming: incoming.clone(),
        sent: sent.clone(),
    });
    client
        .backends
        .id_for(TerminalOwner::Named("unrelated".into()));
    let owner = TerminalOwner::Named("demo.logs".into());
    let backend = heca_core::backend::FakeBackend::new(20, 6);
    incoming
        .lock()
        .unwrap()
        .push_back(ServerMsg::Terminal(Arc::new(TerminalFrame {
            id: 90,
            owner: owner.clone(),
            title: "program title".into(),
            display_title: Some("Logs".into()),
            spec: TerminalSpec {
                program: Program::Shell,
                cwd: None,
                grid: (20, 6),
            },
            screen: backend.terminal_snapshot().unwrap().to_wire(),
            damage: TerminalDamage::Full,
            runtime: Default::default(),
            mouse_grabbed: false,
        })));
    client.poll().unwrap();
    let local = client.backends.find_owner(&owner).unwrap();
    assert_ne!(local.0, 90);
    assert_eq!(client.backends.custom_title(local), Some("Logs"));
    for action in ["terminal_rename", "terminal_rename_to"] {
        for reference in ["90", "demo.logs"] {
            let mut intent = crate::chrome::Intent::new(action)
                .arg("terminal", crate::chrome::PropValue::Text(reference.into()));
            if action == "terminal_rename_to" {
                intent = intent.arg("name", crate::chrome::PropValue::Text("Updated".into()));
            }
            client.normalize_server_intent(&mut intent).unwrap();
            assert_eq!(
                intent.args.get("terminal"),
                Some(&crate::chrome::PropValue::Int(local.0 as i64))
            );
        }
        for missing in ["demo.missing", "Logs", "9999"] {
            let mut intent = crate::chrome::Intent::new(action)
                .arg("terminal", crate::chrome::PropValue::Text(missing.into()));
            if action == "terminal_rename_to" {
                intent = intent.arg("name", crate::chrome::PropValue::Text("Updated".into()));
            }
            assert!(
                client.normalize_server_intent(&mut intent).is_err(),
                "{missing}"
            );
        }
    }
    incoming
        .lock()
        .unwrap()
        .push_back(ServerMsg::Changed(Change::TerminalTitleChanged {
            owner: owner.clone(),
            title: Some("Peer label".into()),
        }));
    client.poll().unwrap();
    assert_eq!(client.backends.custom_title(local), Some("Peer label"));
    let window = heca_core::layout::testing::Windowed::with_shape(&[&[&[1]]]);
    let asker = Asker::seen_through(window.l(), None, (10.0, 20.0));
    client.act(
        WmAction::TerminalRenameTo {
            terminal: "demo.logs".into(),
            name: "Mine".into(),
        },
        asker,
        "terminal_rename_to".into(),
        window.l().before(),
    );
    incoming.lock().unwrap().push_back(ServerMsg::Reply {
        request_id: 1,
        changes: vec![Change::TerminalTitleChanged {
            owner: owner.clone(),
            title: Some("Mine".into()),
        }],
    });
    client.poll().unwrap();
    assert_eq!(client.backends.custom_title(local), Some("Mine"));
    assert!(sent.lock().unwrap().iter().any(|message| matches!(message,
        ClientMsg::Act { terminal_owner: Some(found), .. } if found == &owner)));
}

pub(super) fn client(link: impl ClientLink + 'static) -> ClientState {
    let connection = heca_config::settings::ConnectionConfig::default();
    let wake = ServerWaker::new(|| {});
    let (outbox, requests) = outbox::channel(wake.clone());
    ClientState {
        client_id: 1,
        window_ordinal: 1,
        title: "A".into(),
        title_fmt: "{folder}".into(),
        title_fmt_numbered: "{folder} #{number}".into(),
        title_server: String::new(),
        followed: false,
        following: None,
        feedback: Default::default(),
        session: info(1, "A"),
        sessions: Vec::new(),
        servers: Vec::new(),
        notification_history: None,
        left: None,
        previous_session: None,
        backends: BackendStore::new(),
        widgets: Default::default(),
        programs: Rc::new(ProgramsConfig::default()),
        link: Box::new(link),
        local: None,
        data: Default::default(),
        outbox,
        requests,
        pending: HashMap::new(),
        next_request: 1,
        images: Default::default(),
        image_limit: connection.max_image_bytes.get(),
        reads: Default::default(),
        failed: false,
        switching: false,
        detached: false,
        pending_selection: None,
        hold_selection: None,
        projection_deadline: None,
        wake,
        connection,
    }
}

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
    let chrome = crate::chrome::SharedChromeState::new(
        heca_grid_ui::Length::ZERO,
        heca_grid_ui::Length::ZERO,
    );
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

#[test]
fn recreating_a_terminal_view_never_restores_its_original_launch_grid() {
    use crate::server::wire::terminal::{ProcessInput, TerminalFrame};
    use heca_core::backend::PaneBackend;
    for grid in [(37, 40), (136, 20)] {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let owner = TerminalOwner::Pane(heca_core::layout::PaneId(7));
        let backend = heca_core::backend::FakeBackend::new(grid.0, grid.1);
        let incoming = Arc::new(Mutex::new(VecDeque::from([ServerMsg::Terminal(Arc::new(
            TerminalFrame {
                id: 1,
                owner: owner.clone(),
                title: "shell".into(),
                display_title: None,
                spec: TerminalSpec {
                    program: crate::app::backend_store::Program::Shell,
                    cwd: None,
                    grid: (80, 24),
                },
                screen: backend.terminal_snapshot().unwrap().to_wire(),
                damage: TerminalDamage::Full,
                runtime: Default::default(),
                mouse_grabbed: false,
            },
        ))])));
        let mut client = client(RecordingLink {
            sent: sent.clone(),
            incoming,
        });
        client.poll().unwrap();
        let id = client.backends.find_owner(&owner).unwrap();
        assert_eq!(
            client.backends.spec_of(id).unwrap().grid,
            (80, 24),
            "the original launch spec stays unchanged"
        );
        client.terminal_view(id, 2.0).unwrap();
        client
            .backends
            .get_mut_by_id(id)
            .unwrap()
            .set_size(grid.0, grid.1);
        client.poll().unwrap();
        drop(client);
        let messages = sent.lock().unwrap();
        let sizes: Vec<_> = messages
            .iter()
            .filter_map(|message| match message {
                ClientMsg::Terminal {
                    input: ProcessInput::Resize { cols, rows, .. },
                    ..
                } => Some((*cols, *rows)),
                _ => None,
            })
            .collect();
        assert_eq!(
            sizes,
            vec![grid],
            "reattach must preserve the live grid, not briefly restore 80x24"
        );
    }
}

#[test]
fn a_terminal_without_a_received_screen_still_uses_its_launch_grid() {
    use heca_core::backend::PaneBackend;
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut client = client(RecordingLink {
        sent: sent.clone(),
        incoming: Default::default(),
    });
    let spec = TerminalSpec {
        program: crate::app::backend_store::Program::Shell,
        cwd: None,
        grid: (80, 24),
    };
    let mut view = terminal::TerminalView::new(
        TerminalOwner::Pane(heca_core::layout::PaneId(7)),
        &spec,
        client.data.clone(),
        client.outbox.clone(),
        (8.0, 14.0),
    );
    view.set_scale_factor(2.0);
    client.poll().unwrap();
    drop(client);
    assert!(matches!(
        sent.lock().unwrap().first(),
        Some(ClientMsg::Terminal {
            input: crate::server::wire::terminal::ProcessInput::Resize {
                cols: 80,
                rows: 24,
                ..
            },
            ..
        })
    ));
}

#[test]
fn changing_terminal_geometry_invalidates_its_retained_picture() {
    use heca_core::backend::PaneBackend;
    let client = client(RecordingLink {
        sent: Default::default(),
        incoming: Default::default(),
    });
    let spec = TerminalSpec {
        program: crate::app::backend_store::Program::Shell,
        cwd: None,
        grid: (80, 24),
    };
    let mut view = terminal::TerminalView::new(
        TerminalOwner::Pane(heca_core::layout::PaneId(7)),
        &spec,
        client.data.clone(),
        client.outbox.clone(),
        (8.0, 14.0),
    );
    assert_eq!(view.take_terminal_damage(), TerminalDamage::Full);
    assert_eq!(view.take_terminal_damage(), TerminalDamage::None);
    view.set_cell_size(9.0, 16.0);
    assert_eq!(
        view.take_terminal_damage(),
        TerminalDamage::Full,
        "new cell metrics change the picture before a server reply"
    );
    view.set_cell_size(9.0, 16.0);
    assert_eq!(view.take_terminal_damage(), TerminalDamage::None);
    view.set_size(90, 30);
    assert_eq!(view.take_terminal_damage(), TerminalDamage::Full);
    view.set_size(90, 30);
    assert_eq!(view.take_terminal_damage(), TerminalDamage::None);
    view.set_scale_factor(2.0);
    assert_eq!(view.take_terminal_damage(), TerminalDamage::Full);
    view.set_scale_factor(2.0);
    assert_eq!(view.take_terminal_damage(), TerminalDamage::None);
}

#[test]
fn pending_terminal_geometry_is_sent_as_one_final_resize() {
    use heca_core::backend::PaneBackend;
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut client = client(RecordingLink {
        sent: sent.clone(),
        incoming: Default::default(),
    });
    let spec = TerminalSpec {
        program: crate::app::backend_store::Program::Shell,
        cwd: None,
        grid: (80, 24),
    };
    let mut view = terminal::TerminalView::new(
        TerminalOwner::Pane(heca_core::layout::PaneId(7)),
        &spec,
        client.data.clone(),
        client.outbox.clone(),
        (8.0, 14.0),
    );
    view.set_scale_factor(2.0);
    view.set_cell_size(9.0, 16.0);
    view.set_size(90, 30);
    client.poll().unwrap();
    drop(client);
    let messages = sent.lock().unwrap();
    let messages: Vec<_> = messages
        .iter()
        .filter(|msg| !matches!(msg, ClientMsg::Detach))
        .collect();
    assert_eq!(
        messages.len(),
        1,
        "intermediate metrics must not resize the running shell"
    );
    assert!(matches!(&messages[0], ClientMsg::Terminal {
        input: crate::server::wire::terminal::ProcessInput::Resize { cols: 90, rows: 30, cell, scale: 2.0 }, ..
    } if *cell == (9.0, 16.0)));
}

#[test]
fn logical_detach_keeps_rpc_working_and_allows_explicit_session_selection() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let incoming = Arc::new(Mutex::new(VecDeque::new()));
    let mut client = client(RecordingLink {
        sent: sent.clone(),
        incoming: incoming.clone(),
    });
    client.detach_session().unwrap();
    client.reply_rpc(8, "ok".into());
    client.poll().unwrap();
    {
        let messages = sent.lock().unwrap();
        assert!(matches!(
            &messages[0],
            ClientMsg::RpcReply { request_id: 8, .. }
        ));
        assert!(matches!(&messages[1], ClientMsg::LeaveSession));
    }
    incoming
        .lock()
        .unwrap()
        .push_back(ServerMsg::SessionDetached { id: SessionId(1) });
    let update = client.poll().unwrap();
    assert!(update.session_detached && !update.session_deleted);
    assert!(client.detached && client.projection_ready());
    client.reply_rpc(9, "still here".into());
    client.switch_session("B".into()).unwrap();
    client.poll().unwrap();
    drop(client);
    let messages = sent.lock().unwrap();
    assert!(matches!(
        &messages[2],
        ClientMsg::RpcReply { request_id: 9, .. }
    ));
    assert!(matches!(&messages[3], ClientMsg::AttachTo { name } if name == "B"));
}

/// A frame of the terminal `owner` runs, with `title` so two frames differ.
fn terminal_frame(owner: &TerminalOwner, title: &str) -> ServerMsg {
    use heca_core::backend::PaneBackend;
    let backend = heca_core::backend::FakeBackend::new(20, 6);
    ServerMsg::Terminal(Arc::new(crate::server::wire::terminal::TerminalFrame {
        id: 1,
        owner: owner.clone(),
        title: title.into(),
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
    }))
}

/// A client holding one terminal that has had its first frame, and the terminal's id.
fn client_with_a_terminal() -> (
    ClientState,
    Arc<Mutex<VecDeque<ServerMsg>>>,
    TerminalOwner,
    crate::chrome::panes::terminal::TerminalId,
) {
    let incoming = Arc::new(Mutex::new(VecDeque::new()));
    let mut client = client(RecordingLink {
        sent: Default::default(),
        incoming: incoming.clone(),
    });
    let owner = TerminalOwner::Pane(heca_core::layout::PaneId(7));
    incoming
        .lock()
        .unwrap()
        .push_back(terminal_frame(&owner, "one"));
    client.poll().unwrap();
    let id = client.backends.find_owner(&owner).unwrap();
    (client, incoming, owner, id)
}

/// **A terminal on screen that nothing has drawn yet wakes the loop for what it was sent, once.**
///
/// Every view starts needing a paint. That is not new data: counting it as data kept the loop
/// drawing for a view no frame ever collects, forever.
#[test]
fn a_terminal_wakes_the_loop_once_for_what_it_was_sent_and_not_again() {
    let (mut client, incoming, owner, id) = client_with_a_terminal();
    let on_screen = std::collections::HashSet::from([id]);
    assert!(
        client.poll_views(&on_screen).has_data,
        "its first frame is news"
    );
    for _ in 0..5 {
        assert!(
            !client.poll_views(&on_screen).has_data,
            "nothing new, nothing to draw for"
        );
    }
    incoming
        .lock()
        .unwrap()
        .push_back(terminal_frame(&owner, "two"));
    client.poll().unwrap();
    assert!(
        client.poll_views(&on_screen).has_data,
        "more output is news"
    );
    assert!(!client.poll_views(&on_screen).has_data);
}

/// **Output in a pane nobody is looking at does not draw a frame**, and is on screen the moment it is shown.
#[test]
fn output_in_a_terminal_that_is_not_on_screen_wakes_nothing() {
    let (mut client, incoming, owner, id) = client_with_a_terminal();
    let nowhere = std::collections::HashSet::new();
    assert!(!client.poll_views(&nowhere).has_data);
    incoming
        .lock()
        .unwrap()
        .push_back(terminal_frame(&owner, "two"));
    let update = client.poll().unwrap();
    assert!(
        !update.effects.has_data,
        "receiving a frame is not a reason to draw"
    );
    assert!(!client.poll_views(&nowhere).has_data);
    let (_, damage) = client.terminal_view(id, 1.0).unwrap();
    assert_eq!(
        damage,
        TerminalDamage::Full,
        "what arrived meanwhile is painted once it is shown"
    );
}

/// **A new size still gets its repaint**: the next time the terminal is drawn, in full, and the
/// loop is told once.
#[test]
fn a_new_size_is_painted_on_the_next_draw_and_wakes_the_loop_once() {
    let (mut client, _incoming, _owner, id) = client_with_a_terminal();
    let on_screen = std::collections::HashSet::from([id]);
    client.poll_views(&on_screen);
    assert_eq!(
        client.terminal_view(id, 1.0).unwrap().1,
        TerminalDamage::Full
    );
    assert_eq!(
        client.terminal_view(id, 1.0).unwrap().1,
        TerminalDamage::None
    );
    assert!(!client.poll_views(&on_screen).has_data);

    client.backends.get_mut_by_id(id).unwrap().set_size(90, 30);
    assert!(
        client.poll_views(&on_screen).has_data,
        "the resize asks for a frame"
    );
    assert!(
        !client.poll_views(&on_screen).has_data,
        "once, not until something draws"
    );
    assert_eq!(
        client.terminal_view(id, 1.0).unwrap().1,
        TerminalDamage::Full
    );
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
