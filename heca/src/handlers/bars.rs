//! The bars' items: showing one in a part of a bar, taking one out.
//!
//! Both go through the bar host's one edit path (`BarHost::apply_edit`), the same resolution a call
//! to `bars(..)` and a `[[bar_items]]` entry use, so an RPC call, a key and a plugin cannot drift.

use crate::app_state::AppState;
use crate::chrome::BarEdit;
use crate::input::WmAction;

/// Show a bar item in a part of a bar, at an order and a share (`bar.add`, `bar.move`).
pub fn handle_place_bar_item(
    state: &mut AppState,
    action: &WmAction,
) -> crate::actions::ActionResult {
    let WmAction::PlaceBarItem {
        id,
        bar,
        side,
        order,
        flex,
    } = action
    else {
        return Ok(());
    };
    state.bars.apply_edit(BarEdit::Place {
        id: id.clone(),
        bar: *bar,
        side: *side,
        order: *order,
        flex: *flex,
    })?;
    state.mark_full_redraw();
    Ok(())
}

/// Take a bar item out of its bar (`bar.remove`).
pub fn handle_hide_bar_item(
    state: &mut AppState,
    action: &WmAction,
) -> crate::actions::ActionResult {
    let WmAction::HideBarItem { id } = action else {
        return Ok(());
    };
    state.bars.apply_edit(BarEdit::Hide { id: id.clone() })?;
    state.mark_full_redraw();
    Ok(())
}
