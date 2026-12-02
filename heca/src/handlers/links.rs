//! Opening a link, and the check on which links may be opened.

use crate::app::terminal_host::selection::SelectionOwner;
use crate::app_state::AppState;
use crate::input::WmAction;

/// **Letters on every link on screen** (`prefix+Shift+o`): the one picker, over the links each
/// terminal declares (`chrome::panes::terminal::LINK_SCOPE`). A picked letter sends the link's
/// `open_link`, the same act a click on the link with the window's key held sends.
pub fn handle_follow_link(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    super::pick::begin_hint_pick(state, Some(crate::chrome::panes::terminal::LINK_SCOPE))
}

/// Schemes we are willing to hand to the OS opener. OSC 8 links come from
/// terminal output, so we refuse anything that isn't a plain web/file/mail
/// resource (e.g. no `javascript:` / `data:`).
fn link_scheme_allowed(url: &str) -> bool {
    let scheme = url
        .trim()
        .split_once(':')
        .map(|(s, _)| s.to_ascii_lowercase());
    matches!(
        scheme.as_deref(),
        Some("http" | "https" | "mailto" | "file" | "ftp" | "ftps")
    )
}

/// Open `url` in the OS default handler, detached. Best-effort: a missing opener
/// or a spawn failure is logged (debug) and otherwise ignored.
fn open_url_in_os(url: &str) {
    use std::process::{Command, Stdio};
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut c = Command::new("cmd");
        // Empty title arg so a quoted URL isn't treated as the window title.
        c.args(["/C", "start", "", url]);
        c
    };
    let result = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Err(_e) = result {
        #[cfg(debug_assertions)]
        eprintln!("[heca] failed to open link {url}: {_e}");
    }
}

/// Open an OSC 8 hyperlink target. Shared by every surface (HintKey follow-link,
/// Cmd/Ctrl+click, selection-mode `O`, context menu, RPC).
pub fn handle_open_link(_state: &mut AppState, action: &WmAction) -> crate::actions::ActionResult {
    let WmAction::OpenLink { url } = action else {
        return Ok(());
    };
    if link_scheme_allowed(url) {
        open_url_in_os(url);
        Ok(())
    } else {
        Err(format!(
            "refusing to open a link with a disallowed scheme: {url}"
        ))
    }
}

pub fn handle_open_link_at_caret(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    let Some((owner, stable_row, col)) = state.selection.cursor_cell() else {
        return Ok(());
    };
    let SelectionOwner(terminal) = owner;
    let Some(url) = state
        .terminals
        .get(&terminal)
        .and_then(|t| t.link_at_stable(stable_row, col))
    else {
        return Ok(());
    };
    handle_open_link(state, &WmAction::OpenLink { url })
}

#[cfg(test)]
mod open_link_tests {
    use super::link_scheme_allowed;

    #[test]
    fn allows_web_file_mail_schemes() {
        for url in [
            "https://example.com",
            "http://example.com/path",
            "file:///opt/example/x.txt",
            "mailto:a@b.com",
            "ftp://host/f",
            "FTPS://host/f",
        ] {
            assert!(link_scheme_allowed(url), "should allow {url}");
        }
    }

    #[test]
    fn rejects_dangerous_or_schemeless() {
        for url in [
            "javascript:alert(1)",
            "data:text/html,<script>",
            "vbscript:x",
            "example.com",
            "",
        ] {
            assert!(!link_scheme_allowed(url), "should reject {url}");
        }
    }
}
