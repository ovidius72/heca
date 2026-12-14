//! Driver-supplied identity and reported work status, following one pane's facts.

use heca_grid_ui::component::{Component, View};
use heca_grid_ui::image::ImageSource;
use heca_grid_ui::style::{FontWeight, Spacing};
use heca_grid_ui::widgets::{Flex, Glyph, Grid, Icon};
use heca_grid_ui::{
    Image, Tone,
    builders::{LayoutExt, LiveValue, Parent, PlaceExt, PresenceExt, ToneExt, TooltipExt},
};

use super::pane_row::META_INDENT;

mod binding;
mod session_line;
mod task_line;
mod text;
pub(in crate::providers::workspaces) use binding::{
    identity, image_source, session_title, status_view,
};
pub(in crate::providers::workspaces) use session_line::SessionLine;
pub(in crate::providers::workspaces) use task_line::TaskLine;
use text::{AgentText, AgentTextProps as _};

/// **Who the agent is and how its work stands** — `agent` in a sidebar view's list
/// (`[appearance.sidebar] pane_<view>_view`): the logo the agent sends (else its program's glyph),
/// its model or name in bold, and its status as a glyph in the status's tone with the status's
/// words on hover. The agent's own detail is the whole line's tooltip. Hidden while the pane runs
/// no agent.
///
/// ```ignore
/// AgentLine::new(identity, program) // empty identity: no agent, no line
///     .logo(logo)                   // Option<ImageSource>: none shows the program's glyph
///     .status(status)               // Option<StatusView>: none is a plain circle
///     .detail(detail)
/// ```
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(in crate::providers::workspaces) struct AgentLine {
    /// The model the agent answers with, else its name ([`identity`]). Empty hides the line.
    identity: LiveValue<String>,
    /// The picture the agent sends for itself; none shows [`program`](Self::program) instead.
    #[optional]
    logo: LiveValue<Option<ImageSource>>,
    /// The glyph of the program the pane runs — shown while there is no logo, or when it cannot be
    /// drawn.
    program: LiveValue<Glyph>,
    /// How the agent's status reads ([`status_view`]); none is a plain circle with no words.
    #[optional]
    status: LiveValue<Option<StatusView>>,
    /// What the agent says about its work — the line's tooltip. Empty: none.
    #[optional]
    detail: LiveValue<String>,
}

impl View for AgentLine {
    fn render(&self) -> impl Component + 'static {
        let status = self.status.clone();
        Flex::column()
            .gap(Spacing::S1)
            .padding_x(META_INDENT)
            .child(
                Grid::new()
                    .template_column("auto 1fr auto")
                    .template_area(["logo primary status"])
                    .align("center")
                    // The logo sits close to the model it names.
                    .gap(Spacing::S1)
                    // The picture the agent sends, as tall as the text; with none, or one that
                    // cannot be drawn, the program's glyph in its place. Image owns decoding, load
                    // errors and fitting.
                    .child(
                        Image::new()
                            .src(self.logo.clone())
                            .width("1em")
                            .height("1em")
                            .fallback(Icon::new(self.program.clone()))
                            .area("logo"),
                    )
                    .child(
                        AgentText::new(self.identity.clone())
                            .weight(FontWeight::Bold)
                            .area("primary"),
                    )
                    // The status is its glyph alone, in its tone; its words are the glyph's
                    // tooltip.
                    .child(
                        Flex::row()
                            .align("center")
                            .content_tone(status.clone().map(|s| s.and_then(|s| s.tone)))
                            .child(
                                Icon::new(
                                    status.clone().map(|s| s.map_or(Glyph::Circle, |s| s.glyph)),
                                )
                                .tooltip(status.map(|s| s.map(|s| s.label).unwrap_or_default())),
                            )
                            .area("status"),
                    ),
            )
            .tooltip(self.detail.clone())
            // No agent, no line — and no gap spent on it by the pane row.
            .hidden(self.identity.clone().map(|identity| identity.is_empty()))
    }
}

/// **How the agent's status reads**: the words, the glyph and the tone the user's
/// `[agents.statuses]` give it, else the status's own name on a plain circle.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::providers::workspaces) struct StatusView {
    label: String,
    glyph: Glyph,
    tone: Option<Tone>,
}

#[cfg(test)]
mod tests;
