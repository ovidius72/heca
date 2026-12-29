//! The pane card shares the title’s live name and resolves its menu on each opening.

use super::super::{MENU_PANE, pane_row_items};
use super::DockSeams;
use heca_core::layout::PaneId;
use heca_grid_ui::{Point, widgets::ContextMenu};
use heca_reactive::{Signal, SignalWith};

pub(super) fn pane_menu(
    seams: &DockSeams<'_>,
    pane: PaneId,
    column: Option<(usize, usize)>,
    custom_name: Signal<Option<String>>,
) -> impl Fn(Point) -> ContextMenu + use<> {
    // Resolve icons and actions while the catalog is borrowed. The retained
    // factory holds the menu declarations, never a copy of the action catalog.
    let [ordinary, renamed] = [false, true].map(|has_name| {
        crate::chrome::surfaces::context_menu::menu_from_items(
            "Pane",
            "What you can do with this pane",
            MENU_PANE,
            pane_row_items(pane, column, has_name),
            seams.catalog,
            seams.emit,
        )
    });
    move |_| {
        let menu = if custom_name.with_untracked(Option::is_some) {
            &renamed
        } else {
            &ordinary
        };
        ContextMenu::new(MENU_PANE).child(menu.clone())
    }
}
