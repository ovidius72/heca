use super::*;

impl SessionRuntime {
    /// Process the drained batch in arrival order. Return whether a terminal projection is due.
    pub(super) fn dispatch_pending(
        &mut self,
        pending: Vec<(usize, ClientMsg)>,
        now: Instant,
        detached: &mut Vec<usize>,
    ) -> bool {
        let mut publish_terminals = false;
        for (i, msg) in pending {
            if detached.contains(&i) {
                continue;
            }
            if !matches!(msg, ClientMsg::Attach | ClientMsg::Detach)
                && !matches!(self.clients[i].attachment.get(), Attachment::Attached)
            {
                detached.push(i);
                continue;
            }
            match msg {
                ClientMsg::Attach => {
                    let content = self.session.content();
                    self.clients[i].attachment.set(Attachment::Attached);
                    if self.clients[i]
                        .link
                        .send(ServerMsg::Attached {
                            session: self.info(),
                            client_id: self.clients[i].id,
                            window_ordinal: self.clients[i].window_ordinal.get(),
                            content,
                            widgets: self.state.widgets.clone(),
                        })
                        .is_err()
                    {
                        detached.push(i);
                    } else {
                        self.clients[i].attachment.set(Attachment::Attached);
                        self.clients[i].projection_pending.set(true);
                        if self.clients[i]
                            .link
                            .send(ServerMsg::Feedback {
                                session_id: self.session.id,
                                panes: self.state.feedback.snapshot(),
                            })
                            .is_err()
                        {
                            detached.push(i);
                        }
                        // The attaching (or reattaching) window gets the current notifications so
                        // its toast stack comes back exactly as the session left it — the
                        // session-wide ones plus any addressed to this window.
                        let views = self.state.visible_notifications_for(self.clients[i].id);
                        if self.clients[i]
                            .link
                            .send(ServerMsg::Notifications(views))
                            .is_err()
                        {
                            detached.push(i);
                        }
                        // The newcomer gets the current directory (the other windows), and they get
                        // it refreshed with the newcomer in it; its own title follows on its report.
                        detached.extend(self.publish_windows());
                        publish_terminals = true;
                    }
                }
                ClientMsg::Detach => detached.push(i),
                // Routed by the server loop, which owns them; never queued to a session.
                ClientMsg::AttachTo { .. }
                | ClientMsg::Session { .. }
                | ClientMsg::LeaveSession
                | ClientMsg::ServiceResync { .. } => detached.push(i),
                ClientMsg::Act {
                    mut action,
                    asker,
                    request_id,
                    terminal_owner,
                } => {
                    if !matches!(self.clients[i].attachment.get(), Attachment::Attached)
                        || !ServerState::runs(action.kind())
                    {
                        detached.push(i);
                        continue;
                    }
                    let (name, args) = crate::actions::describe(&action);
                    if let Err(reason) = self.window_may(self.clients[i].id, &name, &args) {
                        crate::server::services::refused(&name, reason);
                        // The window is waiting on this request: answer it, with nothing changed.
                        if let Some(request_id) = request_id
                            && self.clients[i]
                                .link
                                .send(ServerMsg::Reply {
                                    request_id,
                                    changes: Vec::new(),
                                })
                                .is_err()
                        {
                            detached.push(i);
                        }
                        continue;
                    }
                    if let Some(owner) = terminal_owner {
                        let Some(id) = self.state.backends.find_owner(&owner) else {
                            let refusal = crate::server::Refusal::TerminalUnavailable;
                            let message = match request_id {
                                Some(request_id) => ServerMsg::Reply {
                                    request_id,
                                    changes: vec![Change::Refused(refusal)],
                                },
                                None => ServerMsg::Refused(refusal),
                            };
                            if self.clients[i].link.send(message).is_err() {
                                detached.push(i);
                            }
                            continue;
                        };
                        match &mut action {
                            crate::input::WmAction::TerminalRun { terminal, .. }
                            | crate::input::WmAction::TerminalKill { terminal, .. } => {
                                *terminal = Some(id.0)
                            }
                            crate::input::WmAction::TerminalRenameTo { terminal, .. } => {
                                *terminal = id.0.to_string()
                            }
                            _ => {}
                        }
                    }
                    let changes = self.act(action, asker);
                    match request_id {
                        Some(request_id) => {
                            detached.extend(self.broadcast_except(&changes, Some(i)));
                            if self.clients[i]
                                .link
                                .send(ServerMsg::Reply {
                                    request_id,
                                    changes,
                                })
                                .is_err()
                            {
                                detached.push(i);
                            }
                        }
                        None => detached.extend(self.broadcast(&changes)),
                    }
                    publish_terminals = true;
                }
                ClientMsg::EnsureTerminal { owner, spec, cell } => {
                    if !crate::server::stream::valid_grid(
                        spec.grid.0,
                        spec.grid.1,
                        cell,
                        1.0,
                        self.connection.max_terminal_cells.get(),
                    ) {
                        detached.push(i);
                        continue;
                    }
                    if self.state.terminals().start(owner, spec, cell).is_err() {
                        detached.push(i);
                    }
                    publish_terminals = true;
                }
                ClientMsg::Terminal { owner, input } => {
                    if let crate::server::wire::terminal::ProcessInput::Resize {
                        cols,
                        rows,
                        cell,
                        scale,
                    } = &input
                        && !crate::server::stream::valid_grid(
                            *cols,
                            *rows,
                            *cell,
                            *scale,
                            self.connection.max_terminal_cells.get(),
                        )
                    {
                        detached.push(i);
                        continue;
                    }
                    self.state.process_input(self.clients[i].id, &owner, input);
                    publish_terminals = true;
                }
                ClientMsg::Viewport { owner, offset } => {
                    if let Some((frame, images)) = self.state.viewport(&owner, offset) {
                        for image in images {
                            self.images.insert(image.id, image);
                        }
                        if self.clients[i]
                            .link
                            .send(ServerMsg::Terminal(std::sync::Arc::new(frame)))
                            .is_err()
                        {
                            detached.push(i);
                        }
                    }
                }
                ClientMsg::RpcReply { request_id, answer } => {
                    self.clients[i].reply_rpc(request_id, answer);
                }
                ClientMsg::Notify(command) => {
                    // The window that asked is the originator, so an originator-only card is
                    // resolved to this client's id before the store ever sees it.
                    let changes = self
                        .state
                        .execute(command.into_server_action(self.clients[i].id), now);
                    detached.extend(self.publish_notifications(&changes));
                }
                ClientMsg::NotificationHistory => {
                    // Answered to the window that asked, with what that window is meant to see.
                    let records = self.state.notification_history_for(self.clients[i].id);
                    if self.clients[i]
                        .link
                        .send(ServerMsg::NotificationHistory(records))
                        .is_err()
                    {
                        detached.push(i);
                    }
                }
                ClientMsg::AcknowledgeFeedback {
                    session_id,
                    pane_id,
                    revision,
                } => {
                    if session_id == self.session.id {
                        self.state.feedback.acknowledge(pane_id, revision);
                    }
                }
                ClientMsg::RequestFeedbackSound {
                    session_id,
                    pane_id,
                    revision,
                } => {
                    if session_id == self.session.id
                        && self.state.feedback.claim_sound(pane_id, revision)
                    {
                        let _ = self.clients[i].link.send(ServerMsg::FeedbackSound {
                            session_id,
                            pane_id,
                            revision,
                        });
                    }
                }
                ClientMsg::Reload => {
                    let changes = self.reload_config(now);
                    // Colours may have changed without the screens' versions moving.
                    self.published.clear();
                    detached.extend(self.publish_notifications(&changes));
                    publish_terminals = true;
                }
                ClientMsg::Invoke { intent } => {
                    if let Err(reason) =
                        self.window_may(self.clients[i].id, &intent.action, &intent.args)
                    {
                        crate::server::services::refused(&intent.action, reason);
                        continue;
                    }
                    if self.services.borrow().owns(&intent.action) {
                        let reply = crate::server::services::Reply::Window {
                            action: intent.action.clone(),
                        };
                        self.services.borrow_mut().invoke(
                            self.service_ref_for(i),
                            &Call::local(Some(self.clients[i].id)),
                            self.config.as_deref(),
                            &intent,
                            reply,
                        );
                        continue;
                    }
                    crate::chrome::window::signals::sync_pane_runtime_state(
                        &self.session,
                        &self.store.panes,
                    );
                    match self.registry.execute_server_dynamic(
                        &intent.action,
                        self.store.clone(),
                        &intent,
                    ) {
                        Some(intents) => {
                            if self.clients[i]
                                .link
                                .send(ServerMsg::Dispatch { intents })
                                .is_err()
                            {
                                detached.push(i);
                            }
                        }
                        None => detached.push(i),
                    }
                }
                ClientMsg::ImageInfo { id } => {
                    let message = match self.images.get(&id) {
                        Some(image) => {
                            let info = crate::server::wire::image::ImageInfo::of(image);
                            match info.validate(self.connection.max_image_bytes.get()) {
                                Ok(()) => ServerMsg::ImageInfo(info),
                                Err(error) => ServerMsg::ResourceUnavailable {
                                    id,
                                    reason: error.to_string(),
                                },
                            }
                        }
                        None => ServerMsg::ResourceUnavailable {
                            id,
                            reason: "image is no longer available".into(),
                        },
                    };
                    if self.clients[i].link.send(message).is_err() {
                        detached.push(i);
                    }
                }
                ClientMsg::ImageChunk { id, frame, offset } => {
                    let message = match self.images.get(&id).map(|image| {
                        crate::server::wire::image::chunk(
                            image,
                            frame,
                            offset,
                            self.connection.max_frame_bytes.get(),
                        )
                    }) {
                        Some(Ok(chunk)) => ServerMsg::ImageChunk(chunk),
                        Some(Err(error)) => ServerMsg::ResourceUnavailable {
                            id,
                            reason: error.to_string(),
                        },
                        None => ServerMsg::ResourceUnavailable {
                            id,
                            reason: "image is no longer available".into(),
                        },
                    };
                    if self.clients[i].link.send(message).is_err() {
                        detached.push(i);
                    }
                }
                ClientMsg::Read {
                    request_id,
                    owner,
                    start,
                    end,
                    cols,
                    query,
                } => {
                    let rows = end
                        .checked_sub(start)
                        .and_then(|rows| rows.checked_add(1))
                        .and_then(|rows| usize::try_from(rows).ok());
                    if !rows.is_some_and(|rows| {
                        cols > 0
                            && rows.checked_mul(cols).is_some_and(|cells| {
                                cells <= self.connection.max_terminal_cells.get()
                            })
                    }) {
                        detached.push(i);
                        continue;
                    }
                    let backend = self
                        .state
                        .backends
                        .find_owner(&owner)
                        .and_then(|id| self.state.backends.get_by_id(id));
                    let data = match query {
                        Some(query) => crate::server::wire::terminal::ReadData::Matches(
                            backend.map_or_else(Vec::new, |backend| {
                                backend.search_stable_range(&query, cols, start, end)
                            }),
                        ),
                        None => crate::server::wire::terminal::ReadData::Lines(
                            backend.map_or_else(Vec::new, |backend| {
                                backend.lines_in_stable_range(start, end, cols)
                            }),
                        ),
                    };
                    if self.clients[i]
                        .link
                        .send(ServerMsg::Read {
                            request_id,
                            start,
                            data,
                        })
                        .is_err()
                    {
                        detached.push(i);
                    }
                }
                ClientMsg::ReportWindowTitle(title) => {
                    // Attributed to the stamped connection, never a client-named id. A new window
                    // reports right after attaching, so this is also its join into the directory.
                    *self.clients[i].title.borrow_mut() = Some(title);
                    detached.extend(self.publish_windows());
                }
                ClientMsg::Follow { target } => {
                    self.clients[i].follows.set(target);
                    detached.extend(self.refresh_follow());
                    // Mirror at once from the leader's last known view, so following is not blank
                    // until the leader next moves.
                    if let Some(leader) = target
                        && let Some(view) = self
                            .clients
                            .iter()
                            .find(|c| c.id == leader)
                            .and_then(|c| c.view.borrow().clone())
                        && self.clients[i]
                            .link
                            .send(ServerMsg::FollowView(view))
                            .is_err()
                    {
                        detached.push(i);
                    }
                }
                ClientMsg::ReportView(view) => {
                    let leader = self.clients[i].id;
                    *self.clients[i].view.borrow_mut() = Some(view.clone());
                    self.last_view = Some(view.clone());
                    detached.extend(self.relay_follow_view(leader, &view));
                }
                ClientMsg::ReportPresence { workspace, pane } => {
                    // Turn a per-window view change into stream events, each tagged with the window.
                    let window = self.clients[i].id;
                    self.last_focus = Some(crate::server::persist::Focus { workspace, pane });
                    let previous = self.clients[i].presence.replace(Some((workspace, pane)));
                    let (prev_workspace, prev_pane) = match previous {
                        Some((workspace, pane)) => (Some(workspace), Some(pane)),
                        None => (None, None),
                    };
                    if prev_workspace != Some(workspace) {
                        self.events
                            .emit(&crate::server::StreamEvent::Workspace { window, workspace });
                    }
                    if prev_pane != Some(pane) {
                        self.events.emit(&crate::server::StreamEvent::Focus {
                            window,
                            workspace,
                            pane,
                        });
                    }
                }
            }
        }
        publish_terminals
    }
}
