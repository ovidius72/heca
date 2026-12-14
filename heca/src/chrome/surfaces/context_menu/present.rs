//! Putting a menu on screen as a layer: one a widget declared, or one the host builds from
//! entries, with the rows other components contribute merged in.

use heca_grid_ui::Point;
use heca_grid_ui::widgets::{ContextMenu, Menu, MenuAnchor};

use super::{
    ContextPath, ContextTarget, menu_from_items, plugin_providers_for, target_from_subject,
};
use crate::actions::ActionCatalog;
use crate::app::interaction::InteractionSource;
use crate::app_state::AppState;
use crate::chrome::panes::{pane::pane_is_floating, pane_items::allowed_when_floating};
use crate::chrome::{ChromeIntentEmitter, LayerKind, OverlayId};
use crate::providers::ChromeCtx;

// `DropdownItem` lives in `heca-view` now: a menu entry is pure data carrying an
// `Intent`, and a **described** tree must be able to declare one. Re-exported here so the app-side
// name a hundred call sites already use keeps working — one type, not a second one beside it.
pub use heca_view::DropdownItem;

// Mount a declared menu as a modal overlay.
fn insert_menu_layer(state: &mut AppState, id: OverlayId, panel: ContextMenu) {
    let parent = state.layers.current();
    state.layers.insert(
        id.0,
        parent,
        LayerKind::OnDemand,
        heca_grid_ui::WidgetModel::new(panel),
        state.window_root.tree_mut(),
    );
}

/// **Present a menu a widget declared**.
///
/// The whole of the host's job in the declared path: the widget built the menu and the framework
/// chose the anchor, so this only mounts it and wires the two things a widget cannot reach — the
/// layer it lives in, and the close that follows a choice.
///
/// Plugin entries still merge: a menu that gave itself a [`name`](Menu::name) is offered to the
/// mounted providers for that name, so "Open in Docker" can still appear on a row a different
/// component declared. A menu that named itself nothing is simply itself.
pub(crate) fn present_menu(
    state: &mut AppState,
    ctx: ContextMenu,
    anchor: MenuAnchor,
    subject: Option<String>,
) -> OverlayId {
    let id = OverlayId(state.layers.reserve_id());
    let source = InteractionSource::MouseContent;
    let emit = ChromeIntentEmitter::new(&state.event_proxy, source);

    // Rows other components added to this menu — only if it named itself.
    let mut ctx = ctx;
    ctx.set_menu(merge_contributions(
        state,
        ctx.menu().clone(),
        &emit,
        subject.as_deref(),
        anchor_point(&anchor),
    ));

    // Choosing an entry runs its own closure; taking the layer down afterwards is the host's, so an
    // item stays a plain closure that knows nothing about overlays. The anchor was chosen by
    // whatever triggered the menu — the cursor for a right-click, the widget for the keyboard.
    let panel = anchor
        .open(ctx)
        .after_select(id.closer(&emit))
        .on_dismiss(id.closer(&emit));

    insert_menu_layer(state, id, panel);
    state.needs_redraw = true;
    id
}

/// Where the menu was opened, when a pointer opened it. `None` for a keyboard-opened menu, which
/// has no cell under it — which is exactly why "Open link" never appears on one.
fn anchor_point(anchor: &MenuAnchor) -> Option<Point> {
    match anchor {
        MenuAnchor::At(p) => Some(*p),
        _ => None,
    }
}

/// Append every mounted provider's rows for the menu's [`name`](Menu::name).
///
/// A menu without a name is closed: it built its own rows and nothing else may add to it.
fn merge_contributions(
    state: &mut AppState,
    menu: Menu,
    emit: &ChromeIntentEmitter,
    subject: Option<&str>,
    at: Option<Point>,
) -> Menu {
    let Some(path) = menu.declared_name().map(str::to_string) else {
        return menu;
    };
    // **A menu is opened about something, and the thing says what it is.** The declaring widget's
    // own identity travels with the menu, so a provider building entries for this menu is told what
    // it is building them for — rather than the host hit-testing to work it out, which is how a
    // pane's whole menu ended up hand-written in the mouse handler.
    //
    // A menu whose declarer publishes no identity is a contribution like any other: entries that
    // act on app state rather than on a particular thing.
    let target = target_from_subject(state, subject, at);
    let ctx = ChromeCtx::new(&state.chrome_state);
    let plugin = plugin_providers_for(&state.chrome_host, &ctx, &path);
    let items = state
        .context_menu_registry
        .items_for(&ctx, &path, &target, plugin);
    // **The same conversion the declarer's own entries went through** — one door, not a second
    // one for contributed rows — one conversion, every authoring path.
    //
    // What stood here built its rows by hand and wired each to `SubmitOverlay`, which resolves the
    // overlay and hands the chosen id to a *completion* — and a menu presented from a widget's own
    // declaration has no completion, because nobody registers one. So contributed rows opened
    // fine and then did **nothing at all** when chosen, with nothing failing anywhere. It went
    // unnoticed while contributions were the rare case; the moment a pane's whole menu arrived
    // this way, every entry in it was dead.
    //
    // Going through the one conversion means a contributed row runs **its own intent**, dispatched
    // by name through the central gate — the same policy and destructive-confirm a keypress gets —
    // exactly as a row the declarer wrote does.
    let contributed = menu_from_items("", "", "", items, &state.action_catalog, emit);
    let menu = menu.extend(contributed.into_items());
    if path == ContextPath::PANE
        && let ContextTarget::Pane { pane_id, .. } = target
        && pane_is_floating(state, pane_id)
    {
        return floating_pane_menu(menu, &state.action_catalog);
    }
    menu
}

pub(super) fn floating_pane_menu(menu: Menu, catalog: &ActionCatalog) -> Menu {
    menu.retain(|row| {
        row.intent().is_none_or(|intent| {
            catalog.find(&intent.action).is_none() || allowed_when_floating(intent, catalog)
        })
    })
}
