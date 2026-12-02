use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> ScrollRegion {
    let theme = cx.theme;

    let mut grid = ScrollRegion::new()
        .both()
        // Six rows in view, a third of the page wide: each line is longer than that, so the
        // box overflows both ways because of what it holds.
        .visible_children(6)
        .max_width(Length::THIRD)
        .background(theme.colors.surface)
        .border(theme.colors.accent, theme.border_width());
    for r in 1..=14 {
        grid = grid.child(
            Flex::row()
                .gap(Spacing::S2)
                .child(
                    Icon::new(Glyph::FileCode)
                        .color(theme.colors.accent)
                        .size(14.0),
                )
                .child(Label::new(format!(
                    "row {r:02} — a wide line that overflows the viewport horizontally, and keeps going past its edge"
                ))),
        );
    }
    grid
}
