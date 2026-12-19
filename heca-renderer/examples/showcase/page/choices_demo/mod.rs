use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ChoicesDemo {}

impl heca_grid_ui::component::View for ChoicesDemo {
    fn render(&self) -> impl Component {
        Flex::row()
            .gap(Spacing::S2)
            .align("center")
            .child(Choice::labeled("low", "LOW").on_click(report_click("LOW")))
            .child(
                Choice::new("medium")
                    .child(
                        Flex::row()
                            .gap(Spacing::S2)
                            .align("center")
                            .child(Icon::new(Glyph::Warning))
                            .child(Label::new("MEDIUM")),
                    )
                    .selected(true)
                    .on_click(report_click("MEDIUM")),
            )
            // Arbitrary content: two lines, a badge — still one option, one click target.
            .child(
                Choice::new("high")
                    .child(
                        Flex::column()
                            .gap(Spacing::Px)
                            .child(
                                Flex::row()
                                    .gap(Spacing::S2)
                                    .align("center")
                                    .child(Icon::new(Glyph::Lightning))
                                    .child(Label::new("HIGH")),
                            )
                            .child(
                                Label::new("uses more power")
                                    .font_size(heca_grid_ui::style::TextSize::Xs),
                            ),
                    )
                    .on_click(report_click("HIGH")),
            )
    }
}
