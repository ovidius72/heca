use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> Flex {
    let theme = cx.theme;

    Flex::column().gap(Spacing::S2).child({
        // Eight items in view; the other seventeen scroll.
        (1..=25).fold(ScrollRegion::new().visible_children(8), |list, i| {
            list.child(
                Row::new()
                    .variant(RowVariant::List)
                    .child(
                        Icon::new(Glyph::FileCode)
                            .color(theme.colors.accent)
                            .size(16.0),
                    )
                    .child(Label::new(format!("item {i:02}")).grow(1.0)),
            )
        })
    })
}
