//! The agent's task, under its pane in the workspaces dock.

use heca_grid_ui::builders::{LayoutExt as _, Parent as _};
use heca_grid_ui::widgets::{Flex, Visibility};
use heca_reactive::{SignalGet as _, create_memo};

use super::super::pane_row::META_INDENT;
use super::text;
use crate::chrome::panes::pane_items::LineCx;
use heca_grid_ui::style::FontWeight;

/// **What the agent says it is working on** — `agent_task` in a sidebar view's list
/// (`[appearance.sidebar] pane_<view>_view`): dimmed, aligned with the pane's other lines, hidden
/// while the agent names nothing.
pub(in crate::providers::workspaces) fn task_line(cx: &LineCx) -> Visibility {
    let facts = cx.facts.clone();
    let task = create_memo(move |_| facts().agent.and_then(|a| a.task).unwrap_or_default());
    Visibility::new()
        .visible(move || !task.get().is_empty())
        .child(
            Flex::row()
                .padding_x(META_INDENT)
                .child(text(FontWeight::Regular).muted(true).text(task)),
        )
}
