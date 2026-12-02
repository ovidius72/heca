use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> Flex {
    let theme = cx.theme;

    Flex::column().gap(Spacing::S2).child({
        // Eight items in view; the other seventeen scroll.
        let mut list = ScrollRegion::new().visible_children(8);
        for i in 1..=25 {
            list = list.child(
                Item::new(format!("item {i:02}")).leading(
                    Icon::new(Glyph::FileCode)
                        .color(theme.colors.accent)
                        .size(16.0),
                ),
            );
        }
        list
    })
}
