//! First-party **host API** facade — the seam first-party providers (and the
//! future WASM plugin bridge) use to observe and read app state, mirroring §3.5 of
//! `pluggable-chrome-plugin-plan.md`:
//!
//! - [`App::on`] — `app.on(event, handler)`: subscribe to a typed [`ChromeEvent`]
//!   by string name (or `"*"` for all), getting an RAII subscription back.
//! - [`App::state`] — `app.state.*`: read-only selectors over the reactive chrome
//!   store.
//!
//! Today this wraps the in-process [`SharedChromeState`] (the event bus + reactive
//! store). The same surface is what the WASM bridge will marshal across
//! the host boundary later, so plugins never touch the internal `floem_reactive`
//! signals directly — they react via events and read via these selectors. The
//! remaining host-API namespaces from §3.5 (`app.actions`, `app.overlay`,
//! `app.regions`) are not built.

// The host API is the seam first-party providers and the planned plugin bridge read through. Some
// of its methods have no caller in the app yet; tests exercise them.
#![allow(dead_code)]

use crate::chrome::{ChromeEvent, ChromeSubscription, SharedChromeState, WorkspacesContainerState};
use heca_core::layout::PaneId;
use heca_core::runtime::{PaneRuntime, ProcessStatus};

/// Terminal viewport state snapshot for a pane.
///
/// Only terminal-backed panes have meaningful viewport state; for other panes
/// (or unmatched pane IDs) [`StateView::terminal_viewport`] returns `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalViewport {
    /// Host viewport offset in rows above the live bottom.
    /// `0` = pinned to bottom (live scrollback).
    pub viewport_offset: usize,
    /// Whether the viewport is pinned to the live bottom.
    pub at_bottom: bool,
    /// Total retained terminal content rows (history + visible).
    pub scrollback_rows: usize,
}

/// A first-party handle to the host API. Cheap to clone — the underlying store is
/// `Rc`/signal-backed — so providers can each hold their own `App`.
#[derive(Clone)]
pub struct App {
    state: SharedChromeState,
}

impl App {
    /// Build a host handle over the app's shared chrome state.
    pub fn new(state: &SharedChromeState) -> Self {
        Self {
            state: state.clone(),
        }
    }

    /// Subscribe to a typed event by **name** (e.g. `"pane.status.changed"`) or
    /// `"*"` for every event. `handler` runs on the UI thread each time a matching
    /// event is emitted through the store's mutation chokepoint. The returned
    /// [`ChromeSubscription`] unsubscribes on drop — keep it alive for as long as
    /// the provider should listen.
    ///
    /// Event names are the stable strings from [`ChromeEvent::name`].
    #[must_use = "dropping the subscription immediately unsubscribes"]
    pub fn on(
        &self,
        event: impl Into<String>,
        handler: impl FnMut(&ChromeEvent) + 'static,
    ) -> ChromeSubscription {
        self.state.events().subscribe(event, handler)
    }

    /// Read-only state selectors (`app.state.*`).
    pub fn state(&self) -> StateView<'_> {
        StateView { state: &self.state }
    }
}

/// Read-only view over the chrome store — the `app.state.*` selectors. Each read
/// is a cheap signal/`get` (or a snapshot for the per-pane runtime). Providers read
/// *after* an event tells them something changed; they never mutate through here.
pub struct StateView<'a> {
    state: &'a SharedChromeState,
}

impl<'a> StateView<'a> {
    /// A view over a store held somewhere other than an [`App`] — what
    /// [`ProviderCx`](crate::providers::ProviderCx) has during a `perform`, where the only thing
    /// alive is an `Rc` alias of the store (no `&mut AppState` may be, since the provider lives
    /// inside it).
    pub fn over(state: &'a SharedChromeState) -> Self {
        Self { state }
    }

    /// This mount's own scroll offset signal, for a container that nests its own scroll area.
    ///
    /// Keyed by **mount id** — `BuildCx::container_id` — so placing the same container twice gives
    /// each placement its own scroll position, the way rendering a component twice does. The
    /// *content* still comes from the shared store; only this instance-local position is per mount.
    pub fn container_scroll(&self, container: &str) -> heca_grid_ui::reactive::Signal<f32> {
        self.state.container_scroll(container)
    }

    /// Record this mount's scroll offset, emitting `ContainerScrollChanged`.
    pub fn set_container_scroll(&self, container: &str, offset: f32) {
        self.state.set_container_scroll(container, offset);
    }

    /// **This placement's** cursor: the row that declared `key`, or `None`.
    ///
    /// Keyed by mount id like the scroll offset and the keyboard target, so two placements of one
    /// container answer independently.
    pub fn container_cursor(
        &self,
        container: &str,
    ) -> heca_grid_ui::reactive::Signal<Option<String>> {
        self.state.container_cursor(container)
    }

    /// Whether **this placement** is folded to its header (`chrome.container.toggle_collapsed`).
    pub fn is_container_collapsed(&self, container: &str) -> bool {
        self.state.is_container_collapsed(container)
    }

    /// The currently active (focused) pane, if any.
    pub fn active_pane(&self) -> Option<PaneId> {
        self.state.workspaces.active_pane()
    }

    /// **The workspace this window shows**, by its lasting key, as a value to follow: read it in a
    /// binding and the binding follows workspace switches with nothing rebuilt.
    ///
    /// ```ignore
    /// let shown = cx.state().active_workspace();
    /// RoomRow::new(room).hidden(move || shown.get() != Some(room.workspace))
    /// ```
    ///
    /// The same key an action gets from [`ActionCx::workspace`](crate::ActionCx::workspace), so a
    /// room stored by one is found by the other. `workspace.focused` is raised when it changes.
    pub fn active_workspace(
        &self,
    ) -> heca_grid_ui::reactive::Signal<Option<crate::entry::service::WorkspaceKey>> {
        self.state.workspaces.active_workspace()
    }

    /// **Every session the server holds**, terminated ones included, as a value to follow: a list
    /// bound to it (`Flex::column().child(sessions.map(SessionRow::new))`) follows sessions being
    /// made, renamed and deleted. `session.changed` says what happened each time.
    pub fn sessions(
        &self,
    ) -> heca_grid_ui::reactive::Signal<Vec<crate::entry::service::SessionEntry>> {
        self.state.sessions()
    }

    /// **The label of the workspace this window shows**, as a value to follow —
    /// [`Workspace::label`](heca_core::layout::Workspace::label)'s answer, so it prints what the
    /// sidebar prints and nothing has to re-spell it. `None` before the window knows its session.
    ///
    /// ```ignore
    /// let name = cx.state().active_workspace_name();
    /// Label::new("").text(move || name.get().unwrap_or_default())
    /// ```
    ///
    /// `workspace.name.changed` is raised when it changes.
    pub fn active_workspace_name(&self) -> heca_grid_ui::reactive::Signal<Option<String>> {
        self.state.bars.workspace_name()
    }

    /// **What the status line says** — panes, the focused pane, the mode and its prompt, already
    /// split into the segments the line shows by the one rule that knows how (`chrome_status`).
    /// Mirrored once a frame, so an item bound to it follows a focus or a mode change with nothing
    /// rebuilt.
    pub fn status_segments(&self) -> heca_grid_ui::reactive::Signal<Vec<String>> {
        self.state.bars.status()
    }

    /// **The columns of the workspace this window shows**, one dot each with the focused one lit, and
    /// the stretch of them in view in column units (`1.5..3.0` is half the second column and all the
    /// third): a [`DotStrip`](heca_grid_ui::widgets::DotStrip) follows it as columns are added,
    /// closed, focused and scrolled.
    pub fn column_dots(&self) -> heca_grid_ui::reactive::Signal<heca_grid_ui::DotStripState> {
        self.state.bars.dots()
    }

    /// **This window's own title** (the session folder, numbered from the second window on), as a
    /// value to follow.
    pub fn window_title(&self) -> heca_grid_ui::reactive::Signal<String> {
        self.state.bars.window_title()
    }

    /// **The title of the window this one follows**, while it is following one — `None` while
    /// independent.
    pub fn window_follow(&self) -> heca_grid_ui::reactive::Signal<Option<String>> {
        self.state.bars.window_follow()
    }

    /// A snapshot of a pane's runtime (program, status, cwd, git, kind, exit code).
    /// `None` if the pane has no mirrored runtime.
    pub fn pane_runtime(&self, pane: PaneId) -> Option<PaneRuntime> {
        self.state.panes.runtime(pane)
    }

    /// **The flash a pane's attention plays** — the same handle the pane's own row is bound to.
    /// Bind another widget to it (`.flash(handle)`) and it flashes with the pane: in the status's
    /// tone, for as long as heca's feedback settings say, cleared when the pane is visited — all
    /// decided once, by heca. A row elsewhere (a room member bound to the pane) never plays a flash
    /// of its own.
    pub fn pane_flash(&self, pane: PaneId) -> heca_grid_ui::FlashHandle {
        self.state.panes.signals(pane).flash
    }

    /// Convenience: a pane's current [`ProcessStatus`] (`None` if unknown).
    pub fn pane_status(&self, pane: PaneId) -> Option<ProcessStatus> {
        self.state.panes.runtime(pane).map(|r| r.status)
    }

    /// A pane's user-set custom name (from rename), if any. `None` means the pane's
    /// name tracks its running process. Observe changes via `PaneCustomNameChanged`.
    pub fn pane_custom_name(&self, pane: PaneId) -> Option<String> {
        self.state.panes.custom_name(pane)
    }

    /// Terminal viewport state for a pane, if mirrored in the store.
    /// Non-terminal panes or unmirrored panes return `None`.
    pub fn terminal_viewport(&self, pane: PaneId) -> Option<TerminalViewport> {
        self.state.panes.terminal_viewport(pane)
    }

    /// The keyboard pick currently in progress (move/select/swap/take), if any — its
    /// kind + human prompt. Observe changes via `PendingPickChanged` to render a custom
    /// prompt UI for the pending action.
    pub fn pending_pick(&self) -> Option<crate::app_state::PendingPick> {
        self.state.workspaces.pending_pick()
    }

    /// Is workspace `ws_idx` collapsed in the sidebar?
    pub fn is_workspace_collapsed(&self, ws_idx: usize) -> bool {
        self.state.workspaces.is_ws_collapsed(ws_idx)
    }

    /// The workspaces sidebar's **selected row** — the row under the cursor of the placement that
    /// holds the keyboard, or `None` when no workspaces placement does.
    ///
    /// This is the cursor, **not** the focus: it moves with `j`/`k` without changing
    /// [`active_pane`](StateView::active_pane), and the sidebar renders the two
    /// distinctly. Worked out from that placement's cursor key, which is the one record of it;
    /// observe changes via `ChromeEvent::ContainerCursorChanged`.
    pub fn sidebar_selection(&self) -> Option<crate::chrome::SidebarSelection> {
        use heca_grid_ui::reactive::SignalGet as _;
        let mount = self.state.focused_container()?;
        let key = self.state.container_cursor(&mount).get_untracked()?;
        self.state.workspaces.tree().selection_of(&key)
    }

    /// The **workspaces container's** namespaced state (§2.4) — active pane, collapsed
    /// workspaces, pending pick. The selectors above read
    /// individual values out of it; a container that projects the *whole* tree in one
    /// build (the `workspaces` provider) borrows it directly instead of re-reading a
    /// selector per row.
    ///
    /// Still read-only: every mutation goes through the store's write path, which is
    /// what emits the [`ChromeEvent`]s providers observe.
    pub fn workspaces(&self) -> &WorkspacesContainerState {
        &self.state.workspaces
    }

    /// **Every pane's live facts** — program, status, folder, git, terminal viewport — as
    /// signals, for a component that renders panes. Read-only, like the rest of the view.
    pub fn panes(&self) -> &crate::chrome::PaneRuntimeStore {
        &self.state.panes
    }

    /// Is `region` shown (not hidden)?
    pub fn region_visible(&self, region: crate::chrome::RegionId) -> bool {
        self.state.is_visible(region)
    }

    /// Is the left sidebar region visible (not hidden)?
    pub fn left_sidebar_visible(&self) -> bool {
        self.state.is_visible(crate::chrome::RegionId::LeftSidebar)
    }

    /// Is the right sidebar region visible (not hidden)?
    pub fn right_sidebar_visible(&self) -> bool {
        self.state.is_visible(crate::chrome::RegionId::RightSidebar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome::SharedChromeState;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn store() -> SharedChromeState {
        SharedChromeState::new(300.0, 300.0)
    }

    #[test]
    fn on_delivers_typed_and_catch_all_events() {
        let app = App::new(&store());
        let typed: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let all: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

        let t = typed.clone();
        let _typed = app.on("pane.active.changed", move |e| {
            t.borrow_mut().push(e.name().into())
        });
        let a = all.clone();
        let _all = app.on("*", move |e| a.borrow_mut().push(e.name().into()));

        // Drive a store mutation through the public write path — it emits the event.
        app.state.workspaces.set_active_pane(Some(PaneId(7)));

        assert_eq!(typed.borrow().as_slice(), ["pane.active.changed"]);
        assert_eq!(all.borrow().as_slice(), ["pane.active.changed"]);
    }

    #[test]
    fn dropping_the_subscription_stops_delivery() {
        let app = App::new(&store());
        let seen: Rc<RefCell<usize>> = Rc::new(RefCell::new(0));
        let s = seen.clone();
        let sub = app.on("*", move |_| *s.borrow_mut() += 1);
        app.state.workspaces.set_active_pane(Some(PaneId(1)));
        assert_eq!(*seen.borrow(), 1);
        drop(sub);
        app.state.workspaces.set_active_pane(Some(PaneId(2)));
        assert_eq!(*seen.borrow(), 1, "no delivery after unsubscribe");
    }

    #[test]
    fn provider_subscribes_then_reads_state_end_to_end() {
        // A trivial first-party "provider": on a status change, record the pane's
        // status read back through the state selector (the event→read round-trip).
        type Observed = Rc<RefCell<Vec<(PaneId, Option<ProcessStatus>)>>>;
        let app = App::new(&store());
        let observed: Observed = Rc::new(RefCell::new(Vec::new()));

        let app_for_handler = app.clone();
        let log = observed.clone();
        let _sub = app.on("pane.status.changed", move |event| {
            if let ChromeEvent::PaneStatusChanged { pane, .. } = event {
                let status = app_for_handler.state().pane_status(*pane);
                log.borrow_mut().push((*pane, status));
            }
        });

        // Seed the pane runtime, then change its status via the store write path.
        let pane = PaneId(3);
        let running = heca_core::runtime::PaneRuntime {
            status: ProcessStatus::Running,
            ..Default::default()
        };
        app.state.panes.set_runtime(pane, &running, None);

        assert_eq!(
            observed.borrow().as_slice(),
            [(pane, Some(ProcessStatus::Running))],
        );
        // The selector also reads the same value directly.
        assert_eq!(app.state().pane_status(pane), Some(ProcessStatus::Running));
        assert_eq!(app.state().active_pane(), None);
    }

    /// **A window hears `session.changed` and reads the list after it** — the same kinds the
    /// server's services hear, each change once, and nothing when nothing changed.
    #[test]
    fn a_window_hears_every_session_change_and_follows_the_list() {
        use crate::entry::service::{SessionChange, SessionEntry, SessionKey, SessionState};
        let store = store();
        let app = App::new(&store);
        let heard: Rc<RefCell<Vec<(SessionChange, String)>>> = Rc::new(RefCell::new(Vec::new()));
        let log = heard.clone();
        let _sub = app.on("session.changed", move |ev| {
            if let ChromeEvent::SessionChanged { kind, session } = ev {
                log.borrow_mut().push((*kind, session.name().to_owned()));
            }
        });
        let key = SessionKey::generate();
        let entry = |name: &str, state| SessionEntry::new(key, name.into(), None, state);
        store.set_sessions(vec![entry("a", SessionState::Active)]);
        store.set_sessions(vec![entry("a", SessionState::Active)]);
        store.set_sessions(vec![entry("b", SessionState::Active)]);
        store.set_sessions(vec![entry("b", SessionState::Terminated)]);
        store.set_sessions(vec![entry("b", SessionState::Active)]);
        store.set_sessions(Vec::new());
        assert_eq!(
            heard.borrow().as_slice(),
            [
                (SessionChange::Created, "a".into()),
                (SessionChange::Renamed, "b".into()),
                (SessionChange::Terminated, "b".into()),
                (SessionChange::Restarted, "b".into()),
                (SessionChange::Deleted, "b".into()),
            ],
            "the same list twice says nothing"
        );
        use heca_grid_ui::reactive::SignalGet as _;
        assert!(
            app.state().sessions().get_untracked().is_empty(),
            "the list after the last change"
        );
    }
}
