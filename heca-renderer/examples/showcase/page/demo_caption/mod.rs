//! **The small accent title** naming the widget(s) a demo row shows, so each widget in the
//! showcase is quickly recognizable at a glance.

use super::super::*;
use heca_grid_ui::component::View;

/// A small, bold title in the accent.
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(crate) struct DemoCaption {
    name: String,
}

impl View for DemoCaption {
    fn render(&self) -> impl Component + 'static {
        Label::new(self.name.clone())
            .content_tone(Tone::Accent)
            .font_size(heca_grid_ui::style::TextSize::Xs2)
            .font_weight(FontWeight::Bold)
    }
}
