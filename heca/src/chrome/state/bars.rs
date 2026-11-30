//! The **bars' own state** — the values heca's built-in bar items show, mirrored from the session so
//! an item binds a signal and follows a change in place instead of being rebuilt.
//!
//! A bar item is built once and kept with the chrome tree; the tree is rebuilt only on a structural
//! change. Everything that moves while the app runs — which panes are on screen, what the status
//! line says, the name of the workspace being shown — is therefore **not** read at build time: it
//! is mirrored here, and the item binds this value. The same split as the rest of the store
//! (`sync_chrome_state` pushes the session in; the widget follows).
//!
//! This is also what a plugin reads: `cx.state().status_segments()`,
//! `cx.state().active_workspace_name()` and `cx.state().pane_dots()` are these signals. A value the
//! bars can show but nothing can read is a value a plugin cannot reuse, so every field here has an
//! accessor on [`StateView`](crate::host::StateView) and, where a change is worth hearing,
//! an event beside it ([`WorkspaceNameChanged`](ChromeEvent::WorkspaceNameChanged)).

use super::*;

/// **One run of dots in the bar** — the panes of one column of the workspace this window shows, in
/// the order they are stacked.
///
/// A run is the unit because a column is: the dots of the panes stacked in one column are drawn
/// together, and a column that is wholly on screen is drawn inside a frame, so the bar shows at a
/// glance what is in the viewport and what is scrolled away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaneDotGroup {
    /// Whether the column is **wholly on screen** — the box the scrolling view reports for it sits
    /// inside the area the columns are laid out in. A framed run is one in view.
    pub in_view: bool,
    /// One entry per pane of the column, top to bottom: `true` for the pane this window has active.
    pub dots: Vec<bool>,
}

/// The bars' state: what a bar item can follow without the tree being rebuilt.
#[derive(Clone, Debug)]
pub struct BarState {
    events: ChromeEventBus,
    /// What the status line says, one entry per segment — panes, the focused pane, the mode, and
    /// the prompt when the mode has one. Already the words: which part says what lives in
    /// `chrome_status`, not in the item.
    status: Signal<Vec<String>>,
    /// **The label of the workspace this window shows**, as [`Workspace::label`] answers it — the
    /// one name rule, so a bar can never print a different name from the sidebar.
    ///
    /// [`Workspace::label`]: heca_core::layout::Workspace::label
    workspace_name: Signal<Option<String>>,
    /// This window's own title (the session folder, numbered from the second window on).
    window_title: Signal<String>,
    /// The title of the window this one follows, while it is following one.
    window_follow: Signal<Option<String>>,
    /// The tiled panes of the workspace this window shows, one run per column, in layout order.
    dots: Signal<Vec<PaneDotGroup>>,
}

impl BarState {
    pub(super) fn new(events: ChromeEventBus) -> Self {
        Self {
            events,
            status: signal(Vec::new()),
            workspace_name: signal(None),
            window_title: signal(String::new()),
            window_follow: signal(None),
            dots: signal(Vec::new()),
        }
    }

    /// The status line's segments, as a value to follow.
    pub fn status(&self) -> Signal<Vec<String>> {
        self.status
    }

    /// **Mirror the status line's segments** — written once a frame by `sync_chrome_state`; only a
    /// real change writes the signal, so an idle frame repaints nothing.
    pub fn set_status(&self, segments: Vec<String>) {
        if self.status.get_untracked() != segments {
            self.status.set(segments);
        }
    }

    /// The label of the workspace this window shows, as a value to follow.
    pub fn workspace_name(&self) -> Signal<Option<String>> {
        self.workspace_name
    }

    /// **Mirror the label of the workspace this window shows** — the one place the bars learn a
    /// workspace's name, so a rename, a reset and a switch all arrive the same way.
    ///
    /// Raises [`WorkspaceNameChanged`](ChromeEvent::WorkspaceNameChanged) on a change, exactly like
    /// [`set_active_workspace`](WorkspacesContainerState::set_active_workspace) raising
    /// `workspace.focused`: the value a widget follows and the event a plugin hears are the same
    /// fact, never two copies that can drift.
    pub fn set_workspace_name(&self, name: Option<String>) {
        if self.workspace_name.get_untracked() == name {
            return;
        }
        self.workspace_name.set(name.clone());
        self.events.emit(ChromeEvent::WorkspaceNameChanged { name });
    }

    /// This window's own title, as a value to follow.
    pub fn window_title(&self) -> Signal<String> {
        self.window_title
    }

    /// The title of the window this one follows, as a value to follow — `None` while independent.
    pub fn window_follow(&self) -> Signal<Option<String>> {
        self.window_follow
    }

    /// Mirror this window's identity: its own title and, while following, the window it mirrors.
    pub fn set_window(&self, title: String, follow: Option<String>) {
        if self.window_title.get_untracked() != title {
            self.window_title.set(title);
        }
        if self.window_follow.get_untracked() != follow {
            self.window_follow.set(follow);
        }
    }

    /// The panes of the shown workspace, one run per column, as a value to follow.
    pub fn dots(&self) -> Signal<Vec<PaneDotGroup>> {
        self.dots
    }

    /// **Mirror the dots** — the tiled panes of the shown workspace, in the order they are arranged.
    pub fn set_dots(&self, dots: Vec<PaneDotGroup>) {
        if self.dots.get_untracked() != dots {
            self.dots.set(dots);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The name the bar shows is the session's, not a spelling of its own** — and a change is said
    /// out loud once, because that is what a plugin listens for.
    #[test]
    fn a_workspace_name_change_is_mirrored_and_announced_once() {
        let bus = ChromeEventBus::default();
        let state = BarState::new(bus.clone());
        let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = heard.clone();
        let _subscription = bus.subscribe("workspace.name.changed", move |ev| {
            if let ChromeEvent::WorkspaceNameChanged { name } = ev {
                seen.borrow_mut().push(name.clone());
            }
        });

        state.set_workspace_name(Some("build".into()));
        state.set_workspace_name(Some("build".into()));
        state.set_workspace_name(Some("deploy".into()));

        assert_eq!(
            state.workspace_name().get_untracked().as_deref(),
            Some("deploy")
        );
        assert_eq!(
            heard.borrow().as_slice(),
            [Some("build".to_string()), Some("deploy".to_string())]
        );
    }

    /// An unchanged status is not written, so an idle frame costs nothing and repaints nothing.
    #[test]
    fn a_status_that_did_not_change_is_not_written() {
        let state = BarState::new(ChromeEventBus::default());
        state.set_status(vec!["3 panes".into()]);
        state.set_status(vec!["3 panes".into()]);
        assert_eq!(state.status().get_untracked(), ["3 panes"]);
        state.set_status(vec!["4 panes".into()]);
        assert_eq!(state.status().get_untracked(), ["4 panes"]);
    }
}
