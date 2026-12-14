//! **What the agent lines show, worked out from the agent's state and the user's config** — the
//! values the dock's built-in lines (`row_lines`) hand to [`AgentLine`](super::AgentLine) and
//! [`SessionLine`](super::SessionLine). Reading app state is the binding's work, never the
//! component's.

use heca_config::appearance::AgentSessionLine;
use heca_grid_ui::Tone;
use heca_grid_ui::image::ImageSource;
use heca_grid_ui::prop::PropName;
use heca_grid_ui::widgets::Glyph;

use super::StatusView;
use crate::agent::AgentIcon;

/// **How the agent's status reads** — the words, the glyph and the tone the user's
/// `[agents.statuses]` give it, else the status's own name on a plain circle.
pub(in crate::providers::workspaces) fn status_view(
    agent: &crate::agent::AgentState,
    statuses: &heca_config::settings::AgentStatuses,
) -> StatusView {
    let presentation = statuses.get(agent.status.as_str());
    StatusView {
        label: presentation
            .and_then(|p| p.label.clone())
            .unwrap_or_else(|| agent.status.as_str().to_owned()),
        glyph: presentation
            .and_then(|p| p.icon.as_deref())
            .and_then(Glyph::from_prop_name)
            .unwrap_or(Glyph::Circle),
        tone: presentation
            .and_then(|p| p.tone.as_deref())
            .and_then(Tone::from_prop_name),
    }
}

/// **The model the agent answers with, else its name.** Every built-in agent keeps its model
/// current: Codex names it on each event, and Claude's is read from its conversation log at each
/// event (`reporting::command::last_model`). One that names none shows its name.
pub(in crate::providers::workspaces) fn identity(agent: &crate::agent::AgentState) -> String {
    agent
        .model
        .clone()
        .filter(|model| !model.is_empty())
        .unwrap_or_else(|| agent.name.clone())
}

/// What the session line says for `agent` in a pane named `pane_title`, as `setting` asks — never
/// the pane's name repeated by `reported`, never the line above it said again.
pub(in crate::providers::workspaces) fn session_title(
    agent: &crate::agent::AgentState,
    pane_title: &str,
    setting: AgentSessionLine,
) -> Option<String> {
    let reported = agent.session_title.clone().filter(|text| !text.is_empty());
    match setting {
        AgentSessionLine::Reported => reported.filter(|title| title != pane_title),
        AgentSessionLine::Always => Some(reported.unwrap_or_else(|| pane_title.to_owned())),
        AgentSessionLine::Never => None,
    }
    .filter(|title| *title != identity(agent))
}

/// What the image widget loads for an agent's icon.
pub(in crate::providers::workspaces) fn image_source(icon: AgentIcon) -> ImageSource {
    match icon {
        AgentIcon::File(path) => ImageSource::file(path),
        AgentIcon::Svg(svg) => ImageSource::svg(svg),
    }
}
