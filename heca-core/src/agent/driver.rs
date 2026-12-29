use std::{collections::BTreeMap, path::PathBuf};

use super::{AgentError, AgentIntegration, AgentState, IntegrationContext, TerminalNotification};
use crate::backend::ProcessLaunch;

/// Resources supplied by the terminal owner for one program's integration.
#[derive(Clone, Debug)]
pub struct AgentLaunchContext {
    /// Shared host helper for session-local reporting connections.
    pub reporter: super::reporting::ReportingHelper,
    /// Private directory for this run's reporting resources.
    pub directory: PathBuf,
    /// Program's working directory.
    pub cwd: PathBuf,
    /// Private status endpoint, when the program uses a side channel.
    pub endpoint: Option<PathBuf>,
    /// Environment of the command at invocation, after the user's shell configuration and exports.
    pub environment: BTreeMap<String, String>,
}

/// Per-run additions to a program launch. The caller keeps its original arguments after these.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentSetup {
    /// Additional arguments before the user's arguments.
    pub arguments: Vec<String>,
    /// Environment additions for this run only.
    pub environment: BTreeMap<String, String>,
}

/// Report input, borrowed while the driver reads it.
#[derive(Clone, Copy, Debug)]
pub enum AgentInput<'a> {
    /// Notification observed in the program's terminal output.
    Notification(&'a TerminalNotification),
    /// One complete message received through the program's private side channel.
    SideChannel(&'a [u8]),
}

/// One contract for recognition, launch setup and status reports.
///
/// Built-in implementations and additions from another crate implement this same trait.
/// The host never switches on a program name. The driver's setup may write only in the private
/// directory it is given; it must not replace the user's settings.
pub trait AgentDriver: Send + Sync {
    /// Stable driver identity, used in reports and configuration.
    fn id(&self) -> &str;

    /// Configured display name.
    fn name(&self) -> &str;

    /// Optional logo. Built-in and added drivers use the same image metadata contract.
    fn icon(&self) -> Option<super::AgentIcon> {
        None
    }

    /// Executable names recognized by this implementation.
    fn programs(&self) -> &[String];

    /// **How the program reports to heca, and what is lost while it does not** — how to turn its
    /// reporting on (Codex runs heca's hooks only once they are approved with `/hooks`). The agent's
    /// line shows it from launch until the program's first own report replaces it, and the notice of
    /// a restart that could not continue the conversation of a program that never reported repeats
    /// it — so it must read in both places.
    fn not_reporting(&self) -> Option<String> {
        None
    }

    /// Whether this implementation recognizes a program. Paths are reduced to their basename.
    fn recognizes(&self, program: &str) -> bool {
        let name = program_name(program);
        self.programs().iter().any(|candidate| candidate == name)
    }

    /// Describe a persistent integration without changing any files.
    ///
    /// Return `None` when this driver needs no persistent installation. Only an explicit
    /// installer operation may apply the returned resources; terminal setup never does so.
    ///
    /// # Errors
    /// Return a configuration error when the native installation cannot be described.
    fn integration(
        &self,
        _context: &IntegrationContext,
    ) -> Result<Option<AgentIntegration>, AgentError> {
        Ok(None)
    }

    /// Prepare the program's temporary reporting connection and environment.
    ///
    /// # Errors
    /// Return a launch or configuration error without editing personal configuration.
    fn prepare(&self, context: &AgentLaunchContext) -> Result<AgentSetup, AgentError>;

    /// The launch that continues the program's own conversation `session_id` — its native session
    /// identity, as the program reported it — in place of starting a new one.
    ///
    /// `original` is what the program was last started with, which is already the result of an
    /// earlier resume when the session has been restored before. Keep its executable, arguments and
    /// folder unless continuing needs them changed.
    ///
    /// The default is `None`: this program has no way to continue a conversation, and the host will
    /// say so rather than start a fresh one. Return `None` too when `session_id` cannot be used.
    fn resume(&self, _original: &ProcessLaunch, _session_id: &str) -> Option<ProcessLaunch> {
        None
    }

    /// **Where the conversation `session_id` is open already, if it is** — said to the user, with
    /// how to reach it. Asked before a [`resume`](Self::resume): a program refuses to continue a
    /// conversation that runs elsewhere (Claude Code, for one that runs in the background), so the
    /// pane would get a refusal instead of the conversation. `original` is the last launch, for the
    /// program to ask with. The default is `None`: this driver cannot tell.
    fn open_elsewhere(&self, _original: &ProcessLaunch, _session_id: &str) -> Option<String> {
        None
    }

    /// **The conversation `launch` continues**, when it is a resume — the id given to the program's
    /// own "resume this session" (`claude --resume <id>`, `codex resume <id>`). The host records it
    /// from launch, so a program that reports its identity only once a turn starts still keeps the
    /// conversation it was resumed into, however soon it is closed again. The default is `None`.
    fn session_of(&self, _launch: &ProcessLaunch) -> Option<String> {
        None
    }

    /// **Whether `launch` on its own puts the program in a conversation, or may** — it carries a
    /// prompt, chooses or continues a conversation, or holds a word the driver cannot place that
    /// may be a prompt — before anyone types into it. The host starts a harness that never reported
    /// itself again as it was only when nothing could have opened one. The default is `true`: this
    /// driver cannot tell, so the host assumes a conversation may be there.
    fn opens_conversation(&self, _launch: &ProcessLaunch) -> bool {
        true
    }

    /// Read a status report. Return `None` for unrelated input; do not infer a state from it.
    ///
    /// # Errors
    /// Return a report error for malformed input that belongs to this driver.
    fn read_status(&self, input: AgentInput<'_>) -> Result<Option<AgentState>, AgentError>;
}

/// Executable basename used by recognition and configured executable aliases.
pub fn program_name(program: &str) -> &str {
    std::path::Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(program)
}
