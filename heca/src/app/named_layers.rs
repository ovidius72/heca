//! Register and refresh named surfaces in the window that owns them.

use crate::chrome::{ChromeIntentEmitter, LayerId, layer_emitter, surface_key_of};

/// Re-register a **host-owned** named layer, so what it shows is current.
///
/// The one place a layer name maps to the code that rebuilds it. A layer whose content is derived
/// from app state cannot be kept fresh by signals alone — those replace a prop, never a child — so
/// it is rebuilt, and `add_named` replacing under the same name is what makes that safe.
///
/// An unknown name is a no-op: a plugin's layer is rebuilt by the plugin, not from here.
pub(crate) fn rebuild_named_layer(state: &mut crate::app_state::AppState, name: &str) {
    if Some(name) == crate::app::expose::name().as_deref() {
        crate::app::expose::register(state);
    } else {
        // A layer another crate added is rebuilt from the closure it gave, which the app keeps.
        crate::entry::rebuild_added_layer(state, name);
    }
}

/// **Register (or re-register) the layer called `name`** — the one place a named layer is built,
/// put in the stack, and given back what it was doing.
///
/// `build` gets the sink the layer's own widgets report to: stamped with this layer's id, which is
/// how the router tells "the surface acted on itself" from "the user typed at the app behind it".
/// The id is the same on every rebuild — the sink names it — so a rebuild replaces the layer in place
/// and a widget in the new tree still names a layer that exists.
///
/// **A rebuild keeps its place in the stack and what it was doing** — up, arriving or on its way out
/// — and nothing replays: the registry hands the old tree's state to the new one. It is never shown
/// again here: showing a surface on its way out turns it back, and the exposé is rebuilt right after
/// it dismisses itself. The exposé and a layer another crate added take this same path.
pub(crate) fn register_named_layer(
    state: &mut crate::app_state::AppState,
    name: &str,
    build: impl FnOnce(&ChromeIntentEmitter) -> heca_grid_ui::WidgetModel,
) -> LayerId {
    let id = state.layers.slot_for_name(name);
    let emit = layer_emitter(&state.event_proxy, surface_key_of(Some(name), id));
    let root = build(&emit);
    let id = state.layers.add_named(
        id,
        name.to_string(),
        None,
        root,
        state.window_root.tree_mut(),
    );
    state.needs_redraw = true;
    id
}
