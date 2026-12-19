//! Read-only live values for the active window on the UI thread.

use crate::{WorkspaceValues, chrome::SharedChromeState};
use std::{cell::RefCell, rc::Rc};

/// Read-only access to the state installed by the window's controller.
#[derive(Clone)]
pub struct AppStore(Rc<SharedChromeState>);

thread_local! { static CURRENT: RefCell<Option<AppStore>> = const { RefCell::new(None) }; }

impl AppStore {
    pub(crate) fn install(state: &SharedChromeState) {
        Self(Rc::new(state.clone())).enter();
    }
    pub(crate) fn enter(&self) {
        CURRENT.with_borrow_mut(|current| *current = Some(self.clone()));
    }
    pub(crate) fn leave() {
        CURRENT.with_borrow_mut(|current| *current = None);
    }

    /// Live values of this window's workspace. Pass these to the view at placement.
    pub fn workspace(&self) -> WorkspaceValues {
        self.0.workspace.clone()
    }
}

/// The current UI window's store. A server/background thread has no window.
///
/// ```no_run
/// use heca::{PaneId, store};
/// use heca_grid_ui::Label;
/// // In a window controller: hand the view a live title, not a string sampled at mount.
/// let label = store().workspace().pane_title(PaneId(42)).map(Label::new);
/// ```
pub fn store() -> AppStore {
    CURRENT.with_borrow(|current| {
        current
            .clone()
            .expect("heca::store() requires an active UI window")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use heca_core::layout::{Pane, PaneId, Session, SessionId, Size, WindowView};
    use heca_reactive::SignalGet;

    #[test]
    fn switching_windows_restores_the_store_and_kept_title_readers_follow_only_their_window() {
        let install = |title: &str| {
            let state = SharedChromeState::new(100.0.into(), 100.0.into());
            AppStore::install(&state);
            let mut session = Session::new(SessionId(1), Default::default());
            let mut view = WindowView::new(Size::new(700.0, 400.0), 1.0);
            session
                .through_mut(&mut view)
                .add_pane(Pane::new(PaneId(42), title), None, true);
            state.workspace.session_changed(&session);
            (store(), session)
        };
        let (left, mut session) = install("left");
        let id = PaneId(42);
        let title = store().workspace().pane_title(id).unwrap();
        let (right, _) = install("right");
        assert_eq!(store().workspace().pane_title(id).unwrap().get(), "right");
        session.workspaces[0].scrolling.columns[0].panes[0].custom_name = Some("renamed".into());
        left.workspace().session_changed(&session);
        assert_eq!(title.get(), "renamed");
        assert_eq!(right.workspace().pane_title(id).unwrap().get(), "right");
        left.enter();
        assert_eq!(store().workspace().pane_title(id), Some(title));
        AppStore::leave();
    }
}
