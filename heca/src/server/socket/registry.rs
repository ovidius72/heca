//! **Every heca server running for this user, found from anywhere.**
//!
//! A server with a data folder of its own (`HECA_DATA_DIR`) keeps its socket in that folder, where
//! nothing else looks — so a test server, or one a program built on heca started, ran on unseen. Each
//! server now writes one small entry into a folder every heca knows (`servers/` beside the default
//! socket) while it listens, and takes it away when it stops. Listing reads the entries and keeps
//! the ones whose socket still answers; an entry left by a server that died is removed then.
//!
//! What can be done with one — its sessions, stopping it, a window on it — is done by running heca
//! itself pointed at that server's data folder, the same way any heca finds its own server: no
//! second protocol to talk to another server.

use std::path::{Path, PathBuf};

use heca_config::state_file::{DATA_DIR_ENV, folder_from_env};

/// One running server, as its entry says.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct RunningServer {
    /// Its process id — `None` for a server started by an earlier heca, which wrote no entry.
    pub pid: Option<u32>,
    /// Where it listens.
    pub socket: PathBuf,
    /// Its own data folder (`HECA_DATA_DIR`), or `None` for the user's server.
    pub data: Option<PathBuf>,
}

impl RunningServer {
    /// What it is called in a list: the user's server is `default`, another one its data folder.
    pub(crate) fn label(&self) -> String {
        self.data
            .as_deref()
            .map_or_else(|| "default".to_owned(), |data| data.display().to_string())
    }

    /// **heca, pointed at this server** — the program with this server's data folder, so whatever it
    /// does, it does to this server.
    pub(crate) fn heca(&self) -> std::io::Result<std::process::Command> {
        let mut command = std::process::Command::new(std::env::current_exe()?);
        match &self.data {
            Some(data) => command.env(DATA_DIR_ENV, data),
            None => command.env_remove(DATA_DIR_ENV),
        };
        Ok(command)
    }

    /// Whether this is the server the calling heca belongs to.
    pub(crate) fn is_own(&self) -> bool {
        Some(self.socket.as_path()) == super::socket_path().as_deref()
    }

    /// The names of its sessions, as `heca --sessions` pointed at it answers. Empty when it does
    /// not answer.
    fn sessions(&self) -> Vec<String> {
        let Ok(mut heca) = self.heca() else {
            return Vec::new();
        };
        heca.args(["--sessions", "--json"])
            .output()
            .ok()
            .and_then(|out| serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout).ok())
            .map(|sessions| {
                sessions
                    .iter()
                    .filter_map(|session| session["name"].as_str().map(ToOwned::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// **One server as every list shows it** — `heca --servers`, `list_servers` over RPC and the
/// palette's server list alike: what it is, what it is called and its sessions.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Listed {
    #[serde(flatten)]
    pub server: RunningServer,
    pub name: String,
    pub sessions: Vec<String>,
}

/// **Every running server, listed.** `own` is the calling server's own sessions, when a server is
/// the one asking: it cannot ask itself — it is busy answering — so it says them. The others are
/// asked at once, side by side, so the answer takes as long as the slowest of them, not their sum.
pub(crate) fn listing(own: Option<Vec<String>>) -> Vec<Listed> {
    let servers = running();
    std::thread::scope(|scope| {
        let asked: Vec<_> = servers
            .iter()
            .map(|server| {
                let own = own.clone().filter(|_| server.is_own());
                scope.spawn(move || own.unwrap_or_else(|| server.sessions()))
            })
            .collect();
        servers
            .iter()
            .zip(asked)
            .map(|(server, asked)| Listed {
                name: server.label(),
                sessions: asked.join().unwrap_or_default(),
                server: server.clone(),
            })
            .collect()
    })
}

/// **The server this heca belongs to, by name**: `default`, or the data folder it was given — the
/// name every list shows it by.
pub(crate) fn own_name() -> String {
    folder_from_env(DATA_DIR_ENV)
        .map_or_else(|| "default".to_owned(), |data| data.display().to_string())
}

/// **The server this heca belongs to, as a window title names it**: `default`, or the last part of
/// the data folder it was given — short enough to read at a glance.
pub(crate) fn own_short_name() -> String {
    short_name(folder_from_env(DATA_DIR_ENV).as_deref())
}

/// [`own_short_name`] for a heca given the data folder `data`.
fn short_name(data: Option<&Path>) -> String {
    data.map_or_else(
        || "default".to_owned(),
        |data| {
            data.file_name().map_or_else(
                || data.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        },
    )
}

/// The folder every heca writes its entry into: `servers/` beside the user's default socket, whatever
/// data folder this heca was given.
fn folder() -> Option<PathBuf> {
    let dir = super::socket_folder(None).join("servers");
    super::super::private_fs::private_folder(&dir).ok()?;
    Some(dir)
}

/// A server's entry, removed when the server stops.
pub(crate) struct Registration(PathBuf);

impl Drop for Registration {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// **Write this server's entry** — it listens on `socket`. `None` when there is no folder to write
/// it into; the server runs the same, only unlisted.
pub(crate) fn register(socket: &Path) -> Option<Registration> {
    let pid = std::process::id();
    let entry = RunningServer {
        pid: Some(pid),
        socket: socket.to_owned(),
        data: folder_from_env(DATA_DIR_ENV),
    };
    let path = folder()?.join(format!("{pid}.json"));
    std::fs::write(&path, serde_json::to_vec(&entry).ok()?).ok()?;
    Some(Registration(path))
}

/// **Every server running now**: the entries whose socket answers — an entry whose server is gone
/// is removed — and the user's own server even when an earlier heca started it without one.
pub(crate) fn running() -> Vec<RunningServer> {
    let mut found = Vec::new();
    if let Some(dir) = folder()
        && let Ok(entries) = std::fs::read_dir(&dir)
    {
        for path in entries.flatten().map(|entry| entry.path()) {
            let server = std::fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<RunningServer>(&bytes).ok());
            match server {
                Some(server) if answers(&server.socket) => found.push(server),
                _ => {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
    }
    let default = super::socket_folder(None).join("default.sock");
    if !found.iter().any(|server| server.socket == default) && answers(&default) {
        found.push(RunningServer {
            pid: None,
            socket: default,
            data: None,
        });
    }
    found.sort_by_key(|server| (server.data.is_some(), server.label()));
    found
}

/// Whether something listens on `socket`.
fn answers(socket: &Path) -> bool {
    super::UnixStream::connect(socket).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A server is listed while it listens, and not after.** Its entry is written when it starts,
    /// read back with what it says, and gone when the server stops — and an entry whose server died
    /// without taking it away is not listed either.
    #[test]
    fn a_server_is_listed_while_it_listens_and_not_after() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("test.sock");
        let listener = super::super::listener::ControlListener::bind(&socket).unwrap();
        let entry = RunningServer {
            pid: Some(42),
            socket: socket.clone(),
            data: Some(dir.path().to_owned()),
        };
        let written = dir.path().join("42.json");
        std::fs::write(&written, serde_json::to_vec(&entry).unwrap()).unwrap();
        let read = |path: &Path| {
            serde_json::from_slice::<RunningServer>(&std::fs::read(path).unwrap()).unwrap()
        };
        assert_eq!(read(&written), entry);
        assert!(answers(&socket), "it listens");
        drop(listener);
        let _ = std::fs::remove_file(&socket);
        assert!(!answers(&socket), "stopped, it is not listed");
        let registration = Registration(written.clone());
        drop(registration);
        assert!(!written.exists(), "its entry goes with it");
    }

    /// **A window title names its server**: `default`, or a server of its own by its data
    /// folder's last part.
    #[test]
    fn a_window_title_names_its_server_short() {
        assert_eq!(short_name(None), "default");
        assert_eq!(
            short_name(Some(Path::new("/opt/example/heca-test-595"))),
            "heca-test-595"
        );
    }

    /// The user's server is `default`; another one is named by its data folder, and heca pointed at
    /// it carries that folder.
    #[test]
    fn a_server_is_named_by_its_data_folder_and_heca_is_pointed_at_it() {
        let own = RunningServer {
            pid: None,
            socket: "/run/heca/default.sock".into(),
            data: None,
        };
        let test = RunningServer {
            pid: Some(7),
            socket: "/tmp/t/run/default.sock".into(),
            data: Some("/tmp/t".into()),
        };
        assert_eq!(own.label(), "default");
        assert_eq!(test.label(), "/tmp/t");
        let command = test.heca().unwrap();
        assert!(
            command
                .get_envs()
                .any(|(key, value)| key == DATA_DIR_ENV && value == Some("/tmp/t".as_ref())),
            "heca pointed at the test server carries its data folder"
        );
        let command = own.heca().unwrap();
        assert!(
            command
                .get_envs()
                .any(|(key, value)| key == DATA_DIR_ENV && value.is_none()),
            "heca pointed at the user's server drops a data folder of its own"
        );
    }
}
