//! Named-session mutation and construction; wire routing remains in the owner loop.

use super::*;

impl ServerLoop {
    pub(super) fn execute_session(
        &mut self,
        command: SessionCommand,
    ) -> Result<SessionReply, String> {
        let changes_sessions = !matches!(command, SessionCommand::List);
        let result = self.run_session_command(command);
        // A session made, renamed, stopped, started or deleted is written at once, not after the
        // delay: these are what a crash right after must not lose.
        if changes_sessions && result.is_ok() {
            self.save_now();
        }
        result
    }

    fn run_session_command(&mut self, command: SessionCommand) -> Result<SessionReply, String> {
        use crate::entry::service::SessionChange;
        match command {
            SessionCommand::List => Ok(SessionReply::List(
                self.sessions.iter().map(SessionRuntime::info).collect(),
            )),
            SessionCommand::ListServers => Ok(SessionReply::Servers(
                crate::server::socket::registry::listing(Some(
                    self.sessions.iter().map(|s| s.info().name).collect(),
                )),
            )),
            SessionCommand::Create {
                folder,
                name,
                label,
            } => {
                let info = self.create_session(folder, name, label)?;
                self.announce_changed(SessionChange::Created, &info.name);
                Ok(SessionReply::Updated(info))
            }
            SessionCommand::Rename { name, new_name } => {
                crate::server::sessions::validate_name(&new_name)?;
                if self
                    .sessions
                    .iter()
                    .any(|s| s.info().name == new_name && s.info().name != name)
                {
                    return Err("a session already has that name".into());
                }
                let i = self.named(&name)?;
                let mut info = self.sessions[i].info();
                info.name = new_name;
                self.sessions[i].set_identity(info);
                self.announce_session(SessionChange::Renamed, self.sessions[i].service_entry());
                Ok(SessionReply::Updated(self.sessions[i].info()))
            }
            SessionCommand::Terminate { name } => {
                let i = self.named(&name)?;
                if self.sessions[i].info().status == SessionStatus::Active {
                    // Its windows go to the most recent running session first, so the terminate
                    // below tells nobody left on it — only when nothing else runs do they stay
                    // and get the session dialog.
                    let id = self.sessions[i].info().id;
                    self.move_windows_off(id, false);
                    let i = self.named(&name)?;
                    self.sessions[i].terminate();
                    self.announce_session(
                        SessionChange::Terminated,
                        self.sessions[i].service_entry(),
                    );
                }
                Ok(SessionReply::Updated(self.sessions[i].info()))
            }
            SessionCommand::Restart { name } => {
                let i = self.named(&name)?;
                let open = self.open_conversations();
                let (result, drafts) =
                    crate::notification::collect_notifications(|| self.sessions[i].restart(&open));
                for draft in drafts {
                    self.sessions[i].raise_lasting(draft);
                }
                result?;
                self.announce_session(SessionChange::Restarted, self.sessions[i].service_entry());
                Ok(SessionReply::Updated(self.sessions[i].info()))
            }
            SessionCommand::Delete { name } => {
                let i = self.named(&name)?;
                let id = self.sessions[i].info().id;
                // Its windows move on first; the loop below finds them only when nothing else runs.
                self.move_windows_off(id, true);
                let i = self.named(&name)?;
                let gone = self.sessions[i].service_entry();
                for client in &self.clients {
                    if client.session.get() == Some(id) {
                        let _ = client.link.send(ServerMsg::SessionDeleted { id });
                        self.sessions[i].detach_connection(client.id);
                        client.session.set(None);
                        client
                            .attachment
                            .set(super::super::connection::Attachment::Detached);
                        client.projection_pending.set(false);
                    }
                }
                self.sessions[i].shutdown();
                // Its saved entries go with it.
                self.services
                    .borrow()
                    .forget_saved_entries(self.sessions[i].service_ref().key);
                self.sessions.remove(i);
                self.announce_session(SessionChange::Deleted, gone);
                if self.last_session == Some(id) {
                    self.recent_sessions.retain(|recent| *recent != id);
                    self.last_session = self.recent_sessions.last().copied();
                } else {
                    self.recent_sessions.retain(|recent| *recent != id);
                }
                Ok(SessionReply::Deleted(id))
            }
        }
    }

    /// Announce `kind` for the session called `name`, when it exists.
    fn announce_changed(&self, kind: crate::entry::service::SessionChange, name: &str) {
        if let Ok(i) = self.named(name) {
            self.announce_session(kind, self.sessions[i].service_entry());
        }
    }

    pub(super) fn named(&self, name: &str) -> Result<usize, String> {
        self.sessions
            .iter()
            .position(|s| s.info().name == name)
            .ok_or_else(|| "session not found".into())
    }

    pub(super) fn create_session(
        &mut self,
        folder: std::path::PathBuf,
        name: Option<String>,
        label: Option<String>,
    ) -> Result<SessionInfo, String> {
        if !folder.is_absolute() {
            return Err("the session folder must be absolute".into());
        }
        if let Some(name) = &name {
            crate::server::sessions::validate_name(name)?;
            if self.sessions.iter().any(|s| s.info().name == *name) {
                return Err("a session already has that name".into());
            }
        }
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let folder = folder.canonicalize().map_err(|e| e.to_string())?;
        // Naming and runtime construction use one load of the destination's settings.
        let project = self
            .config
            .as_ref()
            .map(|_| (self.machine.project_config)(&folder));
        let settings = project
            .as_ref()
            .map(|c| c.config.settings.clone())
            .unwrap_or_default();
        if name.is_none() && !settings.session_name_format.contains("{number}") {
            return Err("session_name_format must contain {number}".into());
        }
        let id = loop {
            let id = self.next_session;
            self.next_session = id.checked_add(1).ok_or("no more session identifiers")?;
            let proposed = name.clone().unwrap_or_else(|| {
                settings
                    .session_name_format
                    .replace("{number}", &id.to_string())
            });
            if !self.sessions.iter().any(|s| s.info().name == proposed) {
                break (SessionId(id), proposed);
            }
        };
        let mut identity =
            SessionInfo::unnamed(id.0, &settings.session_name_format, Some(folder.clone()));
        identity.name = id.1;
        identity.label = label;
        let (runtime, drafts) = crate::notification::collect_notifications(|| {
            self.make_session(identity.clone(), project.as_ref())
        });
        let mut runtime = runtime?;
        for draft in drafts {
            runtime.raise(draft);
        }
        self.install(runtime);
        self.last_session = Some(identity.id);
        self.recent_sessions.push(identity.id);
        Ok(identity)
    }

    fn make_session(
        &self,
        identity: SessionInfo,
        config: Option<&heca_config::loader::AppConfig>,
    ) -> Result<SessionRuntime, String> {
        if let (Some(config), Some(wake)) = (config, &self.wake) {
            return SessionRuntime::from_config(
                config,
                wake.clone(),
                self.machine.launch,
                identity,
            )
            .map_err(|e| e.to_string());
        }
        #[cfg(test)]
        {
            let layout = Session::new(identity.id, Default::default());
            let mut runtime =
                SessionRuntime::new(ServerState::for_tests(Default::default()), layout);
            runtime.set_identity(identity);
            Ok(runtime)
        }
        #[cfg(not(test))]
        Err(std::io::Error::other("session factory is not configured").to_string())
    }
}
