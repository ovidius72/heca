//! Claude's installed command hooks forward native metadata through the shared report helper.

use super::resume::{
    Arity::{Flag, Many, One, Optional},
    Grammar,
};
use super::*;

/// **Resuming**, from `claude --help` (Claude Code 2.1.323): `-r, --resume [value]` resumes "a
/// conversation by session ID or name". The id goes first, then the user's own options; the prompt
/// (`claude [options] [command] [prompt]`) and every option that picks or starts another
/// conversation are dropped, and `-p/--print` (a non-interactive run) cannot be continued.
static GRAMMAR: Grammar = Grammar {
    options: &[
        ("--add-dir", Many),
        ("--allowedTools", Many),
        ("--allowed-tools", Many),
        ("--betas", Many),
        ("--disallowedTools", Many),
        ("--disallowed-tools", Many),
        ("--file", Many),
        ("--mcp-config", Many),
        ("--tools", Many),
        ("--agent", One),
        ("--agents", One),
        ("--append-system-prompt", One),
        ("--autocompact", One),
        ("--debug-file", One),
        ("--effort", One),
        ("--environment", One),
        ("--fallback-model", One),
        ("--input-format", One),
        ("--json-schema", One),
        ("--max-budget-usd", One),
        ("--model", One),
        ("-n", One),
        ("--name", One),
        ("--output-format", One),
        ("--permission-mode", One),
        ("--permission-prompts", One),
        ("--plugin-dir", One),
        ("--plugin-url", One),
        ("--remote-control-session-name-prefix", One),
        ("--session-id", One),
        ("--setting-sources", One),
        ("--settings", One),
        ("--system-prompt", One),
        ("--system-prompt-snapshot", One),
        ("--cloud", Optional),
        ("-d", Optional),
        ("--debug", Optional),
        ("--from-pr", Optional),
        ("--prompt-suggestions", Optional),
        ("--remote-control", Optional),
        ("-r", Optional),
        ("--resume", Optional),
        ("--teleport", Optional),
        ("-w", Optional),
        ("--worktree", Optional),
        ("--allow-dangerously-skip-permissions", Flag),
        ("--ax-screen-reader", Flag),
        ("--bare", Flag),
        ("--bg", Flag),
        ("--background", Flag),
        ("--brief", Flag),
        ("--chrome", Flag),
        ("-c", Flag),
        ("--continue", Flag),
        ("--dangerously-skip-permissions", Flag),
        ("--desktop", Flag),
        ("--disable-slash-commands", Flag),
        ("--exclude-dynamic-system-prompt-sections", Flag),
        ("--fork-session", Flag),
        ("--forward-subagent-text", Flag),
        ("-h", Flag),
        ("--help", Flag),
        ("--ide", Flag),
        ("--include-hook-events", Flag),
        ("--include-partial-messages", Flag),
        ("--no-chrome", Flag),
        ("--no-session-persistence", Flag),
        ("-p", Flag),
        ("--print", Flag),
        ("--replay-user-messages", Flag),
        ("--restricted", Flag),
        ("--safe-mode", Flag),
        ("--strict-mcp-config", Flag),
        ("--tmux", Flag),
        ("--verbose", Flag),
        ("-v", Flag),
        ("--version", Flag),
    ],
    subcommands: &[
        "agents",
        "attach",
        "auth",
        "auto-mode",
        "doctor",
        "gateway",
        "import",
        "install",
        "logs",
        "mcp",
        "plugin",
        "plugins",
        "purge",
        "respawn",
        "rm",
        "setup-token",
        "stop",
        "kill",
        "ultrareview",
        "update",
        "upgrade",
    ],
    resumes_with: None,
    replaced: &[
        "-r",
        "--resume",
        "-c",
        "--continue",
        "--session-id",
        "--fork-session",
        "--from-pr",
        "--teleport",
        "--cloud",
        "--environment",
        "--bg",
        "--background",
        "-w",
        "--worktree",
        "--tmux",
    ],
    refused: &[
        "-p",
        "--print",
        "-h",
        "--help",
        "-v",
        "--version",
        "--desktop",
    ],
    resume: "--resume",
    keeps_first_word: false,
    open_elsewhere: Some(running_in_the_background),
};

/// How long `claude agents --json` may take before heca resumes without its answer.
const AGENTS_LIST_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// **Whether the conversation `session_id` runs in Claude Code's background**, asked of Claude
/// itself (`claude agents --json`, Claude Code 2.1.332: "Print active sessions (interactive and
/// background) as a JSON array"). Claude refuses `--resume` of such a conversation ("That session is
/// running in the background … Run `claude attach <id>`"), so the pane would get that refusal; the
/// user is told how to open it instead. No answer in time, or one that cannot be read, resumes as
/// before.
fn running_in_the_background(original: &ProcessLaunch, session_id: &str) -> Option<String> {
    let mut child = std::process::Command::new(&original.executable)
        .args(["agents", "--json"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let deadline = std::time::Instant::now() + AGENTS_LIST_WAIT;
    while child.try_wait().ok()?.is_none() {
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let mut out = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut out).ok()?;
    background_entry(&out, session_id)
}

/// The words for `session_id` when the `claude agents --json` listing `listing` has it running in
/// the background.
fn background_entry(listing: &str, session_id: &str) -> Option<String> {
    let sessions: Vec<serde_json::Value> = serde_json::from_str(listing).ok()?;
    let entry = sessions.iter().find(|session| {
        session["sessionId"].as_str() == Some(session_id)
            && session["kind"].as_str() == Some("background")
    })?;
    let short = entry["id"].as_str().unwrap_or(session_id);
    Some(format!(
        "it is running in Claude Code's background ({short}); open it with `claude attach {short}`"
    ))
}

pub(super) fn configured(config: &AgentsConfig) -> Option<Driver> {
    Driver::configured(
        "claude",
        config,
        AgentIcon::svg(include_str!("assets/icons/claude.svg")),
        environment,
        integration,
        Some(&GRAMMAR),
    )
}

fn integration(
    driver: &Driver,
    context: &IntegrationContext,
) -> Result<AgentIntegration, AgentError> {
    let path = context
        .location("CLAUDE_CONFIG_DIR", ".claude")
        .join("settings.json");
    bundled(
        driver,
        hooks::registrations(driver, path, &context.reporter)?,
    )
}

#[cfg(test)]
mod background_tests {
    /// **A conversation Claude lists as running in the background is named, with how to open it**;
    /// one it lists as interactive, one it does not list and a listing it cannot read say nothing.
    /// The listing is the shape `claude agents --json` printed (Claude Code 2.1.332).
    #[test]
    fn a_conversation_running_in_the_background_is_named_with_how_to_open_it() {
        let listing = r#"[
            {"id":"7f4378b8","kind":"background","sessionId":"7f4378b8-1a7c","state":"working"},
            {"pid":90945,"kind":"interactive","sessionId":"425ec21f-39b9"}
        ]"#;
        assert_eq!(
            super::background_entry(listing, "7f4378b8-1a7c").as_deref(),
            Some(
                "it is running in Claude Code's background (7f4378b8); open it with `claude attach 7f4378b8`"
            )
        );
        assert_eq!(super::background_entry(listing, "425ec21f-39b9"), None);
        assert_eq!(super::background_entry(listing, "nope"), None);
        assert_eq!(super::background_entry("not json", "7f4378b8-1a7c"), None);
    }
}
