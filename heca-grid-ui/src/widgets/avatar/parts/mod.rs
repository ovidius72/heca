//! The parts of an [`Avatar`](super::Avatar): its letter and its picture, one shown at a time.

use super::{LETTER, PICTURE};
use crate::FontWeight;
use crate::builders::{LayoutExt, Parent, PlaceExt, PresenceExt};
use crate::image::ImageSource;
use crate::widgets::{Flex, Image, Label};
use heca_reactive::{Signal, SignalGet};

/// **The two parts**: the letter, shown while there is no picture, and the picture, shown while
/// there is one. They fill the tile's square: the letter centred in it, the picture covering it.
///
/// They sit in a centring `Flex` row, not a `Grid`: one is always hidden and takes no room, so the
/// row holds exactly what is shown. Two `auto` grid columns side by side let free space leak into
/// one of them, which widened the tile and pushed the picture to one side. Each part still carries
/// a name (its area), so it is found by name, never by position.
pub(super) fn parts(name: &str, picture: Signal<Option<ImageSource>>) -> Flex {
    // Nothing to load while there is no picture; the part is hidden then.
    let nothing = || ImageSource::bytes(Vec::new());
    Flex::row()
        .align("center")
        .justify("center")
        .fill_parent()
        .child(
            Label::new(initial(name))
                .font_weight(FontWeight::Bold)
                .area(LETTER)
                .hidden(move || picture.get().is_some()),
        )
        // The picture fills the tile: a logo is its own tile, as in a pane row.
        .child(
            Image::from_source(nothing())
                .src(move || picture.get().unwrap_or_else(nothing))
                .fill_parent()
                .area(PICTURE)
                .hidden(move || picture.get().is_none()),
        )
}

/// The first letter of a name, upper-cased.
pub(super) fn initial(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}
