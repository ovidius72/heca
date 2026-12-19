use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ScrollAxesDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for ScrollAxesDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        ScrollRegion::new()
            .both()
            // Six rows in view, a third of the page wide: each line is longer than that, so the
            // box overflows both ways because of what it holds.
            .visible_children(6)
            .max_width(Length::THIRD)
            .background(theme.colors.surface)
            .border(theme.colors.accent, theme.border_width())
            .child((1..=14).map(|row| {
                Grid::new()
                    .template_column("auto 1fr")
                    .gap(Spacing::S2)
                    .child(Icon::new(Glyph::FileCode).content_tone(Tone::Accent))
                    .child(Label::new(format!(
                        "row {row:02} — a wide line that overflows the viewport horizontally, and keeps going past its edge"
                    )))
            }).collect::<Vec<_>>())
    }
}
