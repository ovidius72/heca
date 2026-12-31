use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct TooltipOptionsDemo {}

impl heca_grid_ui::component::View for TooltipOptionsDemo {
    fn render(&self) -> impl Component {
        Flex::row()
            .gap(Spacing::S2)
            .align("center")
            .child(
                Button::secondary("TOP")
                    .on_click(|_| {})
                    .tooltip("Above the target"),
            )
            .child(
                Button::secondary("BOTTOM")
                    .on_click(|_| {})
                    .tooltip("Below the target")
                    .tooltip_side(TooltipSide::Bottom),
            )
            .child(
                Button::secondary("LEFT")
                    .on_click(|_| {})
                    .tooltip("Left of the target")
                    .tooltip_side(TooltipSide::Left),
            )
            .child(
                Button::secondary("RIGHT")
                    .on_click(|_| {})
                    .tooltip("Right of the target")
                    .tooltip_side(TooltipSide::Right),
            )
    }
}
