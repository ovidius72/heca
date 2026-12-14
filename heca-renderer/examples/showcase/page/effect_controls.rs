use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> Flex {
    let theme = cx.theme;
    let ctl = cx.ctl;

    Flex::row()
        .gap(Spacing::S4)
        .align("center")
        .child(
            Label::new("INTENSITY")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        .child(picker(
            INTENSITY_OPTS,
            ctl.intensity.get_untracked(),
            move |i| ctl.intensity.set(i),
        ))
        // The frame every OVERLAY panel draws (this Select's own dropdown
        // included, so the change is visible the moment you reopen it).
        // Mirrors `[appearance] overlay_border_style` in the real app.
        .child(
            Label::new("OVERLAY FRAME")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        .child(picker(
            OVERLAY_FRAME_OPTS,
            ctl.overlay_frame.get_untracked(),
            move |f| ctl.overlay_frame.set(f),
        ))
}
