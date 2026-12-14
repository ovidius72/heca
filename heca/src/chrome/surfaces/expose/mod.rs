//! The **exposé** — a bird's-eye view of every workspace at once.
//!
//! One row per workspace, each laying out **all** of that workspace's columns side by side —
//! including the ones scrolled off-screen, which is the whole point of the view. Panes stack
//! vertically inside their column, and a floating pane is drawn over the strip where it actually
//! sits. It is the same idea as niri's overview (`docs/niri-wiki/03-usage/overview.md`): a
//! zoomed-out map you navigate and act on, not a second way to use the app.
//!
//! # The shape of this surface
//!
//! It is **components**, not one function that draws a picture — each taking properties, events and
//! callbacks, encapsulating its own logic, and testable on its own without a window:
//!
//! | | owns |
//! |---|---|
//! | [`model`](mod@model) | what is on screen, where and how big, as plain data reduced from the session |
//! | [`PaneCard`](pane_card::PaneCard) | one pane: its name, its cursor state, its delete letters, its activate |
//! | [`ColumnCard`](column_card::ColumnCard) | a column: the panes' **vertical** shares |
//! | [`WorkspaceRow`](workspace_row::WorkspaceRow) | a row: the columns' **horizontal** shares, and the floats' rects |
//! | [`ExposeGrid`] | the rows' shares of the map, and the cursor |
//! | [`wiring`](mod@wiring) | [`callbacks`] turns the map's acts into intents; where the cursor opens |
//! | this module | the controller: [`map`] assembles the layer from plain data, and [`register`] gathers `AppState` for it — the one file here that reads it |
//!
//! They live **here, beside the surface**, and move up to `crate::components` the day a second
//! surface wants one.
//!
//! # ⚠️ Every size is a share; nothing is a pixel
//!
//! This module used to compute a `zoom` from the session's extents and emit `Length::Px(width *
//! zoom)`. Doing that takes over the layout engine's job — and then it owns *every* term: the
//! window, the overlay margin, the panel padding, the gaps between cards, the row count, each row's
//! height, the scroll region's centring, the overscroll range. Miss one and the map is wrong by
//! exactly that term, which happened **seven times, six of them differently**.
//!
//! So a column's width is a percentage of one shared denominator, a pane's height is a `grow`
//! weight, a float is a rect of percentages, and taffy answers all of it exactly at every window
//! size. There is no fit to compute, nothing to cap, and nothing to scroll: a picture built out of
//! shares of the window cannot overflow it.
//!
//! **The zoom *effect* is a different thing and stays** — it is declared on the surface itself
//! ([`Overlay::animation`](heca_grid_ui::widgets::Overlay::animation)) and plays over any surface,
//! a plugin's included. A paint transform is not a size: nothing is measured again.
//!
//! Panes are drawn as **boxes** for now: a border, the pane's name and its icon. A real snapshot
//! needs a scene primitive `heca-grid-ui` does not have (its vocabulary is `Rect`, `Text`, `Icon`,
//! clips — there is no image command) plus per-pane offscreen capture in `heca-renderer`. Nothing
//! in the layout, the navigation or the layer changes when that lands: only what fills the box.

pub(crate) mod column_card;
pub(crate) mod empty_card;
pub(crate) mod expose_grid;
pub(crate) mod model;
pub(crate) mod pane_card;
mod wiring;
pub(crate) mod workspace_row;

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

use heca_core::layout::PaneId;
use heca_grid_ui::animation::Animation;
use heca_grid_ui::builders::{LayoutExt, Parent, PresenceExt as _, StyleExt};
use heca_grid_ui::style::{Fill, Length, Spacing};
use heca_grid_ui::widgets::{KeyHintGroup, Overlay, Surface};

pub(crate) use expose_grid::ExposeGrid;
pub(crate) use model::{ExposeWorkspace, model};
pub(crate) use pane_card::{DispatchAction, ExposeCallbacks, ExposeDeleteKeys};
pub(crate) use wiring::register_cursor_action;
use wiring::{callbacks, open_on};

/// The surface name the map registers under, and the one a `[[keys.surface]]` entry addresses. One
/// constant so the layer, the config entry and the key lookup cannot drift apart.
pub(crate) const SURFACE: &str = "expose";

/// **The map's own picker, declared on the widget**.
///
/// The action a `[[keys.surface]] heca.expose` entry binds as `pick`. It is the map's, not the
/// app's: the surface declares the verb, the widget answers it, and config chooses the key. Before
/// this the map had to borrow the built-in `hint_pick` — the only picker there was — which is why a
/// plugin's overlay could contribute targets to heca's picker and never open one of its own.
pub(crate) const PICK_ACTION: &str = "heca.expose.pick";

/// Build the overview layer — **a composition, not a widget**: it binds `PaneId` to a `FocusPane`
/// intent and the `close_overlay` action, which is the only reason it is not in `heca-grid-ui`.
///
/// Plain data in, a `Component` out, and **never `&AppState`**: the session is already
/// reduced to [`ExposeWorkspace`]s by [`model`](fn@model), so the whole map is testable without a window.
///
/// What is drawn, and what is not:
/// - **A workspace is a row.** No box, no border, no fill — position and scale say which it is.
/// - **A column is invisible grouping** that takes its share of the row's width.
/// - **A pane is the only thing with a surface.**
///
/// The overlay behaviour is [`Overlay`]'s and the cursor is [`ExposeGrid`]'s. Neither is
/// re-implemented here.
pub(crate) fn map(
    rows: &[ExposeWorkspace],
    start: Option<PaneId>,
    geometry: &heca_core::layout::LayoutOptions,
    keys: &ExposeDeleteKeys,
    // The pane a back-and-forth binding would return to — plain data, resolved by `register` from
    // the same field `prefix+i` reads.
    previous: Option<PaneId>,
) -> heca_grid_ui::WidgetModel {
    let cb = callbacks(keys.clone());

    let grid = ExposeGrid {
        rows,
        // **The map's spacing is the layout's, not this module's.** `overview_gap` is a
        // `LayoutOptions` field the user sets in config.
        gap_frac: geometry.overview_gap,
        start,
        previous,
        cb: &cb,
    }
    .build();

    // **The picker is a widget, and the map declares it.** Open it and every card beneath wears a
    // letter — each drawn by the card itself, so it lands wherever the card is, at any nesting
    // depth. Typing one runs that card's own `on_hint`. Nothing host-side is involved: no input
    // mode, no host paint pass, no registry.
    let grid = KeyHintGroup::new(grid).open(PICK_ACTION);

    heca_grid_ui::WidgetModel::new(
        Overlay::new()
            .blocking(true)
            // It takes the keyboard but does not cover the content — see `register`.
            .lock(false)
            // **The session stays there underneath, legibly out of focus.** A flat fill made the
            // map a different screen; the blur makes it a lens. One builder on the widget — the
            // surface asks and the host performs it, so this travels with the tree instead of
            // being a fact the registry held about it.
            .blur(true)
            // **The map names how it comes and goes, exactly as a plugin's surface would.**
            //
            // It opens by pulling back, the way niri's overview does — the same session seen from
            // further away, rather than a different picture arriving: a zoom, not a fade. Going,
            // the shrink leads and the dissolve rides it,
            // which is what `ZoomFade` **is**: the gesture is defined once, in the library, so no
            // surface composes it out of parts and none of them can drift.
            //
            // How far back is `[settings] overview_zoom_from`, not a constant here. Starting the
            // cards at exactly life size is the truest reading and overshoots — at 2× the outer
            // rows begin off-screen and rush in. The setting defaults to a gentler value, and a
            // user who wants the literal reading sets 2.0.
            .animation(Animation::ZoomFade.from(geometry.overview_zoom_from as f32))
            .panel_size(Length::Percent(1.0), Length::Percent(1.0))
            // **The panel is the frost's tint, not a lid.** The blurred frame is stamped under this
            // surface (`.blur(true)` above), so the surface here is the background
            // colour at the theme's scrim strength: enough to hold the cards' contrast, thin
            // enough that the session reads behind them as a blurred wash. Painted opaque it hid
            // the blur completely; left at heca's own window colour — translucent by design, for
            // the frosted compositor — the app read straight through it, sharp.
            .panel(
                Surface::column()
                    .background(Fill::theme("background").alpha("scrim"))
                    .padding(Spacing::S3)
                    .child(grid),
            )
            // **Closed until the stack shows it**, which is what plays the arrival: `ShowLayer`
            // rebuilds the map and then shows the layer, and showing states that the surface is
            // open. A rebuild while it is already up carries the gesture over from the tree it
            // replaces, so nothing replays.
            .default_open(false),
    )
}

/// Register (or re-register) the exposé as the named layer `heca.expose` — **host wiring only**.
///
/// The composition itself is [`map`], which takes plain data; this is the part that needs
/// `AppState`, and it does nothing but gather it.
///
/// **Re-registering is the rebuild path.** `add_named` replaces the layer under that name, and the
/// content is structural — a pane opens, a column is deleted — which a signal cannot express. So
/// values follow signals and shape follows this call. It is safe while the view is up: the layer is
/// re-shown if it was showing.
pub(crate) fn register(state: &mut crate::app_state::AppState) -> Option<crate::chrome::LayerId> {
    let name = crate::chrome::surfaces::layers::layer_name(
        crate::chrome::surfaces::layers::HOST_OWNER,
        SURFACE,
    )?;
    let programs = state.client.programs.clone();
    // **Where each pane is, if the user asked for it** — `[appearance.expose] show_cwd`, read here
    // because this is the controller, the one file that may touch `AppState`. Off ⇒ the model simply carries no folder,
    // and nothing below has a flag to pass on.
    let folders = state.settings.expose_show_cwd;
    let add_process_name = state.settings.pane_renamed_add_process_name;
    let rows = model(
        state.layout(),
        |pane| {
            crate::chrome::pane_info_view(
                &programs,
                &pane.title,
                pane.custom_name.as_deref(),
                state.chrome_state.panes.presentation(pane.id).as_ref(),
                add_process_name,
            )
            .label()
        },
        folders,
    );
    let already_up = state
        .layers
        .is_visible_named(state.window_root.tree(), &name);
    let here = open_on(
        state.layout(),
        already_up,
        state.expose_cursor_ws,
        &state.expose_cursor_per_ws,
    );
    // **The cards' delete letters, from `[[keys.surface]] heca.expose`.** Read through
    // `ActionShortcuts`, which is built from the *resolved* keymaps at load and at every
    // `prefix+Shift+r` — so a rebind reaches the map without this path knowing anything about the
    // config file, and without a second reader of it.
    let keys = ExposeDeleteKeys {
        pane: state
            .action_shortcuts
            .in_surface(&name, "delete_pane")
            .to_vec(),
        column: state
            .action_shortcuts
            .in_surface(&name, "delete_column")
            .to_vec(),
        workspace: state
            .action_shortcuts
            .in_surface(&name, "delete_workspace")
            .to_vec(),
    };
    // The map's own "you were just here" mark, from the one field the bindings read.
    let previous = state
        .session
        .workspace_id(state.layout().active_workspace_idx())
        .and_then(|ws| state.last_visited_pane_per_ws.get(&ws).copied())
        .filter(|id| crate::app::focus::find_pane_workspace(&state.session, *id).is_some());
    // **The map's own sink, so its intents say the map made them** — `register_named_layer` hands it
    // over, stamped with this layer's id. Stamped `Keyboard` before, which was indistinguishable from
    // `prefix+j` typed at the session behind the map, and once the active context started refusing
    // the app's bindings that sameness would have refused the map's own deletes with them.
    //
    // **The map says what it is, on itself.** It takes the keyboard while it is up, and it does
    // **not** cover the content: `lock` is what refuses actions on panes the user cannot
    // see — and in the map you can see them; that is what it is. Declaring coverage made the
    // surface refuse every act on the pane it exists to let you choose (`FocusPane` blocked in
    // `Domain::Overlay`), however the intents were arranged. A dialog covers. A map does not.
    //
    // The frost and the animation are declared on the surface too, in `map` — one builder on the
    // widget, exactly what a plugin writes.
    let options = state.session.options.clone();
    // The layer's seat listens for what the map sends (`LayerRegistry::seat`), so the map itself
    // takes no emitter.
    Some(crate::chrome::register_named_layer(state, &name, |_| {
        map(&rows, here, &options, &keys, previous)
    }))
}

/// Remember the map's cursor on `pane_id` — in its workspace's slot, and as the row it stands in.
pub(super) fn record_expose_cursor(state: &mut crate::app_state::AppState, pane_id: PaneId) {
    let Some(ws) = crate::app::focus::find_pane_workspace(&state.session, pane_id)
        .and_then(|idx| state.session.workspace_id(idx))
    else {
        return;
    };
    state.expose_cursor_per_ws.insert(ws, pane_id);
    // …and which row that is, so a rebuild restores the cursor where it stands rather than at the
    // active workspace's remembered one. See `AppState::expose_cursor_ws`.
    state.expose_cursor_ws = Some(ws);
}
