//! The ⋮ menu of a [`ButtonGroup`](super::ButtonGroup): the actions that did not fit.

use super::OVERFLOW_LABEL;
use crate::widgets::{ContextMenu, Glyph, Menu, MenuItem};

/// **The menu of everything that did not fit** — the rows past the first `shown`, each a button's
/// words and glyph as the group read them when the ⋮ was opened, and its own click.
pub(super) fn overflow_menu(
    rows: &[(String, Option<Glyph>)],
    shown: usize,
    chosen: heca_reactive::Signal<Option<usize>>,
) -> ContextMenu {
    let items =
        rows.iter()
            .enumerate()
            .skip(shown.min(rows.len()))
            .map(|(index, (words, glyph))| {
                // **Which button** — the group presses it, the frame after.
                let item = MenuItem::new()
                    .label(words.clone())
                    .on_click(move || heca_reactive::SignalUpdate::set(&chosen, Some(index)));
                match glyph {
                    Some(glyph) => item.icon(*glyph),
                    None => item,
                }
            });
    let menu = items.fold(
        Menu::new(OVERFLOW_LABEL, "Actions that did not fit here"),
        Menu::child,
    );
    ContextMenu::new("button-group-overflow").child(menu)
}
