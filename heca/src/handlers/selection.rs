//! Selection mode, copy and paste.

use crate::app::terminal_host::selection::{SelectionOwner, SelectionRegion, SelectionSource};
use crate::app::terminal_host::{
    enter_selection_mode_for_focused_terminal, move_focused_terminal_selection,
};
use crate::app_state::{AppState, InputMode};
use crate::input::WmAction;

/// Enter the host-owned selection input mode.
///
/// For terminal panes, this action starts or resumes a host-grid selection at
/// the focused terminal cursor so keyboard selection works immediately.
/// For panes that do not yet expose a selection adapter, it still falls back
/// to a pure input-mode transition.
///
/// The action only transitions the input mode so that:
/// - status bar shows `SELECTION`
/// - `Esc` / `Enter` semantics become "clear / confirm selection"
/// - other keys are not forwarded to the focused backend
///
/// Pre-existing selections are allowed: a user who confirmed a selection
/// with `Enter` (leaving it in the `Selected` phase) can re-enter selection
/// mode to reposition it. Mode-internal keyboard behavior (`Esc` clears,
/// `Enter` confirms, `prefix` returns to Prefix, movement keys update the
/// focus cell) is owned by
/// `app::input::handle_selection_mode`.
pub fn handle_enter_selection_mode(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    // If we can't place a caret on the focused terminal, do nothing.
    // Entering selection mode without a caret violates the contract:
    // the user must have a caret position to move and begin selection from.
    let _ = enter_selection_mode_for_focused_terminal(state);
    Ok(())
}

pub fn handle_selection_left(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    let _ = move_focused_terminal_selection(state, 0, -1);
    Ok(())
}

pub fn handle_selection_right(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    let _ = move_focused_terminal_selection(state, 0, 1);
    Ok(())
}

pub fn handle_selection_up(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    let _ = move_focused_terminal_selection(state, -1, 0);
    Ok(())
}

pub fn handle_selection_down(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    let _ = move_focused_terminal_selection(state, 1, 0);
    Ok(())
}

/// Begin selection from the caret position.
///
/// When in caret-only state (selection mode entered but no selection started),
/// this starts a selection with anchor and focus both at the caret position.
/// Movement keys will then grow the selection from that point.
///
/// If a selection already exists, this is a no-op — the user should clear
/// and re-enter if they want to restart selection from a different point.
/// This avoids accidental loss of an in-progress selection.
pub fn handle_begin_selection(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    if state.selection.is_caret() {
        state
            .selection
            .begin_selection_from_caret(SelectionSource::KeyboardMode);
    }
    // If selection already exists: no-op. Document the policy — user must
    // clear (Esc) and re-enter selection mode to restart from caret.;
    Ok(())
}

/// Toggle which endpoint of the selection is active (anchor vs focus).
///
/// After toggling, movement keys update the other end of the selection.
/// This lets the keyboard user grow the selection from both ends without
/// restarting.
pub fn handle_toggle_selection_endpoint(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    state.selection.toggle_selection_endpoint();
    Ok(())
}

/// Clear the active selection and exit selection input mode.
pub fn handle_clear_selection(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    state.selection.clear();
    if matches!(state.input_mode, InputMode::Selection) {
        state.input_mode = InputMode::Normal;
    }
    Ok(())
}

/// Write text to the system clipboard via `arboard`; shared by selection-copy
/// and the `OSC 52` clipboard-write path. Failures are logged in debug builds.
pub(crate) fn set_system_clipboard(text: &str) {
    match arboard::Clipboard::new() {
        Ok(mut clipboard) => {
            if let Err(e) = clipboard.set_text(text) {
                #[cfg(debug_assertions)]
                eprintln!("[heca] clipboard write failed: {e}");
                let _ = e; // Suppress unused warning in release.
            }
        }
        Err(e) => {
            #[cfg(debug_assertions)]
            eprintln!("[heca] clipboard unavailable: {e}");
            let _ = e;
        }
    }
}

/// Copy the active host-grid selection text to the system clipboard.
///
/// Routes through the action registry so it is reachable from keyboard,
/// mouse/UI, and RPC. The extraction uses the shared `SelectionState` and
/// the terminal backend snapshot — no terminal-only selection state.
///
/// # Clipboard contract
///
/// - Uses the system clipboard via `arboard`.
/// - If clipboard write fails, logs in debug builds and keeps app state coherent.
/// - Does NOT clear the selection after copy — the user clears explicitly.
/// - Safe no-op when there is no active selection or the owner is unsupported.
pub fn handle_copy_selection(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    let request = {
        let active = match state.selection.active() {
            Some(a) => a,
            None => return Ok(()), // No active selection — safe no-op.
        };
        let SelectionOwner(terminal) = active.owner;
        let SelectionRegion {
            anchor_stable_row,
            focus_stable_row,
            ..
        } = active.region;
        let (start_stable, end_stable) = (
            anchor_stable_row.min(focus_stable_row),
            anchor_stable_row.max(focus_stable_row),
        );

        // Get the terminal snapshot for the owning pane.
        let snapshot = match state
            .client
            .backends
            .get_by_id(terminal)
            .and_then(|b| b.terminal_snapshot())
        {
            Some(s) => s,
            None => return Ok(()), // No snapshot — safe no-op.
        };

        (
            terminal,
            start_stable,
            end_stable,
            snapshot.cols,
            snapshot.default_bg,
        )
    };
    let selection = state.selection.clone();
    let (terminal, start, end, cols, background) = request;
    state.client.read_lines(terminal, start, end, move |lines| {
        let text = crate::app::terminal_host::selection::extract_selection_text(
            &selection, &lines, start, cols, background,
        );
        crate::client::ReadEffect::Clipboard { text, selection }
    });
    Ok(())
}

pub(crate) fn finish_copy(
    state: &mut AppState,
    selection: crate::app::terminal_host::selection::SelectionState,
    text: Option<String>,
) {
    let Some(text) = text.filter(|text| !text.is_empty()) else {
        return;
    };
    set_system_clipboard(&text);
    // A delayed response must not clear a selection the user made after this copy request.
    if state.selection != selection {
        return;
    }

    // Copying ends the selection, however it was made. Outside selection mode — a mouse selection —
    // that is all; inside it, the caret below stays where the selection ended so the keyboard can
    // carry on.
    if !matches!(state.input_mode, InputMode::Selection) {
        state.selection.clear();
        return;
    }

    // Clear the active selection but stay in selection mode with the caret
    // at the last focus position. This way the user can immediately navigate
    // or start a new selection without the Q5 snap-to-bottom triggering.
    if let Some(active) = state.selection.active() {
        let SelectionRegion {
            focus_stable_row,
            focus_col,
            ..
        } = active.region;
        let owner = active.owner;
        state
            .selection
            .set_caret(owner, focus_stable_row, focus_col);
    } else {
        state.selection.clear();
    }
}

/// Paste the system clipboard into the terminal the keyboard is on — a pane's, or one in a dock or
/// a popup.
///
/// The backend wraps the text in bracketed-paste markers when the program enabled that mode (see
/// `PaneBackend::paste`), so editors treat it as literal input.
pub fn handle_paste_clipboard(
    state: &mut AppState,
    _action: &WmAction,
) -> crate::actions::ActionResult {
    let text = system_clipboard_text()?;
    if let Some(backend) = state.keyboard_backend_mut() {
        backend.paste(&text);
    }
    Ok(())
}

pub(crate) fn system_clipboard_text() -> Result<String, String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|error| format!("clipboard unavailable: {error}"))?;
    clipboard
        .get_text()
        .map_err(|error| format!("clipboard read failed: {error}"))
}
