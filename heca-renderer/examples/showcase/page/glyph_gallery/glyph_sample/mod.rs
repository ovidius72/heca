use super::*;
use heca_grid_ui::style::TextSize;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Sample {
    Icon(Glyph),
    Keyboard(NfGlyph),
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct GlyphSample {
    sample: Sample,
}

impl View for GlyphSample {
    fn render(&self) -> impl Component {
        let cell = Grid::new()
            .template_row("auto auto")
            .gap(Spacing::S2)
            .size(WidgetSize::Header);
        let (cell, name) = match self.sample {
            Sample::Icon(g) => (
                cell.child(Icon::new(g).justify_self("center")),
                format!("{g:?}"),
            ),
            Sample::Keyboard(g) => (
                cell.child(NfIcon::new(g).justify_self("center")),
                format!("{}  U+{:05X}", g.name(), g.codepoint()),
            ),
        };
        cell.child(
            Label::new(name)
                .justify_self("center")
                .content_tone(Tone::Muted)
                .font_size(TextSize::Xs2),
        )
    }
}
