//! **What each terminal starts as when its session starts again** — after Restart, and when a saved
//! session is rebuilt. One rule for both, so a session behaves the same however it came back.
//!
//! The two switches are separate: `resume_programs` is for ordinary programs, `resume_harness` for
//! harnesses. A terminal whose switch is off, or that cannot be brought back as it was, gets the
//! user's own shell through the same start every other shell goes through. A harness is never
//! started as a new conversation in place of the one it had — including one heca was never told was
//! a harness, because agent reporting was off where it ran: it is recognised from what was recorded.
//! A harness that reported but never named a conversation had none, and starts again as it was; so
//! does one that never reported itself (Codex, until its hooks are approved) when nothing could have
//! opened one — it was never typed into and its launch opened none. Otherwise it may hold one heca
//! was never told about, and does not.

use heca_core::agent::AgentDrivers;

use super::SessionRuntime;
use crate::app::backend_store::{Program, TerminalOwner, TerminalSpec};
use crate::notification::Notification;
use crate::server::sessions::{RecordedAgent, RecordedTerminal};

impl SessionRuntime {
    /// Every driver heca knows, switched on or not: what tells a harness from an ordinary program.
    pub(super) fn known_agents(&self) -> AgentDrivers {
        let settings = self
            .config()
            .map(|config| config.config.settings.agents.clone())
            .unwrap_or_default();
        crate::agent::known(&settings)
    }

    /// How `recorded` is started again.
    ///
    /// # Errors
    /// An ordinary program that should come back as it was, but whose launch was never recorded.
    pub(super) fn relaunch(
        &self,
        recorded: &RecordedTerminal,
        known: &AgentDrivers,
        taken: &mut std::collections::HashSet<String>,
    ) -> Result<TerminalSpec, String> {
        let mut spec = recorded.spec.clone();
        // What reported itself as a harness, or else what a driver says the recorded command is.
        let inferred = recorded.agent.is_none();
        let agent = recorded.agent.clone().or_else(|| {
            let driver = known.recognize_launch(recorded.launch.as_ref()?)?;
            Some(RecordedAgent {
                driver: driver.id().to_owned(),
                session_id: None,
                reported: false,
                typed_into: true,
            })
        });
        match &agent {
            Some(agent) if self.resume_harness => {
                self.resume_harness(recorded, agent, inferred, known, taken, &mut spec)
            }
            Some(_) => spec.program = Program::Shell,
            None if !self.resume_programs => spec.program = Program::Shell,
            None if recorded.running => {
                let original = recorded
                    .launch
                    .clone()
                    .ok_or("the running program's original launch data is unavailable")?;
                spec.cwd.clone_from(&original.cwd);
                spec.program = Program::Recorded(original);
            }
            None => {}
        }
        // A program is not run in the wrong folder: with its folder gone, the pane gets a shell,
        // which the one shell start sends to the nearest folder still there and says so.
        if let Program::Recorded(launch) = &spec.program
            && let Some(folder) = launch.cwd.as_deref().filter(|folder| !folder.is_dir())
        {
            spec.cwd = Some(folder.to_owned());
            spec.program = Program::Shell;
        }
        // `HECA_LOG_SESSIONS=1`: what each saved terminal was brought back as, and from what.
        if std::env::var_os("HECA_LOG_SESSIONS").is_some() {
            eprintln!(
                "[sessions] restored {:?}: agent={:?} (inferred={inferred}) running={} -> {:?}",
                recorded.owner, recorded.agent, recorded.running, spec.program
            );
        }
        Ok(spec)
    }

    /// Put the harness's own conversation back through its driver, or say why it cannot be and give
    /// the pane a shell in the harness's folder. `inferred` is a harness known only from its recorded
    /// command, so what is missing is reporting, and the notice says how to turn it on.
    fn resume_harness(
        &self,
        recorded: &RecordedTerminal,
        agent: &RecordedAgent,
        inferred: bool,
        known: &AgentDrivers,
        taken: &mut std::collections::HashSet<String>,
        spec: &mut TerminalSpec,
    ) {
        let none = AgentDrivers::new();
        let drivers = self.state.agent_drivers().unwrap_or(&none);
        // **No conversation yet: start it again as it was.** A harness that reported to heca itself
        // but never named a conversation never had one (Codex and OpenCode name theirs only once a
        // turn starts), so starting it again replaces nothing. One that never reported itself — heca
        // was never told it ran (`inferred`), or only heca's own launch report stood — had none only
        // when nothing could have opened one; otherwise it is never restarted blind.
        if agent.session_id.is_none()
            && let Some(original) = recorded.launch.clone()
            && (agent.reported || opened_nothing(agent, &original, known))
        {
            spec.cwd.clone_from(&original.cwd);
            spec.program = Program::Recorded(original);
            return;
        }
        // **One conversation, one pane.** A conversation another pane of heca has open already —
        // in this session or another — is not opened again here.
        let resumed = agent
            .session_id
            .as_ref()
            .filter(|id| !taken.insert((*id).clone()))
            .map_or(Ok(()), |_| {
                Err("it is open in another heca pane already".to_owned())
            })
            .and_then(|()| {
                recorded
                    .launch
                    .as_ref()
                    .ok_or_else(|| "its original launch was not recorded".to_owned())
            })
            .and_then(|original| {
                drivers
                    .resume(&agent.driver, agent.session_id.as_deref(), original)
                    .map_err(|refusal| refusal.to_string())
            });
        match resumed {
            Ok(launch) => {
                spec.cwd.clone_from(&launch.cwd);
                spec.program = Program::Recorded(launch);
            }
            Err(why) => {
                let driver = known.driver(&agent.driver);
                let name = driver.map_or(agent.driver.as_str(), |driver| driver.name());
                // **Say the cause that is true now.** Reporting switched off is one reason a harness
                // never said its session; with it on, the harness ran without reporting anyway — an
                // earlier heca started it directly, or the folder was not trusted. A harness heca
                // started that never reported itself gets its driver's own word on how it reports,
                // whether or not its reporting is on now.
                let reporting_on = drivers.driver(&agent.driver).is_some();
                let hint = match (inferred, reporting_on) {
                    (false, _) if agent.reported => String::new(),
                    (false, _) => driver
                        .and_then(|driver| driver.not_reporting())
                        .map(|how| format!(" {how}"))
                        .unwrap_or_default(),
                    (true, true) => format!(
                        " {name} ran without reporting to heca (started by an earlier heca, or in a folder \
                         that is not trusted), so heca could not record its session. It will next time."
                    ),
                    (true, false) => format!(
                        " Agent reporting was not on for {name} where it ran (it needs `enabled = true` under \
                         `[settings.agents.programs.{}]`, in a trusted project), so heca could not record its session.",
                        agent.driver,
                    ),
                };
                let pane = self.pane_label(recorded);
                let session = &self.identity.name;
                let started_as = recorded
                    .launch
                    .as_ref()
                    .map(|launch| format!(" It was started as `{}`.", command_line(launch)))
                    .unwrap_or_default();
                Notification::warning(format!("{name} in pane {pane} ({session}) was not resumed"))
                    .body(format!(
                        "{why}.{started_as} A new conversation was not started; this pane has your shell instead.{hint}"
                    ))
                    .tag(format!("session.resume:{}:{:?}", self.session.id.0, recorded.owner))
                    .send();
                spec.cwd = recorded
                    .launch
                    .as_ref()
                    .and_then(|launch| launch.cwd.clone())
                    .or(spec.cwd.take());
                spec.program = Program::Shell;
            }
        }
    }
}

impl SessionRuntime {
    /// **The name the user sees for the terminal `recorded` was in**: the pane's own name when it
    /// was renamed, else the title the terminal had, else the pane's title; a named terminal by its
    /// name.
    fn pane_label(&self, recorded: &RecordedTerminal) -> String {
        match &recorded.owner {
            TerminalOwner::Pane(id) => {
                let pane = self
                    .session
                    .workspaces
                    .iter()
                    .find_map(|workspace| workspace.find_pane(*id));
                pane.and_then(|pane| pane.custom_name.clone())
                    .or_else(|| recorded.display_title.clone())
                    .or_else(|| pane.map(|pane| pane.title.clone()))
                    .filter(|label| !label.is_empty())
                    .unwrap_or_else(|| id.0.to_string())
            }
            TerminalOwner::Named(name) => name.clone(),
        }
    }
}

/// **Whether nothing could have opened a conversation in `agent`'s program**: it was never typed
/// into, and its driver reads `original` as opening none. A driver heca does not know cannot tell.
fn opened_nothing(
    agent: &RecordedAgent,
    original: &heca_core::backend::ProcessLaunch,
    known: &AgentDrivers,
) -> bool {
    !agent.typed_into
        && known
            .driver(&agent.driver)
            .is_some_and(|driver| !driver.opens_conversation(original))
}

/// **A launch as the user would type it**: the program's file name and its arguments, each quoted
/// when it holds a space.
fn command_line(launch: &heca_core::backend::ProcessLaunch) -> String {
    let program = launch
        .executable
        .file_name()
        .unwrap_or(launch.executable.as_os_str())
        .to_string_lossy();
    std::iter::once(program.into_owned())
        .chain(launch.arguments.iter().map(|argument| {
            let argument = argument.to_string_lossy();
            if argument.contains(char::is_whitespace) {
                format!("'{argument}'")
            } else {
                argument.into_owned()
            }
        }))
        .collect::<Vec<_>>()
        .join(" ")
}
