use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct PrefixDemo {}

impl heca_grid_ui::component::View for PrefixDemo {
    fn render(&self) -> impl Component {
        Flex::column()
            .gap(Spacing::S2)
            .child(
                Label::new(format!("PREFIX AS SYMBOL — {PREFIX_SYMBOL}"))
                    .content_tone(Tone::Muted)
                    .font_size(heca_grid_ui::style::TextSize::Xs),
            )
            .child(
                Flex::row()
                    .align("center")
                    .gap(Spacing::S4)
                    .child(Tag::new(display_shortcut("prefix+f")))
                    .child(Tag::new(display_shortcut("prefix+q")))
                    .child(Tag::new(display_shortcut("prefix+Shift+c"))),
            )
            .child(
                Label::new("(config token stays \"prefix+…\")")
                    .content_tone(Tone::Muted)
                    .font_size(heca_grid_ui::style::TextSize::Xs),
            )
    }
}
