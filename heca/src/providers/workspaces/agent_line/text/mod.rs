//! [`AgentText`] — the words of an agent's lines, a step smaller than the pane's name.
//!
//! ```ignore
//! AgentText::new(identity).weight(FontWeight::Bold)
//! AgentText::new(task).muted(true)
//! ```

use heca_grid_ui::builders::LiveValue;
use heca_grid_ui::component::{Component, View};
use heca_grid_ui::style::{FontWeight, TextSize};
use heca_grid_ui::widgets::Label;

/// **A line of an agent's text**, at the small step — one place says how big an agent's lines
/// are, so its three lines cannot disagree.
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct AgentText {
    /// What the line says, followed in place.
    text: LiveValue<String>,
    /// How heavy it is. Unset: regular.
    #[optional]
    weight: Option<FontWeight>,
    /// Drawn in the theme's muted colour: what the agent says it is doing, under who it is.
    #[optional]
    muted: bool,
}

impl View for AgentText {
    fn render(&self) -> impl Component + 'static {
        Label::new(self.text.clone())
            .font_weight(self.weight.unwrap_or(FontWeight::Regular))
            .font_size(TextSize::Sm)
            .muted(self.muted)
    }
}
