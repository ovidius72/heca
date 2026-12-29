//! The info bar's chips: which show, what they say, and how they give way to a narrow bar.

use super::*;

#[derive(Clone, PartialEq)]
pub(crate) struct HeaderSegment {
    pub(crate) name: String,
    pub(crate) chip: crate::chrome::panes::pane_items::PaneChip,
    pub(crate) fit: crate::chrome::panes::pane_items::Fit,
}

/// Project the chips once per input change, in their configured order.
///
/// The builder turns these into a tag. Its shape depends on which chips have data and
/// their icons and tones; each label follows the words of its chip. A chip with nothing
/// to say for this pane is skipped (no empty pill).
///
/// Full chip values travel to their labels; the widget owns fitting and hover text.
pub(crate) fn segment_items(
    chips: &crate::chrome::panes::pane_items::PaneChips,
    defs: &[&crate::chrome::panes::pane_items::PaneChipDef],
    facts: &crate::chrome::panes::pane_items::PaneFacts,
) -> Vec<HeaderSegment> {
    let mut items = Vec::new();
    for def in defs {
        let Some(chip) = chips.chip(def, facts) else {
            continue;
        };
        items.push(HeaderSegment {
            name: def.name.clone(),
            chip,
            fit: def.fit,
        });
    }

    items
}

/// Build the pane info bar's segmented [`Tag`] from what the chips said (`segment_items`). `None`
/// when nothing was produced. Used by the terminal pane shell.
#[cfg(test)]
pub(crate) fn build_pane_info_bar(items: Vec<HeaderSegment>) -> Option<Tag> {
    segmented_bar(&items, |_, segment| {
        heca_grid_ui::builders::LiveValue::fixed(segment.chip.text.clone())
    })
}

pub(super) fn segmented_bar(
    items: &[HeaderSegment],
    words: impl Fn(usize, &HeaderSegment) -> heca_grid_ui::builders::LiveValue<String>,
) -> Option<Tag> {
    use crate::chrome::panes::pane_items::Fit;
    use heca_grid_ui::widgets::{Ellipsis, Label};
    use heca_grid_ui::{TagSegment, ToneExt};
    let mut segments = items.iter().enumerate().map(|(index, item)| {
        let text = words(index, item);
        let HeaderSegment { chip, fit, .. } = item;
        TagSegment::new(Label::new(text).truncate(match fit {
            Fit::PathLeft => Ellipsis::Start,
            Fit::Keep | Fit::End => Ellipsis::End,
        }))
        .leading(Icon::new(chip.icon))
        .content_tone(chip.tone)
        .shrink(if *fit == Fit::Keep { 0.0 } else { 1.0 })
    });
    let first = segments.next()?;
    Some(segments.fold(Tag::of(first), Tag::segment))
}
