//! The ⋯ button at the end of a [`CommandPalette`](super::CommandPalette) row that has a menu.

use crate::builders::{LayoutExt, Parent};
use crate::style::{Spacing, WidgetSize};
use crate::widgets::{Flex, Glyph};
use heca_reactive::{Signal, SignalGet};

/// **The ⋯ at the end of a row with a menu** — the same icon button a pane's header uses (a
/// `Button` showing only its icon), outlined so it reads as a control and never as a key: the
/// keycaps beside it are chips, this is a framed button that brightens to the accent on hover.
/// Centred on the row's height. Drawn while the row is the selected one (the list selects the row
/// the pointer moves onto), its box kept the rest of the time so the row does not move. It opens
/// the menu where it was clicked; a menu of one entry is not opened — the button runs that entry,
/// and its words (shown on hover) name it.
pub(super) fn more_button(
    menu: &crate::widgets::ContextMenu,
    shown: impl Fn() -> bool + 'static,
    menu_tip: Signal<String>,
) -> Flex {
    use crate::builders::{EventExt, PresenceExt};
    let items = menu.menu().clone().into_items();
    let single = (items.len() == 1)
        .then(|| items.into_iter().next())
        .flatten();
    // A menu of one entry is named by it; any other by the palette's own words, as they change.
    let named = single
        .as_ref()
        .and_then(|item| item.label_text().map(str::to_string));
    let menu = menu.clone();
    let button =
        crate::widgets::Button::from(move || named.clone().unwrap_or_else(|| menu_tip.get()))
            .icon(Glyph::DotsThree)
            .icon_only(true)
            .variant(crate::widgets::ButtonVariant::Outline)
            .size(WidgetSize::Small)
            .visible(shown)
            // A button's click is its own: the row is not chosen by it.
            .on_click(move |ev| match &single {
                Some(item) => item.activate(),
                None => menu.show(ev.event()),
            });
    // Apart from the keycaps by a step of the theme's spacing, and centred on the row.
    Flex::row()
        .padding_left(Spacing::S1)
        .align_self("center")
        .child(button)
}
