use super::*;

pub(super) fn build(_cx: &DemoCx<'_>) -> Flex {
    Flex::column().gap(Spacing::S2).child({
        // The bar stands beside the lines it scrolls and is as tall as they are.
        let bar = ScrollBar::new()
            .scroll_height(240.0)
            .client_height(48.0)
            .default_value(96.0);
        let lines = (97..=102).fold(Flex::column(), |lines, n| {
            lines.child(Label::new(format!("line {n}")))
        });
        Flex::row()
            .gap(Spacing::S3)
            .child(bar)
            .child(lines)
            .child(BadgeButton::accent("96 lines above"))
    })
}
