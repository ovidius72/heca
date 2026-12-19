//! **Machine-written state that lives beside the config, not in it.**
//!
//! Everything read from `~/.config/heca/` is configuration a person wrote and heca only reads.
//! What heca writes about itself — the search history, what it has already told the user — goes to
//! the platform's *data* directory, under these rules (the ones `search_state` started with):
//!
//! - it is rewritten without asking, so it must never surprise someone who edited it;
//! - it may be deleted at any time and lose nothing but convenience;
//! - a missing file is a first run; a corrupt or unknown-version one is **said and moved aside**
//!   (`<name>.unreadable`, never over an earlier copy), then a first run — never a failed launch,
//!   and never overwritten without a word, so a newer heca's file survives an older one;
//! - every state file is a [`StateFile`], read only through its `read` / `read_json` — the one
//!   reader that does this, so no state file can be read by hand;
//! - a write is atomic — a temp file, then a rename — so an interrupted one leaves the last good
//!   file rather than half of a new one.
//!
//! This is the one place those rules are written; each kind of state owns only its own shape.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// **The environment variable that moves heca's data folder** — set, heca writes its state there
/// instead of the platform's data folder, and HOME stays what it is (a test run keeps the user's
/// real environment for the programs it starts). Not passed on to programs in panes.
pub const DATA_DIR_ENV: &str = "HECA_DATA_DIR";

/// The same for the config folder (`crate::loader::config_dir`).
pub const CONFIG_DIR_ENV: &str = "HECA_CONFIG_DIR";

/// **The variables that belong to this heca and to no program it starts** — removed from every
/// pane's environment, so a heca started inside a pane uses the normal folders.
pub const HOST_ONLY_ENV: &[&str] = &[CONFIG_DIR_ENV, DATA_DIR_ENV];

/// A folder named by environment variable `name`, when it is set and not empty.
pub fn folder_from_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// **heca's data folder** — `HECA_DATA_DIR` when set, else `~/.local/share/heca` on Linux and
/// `~/Library/Application Support/heca` on macOS. `None` when the platform has no answer.
pub fn data_dir() -> Option<PathBuf> {
    data_dir_given(folder_from_env(DATA_DIR_ENV))
}

/// [`data_dir`] with the variable's value given, so it can be tested without touching the
/// process's environment.
fn data_dir_given(from_env: Option<PathBuf>) -> Option<PathBuf> {
    from_env.or_else(|| dirs::data_dir().map(|d| d.join("heca")))
}

/// **Where heca keeps state called `file`**, in [`data_dir`]. `None` when there is no data folder,
/// in which case the state lives in memory only and nothing panics.
pub fn data_path(file: &str) -> Option<StateFile> {
    data_dir().map(|d| StateFile::at(d.join(file)))
}

/// A folder of heca's own in [`data_dir`], for things that are many files (the servers, the agent
/// integrations); each state file in it is reached as a [`StateFile`].
pub fn data_folder(name: &str) -> Option<PathBuf> {
    data_dir().map(|d| d.join(name))
}

/// **A file heca writes about itself** — read only through [`read`](Self::read) /
/// [`read_json`](Self::read_json), so every state file follows the rules above: there is no way to
/// read one by hand and silently start over on a corrupt file. Writes are atomic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateFile {
    path: PathBuf,
}

impl StateFile {
    /// The state file at `path` — [`data_path`] for heca's own; a test or a server's folder names
    /// its own.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// **Read it with `decode`** — total: a missing file is [`Read::Missing`]; one that cannot be
    /// read is said; one `decode` refuses — not JSON, a version this build does not know — is moved
    /// aside (`<name>.unreadable`, never over an earlier copy) and said, so a newer heca's file is
    /// never overwritten by an older one and nothing is lost without a word.
    pub fn read<T>(&self, decode: impl FnOnce(&str) -> Result<T, String>) -> Read<T> {
        read(&self.path, decode)
    }

    /// **Its JSON, read as `T` when it says it is `version`** — through [`read`](Self::read), so a
    /// file that is not JSON, not a `T`, or another version is moved aside and said.
    pub fn read_json<T: DeserializeOwned>(&self, version: u32) -> Read<T> {
        self.read(|text| decode_json(text, version))
    }

    /// Write `value` as JSON, atomically.
    pub fn write_json(&self, value: &impl Serialize) -> std::io::Result<()> {
        self.write_bytes(&serde_json::to_vec_pretty(value)?)
    }

    /// Write `bytes`, atomically.
    pub fn write_bytes(&self, bytes: &[u8]) -> std::io::Result<()> {
        let _lock = mutation_lock(&self.path)?;
        write_atomically(&self.path, bytes)
    }

    /// Whether it is there.
    pub fn exists(&self) -> bool {
        self.path.exists()
    }

    /// Remove it; a file already gone is not an error.
    pub fn remove(&self) -> std::io::Result<()> {
        if !self.path.try_exists()? {
            return Ok(());
        }
        let _lock = mutation_lock(&self.path)?;
        match std::fs::remove_file(&self.path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

impl std::fmt::Display for StateFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.path.display().fmt(f)
    }
}

/// **What reading a state file gave** — see [`StateFile::read`].
#[derive(Debug, PartialEq)]
pub enum Read<T> {
    /// There is no file: a first run.
    Missing,
    /// The file, understood, with the text it held.
    Read { value: T, text: String },
    /// A file that could not be used: one line saying which and why. A file that could be read but
    /// not understood was moved aside first, so the next write cannot destroy what it held.
    Unusable(String),
}

/// The one reader behind [`StateFile::read`].
fn read<T>(path: &Path, decode: impl FnOnce(&str) -> Result<T, String>) -> Read<T> {
    let bytes = match std::fs::read(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Read::Missing,
        Err(error) => {
            return Read::Unusable(format!("{} cannot be read ({error})", path.display()));
        }
    };
    let (why, rejected) = match String::from_utf8(bytes) {
        Ok(text) => match decode(&text) {
            Ok(value) => return Read::Read { value, text },
            Err(why) => (why, text.into_bytes()),
        },
        Err(error) => (error.to_string(), error.into_bytes()),
    };
    let moved = match quarantine(path, &rejected) {
        Ok(Some(aside)) => format!("; it was kept as {}", aside.display()),
        Ok(None) => "; the file changed during decoding".to_owned(),
        Err(error) => format!("; it could not be moved aside ({error})"),
    };
    Read::Unusable(format!("{}: {why}{moved}", path.display()))
}

/// The directory stays stable across atomic replacements. Windows requires a
/// regular file for locking. Leave it in place for processes waiting on that handle.
fn mutation_lock(path: &Path) -> std::io::Result<std::fs::File> {
    let directory = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(directory)?;
    #[cfg(unix)]
    let file = std::fs::File::open(directory)?;
    #[cfg(not(unix))]
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join(".heca-state.lock"))?;
    file.lock()?;
    Ok(file)
}

/// Decoders run outside the lock. Only quarantine the snapshot they rejected.
fn quarantine(path: &Path, rejected: &[u8]) -> std::io::Result<Option<PathBuf>> {
    let _lock = mutation_lock(path)?;
    if std::fs::read(path)? != rejected {
        return Ok(None);
    }
    let destination = aside(path);
    std::fs::rename(path, &destination)?;
    Ok(Some(destination))
}

impl<T> Read<T> {
    /// **The value, or nothing** — nothing for a first run, and for a file that could not be used,
    /// which is said (once: the file was moved aside, so the next read is a first run).
    pub fn value(self) -> Option<T> {
        match self {
            Self::Missing => None,
            Self::Read { value, .. } => Some(value),
            Self::Unusable(why) => {
                eprintln!("[heca] {why}; starting without it");
                None
            }
        }
    }
}

/// **`text` as `T`, when it says it is `version`** — the one check of a state file's version, for a
/// file read whole ([`StateFile::read_json`]) and one decoded in parts.
pub fn decode_json<T: DeserializeOwned>(text: &str, version: u32) -> Result<T, String> {
    #[derive(serde::Deserialize)]
    struct Header {
        version: u32,
    }
    let unreadable = |error: serde_json::Error| format!("it is not readable ({error})");
    let header: Header = serde_json::from_str(text).map_err(unreadable)?;
    if header.version != version {
        return Err(format!(
            "it is version {}, and this heca reads version {version}",
            header.version
        ));
    }
    serde_json::from_str(text).map_err(unreadable)
}

/// Where a state file nobody can read is kept: beside it, with `.unreadable` added — or, when an
/// earlier unreadable copy already has that name, the first `.unreadable.<n>` that is free, so an
/// older copy is never overwritten. The caller holds the directory’s mutation lock.
fn aside(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(std::ffi::OsStr::to_owned)
        .unwrap_or_default();
    name.push(".unreadable");
    let first = path.with_file_name(&name);
    std::iter::once(first)
        .chain((1u64..).map(|n| {
            let mut numbered = name.clone();
            numbered.push(format!(".{n}"));
            path.with_file_name(numbered)
        }))
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| path.with_file_name(name))
}

/// **Write `value` as JSON at `path`, atomically** — for a file that is not heca's state (a user's
/// settings, an install journal); heca's own state is a [`StateFile`].
pub fn write_json_atomically(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(value)?;
    write_atomically(path, text.as_bytes())
}

/// **Replace the file at `path` atomically**, preserving its permissions; a new file is private to
/// its owner. For a file that is not heca's state (a user's settings, a launcher script); heca's own
/// state is a [`StateFile`], whose writes come here.
///
/// A unique temporary name lets independent writers use this same operation safely.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::{
        fs::{self, OpenOptions},
        io::Write,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let (tmp, mut file) = loop {
        let tmp = path.with_extension(format!(
            "{}.{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match options.open(&tmp) {
            Ok(file) => break (tmp, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let result = (|| {
        if let Ok(metadata) = fs::metadata(path) {
            file.set_permissions(metadata.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn atomic_replacement_keeps_existing_permissions_and_new_files_are_private() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("owned.json");
        write_atomically(&path, b"first").unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        write_atomically(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }

    fn number(text: &str) -> Result<u32, String> {
        text.trim()
            .parse()
            .map_err(|_| "it is not a number".to_owned())
    }

    #[test]
    fn a_missing_state_file_is_a_first_run() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(
            StateFile::at(directory.path().join("absent.json")).read(number),
            Read::Missing
        );
    }

    #[test]
    fn a_state_file_understood_is_read_with_its_text() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("count.json");
        write_atomically(&path, b"7").unwrap();
        assert_eq!(
            StateFile::at(&path).read(number),
            Read::Read {
                value: 7,
                text: "7".to_owned()
            }
        );
    }

    #[test]
    fn a_state_file_not_understood_is_moved_aside_and_named() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("count.json");
        write_atomically(&path, b"seven").unwrap();
        let Read::Unusable(said) = StateFile::at(&path).read(number) else {
            panic!("a file that is not a number was used");
        };
        let aside = directory.path().join("count.json.unreadable");
        assert!(
            said.contains("count.json") && said.contains("it is not a number"),
            "{said}"
        );
        assert!(said.contains(&aside.display().to_string()), "{said}");
        assert!(!path.exists(), "the next write cannot destroy it");
        assert_eq!(std::fs::read(&aside).unwrap(), b"seven");
    }

    #[test]
    fn a_second_unreadable_file_never_overwrites_the_first_copy() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("count.json");
        write_atomically(&path, b"first").unwrap();
        let _ = StateFile::at(&path).read(number);
        write_atomically(&path, b"second").unwrap();
        let Read::Unusable(said) = StateFile::at(&path).read(number) else {
            panic!("a file that is not a number was used");
        };
        let first = directory.path().join("count.json.unreadable");
        let second = directory.path().join("count.json.unreadable.1");
        assert_eq!(std::fs::read(&first).unwrap(), b"first");
        assert_eq!(std::fs::read(&second).unwrap(), b"second");
        assert!(said.contains(&second.display().to_string()), "{said}");
    }

    #[test]
    fn rejecting_a_stale_snapshot_leaves_a_concurrent_replacement_in_place() {
        let directory = tempfile::tempdir().unwrap();
        let file = StateFile::at(directory.path().join("shared.json"));
        file.write_bytes(b"old").unwrap();
        let first = file.read(|text| {
            file.write_bytes(b"42").unwrap();
            number(text)
        });
        assert!(matches!(first, Read::Unusable(_)));
        assert_eq!(file.read(number).value(), Some(42));
        assert!(!directory.path().join("shared.json.unreadable").exists());
    }

    #[test]
    fn independent_writers_cannot_rename_each_others_temporary_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("shared.json");
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let writers: Vec<_> = b"ab"
                .iter()
                .copied()
                .map(|byte| {
                    let path = &path;
                    let barrier = &barrier;
                    scope.spawn(move || {
                        barrier.wait();
                        write_atomically(path, &vec![byte; 131072])
                    })
                })
                .collect();
            for writer in writers {
                writer.join().unwrap().unwrap();
            }
        });
        let bytes = std::fs::read(path).unwrap();
        assert!(bytes == vec![b'a'; 131072] || bytes == vec![b'b'; 131072]);
    }
}

#[cfg(test)]
mod folder_tests {
    use super::*;

    #[test]
    fn invalid_utf8_is_preserved_before_the_next_write() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("broken");
        std::fs::write(&file, [255]).unwrap();
        assert!(matches!(read(&file, |_| Ok(())), Read::Unusable(_)));
        assert!(!file.exists());
        assert_eq!(
            std::fs::read(dir.path().join("broken.unreadable")).unwrap(),
            [255]
        );
    }

    /// **`HECA_DATA_DIR` moves the data folder, and only when it says something** — set, every
    /// state file goes there; unset (or empty), the platform's data folder stays.
    #[test]
    fn the_data_folder_follows_its_variable() {
        let moved = PathBuf::from("/tmp/heca-test-data");
        assert_eq!(data_dir_given(Some(moved.clone())), Some(moved));
        assert_eq!(
            data_dir_given(None),
            dirs::data_dir().map(|d| d.join("heca")),
            "unset: the platform's folder"
        );
        assert_eq!(
            std::env::var_os("HECA_T588_NEVER_SET").map(PathBuf::from),
            None
        );
        assert_eq!(
            folder_from_env("HECA_T588_NEVER_SET"),
            None,
            "an unset variable names nothing"
        );
    }

    /// The variables that move the folders are the ones kept from programs in panes.
    #[test]
    fn the_folder_variables_are_kept_from_panes() {
        assert!(HOST_ONLY_ENV.contains(&DATA_DIR_ENV));
        assert!(HOST_ONLY_ENV.contains(&CONFIG_DIR_ENV));
    }
}
