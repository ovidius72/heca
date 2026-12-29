//! Where heca reads and writes its own files: the config folder is the user's, the data folder is
//! heca's.
#![cfg(unix)]

mod common;
use common::headless::*;
use std::time::{Duration, Instant};

/// **The shell files heca writes go to its data folder**, never among the user's settings — and are
/// written with shell integration off too, so they can be sourced by hand.
#[test]
fn the_shell_files_heca_writes_go_to_its_data_folder_even_with_integration_off() {
    let (root, path) = server_environment("[settings]\nshell_integration = false\n");
    let data = root.path().join("moved-data");
    let mut command = isolated_command(root.path());
    command.env("HECA_DATA_DIR", &data);
    let _server = serve(command, &path);
    let _attached = attach(&path);
    let written = data.join("runtime/shell-integration");
    let deadline = Instant::now() + Duration::from_secs(8);
    while !written.is_dir() {
        assert!(Instant::now() < deadline, "nothing written to {written:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        !config_folder(root.path()).join("runtime").exists(),
        "heca wrote among the user's settings"
    );
}
