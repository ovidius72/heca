use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct IconGlowDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for IconGlowDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        Flex::row()
            .gap(Spacing::S6)
            .align("center")
            .child(
                Flex::column()
                    .gap(Spacing::S2)
                    .align("center")
                    .child(
                        Icon::new(Glyph::Lightning)
                            .color(theme.colors.accent)
                            .size(SizeStep::S8),
                    )
                    .child(
                        Label::new("FLAT")
                            .font_size(heca_grid_ui::style::TextSize::Xs2)
                            .color(theme.colors.muted),
                    ),
            )
            .child(
                Flex::column()
                    .gap(Spacing::S2)
                    .align("center")
                    .child(
                        Icon::new(Glyph::Lightning)
                            .color(theme.colors.accent)
                            .size(SizeStep::S8)
                            .glow(true),
                    )
                    .child(
                        Label::new("GLOW")
                            .font_size(heca_grid_ui::style::TextSize::Xs2)
                            .color(theme.colors.muted),
                    ),
            )
            .child(
                Flex::column()
                    .gap(Spacing::S2)
                    .align("center")
                    .child(
                        Icon::new(Glyph::Terminal)
                            .color(theme.colors.foreground)
                            .size(SizeStep::S8)
                            .glow(true),
                    )
                    .child(
                        Label::new("GLOW")
                            .font_size(heca_grid_ui::style::TextSize::Xs2)
                            .color(theme.colors.muted),
                    ),
            )
    }
}
