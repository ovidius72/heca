use super::*;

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
