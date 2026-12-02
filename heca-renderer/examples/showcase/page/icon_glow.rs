use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> Flex {
    let theme = cx.theme;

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
                        .size(34.0),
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
                        .size(34.0)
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
                        .size(34.0)
                        .glow(true),
                )
                .child(
                    Label::new("GLOW")
                        .font_size(heca_grid_ui::style::TextSize::Xs2)
                        .color(theme.colors.muted),
                ),
        )
}
