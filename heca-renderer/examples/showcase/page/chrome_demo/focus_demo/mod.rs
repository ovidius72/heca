use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct FocusDemo {}

impl heca_grid_ui::component::View for FocusDemo {
    fn render(&self) -> impl Component {
        Flex::column()
            .gap(Spacing::S2)
            .child(
                Label::new("FOCUS RING — a focused AREA, not a control")
                    .content_tone(Tone::Muted)
                    .font_size(heca_grid_ui::style::TextSize::Xs),
            )
            .child(
                Flex::row()
                    .gap(Spacing::S6)
                    .align("center")
                    .child(
                        FocusScope::new()
                            .child(Card::new("dock A").child(Button::secondary("Focus A"))),
                    )
                    .child(
                        FocusScope::new()
                            .child(Card::new("dock B").child(Button::secondary("Focus B"))),
                    )
                    // A tip for a region, not one control: the wrapper has no box of its own, and
                    // the tip hangs from the card it holds.
                    .child(
                        heca_grid_ui::Tooltip::from("A tip for the whole card")
                            .child(Card::new("group C").child(Label::new("Hover the card"))),
                    ),
            )
    }
}
