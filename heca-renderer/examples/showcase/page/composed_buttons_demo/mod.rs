use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ComposedButtonsDemo {}

impl heca_grid_ui::component::View for ComposedButtonsDemo {
    fn render(&self) -> impl Component {
        Flex::row()
            .gap(Spacing::S3)
            .align("center")
            // Sugar: `.icon(..)` prepends an Icon child → [Icon, Label].
            .child(
                Button::primary("SAVE")
                    .icon(Glyph::Check)
                    .on_click(report_click("SAVE")),
            )
            .child(
                Button::destructive("DELETE")
                    .icon(Glyph::Trash)
                    .on_click(report_click("DELETE")),
            )
            // Disabled: the whole cluster (icon + label) fades with the chrome.
            .child(Button::primary("SAVE").icon(Glyph::Check).disabled(true))
            // An arbitrary tree: a column of a row + an accelerator hint. The button hugs it.
            .child(
                Button::new()
                    .variant(ButtonVariant::Outline)
                    .child(
                        Flex::column()
                            .gap(Spacing::Px)
                            .align("center")
                            .child(
                                Flex::row()
                                    .gap(Spacing::S2)
                                    .align("center")
                                    .child(Icon::new(Glyph::Lightning))
                                    .child(Label::new("COMPOSED").font_weight(FontWeight::Bold)),
                            )
                            // Not styled → inherits the button's state color, like the rest.
                            .child(
                                Label::new("any tree, any depth")
                                    .font_size(heca_grid_ui::style::TextSize::Xs),
                            ),
                    )
                    .on_click(report_click("COMPOSED")),
            )
            // The size variant reaches the composed content (icon + label shrink too).
            .child(
                Button::secondary("SMALL")
                    .icon(Glyph::Gear)
                    .size(WidgetSize::Small),
            )
    }
}
