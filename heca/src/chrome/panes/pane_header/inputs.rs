//! A pane's session metadata, combined with the live runtime facts of that same pane.

use super::*;

/// What one pane's header needs to know, as plain data gathered from the session.
#[derive(Clone, PartialEq)]
pub(crate) struct PaneHeaderInput {
    pub(super) pane_id: PaneId,
    pub(super) ws_idx: usize,
    pub(super) col_idx: usize,
    pub(super) name: String,
    pub(super) custom_name: Option<String>,
    pub(super) runtime: Option<crate::chrome::PanePresentation>,
    pub(super) zoomed: bool,
    pub(super) floating: bool,
}

impl PaneHeaderInput {
    /// Session facts only. Runtime facts are attached by this pane's own live reader.
    pub(crate) fn from_session(
        pane: &heca_core::layout::Pane,
        ws_idx: usize,
        col_idx: usize,
        zoomed: bool,
        floating: bool,
    ) -> Self {
        Self {
            pane_id: pane.id,
            ws_idx,
            col_idx,
            name: pane.title.clone(),
            custom_name: pane.custom_name.clone(),
            runtime: None,
            zoomed,
            floating,
        }
    }

    pub(crate) fn displayed_name(&self) -> String {
        self.custom_name
            .as_ref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.name)
            .clone()
    }
}
