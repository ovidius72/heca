//! **Keeping the retained chrome in step with the session**.
//!
//! Two directions, and the split between them is the point:
//!
//! - [`sync_chrome_state`] pushes the **session** into the reactive store — what is active, what is
//!   collapsed, what a pane is running. The store is what components and plugins read.
//! - [`sync_chrome_signals`] pushes the **store** into the retained widget tree, through the signals
//!   a component registered while building itself. This is what lets focus move without
//!   rebuilding anything: `ChromeShape::signature` deliberately excludes focus, so a state read at
//!   build time would freeze for the session.
//!
//! [`ChromeSignals`] is the list a component fills in as it builds. **A state that changes with
//! focus must be published here**, a line after the value it was built with — the mistake that
//! produced three bugs in one day.
//!
//! Split out of a 5236-line `chrome/mod.rs` that held every kind of logic at once.

use crate::chrome::*;

/// Handles to the retained chrome tree's **value** signals — the state that changes without a
/// structural change. Collected during [`build_chrome_root`], so these values are **not** in
/// [`ChromeShape::signature`] and a change no longer rebuilds the tree. Rebuilt with the tree on
/// structural change.
///
/// Nothing is collected here today: the bars' values live in the chrome store
/// (`BarState`) and each item binds them itself.
#[derive(Default)]
pub(crate) struct ChromeSignals {}

pub(crate) fn sync_pane_runtime_state(
    session: &heca_core::layout::Session,
    panes: &crate::chrome::PaneRuntimeStore,
) -> bool {
    use std::collections::HashSet;
    // Every frame, every pane is compared with the store. Only a real change sets a signal or
    // announces, so an idle frame repaints nothing; the cost is the scan itself.
    let mut live_panes = HashSet::new();
    let mut changed = false;
    for pane in session.workspaces.iter().flat_map(|ws| ws.panes()) {
        live_panes.insert(pane.id);
        changed |= panes.set_runtime(pane.id, &pane.runtime, pane.custom_name.as_deref());
    }
    panes.retain(&live_panes);
    changed
}

/// Mirror canonical app/runtime state into the shared chrome store before the
/// retained tree reads it. `InputMode` remains the source of truth for keyboard
/// pick flows; the store is the reactive UI mirror.
pub(crate) fn sync_chrome_state(state: &mut crate::app_state::AppState) -> bool {
    state
        .chrome_state
        .workspaces
        .set_active_pane(state.focused_pane);
    // What the bars show: the status line, the workspace's name, this window's title, the dots.
    super::bar_state::sync_bar_state(state);
    // The workspace this window shows, by its lasting key: the session's key and the workspace's id.
    let shown = state.client.session.key.zip(
        state
            .session
            .workspaces
            .get(state.layout().active_workspace_idx())
            .map(|ws| ws.id),
    );
    state.chrome_state.set_sessions(
        state
            .client
            .sessions
            .iter()
            .filter_map(crate::entry::service::SessionEntry::of)
            .collect(),
    );
    state.chrome_state.workspaces.set_active_workspace(
        shown.map(|(session, ws)| crate::entry::service::WorkspaceKey::new(session, ws)),
    );
    state
        .chrome_state
        .workspaces
        .set_pane_renamed_add_process_name(state.settings.pane_renamed_add_process_name);
    // The lines of a pane card in each view, by name — the user's lists, plus what other crates
    // added while one is still the default.
    state
        .chrome_state
        .workspaces
        .set_pane_views(state.pane_lines.views(&state.appearance.sidebar));
    crate::providers::workspaces::follow_configured_pane_view(state);
    state
        .chrome_state
        .workspaces
        .set_workspace_numbers(state.appearance.sidebar.workspace_numbers);
    state
        .chrome_state
        .workspaces
        .set_agent_statuses(&state.settings.agents.statuses);
    state
        .chrome_state
        .workspaces
        .set_agent_session_line(state.appearance.sidebar.agent_session_line);
    state
        .chrome_state
        .panes
        .configure_sounds(&state.settings.agents, state.settings.notification_sound);
    state
        .chrome_state
        .panes
        .set_name_delay(state.settings.pane_name_delay);
    // The program catalog is this component's, not the shared context's. Mirrored
    // here like the display flags above, so `prefix+Shift+r` reaches it; guarded on `Rc` identity,
    // which is exactly what a reload replaces.
    state
        .chrome_state
        .workspaces
        .set_programs(state.client.programs.clone());
    // Mirror the in-progress pick (its kind + prompt) into the store so components and
    // plugins can react to the pending action (e.g. a custom prompt overlay).
    let pending_pick = state.input_mode.pending_pick(&state.action_catalog);
    state.chrome_state.workspaces.set_pending_pick(pending_pick);
    // Bridge backend-detected runtime → canonical `Pane.runtime` + emit
    // `pane.exited{code}` BEFORE mirroring `Pane.runtime` into the store.
    crate::app::process_monitor::sync_pane_runtime_from_backends(state);
    let changed = sync_pane_runtime_state(&state.session, &state.chrome_state.panes);
    state
        .chrome_state
        .panes
        .advance_names(std::time::Instant::now())
        || changed
}

/// Push the chrome's value-state (selection + status text) into the retained tree's
/// bound signals. Guarded — writes only on change, so unchanged frames cause no
/// signal churn. Called each frame before paint; this is what lets focus changes
/// update the highlight + status **without** rebuilding the tree.
pub(crate) fn sync_chrome_signals(state: &crate::app_state::AppState) {
    if state.chrome_tree.is_none() {
        return;
    }
    // Rows, columns and workspace frames follow focus themselves, from the store's signals
    // (`providers/workspaces`): nothing about selection is written here any more.
    // **Each keyboard-navigable dock's cursor lights its row, by key.** A row declares only its
    // `.key(..)` — heca's and an extension's alike — and the dock's cursor (`container_cursor`)
    // reaches it here, distinct from `active` above, so the sidebar shows both the real focus and
    // the cursor. Per mount, so two placements of one component light **different** rows.
    for region in crate::chrome::RegionId::ALL {
        for mounted in state.chrome_host.contributions(region) {
            if mounted.keyboard_navigable() {
                let cursor = state
                    .chrome_state
                    .container_cursor(mounted.id())
                    .get_untracked();
                heca_grid_ui::select_key_in_scope(
                    state.window_root.tree(),
                    mounted.id(),
                    cursor.as_deref(),
                );
            }
        }
    }
    // **The letters are not projected from here any more**.
    //
    // They were: four per-widget signal lists written every frame, which wrote `None` over any
    // letter the universal picker had offered — so `prefix+/` lit nothing in the sidebar while
    // working perfectly over a layer, which is not synced from here. `chrome::hint` owns them now,
    // by the one rule that does not need a list of modes: **whoever offers a letter owns it until
    // they withdraw it.** A plugin's own picker is safe for the same reason heca's is.
    crate::chrome::hint::sync_offered_letters(state);
}

#[cfg(test)]
mod tests {
    use super::*;
    use heca_core::layout::testing::Windowed;
    use heca_core::runtime::{ContentKind, GitInfo, PaneRuntime, ProcessStatus};
    use std::path::PathBuf;

    #[test]
    fn sync_pane_runtime_state_projects_session_runtime_into_store() {
        let chrome = SharedChromeState::new(
            heca_grid_ui::Length::Px(280.0),
            heca_grid_ui::Length::Px(260.0),
        );
        let mut window = Windowed::new(Size::new(1280.0, 800.0), 1.0);
        {
            window.m().add_pane(
                heca_core::layout::Pane::new(PaneId(10), "editor"),
                None,
                true,
            );
            let ws = window
                .session
                .workspaces
                .first_mut()
                .expect("session should create an initial workspace");
            ws.add_floating_pane(heca_core::layout::Pane::new(PaneId(20), "git"), None);
            ws.find_pane_mut(PaneId(10)).expect("tiled pane").runtime = PaneRuntime {
                program: Some("nvim".into()),
                status: ProcessStatus::Running,
                cwd: Some(PathBuf::from("/tmp/project")),
                exit_code: Some(0),
                git: Some(GitInfo {
                    branch: Some("main".into()),
                    ahead: 1,
                    behind: 0,
                    added: 2,
                    modified: 3,
                    deleted: 4,
                    dirty: true,
                }),
                kind: ContentKind::Terminal,
                agent: None,
            };
            ws.find_pane_mut(PaneId(20)).expect("floating pane").runtime = PaneRuntime {
                program: Some("lazygit".into()),
                status: ProcessStatus::Idle,
                cwd: Some(PathBuf::from("/tmp/project")),
                exit_code: None,
                git: None,
                kind: ContentKind::Terminal,
                agent: None,
            };
        }

        super::sync_pane_runtime_state(&window.session, &chrome.panes);

        let tiled = chrome.panes.with(PaneId(10), |runtime| {
            runtime.expect("tiled runtime").snapshot()
        });
        let floating = chrome.panes.with(PaneId(20), |runtime| {
            runtime.expect("floating runtime").snapshot()
        });
        assert_eq!(tiled.program.as_deref(), Some("nvim"));
        assert_eq!(tiled.status, ProcessStatus::Running);
        assert_eq!(tiled.cwd, Some(PathBuf::from("/tmp/project")));
        assert_eq!(
            tiled.git,
            Some(GitInfo {
                branch: Some("main".into()),
                ahead: 1,
                behind: 0,
                added: 2,
                modified: 3,
                deleted: 4,
                dirty: true,
            })
        );
        assert_eq!(floating.program.as_deref(), Some("lazygit"));
        assert_eq!(floating.status, ProcessStatus::Idle);
    }

    #[test]
    fn sync_pane_runtime_state_prunes_removed_panes() {
        let chrome = SharedChromeState::new(
            heca_grid_ui::Length::Px(280.0),
            heca_grid_ui::Length::Px(260.0),
        );
        let mut window = Windowed::new(Size::new(1280.0, 800.0), 1.0);
        window.m().add_pane(
            heca_core::layout::Pane::new(PaneId(10), "editor"),
            None,
            true,
        );

        super::sync_pane_runtime_state(&window.session, &chrome.panes);
        assert!(chrome.panes.with(PaneId(10), |runtime| runtime.is_some()));

        window
            .session
            .workspaces
            .first_mut()
            .expect("session should keep its workspace")
            .scrolling
            .columns
            .clear();
        super::sync_pane_runtime_state(&window.session, &chrome.panes);

        assert!(!chrome.panes.with(PaneId(10), |runtime| runtime.is_some()));
    }
}
