//! **A headless heca server for a test, and its socket** — started isolated in a folder of its own,
//! attached to as a window is, and driven by the same command line a user types.

use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use super::Server;

pub fn send(stream: &mut UnixStream, value: Value) {
    let data = serde_json::to_vec(&value).unwrap();
    stream
        .write_all(&(data.len() as u32).to_be_bytes())
        .unwrap();
    stream.write_all(&data).unwrap();
}

/// One message from the server, as the window's reader sees it: a plain message is unwrapped, and a
/// terminal's changed rows are put back onto the screen last read on this stream
/// (`heca/src/server/wire/rows.rs` is the format), so a frame here always has every line.
pub fn receive(stream: &mut UnixStream) -> Value {
    use std::os::fd::AsRawFd;
    let mut header = [0; 4];
    stream.read_exact(&mut header).unwrap();
    let length = u32::from_be_bytes(header) as usize;
    assert!(
        length
            <= heca_config::settings::ConnectionConfig::default()
                .max_frame_bytes
                .get()
    );
    let mut data = vec![0; length];
    stream.read_exact(&mut data).unwrap();
    let mut message: Value = serde_json::from_slice(&data).unwrap();
    if let Some(plain) = message.get_mut("m") {
        return plain.take();
    }
    let packed = message
        .get_mut("t")
        .expect("a server message is plain or a terminal");
    let mut frame = packed["f"].take();
    let styles = packed["s"].as_array().unwrap().len();
    SCREENS.with(|screens| {
        let mut screens = screens.borrow_mut();
        let screen = screens
            .entry((stream.as_raw_fd(), frame["owner"].to_string()))
            .or_default();
        let height = frame["screen"]["rows"].as_u64().unwrap() as usize;
        if packed["a"].as_bool().unwrap() || screen.len() != height {
            *screen = vec![json!({ "cells": [] }); height];
        }
        for row in packed["r"].as_array().unwrap() {
            let mut cells = Vec::new();
            for run in row["r"].as_array().unwrap() {
                assert!(
                    (run["s"].as_u64().unwrap() as usize) < styles,
                    "a run names a style that was sent"
                );
                match run.get("c").and_then(Value::as_str) {
                    Some(chars) => {
                        cells.extend(chars.chars().map(|ch| json!({ "text": ch.to_string() })))
                    }
                    None => cells.extend(
                        run["t"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|cell| json!({ "text": cell[0] })),
                    ),
                }
            }
            screen[row["y"].as_u64().unwrap() as usize] = json!({ "cells": cells });
        }
        frame["screen"]["lines"] = Value::Array(screen.clone());
    });
    json!({ "Terminal": frame })
}

thread_local! {
    /// The screens read so far, per stream and terminal.
    static SCREENS: std::cell::RefCell<std::collections::HashMap<(i32, String), Vec<Value>>> = Default::default();
}

/// The attach line, and the server's answer to it.
pub fn attach_line(stream: &mut UnixStream) {
    stream.write_all(b"@heca-attach 2\n").unwrap();
    let mut answer = [0; b"@heca-attach ok\n".len()];
    stream.read_exact(&mut answer).unwrap();
    assert_eq!(&answer, b"@heca-attach ok\n");
}

pub fn attach(path: &Path) -> (UnixStream, Value) {
    attach_named(path, json!("Attach"))
}

pub fn attach_named(path: &Path, request: Value) -> (UnixStream, Value) {
    let mut stream = UnixStream::connect(path).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    attach_line(&mut stream);
    send(&mut stream, request);
    let attached = receive(&mut stream);
    assert!(attached.get("Attached").is_some(), "{attached}");
    (stream, attached)
}

pub fn screen_lines(frame: &Value) -> Vec<String> {
    frame["screen"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            line["cells"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|cell| cell["text"].as_str())
                .collect()
        })
        .collect()
}

pub fn until_frame(stream: &mut UnixStream, mut accept: impl FnMut(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        assert!(
            Instant::now() < deadline,
            "terminal did not reach the expected state"
        );
        let message = receive(stream);
        if let Some(frame) = message.get("Terminal")
            && accept(frame)
        {
            return frame.clone();
        }
    }
}

/// `heca` isolated in `root`, with `/bin/sh` as the user's shell.
pub fn isolated_command(root: &Path) -> Command {
    let mut command = super::isolated_heca(root);
    command.env("SHELL", "/bin/sh");
    command
}

pub fn start_server() -> (tempfile::TempDir, Server, std::path::PathBuf) {
    start_server_with(
        "/bin/sh",
        "[settings]\nshell_integration = false\nwindow_width = 640\nwindow_height = 280\n",
    )
}

pub fn start_server_with(
    shell: &str,
    settings: &str,
) -> (tempfile::TempDir, Server, std::path::PathBuf) {
    let (dir, path) = server_environment(settings);
    let mut command = isolated_command(dir.path());
    command.env("SHELL", shell);
    let server = serve(command, &path);
    (dir, server, path)
}

/// Start `command` as a headless server on `path`, and wait until it listens. Its stderr is the
/// test's unless `command` already sends it elsewhere.
pub fn serve(mut command: Command, path: &Path) -> Server {
    let mut server = Server(
        command
            .arg("--server")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        assert!(
            server.0.try_wait().unwrap().is_none(),
            "headless server exited at startup"
        );
        assert!(Instant::now() < deadline, "headless server did not bind");
        if UnixStream::connect(path).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    server
}

/// **The config folder of a heca isolated in `root`** — the platform's, under the `HOME` and
/// `XDG_CONFIG_HOME` that [`super::isolated_heca`] gives it.
pub fn config_folder(root: &Path) -> std::path::PathBuf {
    if cfg!(target_os = "macos") {
        root.join("home/Library/Application Support/heca")
    } else {
        root.join("config/heca")
    }
}

/// A folder for a test's server, with `settings` as its user's `config.toml`, and the socket it
/// listens on.
pub fn server_environment(settings: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let config = config_folder(dir.path());
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("config.toml"), settings).unwrap();
    let path = dir.path().join("heca/default.sock");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    (dir, path)
}

pub fn cli(root: &Path, arguments: &[&str]) -> String {
    let output = isolated_command(root).args(arguments).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

pub fn until(stream: &mut UnixStream, variant: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        assert!(Instant::now() < deadline, "server did not send {variant}");
        let message = receive(stream);
        if let Some(value) = message.get(variant) {
            return value.clone();
        }
    }
}

pub fn control(path: &Path, command: Value) -> Value {
    let mut stream = UnixStream::connect(path).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    attach_line(&mut stream);
    send(
        &mut stream,
        json!({"Session":{"request_id":1,"command":command}}),
    );
    let reply = receive(&mut stream);
    assert_eq!(reply["Sessions"]["request_id"], 1);
    assert!(reply["Sessions"]["result"].get("Ok").is_some(), "{reply}");
    reply["Sessions"]["result"]["Ok"].clone()
}

pub fn cli_with_input(root: &Path, arguments: &[&str], input: &str) -> std::process::Output {
    let mut child = isolated_command(root)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

pub fn confirmed_termination(root: &Path, name: &str) -> String {
    let output = cli_with_input(root, &["--kill", name], "y\n");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
