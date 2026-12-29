//! The window resolves a menu's subject and providers, then mounts the declared menu.

use heca_grid_ui::widgets::{ContextMenu, MenuAnchor};

use crate::app::interaction::InteractionSource;
use crate::app_state::AppState;
use crate::chrome::panes::{pane::pane_is_floating, terminal};
use crate::chrome::surfaces::context_menu::{
    ContextPath, ContextTarget, merge_contributions, plugin_providers_for, target_from_subject,
};
use crate::chrome::{ChromeIntentEmitter, OverlayId};
use crate::providers::ChromeCtx;

/// Only menus with a declared name accept contributions. The declaring widget supplies the
/// anchor and subject for both mouse and keyboard gestures.
pub(crate) fn present_menu(
    state: &mut AppState,
    mut menu: ContextMenu,
    anchor: MenuAnchor,
    subject: Option<String>,
) -> OverlayId {
    let id = OverlayId(state.layers.reserve_id());
    let emit = ChromeIntentEmitter::new(&state.event_proxy, InteractionSource::MouseContent);
    if let Some(path) = menu.menu().declared_name() {
        let target = target_from_subject(subject.as_deref(), anchor, |id, point| {
            terminal::of_pane(state, id)?.link_at((point.x as f32, point.y as f32))
        });
        let ctx = ChromeCtx::new(&state.chrome_state);
        let plugin = plugin_providers_for(&state.chrome_host, &ctx, path);
        let items = state
            .context_menu_registry
            .items_for(&ctx, path, &target, plugin);
        let floating = path == ContextPath::PANE
            && matches!(target, ContextTarget::Pane { pane_id, .. } if pane_is_floating(state, pane_id));
        menu.set_menu(merge_contributions(
            menu.menu().clone(),
            items,
            &state.action_catalog,
            &emit,
            floating,
        ));
    }
    let panel = anchor
        .open(menu)
        .after_select(id.closer(&emit))
        .on_dismiss(id.closer(&emit));
    super::overlays::mount_registered_overlay(state, id, heca_grid_ui::WidgetModel::new(panel));
    id
}
