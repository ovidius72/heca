use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ScrollRegionDemo {}

impl heca_grid_ui::component::View for ScrollRegionDemo {
    fn render(&self) -> impl Component {
        ScrollRegion::new().visible_children(8).child(
            (1..=25)
                .map(|i| {
                    Row::new()
                        .variant(RowVariant::List)
                        .child(Icon::new(Glyph::FileCode).content_tone(Tone::Accent))
                        .child(Label::new(format!("item {i:02}")).grow(1.0))
                })
                .collect::<Vec<_>>(),
        )
    }
}
