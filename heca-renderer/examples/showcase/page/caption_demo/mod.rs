use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct CaptionDemo {}

impl heca_grid_ui::component::View for CaptionDemo {
    fn render(&self) -> impl Component {
        // The field's text, shown by the caption below it as it is typed.
        let text = signal(String::from("Build output"));
        Flex::column()
            .gap(Spacing::S2)
            .child(
                Caption::new("Release logs")
                    .size(WidgetSize::Normal)
                    .content_tone(Tone::Accent),
            )
            .child(Input::new().value(text))
            .child(Caption::new(text))
            .child(Caption::new(""))
    }
}
