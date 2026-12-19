use super::*;
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct NativeTwin {}
impl heca_grid_ui::component::View for NativeTwin {
    fn render(&self) -> impl Component {
        Panel::titled("NATIVE")
            .child(
                Row::new()
                    .padding(Spacing::S2)
                    .on_click(|_| println!("[showcase] native row activated"))
                    // The native half of the pair above: one builder, on the widget.
                    .tooltip("Running · 3 days")
                    .tooltip_side(TooltipSide::Bottom)
                    // One builder on the widget — no `KeyHint` wrapper, which is the point.
                    .hint_placement(HintPlacement::CenterRight)
                    .child(Label::new("nginx"))
                    .child(Badge::new("UP")),
            )
            .child(Separator::horizontal())
            .child(Label::new("colour by token name").content_tone(Tone::Danger))
            // The native half of the pair above — one builder each, on the widget.
            .child(Label::new("ink hidden, box kept").visible(false))
            .child(Label::new("gone from the layout").hidden(true))
            .child(
                Flex::row()
                    .gap(Spacing::S2)
                    .align("center")
                    .child(Spinner::new())
                    .child(ProgressBar::new().value(0.4))
                    .child(NfIcon::new(NfGlyph::Command).size(14.0))
                    .child(Label::new("K")),
            )
            .child(
                ButtonGroup::new()
                    .display(heca_grid_ui::widgets::Display::IconOnly)
                    .child(
                        Button::from("Close")
                            .icon(Glyph::Close)
                            .on_click(|_| println!("[showcase] native close")),
                    )
                    .child(
                        Button::from("Split")
                            .icon(Glyph::SquareSplitHorizontal)
                            .on_click(|_| println!("[showcase] native split")),
                    ),
            )
    }
}
