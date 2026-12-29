//! Merge provider entries through the same conversion used by the declaring widget.

use heca_grid_ui::widgets::Menu;
use heca_view::DropdownItem;

use super::menu_from_items;
use crate::actions::ActionCatalog;
use crate::chrome::ChromeIntentEmitter;
use crate::chrome::panes::pane_items::allowed_when_floating;

/// A contributed row dispatches its own intent through the same policy and confirmation
/// as a declared row. Neither path expects a modal form result.
pub(crate) fn merge_contributions(
    menu: Menu,
    items: Vec<DropdownItem>,
    catalog: &ActionCatalog,
    emit: &ChromeIntentEmitter,
    floating: bool,
) -> Menu {
    let contributed = menu_from_items("", "", "", items, catalog, emit);
    let menu = menu.extend(contributed.into_items());
    if floating {
        floating_pane_menu(menu, catalog)
    } else {
        menu
    }
}

fn floating_pane_menu(menu: Menu, catalog: &ActionCatalog) -> Menu {
    menu.retain(|row| {
        row.intent().is_none_or(|intent| {
            catalog.find(&intent.action).is_none() || allowed_when_floating(intent, catalog)
        })
    })
}
