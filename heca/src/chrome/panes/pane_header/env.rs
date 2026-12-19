//! **What a pane's header is built from, and how a pane is handed the facts it shows.**
//!
//! The header's content and look live in the parent module; this is the seam between a pane and it.

use super::*;

/// **Everything a pane's header is built from that does not change from frame to frame**, taken
/// when the pane is built.
///
/// It lives as long as the pane does, and a config reload rebuilds every pane (and with it this), so
/// nothing in it is refreshed per frame — **do not add a per-frame field**. What is true of the pane
/// right now travels beside it, as the [`PaneHeaderInput`] the pane is handed.
pub(crate) struct HeaderEnv {
    pub(super) segment_names: Vec<String>,
    pub(super) action_names: Vec<String>,
    pub(super) chips: crate::chrome::panes::pane_items::PaneChips,
    pub(super) buttons: crate::chrome::panes::pane_items::PaneButtons,
    pub(super) programs: std::rc::Rc<ProgramsConfig>,
    pub(super) shortcuts: ActionShortcuts,
    pub(super) catalog: crate::actions::ActionCatalog,
}

#[cfg(test)]
impl HeaderEnv {
    pub(crate) fn for_test() -> std::rc::Rc<Self> {
        std::rc::Rc::new(Self {
            segment_names: vec!["pane_name".into(), "location".into()],
            action_names: vec![],
            chips: Default::default(),
            buttons: Default::default(),
            programs: Default::default(),
            shortcuts: Default::default(),
            catalog: crate::actions::ActionCatalog::with_builtins(),
        })
    }
}
