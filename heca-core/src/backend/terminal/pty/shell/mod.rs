//! Shell selection, startup files and command construction for pane processes.
use super::ShellIntegrationAssets;
use portable_pty::CommandBuilder;
use std::path::Path;

pub(super) fn command_for_shell(
    shell: &str,
    shell_integration: Option<&ShellIntegrationAssets>,
    env_clear: bool,
    env: &[(String, String)],
    cwd: Option<&Path>,
) -> CommandBuilder {
    let mut cmd = CommandBuilder::new(shell);
    if let Some(cwd) = cwd {
        cmd.cwd(cwd);
    }
    if env_clear {
        cmd.env_clear();
    }
    for (key, value) in env {
        cmd.env(key, value);
    }
    let kind = shell_kind(shell);
    let Some(assets) = shell_integration else {
        if LOGIN_SHELL && kind.is_some() {
            cmd.arg("-l");
        }
        return cmd;
    };

    match kind {
        Some(ShellKind::Bash) => {
            // `--init-file` is ignored by a login bash, so the init file itself reads the login
            // files when asked to (`HECA_LOGIN_SHELL`).
            if LOGIN_SHELL {
                cmd.env("HECA_LOGIN_SHELL", "1");
            }
            cmd.arg("--init-file");
            cmd.arg(&assets.bash_init);
        }
        Some(ShellKind::Zsh) => {
            if LOGIN_SHELL {
                cmd.arg("-l");
            }
            cmd.env(
                "OLD_ZDOTDIR",
                users_zdotdir(std::env::var_os("ZDOTDIR"), std::env::var_os("OLD_ZDOTDIR")),
            );
            cmd.env("ZDOTDIR", &assets.zsh_zdotdir);
        }
        Some(ShellKind::Fish) => {
            if LOGIN_SHELL {
                cmd.arg("-l");
            }
            cmd.arg("-C");
            cmd.arg(format!("source {}", assets.fish_init.display()));
        }
        None => {}
    }

    cmd
}

/// **Whether the user's shell starts as a login shell** — on macOS, as Terminal.app and iTerm2 do.
///
/// An app started from the Dock or the Finder gets launchd's bare `PATH`, not the one a terminal
/// has; the user's `PATH` (Homebrew's `brew shellenv`, for one) is set in the login files
/// (`~/.zprofile`, `~/.bash_profile`, fish's login config). A login shell reads them, so a command
/// typed in heca is found however heca was started. Linux desktops start a session from a login
/// shell already, and terminals there start ordinary shells.
const LOGIN_SHELL: bool = cfg!(target_os = "macos");

pub(super) fn command_for_spawned_command(
    shell: &str,
    command: &str,
    cwd: Option<&Path>,
) -> CommandBuilder {
    let mut cmd = CommandBuilder::new(shell);
    if let Some(cwd) = cwd {
        cmd.cwd(cwd);
    }
    #[cfg(windows)]
    {
        cmd.arg("/C");
        cmd.arg(command);
    }
    #[cfg(not(windows))]
    {
        // Use interactive command mode so terminal-first programs keep shell UX
        // features such as job control and interactive rc sourcing — and a login shell where
        // the user's shell starts as one, so the command is found on the user's `PATH`.
        if LOGIN_SHELL && shell_kind(shell).is_some() {
            cmd.arg("-l");
        }
        cmd.arg("-ic");
        cmd.arg(command);
    }
    cmd
}

/// **A program started again — a harness resumed, `nvim` brought back — runs as if typed in the
/// pane**: through the user's shell, the way [`command_for_spawned_command`] runs a typed command,
/// so it finds what the user's shell puts on `PATH` (Homebrew from the login files, a Node manager
/// from the interactive ones). Started directly, it had only the `PATH` heca itself was given —
/// launchd's, for an app opened from the Dock — and a resumed Claude Code could not run its
/// statusline. `exec` keeps the program as the pane's own process.
#[cfg(not(windows))]
pub(super) fn command_for_program(
    run: &crate::backend::ProcessLaunch,
    cwd: Option<&Path>,
) -> CommandBuilder {
    let line = std::iter::once(run.executable.as_os_str())
        .chain(run.arguments.iter().map(std::ffi::OsString::as_os_str))
        .map(|word| crate::agent::quote(&word.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    command_for_spawned_command(&default_shell(), &format!("exec {line}"), cwd)
}

/// On Windows a program is started directly: there is no login environment to take from a shell.
#[cfg(windows)]
pub(super) fn command_for_program(
    run: &crate::backend::ProcessLaunch,
    cwd: Option<&Path>,
) -> CommandBuilder {
    let mut command = CommandBuilder::new(&run.executable);
    command.args(&run.arguments);
    if let Some(cwd) = cwd {
        command.cwd(cwd);
    }
    command
}

#[cfg(not(windows))]
pub(super) fn agent_command(shell: &str, bin: &Path, command: &str) -> String {
    let bin = crate::agent::quote(&bin.to_string_lossy());
    if shell_kind(shell) == Some(ShellKind::Fish) {
        format!("set -gx PATH {bin} $PATH; {command}")
    } else {
        format!("export PATH={bin}:\"$PATH\"; {command}")
    }
}

#[cfg(windows)]
pub(super) fn agent_command(_shell: &str, _bin: &Path, command: &str) -> String {
    // The reporting wrappers use Unix shell integration. Keep Windows commands unchanged.
    command.to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShellKind {
    Bash,
    Zsh,
    Fish,
}

fn shell_kind(shell: &str) -> Option<ShellKind> {
    match Path::new(shell).file_name()?.to_str()? {
        name if name.starts_with("bash") => Some(ShellKind::Bash),
        name if name.starts_with("zsh") => Some(ShellKind::Zsh),
        name if name.starts_with("fish") => Some(ShellKind::Fish),
        _ => None,
    }
}

pub(super) fn default_shell() -> String {
    #[cfg(windows)]
    {
        resolve_shell(std::env::var("COMSPEC").ok(), "cmd.exe")
    }

    #[cfg(not(windows))]
    {
        resolve_shell(std::env::var("SHELL").ok(), "/bin/sh")
    }
}

fn resolve_shell(shell: Option<String>, fallback: &str) -> String {
    shell
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

/// **The user's own zsh config folder**, for heca's startup files to read first.
///
/// It is the inherited `ZDOTDIR` — unless that is a heca folder ([`is_heca_zsh_folder`](crate::backend::terminal::launch::is_heca_zsh_folder): this
/// heca's, or that of any heca whose pane started this one, whatever its version), which is what a
/// shell started inside a heca pane inherits. Handing a heca folder on would make heca's `.zshenv`
/// read heca's again — itself, until zsh gives up ("job table full or recursion limit exceeded") —
/// so the folder the outer heca saved in `OLD_ZDOTDIR` is the user's.
fn users_zdotdir(
    inherited: Option<std::ffi::OsString>,
    saved: Option<std::ffi::OsString>,
) -> std::ffi::OsString {
    let is_heca = |dir: &std::ffi::OsStr| {
        crate::backend::terminal::launch::is_heca_zsh_folder(std::path::Path::new(dir))
    };
    match inherited {
        Some(dir) if is_heca(&dir) => saved.filter(|saved| !is_heca(saved)).unwrap_or_default(),
        Some(dir) => dir,
        None => Default::default(),
    }
}

#[cfg(test)]
mod tests;
