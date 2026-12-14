use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> Flex {
    let theme = cx.theme;
    let workspaces = cx.workspaces.clone();

    let report = |value: String| println!("[showcase] select -> {value}");
    Flex::row()
        .gap(Spacing::S4)
        .align("center")
        .child(
            Label::new("MODE")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        .child(Select::from(["NORMAL", "PREFIX", "PASSTHROUGH"]).on_change(report))
        .child(
            Label::new("WORKSPACE")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        .child(
            Select::from(workspaces)
                .default_value("WORKSPACE 04")
                .on_change(report),
        )
        // Composed options: an option is a value plus any content — here an icon and a
        // label, which tint together as the row is chosen.
        .child(
            Label::new("LEVEL")
                .color(theme.colors.muted)
                .font_size(heca_grid_ui::style::TextSize::Xs),
        )
        .child(
            Select::new()
                .child(level_option("low", Glyph::Circle, "LOW"))
                .child(level_option("medium", Glyph::Warning, "MEDIUM"))
                .child(level_option("high", Glyph::Lightning, "HIGH"))
                .default_value("medium")
                .on_change(report),
        )
}
