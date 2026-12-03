//! One segment of a [`Tag`](super::Tag): a centred row of slots, its parts a theme gap apart.

use crate::builders::LayoutExt as _;
use crate::widgets::Flex;

/// An empty segment — a centred row of slots, filled by the tag.
pub(super) fn segment() -> Flex {
    Flex::row()
        .align("center")
        .gap(crate::style::Space::theme(crate::measure!(
            widgets.tag.slot_gap
        )))
}
