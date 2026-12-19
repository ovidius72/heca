use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct FileRow {
    name: &'static str,
    selected: Signal<&'static str>,
    #[optional]
    tone: Option<Tone>,
}

impl heca_grid_ui::component::View for FileRow {
    fn render(&self) -> impl Component {
        let (selected, name) = (self.selected, self.name);
        Row::new()
            .variant(RowVariant::List)
            .marker(ActiveMarker::Bar)
            .current(move || selected.get() == name)
            .on_click(move |_| selected.set(name))
            .child(
                Icon::new(Glyph::FileCode)
                    .size(SizeStep::S5)
                    .content_tone(self.tone),
            )
            .child(Label::new(name).grow(1.0))
    }
}
