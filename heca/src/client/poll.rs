use super::*;

impl ClientState {
    pub(crate) fn poll(&mut self) -> io::Result<Update> {
        if self.failed {
            return Ok(Update::default());
        }
        let result = self.poll_connected();
        if result.is_err() {
            self.failed = true;
        }
        result
    }

    fn poll_connected(&mut self) -> io::Result<Update> {
        self.outbox.check()?;
        for message in outbox::drain(&self.requests) {
            let allowed_detached = matches!(&message, ClientMsg::Session { .. })
                || matches!(&message, ClientMsg::Act { action, .. } if crate::server::sessions::owns(action.kind()));
            let allowed = !self.switching && (!self.detached || allowed_detached);
            if allowed || matches!(message, ClientMsg::RpcReply { .. }) {
                self.link.send(message)?;
            }
        }
        if self
            .hold_selection
            .is_none_or(|until| Instant::now() >= until)
            && let Some(selection) = self.pending_selection.take()
        {
            self.hold_selection = None;
            self.link.send(selection)?;
        }
        if let Some(server) = &mut self.local {
            server.pump();
        }
        let mut update = Update::default();
        while let Some(message) = self.link.poll()? {
            match message {
                ServerMsg::Attached {
                    session,
                    client_id,
                    window_ordinal,
                    content,
                    widgets,
                } => {
                    update = Update::default();
                    if session.id != self.session.id {
                        self.feedback = Default::default();
                    }
                    self.reset_projection();
                    self.widgets = Rc::new(widgets);
                    self.detached = false;
                    if session.id != self.session.id {
                        self.notification_history = None;
                        self.previous_session = Some(self.session.id);
                    }
                    self.session = session;
                    self.client_id = client_id;
                    self.window_ordinal = window_ordinal;
                    self.retitle()?;
                    update.content = Some(content);
                    update.session_attached = true;
                    update.left_session = self.left.take();
                }
                ServerMsg::Content { content, widgets } => {
                    if *self.widgets != widgets {
                        self.widgets = Rc::new(widgets);
                    }
                    update.content = Some(content);
                }
                ServerMsg::Windows {
                    session_id,
                    windows,
                } => {
                    if session_id == self.session.id {
                        update.windows = Some(windows);
                    }
                }
                ServerMsg::Followed { active } => self.followed = active,
                ServerMsg::FollowView(view) => update.follow_view = Some(view),
                ServerMsg::ProjectionReady { session_id } => {
                    if session_id == self.session.id {
                        self.projection_deadline = None;
                        update.effects.has_data = true;
                    }
                }
                ServerMsg::Sessions { request_id, result } => match result {
                    Ok(crate::server::sessions::SessionReply::List(sessions)) => {
                        if self
                            .pending
                            .get(&request_id)
                            .is_some_and(|pending| matches!(pending.action, WmAction::ListSessions))
                        {
                            update.intents.push(
                                crate::chrome::Intent::new("command_palette")
                                    .arg("mode", crate::chrome::PropValue::Text("session".into())),
                            );
                        }
                        if let Some(current) = sessions
                            .iter()
                            .find(|session| session.id == self.session.id)
                        {
                            self.session = current.clone();
                            self.retitle()?;
                        }
                        self.sessions = sessions;
                    }
                    Ok(crate::server::sessions::SessionReply::Updated(session)) => {
                        if self.pending.get(&request_id).is_some_and(|pending| {
                            matches!(pending.action, WmAction::CreateSession { .. })
                        }) {
                            self.switch_session(session.name.clone())?;
                        }
                        if session.id == self.session.id {
                            self.session = session;
                            self.retitle()?;
                        }
                    }
                    Ok(crate::server::sessions::SessionReply::Deleted(_)) => {}
                    Ok(crate::server::sessions::SessionReply::Servers(servers)) => {
                        if self
                            .pending
                            .get(&request_id)
                            .is_some_and(|pending| matches!(pending.action, WmAction::ListServers))
                        {
                            update.intents.push(
                                crate::chrome::Intent::new("command_palette")
                                    .arg("mode", crate::chrome::PropValue::Text("server".into())),
                            );
                        }
                        self.servers = servers;
                    }
                    Err(error) => {
                        self.switching = false;
                        update.errors.push(error);
                    }
                },
                ServerMsg::SessionTerminated { session } => {
                    self.projection_deadline = None;
                    self.switching = false;
                    self.session = session;
                    self.pending.clear();
                    update.session_terminated = true;
                }
                ServerMsg::SessionLeft { name, deleted } => self.left = Some((name, deleted)),
                ServerMsg::SessionDeleted { id } | ServerMsg::SessionDetached { id } => {
                    if id == self.session.id {
                        let deleted = matches!(message, ServerMsg::SessionDeleted { .. });
                        self.reset_projection();
                        self.projection_deadline = None;
                        self.detached = true;
                        self.window_ordinal = 0;
                        self.feedback = Default::default();
                        update = Update::default();
                        update.session_deleted = deleted;
                        update.session_detached = !deleted;
                    }
                }
                ServerMsg::Notifications(views) => update.notifications = Some(views),
                ServerMsg::NotificationHistory(records) => {
                    // Keep the answer for the palette's notifications mode and say it has come: the
                    // window opens the palette on it directly. It is not routed as a new action —
                    // the request was already judged by the policy, and `command_palette` is refused
                    // while a palette or a floating pane has the screen, which is exactly when a
                    // typed `!` asks.
                    self.notification_history = Some(records);
                    update.notification_history_answered = true;
                }
                ServerMsg::Feedback { session_id, panes } => {
                    if session_id == self.session.id {
                        self.feedback.receive(panes);
                        update.effects.has_data = true;
                    }
                }
                ServerMsg::FeedbackSound {
                    session_id,
                    pane_id,
                    revision,
                } => {
                    if session_id == self.session.id {
                        self.feedback.grant_sound(pane_id, revision);
                        update.effects.has_data = true;
                    }
                }
                ServerMsg::Changed(change) => update.changes.push(change),
                ServerMsg::Refused(reason) => update.changes.push(Change::Refused(reason)),
                ServerMsg::Reply {
                    request_id,
                    changes,
                } => {
                    if let Some(pending) = self.pending.remove(&request_id) {
                        update.answers.push(Answered {
                            action: pending.action,
                            name: pending.name,
                            before: pending.before,
                            changes,
                        });
                    }
                }
                ServerMsg::Rpc { request_id, line } => update.rpc.push((request_id, line)),
                ServerMsg::Dispatch { intents } => update.intents.extend(intents),
                ServerMsg::Service(service) => update.services.push(service),
                ServerMsg::BackendEffects(effects) => {
                    update
                        .effects
                        .clipboard_writes
                        .extend(effects.clipboard_writes);
                }
                ServerMsg::Terminal(frame) => {
                    for placement in &frame.screen.graphics {
                        self.images.need(placement.image_id, &self.outbox);
                    }
                    let (owner, spec, cell) = (
                        frame.owner.clone(),
                        frame.spec.clone(),
                        (frame.screen.cell_w, frame.screen.cell_h),
                    );
                    let display_title = frame.display_title.clone();
                    self.data
                        .lock()
                        .map_err(|error| io::Error::other(error.to_string()))?
                        .receive(frame);
                    self.ensure_view(owner.clone(), spec, cell)
                        .map_err(|error| io::Error::other(error.to_string()))?;
                    if let Some(id) = self.backends.find_owner(&owner) {
                        self.backends.set_custom_title(id, display_title);
                    }
                }
                ServerMsg::ImageInfo(info) => {
                    self.images.begin(info, self.image_limit, &self.outbox)?
                }
                ServerMsg::ImageChunk(chunk) => {
                    if let Some(image) = self.images.receive(chunk, &self.outbox)? {
                        self.data
                            .lock()
                            .map_err(|error| io::Error::other(error.to_string()))?
                            .receive_image(image);
                        update.effects.has_data = true;
                    }
                }
                ServerMsg::ResourceUnavailable { id, reason } => {
                    self.images.unavailable(id);
                    update.errors.push(reason);
                }
                ServerMsg::ProcessExited { pane, code } => update.exits.push((pane, code)),
                ServerMsg::Read {
                    request_id,
                    start,
                    data,
                } => {
                    if let Some(effect) =
                        self.reads.receive(request_id, start, data, &self.outbox)?
                    {
                        update.reads.push(effect);
                    }
                }
                ServerMsg::TerminalClosed { owner } => {
                    if let Some(id) = self.backends.find_owner(&owner) {
                        self.backends.kill(id);
                    }
                    self.data
                        .lock()
                        .map_err(|error| io::Error::other(error.to_string()))?
                        .terminals
                        .retain(|(found, _), _| found != &owner);
                    update.effects.has_data = true;
                }
            }
        }
        if self
            .projection_deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "session projection did not finish",
            ));
        }
        self.receive_titles(&update);
        Ok(update)
    }
}
