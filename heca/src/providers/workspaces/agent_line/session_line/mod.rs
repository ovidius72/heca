//! [`SessionLine`] — the agent's session title, under its pane in the workspaces dock.

use heca_grid_ui::builders::{LayoutExt as _, LiveValue, Parent as _, PresenceExt as _};
use heca_grid_ui::component::{Component, View};
use heca_grid_ui::style::Spacing;
use heca_grid_ui::widgets::{Flex, Glyph, Icon};

use super::super::pane_row::META_INDENT;
use super::text::AgentText;

/// **The line under an agent with its session title** — `agent_session` in a sidebar view's list
/// (`[appearance.sidebar] pane_<view>_view`). A clock turning back and the title, aligned with the
/// pane's other lines; hidden while there is nothing to say.
///
/// ```ignore
/// SessionLine::new(title)   // what `agent_session_line` says to show, worked out by the caller
/// ```
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(in crate::providers::workspaces) struct SessionLine {
    /// The title to show — fixed, or a value that changes, followed in place. Empty hides the line.
    title: LiveValue<String>,
}

impl View for SessionLine {
    fn render(&self) -> impl Component + 'static {
        Flex::row()
            .align("center")
            .gap(Spacing::S2)
            .padding_x(META_INDENT)
            .child(Icon::new(Glyph::ClockCounterClockwise))
            .child(AgentText::new(self.title.clone()))
            // Nothing to say, no line — and no gap spent on it by the pane row.
            .hidden(self.title.clone().map(|title| title.is_empty()))
    }
}

#[cfg(test)]
mod tests;
