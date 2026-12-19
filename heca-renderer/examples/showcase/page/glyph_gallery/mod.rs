use super::*;
use heca_grid_ui::component::View;
mod glyph_sample;
use glyph_sample::{GlyphSample, Sample};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum GlyphSet {
    Phosphor,
    Keyboard,
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct GlyphGallery {
    set: GlyphSet,
}

impl View for GlyphGallery {
    fn render(&self) -> impl Component {
        match self.set {
            GlyphSet::Phosphor => Grid::new().template_column("repeat(8, auto)").child(
                Glyph::ALL
                    .iter()
                    .map(|&g| GlyphSample::new(Sample::Icon(g)))
                    .collect::<Vec<_>>(),
            ),
            GlyphSet::Keyboard => Grid::new().template_column("repeat(7, auto)").child(
                NfGlyph::ALL
                    .iter()
                    .map(|&g| GlyphSample::new(Sample::Keyboard(g)))
                    .collect::<Vec<_>>(),
            ),
        }
        .gap(Spacing::S2)
    }
}
