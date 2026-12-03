//! One session's state, processes and attached clients, without a window.
//! Driven by the server's owner loop through [`SessionRuntime::pump`].
//!
//! A pump is one turn of the loop: take what each client sent, do it, send back what changed. It
//! needs no winit and no threads, so it runs and is tested headless. The headless `heca --server`
//! wraps it in a thread that pumps when its mpsc wakes (a client message, a terminal's output, a
//! timer); standalone pumps it from the window's loop. One loop body, both ways.

use std::rc::Rc;
use std::time::Instant;

use heca_core::layout::Session;

use super::connection::{Attachment, Connection};
use super::services::Call;
use super::sessions::{SessionInfo, SessionStatus};
use super::wire::{ClientMsg, ServerMsg};
use super::{Asker, Change, ServerState};
use crate::entry::service::SessionKey;

mod lifecycle;
mod publish;
mod relaunch;
mod rpc;
mod saved;
#[cfg(test)]
mod tests;

/// Everything a session is and the clients watching it.
pub(crate) struct SessionRuntime {
    state: ServerState,
    session: Session,
    identity: SessionInfo,
    /// Made when the session is, kept through everything but its deletion; never on the wire.
    key: SessionKey,
    saved_terminals: Vec<super::sessions::RecordedTerminal>,
    /// Where a window last said it was looking, kept for the saved file.
    last_focus: Option<super::persist::Focus>,
    /// The view a followed window last reported, kept for the saved file.
    last_view: Option<heca_core::layout::ViewSnapshot>,
    resume_programs: bool,
    resume_harness: bool,
    /// The server end of each attached client. A detached client is dropped from here.
    clients: Vec<Rc<Connection>>,
    registry: crate::actions::ActionRegistry,
    catalog: crate::actions::ActionCatalog,
    store: crate::chrome::SharedChromeState,
    confirm: heca_config::confirm::ConfirmConfig,
    rpc_asker: Asker,
    connection: heca_config::settings::ConnectionConfig,
    images: std::collections::HashMap<u64, heca_core::backend::TerminalImage>,
    known_terminals: std::collections::HashSet<crate::app::backend_store::TerminalOwner>,
    /// The live frame last sent for each terminal and the screen version it was built at: a
    /// terminal whose screen did not change is not snapshotted again, and is not sent again unless
    /// its title or state changed. Cleared on a reload (colours may have changed).
    published: std::collections::HashMap<
        crate::app::backend_store::TerminalOwner,
        (u64, std::sync::Arc<super::wire::terminal::TerminalFrame>),
    >,
    /// `heca rpc --events` subscribers (shared across sessions), fanned to from this session's
    /// broadcast. Empty until the owner loop installs the shared fanout.
    events: super::EventFanout,
    /// The server's extension services, shared with it: a window's call to one runs here.
    services: super::services::SharedServices,
    /// Saved-state entries restored with the session, held until the services are installed.
    restored_state: super::services::saved::Entries,
    /// The session's effective configuration — the user's, with a trusted project's on top — as
    /// its services see it. `None` for a session built without one (tests).
    config: Option<Rc<heca_config::loader::AppConfig>>,
}

impl SessionRuntime {
    pub(crate) fn new(state: ServerState, session: Session) -> Self {
        let defaults = heca_config::settings::SettingsConfig::default();
        let registry = crate::actions::ActionRegistry::new();
        let catalog = crate::actions::ActionCatalog::with_builtins();
        let store = crate::chrome::SharedChromeState::new(
            heca_grid_ui::Length::ZERO,
            heca_grid_ui::Length::ZERO,
        );
        store.workspaces.set_programs(state.programs.clone());
        let view = heca_core::layout::WindowView::new(Default::default(), 1.0);
        let rpc_asker = Asker::seen_through(
            session.through(&view),
            None,
            heca_core::backend::DEFAULT_CELL_SIZE,
        );
        Self {
            state,
            identity: SessionInfo::unnamed(session.id, &defaults.session_name_format, None),
            key: SessionKey::generate(),
            saved_terminals: Vec::new(),
            last_focus: None,
            last_view: None,
            resume_programs: defaults.resume_programs,
            resume_harness: defaults.resume_harness,
            session,
            clients: Vec::new(),
            registry,
            catalog,
            store,
            rpc_asker,
            confirm: Default::default(),
            connection: Default::default(),
            images: Default::default(),
            known_terminals: Default::default(),
            published: Default::default(),
            events: Default::default(),
            services: Default::default(),
            restored_state: Default::default(),
            config: None,
        }
    }

    pub(crate) fn install_actions(
        &mut self,
        registry: crate::actions::ActionRegistry,
        catalog: crate::actions::ActionCatalog,
    ) {
        self.registry = registry;
        self.catalog = catalog;
    }

    /// Share the server-wide `heca rpc --events` fanout: this session's broadcast streams its
    /// events to every subscriber.
    pub(crate) fn install_event_fanout(&mut self, events: super::EventFanout) {
        self.events = events;
    }

    /// Share the server's service host, so a window's call to a service action reaches it.
    pub(crate) fn install_services(&mut self, services: super::services::SharedServices) {
        self.services = services;
        let restored = std::mem::take(&mut self.restored_state);
        if !restored.is_empty() {
            self.services
                .borrow()
                .adopt_saved_entries(self.key, restored);
        }
    }

    pub(crate) fn set_config(&mut self, config: &heca_config::loader::AppConfig) {
        self.config = Some(Rc::new(config.clone()));
    }

    /// The session's effective configuration, when it has one.
    pub(crate) fn config(&self) -> Option<&heca_config::loader::AppConfig> {
        self.config.as_deref()
    }

    /// This session as the services are told of it.
    pub(crate) fn service_ref(&self) -> super::services::SessionRef {
        let workspace = self
            .last_focus
            .and_then(|focus| self.workspace_key(focus.workspace));
        super::services::SessionRef {
            id: self.session.id,
            key: self.key,
            workspace,
        }
    }

    /// This session as the services are told of it **for a call from window `i`**: the workspace is
    /// the one that window shows (else the one shown last, as [`service_ref`](Self::service_ref)).
    pub(crate) fn service_ref_for(&self, i: usize) -> super::services::SessionRef {
        let shown = self.clients[i]
            .presence
            .get()
            .and_then(|(workspace, _)| self.workspace_key(workspace));
        let mut session = self.service_ref();
        session.workspace = shown.or(session.workspace);
        session
    }

    /// The lasting key of the workspace at position `ws_idx`, if there is one there.
    fn workspace_key(&self, ws_idx: usize) -> Option<crate::entry::service::WorkspaceKey> {
        let workspace = self.session.workspaces.get(ws_idx)?;
        Some(crate::entry::service::WorkspaceKey::new(
            self.key,
            workspace.id,
        ))
    }

    /// **This session as a service reads it** — the one place its key, name, folder and state are
    /// put together for the services and the events.
    pub(crate) fn service_entry(&self) -> crate::entry::service::SessionEntry {
        let mut info = self.info();
        info.key = Some(self.key);
        crate::entry::service::SessionEntry::of(&info).expect("the key was just given")
    }

    /// This session's attached windows, for the services to show.
    pub(super) fn audience(&self) -> super::services::Audience<'_> {
        super::services::Audience {
            session: self.session.id,
            key: self.key,
            config: self.config(),
            clients: self
                .clients
                .iter()
                .filter(|client| {
                    !client.is_closed() && matches!(client.attachment.get(), Attachment::Attached)
                })
                .cloned()
                .collect(),
        }
    }

    pub(crate) fn shutdown(&mut self) {
        for client in &self.clients {
            client.close();
        }
        self.clients.clear();
        self.state.backends.clear();
    }

    pub(super) fn raise(&mut self, draft: crate::notification::NotificationDraft) {
        let changes = self
            .state
            .execute(super::ServerAction::Raise(draft), Instant::now());
        let _ = self.publish_notifications(&changes);
    }

    /// **The live frame to send for a terminal now**, or `None` when it has nothing new: its screen
    /// is snapshotted only when its [screen version](ServerState::screen_version) moved, and a frame
    /// is made only when that or its title or state changed since the one last sent.
    fn live_frame(
        &mut self,
        owner: &crate::app::backend_store::TerminalOwner,
    ) -> Option<std::sync::Arc<super::wire::terminal::TerminalFrame>> {
        let runtime = match owner {
            crate::app::backend_store::TerminalOwner::Pane(pane) => self
                .session
                .workspaces
                .iter()
                .find_map(|workspace| workspace.find_pane(*pane))
                .map(|pane| pane.runtime.clone()),
            _ => None,
        };
        let version = self.state.screen_version(owner);
        if let (Some(version), Some((sent_at, sent))) = (version, self.published.get(owner))
            && version == *sent_at
            && self.state.facts_unchanged(owner, sent, runtime.as_ref())
        {
            return None;
        }
        let (mut frame, images) = self.state.viewport(owner, 0)?;
        if let Some(runtime) = runtime {
            frame.runtime = runtime;
        }
        for image in images {
            self.images.insert(image.id, image);
        }
        let frame = std::sync::Arc::new(frame);
        match version {
            Some(version) => {
                self.published
                    .insert(owner.clone(), (version, frame.clone()));
            }
            None => {
                self.published.remove(owner);
            }
        }
        Some(frame)
    }

    /// Re-read the config file and re-apply the server's own terminal and notification settings —
    /// the `prefix+Shift+r` path. The window hands nothing over: it reloads its view-side config and
    /// sends [`ClientMsg::Reload`], and the server (which runs as the same local user) reads the
    /// same file itself. A load error keeps the current settings. Returns the notification changes.
    fn reload_config(&mut self, now: Instant) -> Vec<Change> {
        let loaded = self.identity.folder.as_deref().map_or_else(
            heca_config::loader::AppConfig::try_load,
            heca_config::loader::AppConfig::try_load_for,
        );
        let Ok(config) = loaded else {
            return Vec::new();
        };
        self.set_config(&config);
        self.configure_recovery(&config.config.settings);
        let terminals = crate::app::backend_factory::TerminalSettings::from_config(&config);
        let _ = self.state.execute(
            super::ServerAction::ConfigureTerminals(Box::new(terminals)),
            now,
        );
        self.state.execute(
            super::ServerAction::Configure(super::NotificationSettings::from(
                &config.config.settings.notification_system,
            )),
            now,
        )
    }

    /// A window joins the session, with **the lowest number no window on it holds now** — a window
    /// alone is the first (its title carries no number), a second one is #2, and a number a window
    /// left is the next one's. It keeps its number while it stays, whoever joins or leaves; a
    /// restart of the session keeps its windows, and their numbers with them.
    pub(super) fn add_connection(&mut self, client: Rc<Connection>) {
        let held: std::collections::HashSet<u64> = self
            .clients
            .iter()
            .map(|c| c.window_ordinal.get())
            .collect();
        let free = (1..).find(|n| !held.contains(n)).unwrap_or(1);
        client.window_ordinal.set(free);
        self.clients.push(client);
    }

    pub(super) fn detach_connection(&mut self, id: u64) {
        self.clients.retain(|client| client.id != id);
    }

    pub(crate) fn next_wake(&self) -> Option<Instant> {
        self.clients
            .iter()
            .filter_map(|client| client.rpc_deadline())
            .chain(self.state.next_wake())
            .min()
    }

    /// One turn of the loop: drain every client, do what it asked, and send back what changed;
    /// then let time pass (notification deadlines). Detached clients are dropped.
    pub(crate) fn pump(&mut self, now: Instant) {
        let _slow = crate::slow_steps::step("session.pump");
        // Drain first (borrows the client ends), then act (borrows the state + session), so the two
        // borrows never overlap.
        let mut pending: Vec<(usize, ClientMsg)> = Vec::new();
        let mut detached: Vec<usize> = Vec::new();
        let mut publish_terminals = self
            .clients
            .iter()
            .any(|client| client.projection_pending.get());
        for (i, client) in self.clients.iter().enumerate() {
            loop {
                match client.poll() {
                    Ok(Some(msg)) => pending.push((i, msg)),
                    Ok(None) => break,
                    Err(_) => {
                        detached.push(i);
                        break;
                    }
                }
            }
        }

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
                        super::services::refused(&name, reason);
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
                            let refusal = super::Refusal::TerminalUnavailable;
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
                    if !super::stream::valid_grid(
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
                    if let super::wire::terminal::ProcessInput::Resize {
                        cols,
                        rows,
                        cell,
                        scale,
                    } = &input
                        && !super::stream::valid_grid(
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
                        super::services::refused(&intent.action, reason);
                        continue;
                    }
                    if self.services.borrow().owns(&intent.action) {
                        let reply = super::services::Reply::Window {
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
                            let info = super::wire::image::ImageInfo::of(image);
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
                        super::wire::image::chunk(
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
                        Some(query) => super::wire::terminal::ReadData::Matches(
                            backend.map_or_else(Vec::new, |backend| {
                                backend.search_stable_range(&query, cols, start, end)
                            }),
                        ),
                        None => super::wire::terminal::ReadData::Lines(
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
                    self.last_focus = Some(super::persist::Focus { workspace, pane });
                    let previous = self.clients[i].presence.replace(Some((workspace, pane)));
                    let (prev_workspace, prev_pane) = match previous {
                        Some((workspace, pane)) => (Some(workspace), Some(pane)),
                        None => (None, None),
                    };
                    if prev_workspace != Some(workspace) {
                        self.events
                            .emit(&super::StreamEvent::Workspace { window, workspace });
                    }
                    if prev_pane != Some(pane) {
                        self.events.emit(&super::StreamEvent::Focus {
                            window,
                            workspace,
                            pane,
                        });
                    }
                }
            }
        }

        let ticks = {
            let _s = crate::slow_steps::step("session.tick");
            self.state.tick(now)
        };
        detached.extend(self.publish_notifications(&ticks));
        let poll = {
            let _s = crate::slow_steps::step("session.poll_backends");
            self.state.poll_backends()
        };
        {
            let _s = crate::slow_steps::step("session.collect_feedback");
            self.state.collect_feedback(&self.session)
        };
        let _reconcile = crate::slow_steps::step("session.reconcile_processes");
        let (process_changes, exits) = self.state.reconcile_processes(
            &mut self.session,
            poll.closing_panes.clone(),
            self.rpc_asker,
        );
        drop(_reconcile);
        detached.extend(self.broadcast(&process_changes));
        detached.extend(self.publish_feedback());
        {
            let _s = crate::slow_steps::step("session.refresh_git");
            self.state.refresh_git(&mut self.session, now)
        };
        for (pane, code) in exits {
            for (i, client) in self.clients.iter().enumerate() {
                if matches!(client.attachment.get(), Attachment::Attached)
                    && client
                        .link
                        .send(ServerMsg::ProcessExited { pane, code })
                        .is_err()
                {
                    detached.push(i);
                }
            }
        }
        publish_terminals |= poll.has_data;
        if poll.has_effects() {
            for (i, client) in self.clients.iter().enumerate() {
                if matches!(client.attachment.get(), Attachment::Attached)
                    && client
                        .link
                        .send(ServerMsg::BackendEffects(poll.clone()))
                        .is_err()
                {
                    detached.push(i);
                }
            }
        }

        let _publish = crate::slow_steps::step("session.publish_terminals");
        if publish_terminals {
            let owners: Vec<_> = self
                .state
                .backends
                .owners()
                .map(|(owner, _)| owner)
                .collect();
            self.published.retain(|owner, _| owners.contains(owner));
            for owner in owners {
                // What changed goes to every window; a window still waiting for its first picture
                // gets every terminal, changed or not.
                let fresh = self.live_frame(&owner);
                let last = fresh
                    .clone()
                    .or_else(|| self.published.get(&owner).map(|(_, frame)| frame.clone()));
                for (i, client) in self.clients.iter().enumerate() {
                    let frame = if client.projection_pending.get() {
                        last.as_ref()
                    } else {
                        fresh.as_ref()
                    };
                    if let Some(frame) = frame
                        && !detached.contains(&i)
                        && matches!(client.attachment.get(), Attachment::Attached)
                        && client
                            .link
                            .send(ServerMsg::Terminal(frame.clone()))
                            .is_err()
                    {
                        detached.push(i);
                    }
                }
            }
        }
        let current: std::collections::HashSet<_> = self
            .state
            .backends
            .owners()
            .map(|(owner, _)| owner)
            .collect();
        let closed: Vec<_> = self.known_terminals.difference(&current).cloned().collect();
        for owner in closed {
            // Drop the ended terminal's sizing so a later one reusing the owner starts clean.
            self.state.terminal_gone(&owner);
            for (i, client) in self.clients.iter().enumerate() {
                if matches!(client.attachment.get(), Attachment::Attached)
                    && client
                        .link
                        .send(ServerMsg::TerminalClosed {
                            owner: owner.clone(),
                        })
                        .is_err()
                {
                    detached.push(i);
                }
            }
        }
        self.known_terminals = current;

        // End the initial projection only after every available terminal snapshot was queued.
        for (i, client) in self.clients.iter().enumerate() {
            if !detached.contains(&i)
                && client.projection_pending.replace(false)
                && client
                    .link
                    .send(ServerMsg::ProjectionReady {
                        session_id: self.session.id,
                    })
                    .is_err()
            {
                detached.push(i);
            }
        }

        // Drop detached clients, highest index first so the earlier ones keep their positions.
        detached.sort_unstable();
        detached.dedup();
        let someone_left = !detached.is_empty();
        for i in detached.into_iter().rev() {
            let gone = self.clients.remove(i);
            // Forget this window's pane-size claims so a pane it kept small (or was driving under
            // `latest`) returns to the size the remaining windows ask for.
            self.state.client_gone(gone.id);
            gone.close();
        }
        // A window leaving changes the directory the others see; republish it once (a client that
        // drops during this send is caught on the next pump).
        if someone_left {
            let mut gone = self.publish_windows();
            // A window leaving can drop a leader's last follower, too.
            gone.extend(self.refresh_follow());
            gone.sort_unstable();
            gone.dedup();
            for i in gone.into_iter().rev() {
                let client = self.clients.remove(i);
                self.state.client_gone(client.id);
                client.close();
            }
        }
        for client in &self.clients {
            client.expire_rpc(now);
        }
    }

    /// Run one server action on the shared state for the window that asked, and say what changed.
    fn act(&mut self, action: crate::input::WmAction, asker: Asker) -> Vec<Change> {
        self.state.run(&mut self.session, asker, &action)
    }
}
