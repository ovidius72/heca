use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> Flex {
    let theme = cx.theme;
    let ctl = cx.ctl;

    Flex::row()
        .gap(Spacing::S4)
        .align("center")
        .child(
            Label::new("SIZE")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        .child(picker(SIZE_OPTS, ctl.size.get_untracked(), move |s| {
            ctl.size.set(s)
        }))
        .child(
            Label::new("ZOOM")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        // The dial's whole levels; a fractional level (from `Ctrl` + wheel) starts on the nearest.
        .child(picker(
            [
                ("0", 0.0),
                ("1", 1.0),
                ("2", 2.0),
                ("3", 3.0),
                ("4", 4.0),
                ("5", ZOOM_MAX),
            ],
            ctl.zoom.get_untracked().round(),
            move |z| ctl.zoom.set(z),
        ))
}
