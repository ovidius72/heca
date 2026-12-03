use super::*;

/// Avatars: a plain one, one with a fill of its own, one with a ring, and one with both — the shape
/// a member row uses (what it is on the fill, how it is doing on the ring). At the caption size and
/// the normal one.
pub(super) fn build(_cx: &DemoCx<'_>) -> Flex {
    let row = |size: WidgetSize| {
        Flex::row()
            .gap(Spacing::S3)
            .align("center")
            .child(Avatar::new("ada").size(size))
            .child(Avatar::new("pi").tint(Tone::Success).size(size))
            .child(Avatar::new("bob").outline(Tone::Warning).size(size))
            .child(
                Avatar::new("dee")
                    .tint(Tone::Muted)
                    .outline(Tone::Accent)
                    .size(size),
            )
    };
    Flex::column()
        .gap(Spacing::S2)
        .child(row(WidgetSize::Caption))
        .child(row(WidgetSize::Normal))
}
