use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> Flex {
    let theme = cx.theme;
    let ctl = cx.ctl;

    Flex::row()
        .gap(Spacing::S4)
        .align("center")
        .child(
            Label::new("FONT")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        .child(picker(
            [
                ("8", 8.0),
                ("10", 10.0),
                ("12", 12.0),
                ("15", 15.0),
                ("20", 20.0),
                ("28", 28.0),
            ],
            ctl.font.get_untracked(),
            move |f| ctl.font.set(f),
        ))
        .child(Input::new().default_value("SIZED"))
        .child(Select::from(["ALPHA", "BETA", "GAMMA"]))
        .child(Label::new("Aa").color(theme.colors.foreground))
}
