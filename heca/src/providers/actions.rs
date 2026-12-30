//! The host side of a component's declared actions.
//!
//! The dock host registers each placement. The registry calls this bridge with
//! the accepted mount and applies the intents returned by [`ProviderCx`].
//!
//! That is the whole point of the shape: a component author writes a `kind()`, some `ActionMeta`s
//! and a short `perform`, and gets the palette entry, the icon and label, `describe-action`, RPC,
//! the `prefix+/` hint and the destructive-confirm gate without writing a line of host code.

use crate::app_state::AppState;
use crate::chrome::{ChromeHost, Intent, SharedChromeState};
use crate::keymap::KeymapRegistry;
use crate::providers::ProviderCx;
use std::collections::HashMap;

/// Bind every mounted component's **runtime-registered** keys into its layer.
///
/// This is the **plugin** path, and only the plugin path. A component shipped with heca writes its
/// keys in `keybindings.default.toml` under `[[keys.component]]`, where the user can see them next
/// to everything else and change them; a plugin has no file in that merge, so runtime registration
/// is its only way in. Anything in the config file wins over what is registered here.
///
/// Called at mount **and after a reload**: a reload throws the layers away and rebuilds them from a
/// file that knows nothing about a plugin that mounted afterwards, so without this second call
/// reloading would silently unbind every plugin key.
pub(crate) fn bind_provider_keybindings(
    state: &AppState,
    component_keymaps: &mut HashMap<String, KeymapRegistry>,
    index: &mut crate::keymap::BindingIndex,
) {
    for provider in state.chrome_host.mounted_providers() {
        let kind = provider.kind().to_string();
        for (action, keys) in provider.keybindings() {
            crate::app::registry::register_component_keybinding(
                component_keymaps,
                index,
                &kind,
                &keys,
                &action,
            );
        }
    }
}

/// Send what a component asked for out the door a click or a key uses — policy-routed and
/// confirm-gated. The one place a [`ProviderCx`]'s queue is applied, whether the call came through
/// a mounted component ([`route_to_owner`]) or a free action (an extension's `.action(..)`).
pub(crate) fn emit_queued(state: &AppState, queued: Vec<Intent>) {
    for queued_intent in queued {
        let _ = state
            .event_proxy
            .send_event(crate::app::events::AppEvent::ChromeIntent {
                source: crate::app::interaction::InteractionSource::Provider,
                intent: crate::app::interaction::InteractionIntent::View(queued_intent),
            });
    }
}

/// Run a mounted action. Apply its queued requests only after the provider borrow ends.
pub(crate) fn route_to_owner(
    host: &ChromeHost,
    store: &SharedChromeState,
    mount: &str,
    intent: &Intent,
) -> Result<Vec<Intent>, String> {
    let provider = host
        .provider(mount)
        .ok_or_else(|| format!("dock '{mount}' is no longer mounted"))?;
    if header_answers(store, mount, &intent.action) {
        return Ok(Vec::new());
    }
    let cursor_before = cursor_of(store, mount);
    let mut cx = ProviderCx::new(mount, store.clone());
    provider.perform(&intent.action, intent, &mut cx);
    // **Up from the first row is the header.** A dock that did not move its cursor on `cursor_up`
    // is at its top, so the cursor steps onto the header heca drew above it — every dock, with
    // nothing written by any of them.
    step_onto_header(store, mount, &intent.action, cursor_before);
    Ok(cx.drain())
}

/// A dock action's verb — the part after its kind (`workspaces.cursor_up` → `cursor_up`).
fn verb_of(action: &str) -> &str {
    action.rsplit('.').next().unwrap_or(action)
}

/// Where placement `mount`'s cursor is.
fn cursor_of(store: &crate::chrome::SharedChromeState, mount: &str) -> Option<String> {
    use heca_reactive::SignalGet as _;
    store.container_cursor(mount).get_untracked()
}

/// **Up from the first row is the header.** A dock that did not move its cursor on `cursor_up` is
/// at its top, so the cursor steps onto the header heca drew above it — every dock, with nothing
/// written by any of them. `before` is where the cursor was before the dock ran the verb.
pub(crate) fn step_onto_header(
    store: &crate::chrome::SharedChromeState,
    mount: &str,
    action: &str,
    before: Option<String>,
) {
    if verb_of(action) == "cursor_up" && cursor_of(store, mount) == before {
        store.set_header_return(mount, before);
        store.set_container_cursor(mount, Some(crate::chrome::dock_header_key(mount)));
    }
}

/// **The header answers while the cursor is on it** — or while the dock is folded, when it is all
/// there is: `h` folds the dock, `l` / `Enter` open it, `j` goes back to the row the cursor came
/// from, and every other verb of the dock does nothing. Answers whether it took the action.
pub(crate) fn header_answers(
    store: &crate::chrome::SharedChromeState,
    mount: &str,
    action: &str,
) -> bool {
    let header = crate::chrome::dock_header_key(mount);
    let folded = store.is_container_collapsed(mount);
    let on_header = cursor_of(store, mount).as_deref() == Some(header.as_str());
    if !on_header && !folded {
        return false;
    }
    if !on_header {
        // Folded: its rows are hidden, so the cursor belongs on the header.
        store.set_header_return(mount, cursor_of(store, mount));
        store.set_container_cursor(mount, Some(header.clone()));
    }
    match verb_of(action) {
        "collapse_row" => store.set_container_collapsed(mount, true),
        "activate_selected" => store.set_container_collapsed(mount, false),
        "cursor_down" if !folded => {
            let back = store.header_return(mount);
            store.set_container_cursor(mount, back);
        }
        // Nothing above the header, nothing below a folded dock — and no other verb of the dock:
        // they act on a row, and the cursor is on none of the dock's own (deleting "the row under
        // the cursor" must not reach whatever row the dock last had).
        _ => {}
    }
    true
}

/// **The argument that addresses a call at one seating.**
///
/// A widget built inside a mounted container knows which seating it is in, so the gesture it
/// declares says so and nothing has to be resolved back to an instance — the way a DOM handler acts
/// on the element it is bound to rather than on "whichever one of these has focus". A call that
/// genuinely names no element (a keybinding, a palette entry) omits it, and only then does
/// [`owning_mount`] answer.
///
/// **It is the host's address, never one of the action's arguments.** Dispatch removes it
/// before confirmation or execution and excludes it when judging the args against the
/// action's declaration — so a component never sees it and cannot be written to depend on it. It
/// answers the same question the RPC verb's `--dock <id>` does (`heca/src/rpc.rs`), which likewise
/// never reaches the action.
///
/// ⚠️ **The `@` is what keeps it out of the way, and it is not decoration.** This was spelled
/// `"dock"` for a few hours and collided with the real `dock` argument of the built-in `focus_dock`
/// action: the dispatch path stripped it as an address, `focus_dock` was left with no dock named,
/// and a hint that meant "focus THIS seat" opened the **dock picker** instead — a second set of
/// letters over every dock, and picking one toggled the focus away again. An action argument is a
/// plain identifier, so a leading `@` cannot be one.
pub(crate) const SEAT_ARG: &str = "@seat";

/// Pick among registered placements for keys, palette and unaddressed calls.
pub(crate) fn owning_mount(state: &AppState, action: &str) -> Option<String> {
    state
        .chrome_host
        .action_mount(
            action,
            None,
            crate::app::tree_focus::focused_dock(state).as_deref(),
            state.chrome_state.last_focused_container().as_deref(),
        )
        .map(str::to_owned)
}
