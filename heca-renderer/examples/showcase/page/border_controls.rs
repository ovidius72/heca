use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> Flex {
    let theme = cx.theme;
    let ctl = cx.ctl;

    Flex::row()
        .gap(Spacing::S4)
        .align("center")
        .child(
            Label::new("GLOW")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        .child(picker(
            GlowLevel::ALL.map(|g| (g.label(), g)),
            ctl.glow.get_untracked(),
            move |g| ctl.glow.set(g),
        ))
        .child(
            Label::new("RADIUS")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        .child(picker(
            [("0", 0.0), ("4", 4.0), ("8", 8.0), ("16", 16.0)],
            ctl.radius.get_untracked(),
            move |r| ctl.radius.set(r),
        ))
        .child(
            Label::new("BORDER")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        .child(picker(
            [("0", 0.0), ("1", 1.0), ("2", 2.0), ("3", 3.0)],
            ctl.border.get_untracked(),
            move |b| ctl.border.set(b),
        ))
}
