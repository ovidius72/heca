//! Host adapter for the exposé. The map receives a snapshot and emits intents.
use crate::chrome::surfaces::expose::{ExposeDeleteKeys, SURFACE, map, model, open_on};
use heca_core::layout::PaneId;

pub(crate) fn name() -> Option<String> {
    crate::chrome::layer_name(crate::chrome::HOST_OWNER, SURFACE)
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
    let name = name()?;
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
    Some(crate::app::named_layers::register_named_layer(
        state,
        &name,
        |_| map(&rows, here, &options, &keys, previous),
    ))
}

/// Remember the map's cursor on `pane_id` — in its workspace's slot, and as the row it stands in.
pub(crate) fn record_expose_cursor(state: &mut crate::app_state::AppState, pane_id: PaneId) {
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
