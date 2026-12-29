//! Session identities and lifecycle requests shared by the one server protocol.

use heca_core::layout::SessionId;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SessionStatus {
    Active,
    Terminated,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SessionInfo {
    pub id: SessionId,
    /// The session's lasting key ([`SessionKey`](crate::entry::service::SessionKey)), so a window
    /// can name its workspaces the way the server does ([`WorkspaceKey`](crate::entry::service::WorkspaceKey)).
    /// `None` only in a value not made from a live session.
    #[serde(default)]
    pub key: Option<crate::entry::service::SessionKey>,
    pub name: String,
    pub folder: Option<PathBuf>,
    pub label: Option<String>,
    pub status: SessionStatus,
    pub windows: usize,
    pub agents: usize,
}

impl SessionInfo {
    pub(super) fn unnamed(id: SessionId, template: &str, folder: Option<PathBuf>) -> Self {
        Self {
            id,
            key: None,
            name: template.replace("{number}", &id.0.to_string()),
            folder,
            label: None,
            status: SessionStatus::Active,
            windows: 0,
            agents: 0,
        }
    }
}

/// One attached window in a session's directory: its stable connection id, its presentation
/// ordinal, and the title the window itself formatted and reported. The follow picker shows the
/// title and stores the id, so renaming a window never breaks a follow.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct WindowInfo {
    pub id: u64,
    pub ordinal: u64,
    pub title: String,
}

/// **The one place a window title is formatted** — client-side, from the session folder and the
/// window's ordinal. The first window on an instance (ordinal 1) carries no suffix;
/// every later one gets the numbered form. Both strings come from `[settings.session_text]`, so the
/// suffix is never hardcoded. `folder` is already shown home-relative by the caller.
pub(crate) fn window_title(
    app: &str,
    session: &str,
    folder: &str,
    ordinal: u64,
    base: &str,
    numbered: &str,
    server: &str,
) -> String {
    let format = if ordinal <= 1 { base } else { numbered };
    format
        .replace("{app}", app)
        .replace("{session}", session)
        .replace("{folder}", folder)
        .replace("{number}", &ordinal.to_string())
        .replace("{server}", server)
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum SessionCommand {
    List,
    /// Every heca server running for this user ([`registry`](crate::server::socket::registry)).
    ListServers,
    Create {
        folder: PathBuf,
        name: Option<String>,
        label: Option<String>,
    },
    Rename {
        name: String,
        new_name: String,
    },
    Terminate {
        name: String,
    },
    Restart {
        name: String,
    },
    Delete {
        name: String,
    },
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum SessionReply {
    List(Vec<SessionInfo>),
    Servers(Vec<crate::server::socket::registry::Listed>),
    Updated(SessionInfo),
    Deleted(SessionId),
}

/// A terminal's original launch and reported native agent identity, not a live process.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct RecordedTerminal {
    pub display_title: Option<String>,
    pub running: bool,
    pub launch: Option<heca_core::backend::ProcessLaunch>,
    pub owner: crate::app::backend_store::TerminalOwner,
    pub spec: crate::app::backend_store::TerminalSpec,
    pub agent: Option<RecordedAgent>,
}

/// What it takes to continue a harness's conversation: the driver that knows the program and the
/// native session identity the program reported. Nothing about what it was doing when it stopped.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct RecordedAgent {
    pub driver: String,
    pub session_id: Option<String>,
    /// Whether the program itself ever reported, so a missing `session_id` means it had no
    /// conversation yet — not that it never told heca. Missing from a file an older heca wrote, which
    /// could not tell the two apart: read as not reported, so no harness is restarted blind.
    #[serde(default)]
    pub reported: bool,
    /// Whether the pane gave the program input since it started; one never typed into opened no
    /// conversation but its launch's. Missing from a file an older heca wrote: read as typed into.
    #[serde(default = "typed_into_unknown")]
    pub typed_into: bool,
}

/// What a record that does not say whether its program was typed into is taken to mean.
fn typed_into_unknown() -> bool {
    true
}

pub(super) fn validate_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.chars().any(char::is_control) {
        return Err("a session name must contain visible text and no control characters".into());
    }
    Ok(())
}

/// The actions the server loop runs itself, because they belong to no session: the session
/// lifecycle, and stopping the server.
pub(crate) fn owns(kind: crate::input::WmActionKind) -> bool {
    use crate::input::WmActionKind as K;
    matches!(
        kind,
        K::ListSessions
            | K::ListServers
            | K::KillServer
            | K::CreateSession
            | K::RenameSessionTo
            | K::TerminateSession
            | K::RestartSession
            | K::DeleteSession
    )
}

pub(super) fn from_action(
    action: &crate::input::WmAction,
    current: Option<&str>,
) -> Result<SessionCommand, String> {
    use crate::input::WmAction as A;
    let target = |name: &Option<String>| {
        name.clone()
            .or_else(|| current.map(str::to_owned))
            .ok_or("no session is selected".to_owned())
    };
    Ok(match action {
        A::ListSessions => SessionCommand::List,
        A::ListServers => SessionCommand::ListServers,
        A::CreateSession {
            folder,
            name,
            label,
        } => SessionCommand::Create {
            folder: folder.into(),
            name: name.clone(),
            label: label.clone(),
        },
        A::RenameSessionTo { session, name } => SessionCommand::Rename {
            name: target(session)?,
            new_name: name.clone(),
        },
        A::TerminateSession { session } => SessionCommand::Terminate {
            name: target(session)?,
        },
        A::RestartSession { session } => SessionCommand::Restart {
            name: target(session)?,
        },
        A::DeleteSession { session } => SessionCommand::Delete {
            name: target(session)?,
        },
        _ => return Err("not a session lifecycle action".into()),
    })
}

/// Resolve a user path without changing the server process's working directory.
pub(crate) fn resolve_folder(
    path: Option<&str>,
    base: &std::path::Path,
) -> std::io::Result<PathBuf> {
    let path = match path {
        None | Some("") => return Ok(base.to_owned()),
        Some("~") => {
            return dirs::home_dir().ok_or_else(|| std::io::Error::other("no home folder"));
        }
        Some(path) if path.starts_with("~/") => dirs::home_dir()
            .ok_or_else(|| std::io::Error::other("no home folder"))?
            .join(&path[2..]),
        Some(path) => PathBuf::from(path),
    };
    Ok(if path.is_absolute() {
        path
    } else {
        base.join(path)
    })
}

#[cfg(test)]
mod tests {
    use super::window_title;

    #[test]
    fn the_first_window_has_no_number_and_later_ones_do() {
        let base = "{app} - {session} ({folder})";
        let numbered = "{app} - {session} ({folder}) - #{number}";
        assert_eq!(
            window_title("Heca Pro", "work", "~/projects/heca", 1, base, numbered, ""),
            "Heca Pro - work (~/projects/heca)"
        );
        assert_eq!(
            window_title("Heca Pro", "work", "~/projects/heca", 2, base, numbered, ""),
            "Heca Pro - work (~/projects/heca) - #2"
        );
        assert_eq!(
            window_title("heca", "work", "~/projects/heca", 5, base, numbered, ""),
            "heca - work (~/projects/heca) - #5"
        );
        // **The title names the server the window is on**, and a later window by its number.
        let (base, numbered) = (
            "@{server} - {session} ({folder})",
            "@{server} - {session} ({folder}) w-{number}",
        );
        assert_eq!(
            window_title("heca", "#1", "~", 1, base, numbered, "default"),
            "@default - #1 (~)"
        );
        assert_eq!(
            window_title("heca", "#3", "~/x", 2, base, numbered, "heca-test-595"),
            "@heca-test-595 - #3 (~/x) w-2"
        );
    }
}
