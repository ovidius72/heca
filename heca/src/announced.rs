//! **Things heca has already told the user, so it says each one once.**
//!
//! "`demo.show_notes` is available; add it to `title_actions` to show it" is worth saying the first
//! time it is true and never again after — repeating it on every start is noise, and saying it
//! nowhere leaves the thing undiscoverable. So each message has a key, and the key is remembered.
//!
//! Machine-written state, so it follows [`state_file`](crate::state_file): a missing file is a first
//! run (everything is announced again, which is harmless), an unreadable one is said and moved
//! aside first, and neither stops a launch.

use crate::state_file::StateFile;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Default)]
struct Persisted {
    version: u32,
    #[serde(default)]
    keys: BTreeSet<String>,
}

/// Whether `key` has never been announced — and remember that it now has. `true` means say it.
///
/// Reads and writes the file each time: it is called a handful of times at startup and reload, and
/// never per frame. A write that fails (read-only disk) still answers `true` — better to say it
/// twice than never.
pub(crate) fn first_time(key: &str) -> bool {
    match crate::state_file::data_path("announced.json") {
        Some(file) => first_time_in(&file, key),
        None => true,
    }
}

/// [`first_time`] against a chosen file — what a test uses.
pub(crate) fn first_time_in(state: &StateFile, key: &str) -> bool {
    let mut file = read(state);
    if !file.keys.insert(key.to_string()) {
        return false;
    }
    file.version = VERSION;
    let _ = state.write_json(&file);
    true
}

/// The file at `path`, or an empty one: a file that cannot be used is said and moved aside by the
/// one state-file reader.
fn read(state: &StateFile) -> Persisted {
    state.read_json(VERSION).value().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> StateFile {
        let dir =
            std::env::temp_dir().join(format!("heca-announced-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        StateFile::at(dir.join("announced.json"))
    }

    /// A file that cannot be used is moved aside by the one state-file reader, never overwritten.
    #[test]
    fn a_corrupt_file_is_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("announced.json");
        std::fs::write(&path, b"not json").unwrap();
        assert!(
            first_time_in(&StateFile::at(&path), "a.key"),
            "a corrupt file is a first run"
        );
        let aside = dir.path().join("announced.json.unreadable");
        assert_eq!(std::fs::read(&aside).unwrap(), b"not json");
    }

    /// **Said once, then never** — including by the next launch, which is a fresh read of the file.
    #[test]
    fn a_message_is_first_time_once_and_across_launches() {
        let path = temp("once");
        assert!(first_time_in(&path, "pane_button:demo.show_notes"));
        assert!(
            !first_time_in(&path, "pane_button:demo.show_notes"),
            "already said"
        );
        assert!(
            first_time_in(&path, "pane_button:demo.other"),
            "a different message"
        );
    }

    /// **A broken file is a first run, never a failure.**
    #[test]
    fn an_unreadable_file_announces_again_instead_of_failing() {
        let path = temp("broken");
        path.write_bytes(b"{ not json").unwrap();
        assert!(first_time_in(&path, "k"));
        assert!(
            !first_time_in(&path, "k"),
            "and it is remembered from then on"
        );
    }
}
