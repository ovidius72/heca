use super::{ShellKind, command_for_spawned_command, resolve_shell, shell_kind};

#[test]
fn a_shell_started_inside_heca_still_reads_the_users_own_zsh_folder() {
    use std::ffi::OsString;
    let root = tempfile::tempdir().unwrap();
    let heca = super::ShellIntegrationAssets::write_to(root.path())
        .unwrap()
        .zsh_zdotdir;
    let heca = heca.to_str().unwrap();
    let own = root.path().join("own");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join(".zshenv"), "export EDITOR=vim\n").unwrap();
    let own = own.to_str().unwrap();
    let users = |inherited: Option<&str>, saved: Option<&str>| {
        super::users_zdotdir(inherited.map(OsString::from), saved.map(OsString::from))
    };
    assert_eq!(users(None, None), "");
    assert_eq!(users(Some(own), None), own);
    assert_eq!(
        users(Some(heca), Some(own)),
        own,
        "inside a heca pane, the folder the outer heca saved"
    );
    assert_eq!(users(Some(heca), Some("")), "");
    assert_eq!(users(Some(heca), Some(heca)), "");
}

#[test]
fn resolve_shell_falls_back_for_missing_or_empty_values() {
    assert_eq!(resolve_shell(None, "/bin/sh"), "/bin/sh");
    assert_eq!(resolve_shell(Some(String::new()), "/bin/sh"), "/bin/sh");
    assert_eq!(resolve_shell(Some("   ".to_string()), "/bin/sh"), "/bin/sh");
}

#[test]
fn resolve_shell_preserves_non_empty_value() {
    assert_eq!(
        resolve_shell(Some("/bin/zsh".to_string()), "/bin/sh"),
        "/bin/zsh"
    );
}

#[test]
fn shell_kind_detects_supported_shell_wrappers() {
    assert_eq!(shell_kind("/bin/bash"), Some(ShellKind::Bash));
    assert_eq!(shell_kind("/usr/local/bin/bash-5.2"), Some(ShellKind::Bash));
    assert_eq!(shell_kind("/opt/homebrew/bin/zsh"), Some(ShellKind::Zsh));
    assert_eq!(shell_kind("/usr/bin/fish"), Some(ShellKind::Fish));
    assert_eq!(shell_kind("/bin/sh"), None);
}

#[test]
fn command_for_spawned_command_uses_shell_execution() {
    let rendered = format!(
        "{:?}",
        command_for_spawned_command("/bin/sh", "lazygit", None)
    );
    #[cfg(windows)]
    assert!(rendered.contains("/C"));
    #[cfg(not(windows))]
    assert!(rendered.contains("-ic"));
    assert!(rendered.contains("lazygit"));
}

mod login_shell {
    use super::super::{LOGIN_SHELL, ShellIntegrationAssets, command_for_shell};
    use std::path::PathBuf;

    fn assets() -> ShellIntegrationAssets {
        ShellIntegrationAssets {
            bash_init: PathBuf::from("/heca/bash_init.sh"),
            fish_init: PathBuf::from("/heca/fish_init.fish"),
            zsh_zdotdir: PathBuf::from("/heca/zsh"),
        }
    }

    fn argv(cmd: &portable_pty::CommandBuilder) -> Vec<String> {
        cmd.get_argv()
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    /// **On macOS the user's shell is a login shell**, so it reads the login files (Homebrew's
    /// `PATH`, for one) however heca was started — from the Dock it gets launchd's bare `PATH`.
    /// Elsewhere it is an ordinary shell, as terminals there start it.
    #[test]
    fn the_users_shell_is_a_login_shell_where_terminals_start_one() {
        let assets = assets();
        for shell in ["/bin/zsh", "/opt/homebrew/bin/fish"] {
            let cmd = command_for_shell(shell, Some(&assets), false, &[], None);
            assert_eq!(
                argv(&cmd).contains(&"-l".to_string()),
                LOGIN_SHELL,
                "{shell}: {:?}",
                argv(&cmd)
            );
        }
        for shell in ["/bin/zsh", "/bin/bash", "/opt/homebrew/bin/fish"] {
            let bare = command_for_shell(shell, None, false, &[], None);
            assert_eq!(
                argv(&bare).contains(&"-l".to_string()),
                LOGIN_SHELL,
                "{shell} without integration"
            );
        }
    }

    /// **A program started again runs through the user's shell, as if typed**: an interactive
    /// shell (a login one where terminals start one) told to `exec` the program, its words
    /// quoted — so it finds what the user's shell puts on `PATH`. Started directly, a resumed
    /// Claude Code had launchd's bare `PATH` and could not run its statusline.
    #[cfg(not(windows))]
    #[test]
    fn a_program_started_again_runs_through_the_users_shell_as_if_typed() {
        let run = crate::backend::ProcessLaunch {
            executable: "/opt/tools/claude".into(),
            arguments: vec!["--resume".into(), "a b".into()],
            cwd: Some("/work".into()),
        };
        let cmd = super::super::command_for_program(&run, run.cwd.as_deref());
        let args = argv(&cmd);
        assert_eq!(
            args.first().map(String::as_str),
            Some(super::super::default_shell().as_str())
        );
        assert!(args.contains(&"-ic".to_string()), "{args:?}");
        assert_eq!(
            args.last().map(String::as_str),
            Some("exec '/opt/tools/claude' '--resume' 'a b'"),
            "{args:?}"
        );
        assert_eq!(
            cmd.get_cwd().map(|c| c.to_string_lossy().into_owned()),
            Some("/work".into())
        );
    }

    /// A login bash ignores `--init-file`, so heca keeps the init file and asks it to read the
    /// login files instead.
    #[test]
    fn bash_keeps_its_init_file_and_is_asked_to_read_the_login_files() {
        let assets = assets();
        let cmd = command_for_shell("/bin/bash", Some(&assets), false, &[], None);
        let args = argv(&cmd);
        assert!(!args.contains(&"-l".to_string()), "{args:?}");
        assert!(args.contains(&"--init-file".to_string()), "{args:?}");
        assert_eq!(cmd.get_env("HECA_LOGIN_SHELL").is_some(), LOGIN_SHELL);
    }

    /// A command run in a pane (lazygit, an agent) is found on the same `PATH` as one typed.
    #[cfg(not(windows))]
    #[test]
    fn a_command_runs_under_the_same_kind_of_shell() {
        let cmd = super::super::command_for_spawned_command("/bin/zsh", "lazygit", None);
        assert_eq!(
            argv(&cmd).contains(&"-l".to_string()),
            LOGIN_SHELL,
            "{:?}",
            argv(&cmd)
        );
        assert!(argv(&cmd).ends_with(&["-ic".to_string(), "lazygit".to_string()]));
    }
}
