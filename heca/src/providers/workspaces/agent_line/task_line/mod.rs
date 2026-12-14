//! [`TaskLine`] — the agent's task, under its pane in the workspaces dock.

use heca_grid_ui::builders::{LayoutExt as _, LiveValue, Parent as _, PresenceExt as _};
use heca_grid_ui::component::{Component, View};
use heca_grid_ui::widgets::Flex;

use super::super::pane_row::META_INDENT;
use super::text::{AgentText, AgentTextProps as _};

/// **What the agent says it is working on** — `agent_task` in a sidebar view's list
/// (`[appearance.sidebar] pane_<view>_view`): dimmed, aligned with the pane's other lines, hidden
/// while the agent names nothing.
///
/// ```ignore
/// TaskLine::new(move || facts().agent.and_then(|a| a.task).unwrap_or_default())
/// ```
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(in crate::providers::workspaces) struct TaskLine {
    /// What the agent reports it is doing — fixed, or a value that changes, followed in place.
    /// Empty hides the line.
    task: LiveValue<String>,
}

impl View for TaskLine {
    fn render(&self) -> impl Component + 'static {
        Flex::row()
            .padding_x(META_INDENT)
            .child(AgentText::new(self.task.clone()).muted(true))
            // Nothing reported, no line — and no gap spent on it by the pane row.
            .hidden(self.task.clone().map(|task| task.is_empty()))
    }
}

#[cfg(test)]
mod tests;
