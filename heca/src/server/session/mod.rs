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

mod dispatch;
mod lifecycle;
mod publish;
mod pump;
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
        let store = crate::chrome::SharedChromeState::headless();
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

    /// Run one server action on the shared state for the window that asked, and say what changed.
    fn act(&mut self, action: crate::input::WmAction, asker: Asker) -> Vec<Change> {
        self.state.run(&mut self.session, asker, &action)
    }
}
