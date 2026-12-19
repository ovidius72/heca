use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct SelectDemo {}

impl heca_grid_ui::component::View for SelectDemo {
    fn render(&self) -> impl Component {
        let workspaces = (1..=20).map(|n| format!("WORKSPACE {n:02}"));

        let report = |value: String| println!("[showcase] select -> {value}");
        Flex::row()
            .gap(Spacing::S4)
            .align("center")
            .child(
                Label::new("MODE")
                    .content_tone(Tone::Muted)
                    .font_size(heca_grid_ui::style::TextSize::Xs),
            )
            .child(Select::from(["NORMAL", "PREFIX", "PASSTHROUGH"]).on_change(report))
            .child(
                Label::new("WORKSPACE")
                    .content_tone(Tone::Muted)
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
                    .content_tone(Tone::Muted)
                    .font_size(heca_grid_ui::style::TextSize::Xs),
            )
            .child(
                Select::new()
                    .child(
                        [
                            ("low", Glyph::Circle),
                            ("medium", Glyph::Warning),
                            ("high", Glyph::Lightning),
                        ]
                        .map(|(value, glyph)| {
                            Choice::new(value)
                                .child(Icon::new(glyph))
                                .child(Label::new(value.to_ascii_uppercase()))
                        }),
                    )
                    .default_value("medium")
                    .on_change(report),
            )
    }
}
