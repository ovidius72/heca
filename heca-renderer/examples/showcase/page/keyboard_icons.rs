use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> Flex {
    let theme = cx.theme;

    const PER_ROW: usize = 7;
    let cell = |glyph: NfGlyph| {
        Flex::column()
            .gap(Spacing::S2)
            .align("center")
            .child(NfIcon::new(glyph).color(theme.colors.foreground).size(26.0))
            .child(
                Label::new(format!("{}  U+{:05X}", glyph.name(), glyph.codepoint()))
                    .font_size(heca_grid_ui::style::TextSize::Xs2)
                    .color(theme.colors.muted),
            )
    };
    let mut grid = Flex::column().gap(Spacing::S4);
    let mut row = Flex::row().gap(Spacing::S2).align("start");
    for (i, &glyph) in NfGlyph::ALL.iter().enumerate() {
        if i > 0 && i % PER_ROW == 0 {
            grid = grid.child(row);
            row = Flex::row().gap(Spacing::S2).align("start");
        }
        row = row.child(cell(glyph));
    }
    grid.child(row)
}
