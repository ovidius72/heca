//! The agent's session title, under its pane in the workspaces dock.

use heca_grid_ui::builders::{LayoutExt as _, Parent as _};
use heca_grid_ui::style::Spacing;
use heca_grid_ui::widgets::{Flex, Glyph, Icon, Visibility};
use heca_reactive::{SignalGet as _, create_memo};

use super::super::pane_row::META_INDENT;
use super::{session_title, text};
use crate::chrome::panes::pane_items::LineCx;
use heca_grid_ui::style::FontWeight;

/// **The line under an agent with its session title** — `agent_session` in a sidebar view's list
/// (`[appearance.sidebar] pane_<view>_view`). A clock turning back and the title, aligned with the
/// pane's other lines; what it says follows `agent_session_line`, and it hides when there is
/// nothing to say.
pub(in crate::providers::workspaces) fn session_line(cx: &LineCx) -> Visibility {
    let facts = cx.facts.clone();
    let setting = cx.agent_session_line;
    let title = create_memo(move |_| {
        let facts = facts();
        facts
            .agent
            .as_ref()
            .and_then(|agent| session_title(agent, &facts.title, setting.get()))
            .unwrap_or_default()
    });
    Visibility::new()
        .visible(move || !title.get().is_empty())
        .child(
            Flex::row()
                .align("center")
                .gap(Spacing::S2)
                .padding_x(META_INDENT)
                .child(Icon::new(Glyph::ClockCounterClockwise).shrink(0.0))
                .child(text(FontWeight::Regular).text(title)),
        )
}
