use super::ShellIntegrationAssets;
use super::engine::SharedWriter;
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

type WakeCallback = Arc<dyn Fn() + Send + Sync>;

mod error;
mod shell;
pub use error::{PtyError, PtyOperation};
use shell::{
    agent_command, command_for_program, command_for_shell, command_for_spawned_command,
    default_shell,
};

pub(super) enum PtyRead {
    Data(Vec<u8>),
    Empty,
    Disconnected,
}

/// Cross-platform PTY handle with buffered output delivery.
pub(super) struct PtyHandle {
    pub(super) launch: crate::backend::ProcessLaunch,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    /// `None` once the program has ended and the terminal was closed so its last output drains
    /// ([`finish_output`](Self::finish_output)).
    master: Option<Box<dyn portable_pty::MasterPty + Send>>,
    writer: SharedWriter,
    rx: Receiver<Vec<u8>>,
    /// The resolved shell path this PTY spawned (e.g. `/bin/zsh`). Used by the
    /// backend to report the foreground program name when the shell itself is
    /// foreground (`Idle`).
    shell: String,
}

/// A folder to start in must be a folder. Checked before the fork: the child's own `chdir` failing
/// does not fail the spawn, it just leaves a dead pane that exited with an error nobody sees.
fn check_cwd(cwd: Option<&Path>) -> Result<(), PtyError> {
    match cwd {
        Some(dir) if !dir.is_dir() => Err(PtyError::new(
            PtyOperation::Spawn,
            anyhow::anyhow!("{} is not a folder", dir.display()),
        )),
        _ => Ok(()),
    }
}

/// Process-launch inputs, kept together for shell and direct-command terminals.
pub(super) struct PtyLaunchOptions<'a> {
    pub(super) shell_override: Option<&'a str>,
    pub(super) shell_integration: Option<&'a ShellIntegrationAssets>,
    pub(super) env_clear: bool,
    pub(super) env: &'a [(String, String)],
    pub(super) cwd: Option<&'a Path>,
    pub(super) agents: Option<&'a crate::agent::AgentSession>,
}

impl PtyHandle {
    pub(super) fn command_launch(
        &self,
        command: &str,
        cwd: Option<&Path>,
    ) -> Result<crate::backend::ProcessLaunch, PtyError> {
        process_launch(&command_for_spawned_command(&self.shell, command, cwd), cwd)
    }

    pub(super) fn new_with_process(
        cols: usize,
        rows: usize,
        cell_px: (f32, f32),
        wake: Option<WakeCallback>,
        process: &crate::backend::ProcessLaunch,
        started_as: Option<&crate::backend::ProcessLaunch>,
    ) -> Result<Self, PtyError> {
        check_cwd(process.cwd.as_deref())?;
        // What is run — `started_as` when the process goes through a launcher — while `process`
        // stays what the pane records and saves.
        let run = started_as.unwrap_or(process);
        let command = command_for_program(run, process.cwd.as_deref());
        let pair = native_pty_system()
            .openpty(pty_size(cols, rows, cell_px))
            .map_err(|error| PtyError::new(PtyOperation::OpenPty, error))?;
        Self::spawn_with_command_builder(
            pair,
            process.executable.display().to_string(),
            command,
            process.clone(),
            wake,
        )
    }
    pub(super) fn new_with_shell(
        cols: usize,
        rows: usize,
        cell_px: (f32, f32),
        wake_on_output: Option<WakeCallback>,
        options: PtyLaunchOptions<'_>,
    ) -> Result<Self, PtyError> {
        check_cwd(options.cwd)?;
        let pty_system = native_pty_system();
        let size = pty_size(cols, rows, cell_px);
        let pair = pty_system
            .openpty(size)
            .map_err(|err| PtyError::new(PtyOperation::OpenPty, err))?;

        let shell = options
            .shell_override
            .map(str::to_string)
            .unwrap_or_else(default_shell);
        let mut cmd = command_for_shell(
            &shell,
            options.shell_integration,
            options.env_clear,
            options.env,
            options.cwd,
        );
        let original = command_for_shell(&shell, None, options.env_clear, options.env, options.cwd);
        if let Some(agents) = options.agents {
            cmd.env("HECA_AGENT_BIN", agents.bin());
        }
        Self::spawn_with_command_builder(
            pair,
            shell,
            cmd,
            process_launch(&original, options.cwd)?,
            wake_on_output,
        )
    }

    pub(super) fn new_with_command(
        cols: usize,
        rows: usize,
        cell_px: (f32, f32),
        wake_on_output: Option<WakeCallback>,
        command: &str,
        options: PtyLaunchOptions<'_>,
    ) -> Result<Self, PtyError> {
        check_cwd(options.cwd)?;
        let pty_system = native_pty_system();
        let size = pty_size(cols, rows, cell_px);
        let pair = pty_system
            .openpty(size)
            .map_err(|err| PtyError::new(PtyOperation::OpenPty, err))?;

        // An explicit shell wins over `$SHELL`: a caller that needs the same behaviour on every
        // machine cannot have the user's interactive rc in the way.
        let shell = options
            .shell_override
            .map(str::to_string)
            .unwrap_or_else(default_shell);
        let prepared = options
            .agents
            .map(|agents| agent_command(&shell, &agents.bin(), command));
        let cmd = command_for_spawned_command(
            &shell,
            prepared.as_deref().unwrap_or(command),
            options.cwd,
        );
        let original = command_for_spawned_command(&shell, command, options.cwd);
        Self::spawn_with_command_builder(
            pair,
            shell,
            cmd,
            process_launch(&original, options.cwd)?,
            wake_on_output,
        )
    }

    fn spawn_with_command_builder(
        pair: portable_pty::PtyPair,
        shell: String,
        mut cmd: CommandBuilder,
        launch: crate::backend::ProcessLaunch,
        wake_on_output: Option<WakeCallback>,
    ) -> Result<Self, PtyError> {
        strip_host_only(&mut cmd);
        describe_terminal(&mut cmd);
        // A shell with no locale miscounts every non-ASCII character in its prompt — see `locale`.
        if let Some(lang) = super::locale::missing_lang() {
            cmd.env("LANG", lang);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|err| PtyError::new(PtyOperation::Spawn, err))?;

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| PtyError::new(PtyOperation::CloneReader, err))?;
        let writer = SharedWriter::new(
            pair.master
                .take_writer()
                .map_err(|err| PtyError::new(PtyOperation::TakeWriter, err))?,
        );

        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    // End of file: the slave side is closed for good.
                    Ok(0) => {
                        if let Some(wake) = wake_on_output.as_ref() {
                            wake();
                        }
                        break;
                    }
                    Ok(n) => {
                        if tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                        if let Some(wake) = wake_on_output.as_ref() {
                            wake();
                        }
                    }
                    // **A recoverable read error is not the end of the terminal.** Read on again;
                    // see `read_ends_the_reader` for why this is not a detail.
                    Err(err) if !read_ends_the_reader(&err) => continue,
                    Err(_) => {
                        if let Some(wake) = wake_on_output.as_ref() {
                            wake();
                        }
                        break;
                    }
                }
            }
        });

        Ok(Self {
            launch,
            child,
            master: Some(pair.master),
            writer,
            rx,
            shell,
        })
    }

    /// **Let the last output of an ended program reach end of file.** On unix the terminal hangs up
    /// by itself when the program's side closes, so the reader sees end of file with nothing done
    /// here. A Windows pseudo console keeps its output open until it is closed, so the reader would
    /// never see end of file: it is closed here, which flushes what the program wrote and then ends
    /// the reader.
    pub(super) fn finish_output(&mut self) {
        if cfg!(windows) {
            self.master = None;
        }
    }

    pub(super) fn writer(&self) -> SharedWriter {
        self.writer.clone()
    }

    /// The resolved shell path this PTY spawned (e.g. `/bin/zsh`).
    #[cfg(unix)]
    pub(super) fn shell_path(&self) -> &str {
        &self.shell
    }

    /// The PTY child's process-group leader pid (the shell's pgrp). `None` where
    /// the platform exposes no such accessor.
    #[cfg(unix)]
    pub(super) fn process_group_leader(&self) -> Option<libc::pid_t> {
        self.master.as_ref()?.process_group_leader()
    }

    /// The PTY child's own process id — the shell or program heca started. Unlike
    /// [`process_group_leader`](Self::process_group_leader), it does not move when that shell
    /// hands the terminal to a job it starts.
    // Only the unix reporting test reads it.
    #[cfg(all(test, unix))]
    pub(super) fn child_pid(&self) -> Option<u32> {
        self.child.process_id()
    }

    /// The raw fd of the PTY master, for `tcgetpgrp` (foreground pgrp lookup).
    /// `None` where the platform exposes no such accessor.
    #[cfg(unix)]
    pub(super) fn as_raw_fd(&self) -> Option<std::os::unix::io::RawFd> {
        self.master.as_ref()?.as_raw_fd()
    }

    pub(super) fn resize(
        &self,
        cols: usize,
        rows: usize,
        cell_px: (f32, f32),
    ) -> Result<(), PtyError> {
        // A terminal closed after its program ended has nothing left to resize.
        let Some(master) = &self.master else {
            return Ok(());
        };
        master
            .resize(pty_size(cols, rows, cell_px))
            .map_err(|err| PtyError::new(PtyOperation::Resize, err))
    }

    pub(super) fn try_read(&self) -> PtyRead {
        match self.rx.try_recv() {
            Ok(bytes) => PtyRead::Data(bytes),
            Err(TryRecvError::Empty) => PtyRead::Empty,
            Err(TryRecvError::Disconnected) => PtyRead::Disconnected,
        }
    }

    pub(super) fn try_wait(&mut self) -> std::io::Result<Option<portable_pty::ExitStatus>> {
        self.child.try_wait()
    }
}

fn process_launch(
    command: &CommandBuilder,
    cwd: Option<&Path>,
) -> Result<crate::backend::ProcessLaunch, PtyError> {
    let [executable, arguments @ ..] = command.get_argv().as_slice() else {
        return Err(PtyError::new(
            PtyOperation::Spawn,
            anyhow::anyhow!("missing executable"),
        ));
    };
    let cwd = cwd
        .map(Path::to_owned)
        .or_else(|| std::env::current_dir().ok());
    Ok(crate::backend::ProcessLaunch {
        executable: executable.into(),
        arguments: arguments.to_vec(),
        cwd,
    })
}

/// Whether a failed read from the PTY master means the terminal is **over**, or merely that this
/// one call did not complete.
///
/// **Getting this wrong kills the user's shell.** The reader thread owns the only cloned read handle
/// on the master; when it returns, that handle drops, the kernel hangs up the terminal, and the
/// child's process group is sent `SIGHUP`. So ending the thread does not just stop reading — it
/// **terminates whatever was running in the pane**, and heca then closes the pane because its child
/// exited.
///
/// It used to end on **any** error. `EINTR` is the ordinary case: a signal delivered while a read is
/// blocked interrupts it, and the caller is expected to read again. Resizing a PTY raises `SIGWINCH`
/// on the child's process group, and dragging a pane divider with the mouse resizes on **every
/// frame** — hundreds of times a second. One interrupted read in that storm was enough to take the
/// pane down, which is why the keyboard resize (a handful of calls) never did it and the mouse did
/// it "after a few attempts".
///
/// `Interrupted` and `WouldBlock` are retried; everything else is treated as fatal, as before.
fn read_ends_the_reader(err: &std::io::Error) -> bool {
    !matches!(
        err.kind(),
        std::io::ErrorKind::Interrupted | std::io::ErrorKind::WouldBlock
    )
}

fn pty_size(cols: usize, rows: usize, cell_px: (f32, f32)) -> PtySize {
    let cols = cols.max(1);
    let rows = rows.max(1);
    // Report pixel dimensions in the PTY winsize (`TIOCSWINSZ`). Programs read
    // them back via `ioctl(TIOCGWINSZ)` to size inline images — `kitten icat`
    // errors outright without them, and Yazi's kitty/sixel previewers need them
    // to render at all. A per-cell size of at least 1px keeps the totals valid.
    let cell_w = cell_px.0.round().max(1.0) as usize;
    let cell_h = cell_px.1.round().max(1.0) as usize;
    PtySize {
        rows: rows as u16,
        cols: cols as u16,
        pixel_width: (cols * cell_w).min(u16::MAX as usize) as u16,
        pixel_height: (rows * cell_h).min(u16::MAX as usize) as u16,
    }
}

#[cfg(test)]
mod tests;

/// **What the terminal heca was started from said about itself** — untrue of the terminal a pane is,
/// so no program in one inherits it: started from a terminal without colour (`NO_COLOR`) or of
/// another size (`COLUMNS`, `LINES`), heca would pass that on to every program in every pane.
const LAUNCHING_TERMINAL_ENV: &[&str] = &["NO_COLOR", "COLUMNS", "LINES"];

/// **Tell a program in a pane the terminal it runs in** — heca's own, never the one heca itself was
/// started from ([`LAUNCHING_TERMINAL_ENV`]).
fn describe_terminal(cmd: &mut CommandBuilder) {
    for name in LAUNCHING_TERMINAL_ENV {
        cmd.env_remove(name);
    }
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    // Advertise WezTerm-compatible image support. heca embeds wezterm-term and
    // genuinely renders the same inline-image protocols WezTerm does (iTerm2
    // `OSC 1337` + Sixel), but tools pick their image protocol by sniffing the
    // terminal identity. Without a recognized identity, image viewers like Yazi
    // fall back to Kitty Unicode placeholders — a mode no WezTerm release
    // implements either, which renders as garbage. Presenting as WezTerm makes
    // them choose the iTerm2 protocol heca supports, exactly as they do in real
    // WezTerm. See `terminal-09`.
    cmd.env("TERM_PROGRAM", "WezTerm");
    cmd.env("TERM_PROGRAM_VERSION", "20240203-110809-5046fc22");
}

/// The environment variables no program in a pane inherits, as the host named them.
static HOST_ONLY_ENV: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// Remove from `cmd` what belongs to the host and to no program it starts (`keep_from_panes`) —
/// inherited or set, it is gone.
fn strip_host_only(cmd: &mut CommandBuilder) {
    for name in HOST_ONLY_ENV.get().into_iter().flatten() {
        cmd.env_remove(name);
    }
}

/// **Keep these variables from every program started in a pane** — the host's own settings (where
/// its config and data live), which a program, or a heca started inside a pane, must not see. Said
/// once, as the host starts; the names are the host's, this only removes them.
pub fn keep_from_panes(names: &[&str]) {
    let _ = HOST_ONLY_ENV.set(names.iter().map(|name| name.to_string()).collect());
}

#[cfg(test)]
mod host_only_tests {
    use super::*;

    /// **What the host keeps from panes never reaches a program in one** — inherited from the host's
    /// own environment or set on the way, it is removed; everything else passes through.
    #[test]
    fn what_the_host_keeps_from_panes_never_reaches_a_program() {
        keep_from_panes(&["HECA_T588_HOST_ONLY"]);
        let mut cmd = CommandBuilder::new("sh");
        cmd.env("HECA_T588_HOST_ONLY", "/tmp/somewhere");
        cmd.env("HECA_T588_PASSES", "1");
        strip_host_only(&mut cmd);
        assert_eq!(cmd.get_env("HECA_T588_HOST_ONLY"), None, "removed");
        assert!(
            cmd.get_env("HECA_T588_PASSES").is_some(),
            "the rest passes through"
        );
    }

    /// **A pane is told heca's terminal, never the one heca was started from** — a launching
    /// terminal without colour or of another size reaches no program; heca's own `TERM` and
    /// `COLORTERM` do.
    #[test]
    fn a_pane_is_told_heca_s_terminal_not_the_one_heca_was_started_from() {
        let mut cmd = CommandBuilder::new("sh");
        for (name, value) in [
            ("NO_COLOR", "1"),
            ("COLUMNS", "40"),
            ("LINES", "10"),
            ("TERM", "dumb"),
            ("COLORTERM", ""),
        ] {
            cmd.env(name, value);
        }
        describe_terminal(&mut cmd);
        for name in ["NO_COLOR", "COLUMNS", "LINES"] {
            assert_eq!(cmd.get_env(name), None, "{name}");
        }
        assert_eq!(cmd.get_env("TERM").unwrap(), "xterm-256color");
        assert_eq!(cmd.get_env("COLORTERM").unwrap(), "truecolor");
    }
}
