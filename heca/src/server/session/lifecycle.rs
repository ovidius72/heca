use super::*;

impl SessionRuntime {
    pub(crate) fn info(&self) -> SessionInfo {
        let mut info = self.identity.clone();
        info.key = Some(self.key);
        info.windows = self
            .clients
            .iter()
            .filter(|c| !c.is_closed() && matches!(c.attachment.get(), Attachment::Attached))
            .count();
        info.agents = if info.status == SessionStatus::Terminated {
            0
        } else {
            self.session
                .workspaces
                .iter()
                .flat_map(|w| w.panes())
                .filter(|p| p.runtime.agent.is_some() && p.runtime.exit_code.is_none())
                .count()
        };
        info
    }

    pub(crate) fn set_identity(&mut self, identity: SessionInfo) {
        self.session.id = identity.id;
        self.identity = identity;
    }

    #[cfg(test)]
    pub(crate) fn content(&self) -> heca_core::layout::SessionContent {
        self.session.content()
    }

    /// **The harness conversations this session has open** — none while it is stopped. What a
    /// restart elsewhere must not open a second time.
    pub(crate) fn open_conversations(&self) -> std::collections::HashSet<String> {
        if self.identity.status != SessionStatus::Active {
            return std::collections::HashSet::new();
        }
        self.recorded_terminals()
            .into_iter()
            .filter_map(|terminal| terminal.agent?.session_id)
            .filter(|id| !id.is_empty())
            .collect()
    }

    pub(crate) fn recorded_terminals(&self) -> Vec<crate::server::sessions::RecordedTerminal> {
        if self.identity.status == SessionStatus::Terminated {
            return self.saved_terminals.clone();
        }
        self.state
            .backends
            .owners()
            .filter_map(|(owner, id)| {
                let backend = self.state.backends.get_by_id(id)?;
                let runtime = backend.runtime();
                let agent =
                    runtime
                        .agent
                        .as_ref()
                        .map(|agent| crate::server::sessions::RecordedAgent {
                            driver: agent.driver.clone(),
                            session_id: agent.session_id.clone(),
                            reported: agent.program_reported(),
                            typed_into: agent.typed_into(),
                        });
                Some(crate::server::sessions::RecordedTerminal {
                    display_title: self.state.backends.custom_title(id).map(str::to_owned),
                    running: runtime.status == heca_core::runtime::ProcessStatus::Running,
                    launch: runtime
                        .agent
                        .as_ref()
                        .and_then(|agent| agent.launch.clone())
                        .or_else(|| backend.process_launch()),
                    owner,
                    spec: self.state.backends.spec_of(id)?.clone(),
                    agent,
                })
            })
            .collect()
    }

    pub(crate) fn terminate(&mut self) {
        self.saved_terminals = self.recorded_terminals();
        self.state.backends.clear();
        self.known_terminals.clear();
        self.images.clear();
        self.identity.status = SessionStatus::Terminated;
        let info = self.info();
        for client in &self.clients {
            let _ = client.link.send(ServerMsg::SessionTerminated {
                session: info.clone(),
            });
        }
    }

    /// Raise what starting the session again had to say — a harness that was not resumed, a folder
    /// that is gone, a file that could not be read. The user must act on it, so it stays until it is
    /// dismissed instead of leaving on a timer. The one place these are raised.
    pub(crate) fn raise_lasting(&mut self, draft: crate::notification::NotificationDraft) {
        self.raise(draft.sticky());
    }

    pub(crate) fn configure_recovery(&mut self, settings: &heca_config::settings::SettingsConfig) {
        self.resume_programs = settings.resume_programs;
        self.resume_harness = settings.resume_harness;
    }

    /// Start the session again. `open` is every harness conversation open in the server's other
    /// sessions: none of those is resumed here a second time, and neither is one this session
    /// already resumed in another pane.
    pub(crate) fn restart(
        &mut self,
        open: &std::collections::HashSet<String>,
    ) -> Result<(), String> {
        if self.identity.status == SessionStatus::Active {
            return Ok(());
        }
        let mut launches = Vec::new();
        let known = self.known_agents();
        let mut taken = open.clone();
        for recorded in &self.saved_terminals {
            let spec = self.relaunch(recorded, &known, &mut taken)?;
            launches.push((recorded.owner.clone(), spec, recorded.display_title.clone()));
        }
        for (owner, spec, title) in launches {
            if let Err(error) =
                self.state
                    .terminals()
                    .start(owner.clone(), spec, self.rpc_asker.cell)
            {
                self.state.backends.clear();
                return Err(error.to_string());
            }
            if let Some(id) = self.state.backends.find_owner(&owner) {
                self.state.backends.set_custom_title(id, title);
            }
        }
        // Keep the pane and factory identity. Omitting the launch inputs gives each
        // registered component its normal constructor defaults.
        if !self.resume_programs {
            for widget in self.state.widgets.values_mut() {
                widget.args.clear();
            }
        }
        self.identity.status = SessionStatus::Active;
        let info = self.info();
        for client in &self.clients {
            client.projection_pending.set(true);
            let _ = client.link.send(ServerMsg::Attached {
                session: info.clone(),
                client_id: client.id,
                window_ordinal: client.window_ordinal.get(),
                content: self.session.content(),
                widgets: self.state.widgets.clone(),
            });
            let _ = client.link.send(ServerMsg::Feedback {
                session_id: self.session.id,
                panes: self.state.feedback.snapshot(),
            });
        }
        Ok(())
    }
}
