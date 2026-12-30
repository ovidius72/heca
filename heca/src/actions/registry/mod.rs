//! The registry — what runs when an action fires. Legacy actions use their `WmAction`
//! variant, native declarations and contributions use their name; both run through `execute*`,
//! which follows every handler with what every action is followed by.

use super::{ActionCatalog, ActionMeta};
use std::collections::HashMap;
pub(crate) mod server;

/// Handler signature for all window-manager actions.
///
/// The `WmAction` parameter carries the full variant (including any embedded
/// arguments), so the same handler can serve both unit and parameterized
/// variants that share a discriminant.
pub type ActionHandler =
    fn(&mut crate::app_state::AppState, &crate::input::WmAction) -> ActionResult;

/// **What running an action came to**: done, or not done and why — the words a user or a script is
/// shown. A handler that cannot do what it was asked returns the reason instead of only logging it,
/// so an RPC call answers with an error rather than "ok", and no handler has to know who asked.
pub type ActionResult = Result<(), String>;

/// Registry that maps action discriminants to handler functions.
///
/// Call `register()` during app initialization to wire up all actions,
/// then `execute()` at runtime to dispatch.
///
/// # Invariants
///
/// - Every `WmAction` variant must have a registered handler in
///   `build_registry()`. In debug builds, `execute()` panics if a handler
///   is missing. In release builds, missing handlers are silently skipped.
/// - Handlers are keyed by [`WmActionKind`](crate::input::WmActionKind), so all parameterized
///   variants of the same action share one handler (the handler destructures
///   the action to extract arguments).
#[derive(Clone)]
pub struct ActionRegistry {
    handlers: HashMap<crate::input::WmActionKind, ActionHandler>,
    /// Handlers for **name-keyed** actions registered at runtime by providers (and later WASM
    /// plugins) — the actions that have no [`WmAction`](crate::input::WmAction) variant because the
    /// enum is closed and a plugin cannot extend it. Their *metadata* lives in the one
    /// [`ActionCatalog`], next to the built-ins; only the handler lives here. One with no handler is declared but
    /// not runnable by the host — its owner is across the plugin boundary.
    dyn_handlers: HashMap<String, registration::Registration>,
    /// Which side each kind of built-in runs on — what `execute` routes by.
    sides: &'static super::sides::Sides,
}

/// The handler for a name-keyed action. Unlike [`ActionHandler`] (a bare `fn` pointer keyed by
/// discriminant), this is a closure — a provider closes over its own state — and it receives the
/// [`Intent`](crate::chrome::Intent), so its arguments arrive as serializable data rather than as
/// an enum variant's fields.
///
/// It takes `&mut AppState` deliberately: a provider never mutates app state from its
/// *build/observe* path, but an action handler **is** the sanctioned write path — dispatching an
/// action is exactly how a provider is supposed to change things.
pub type DynHandler = std::rc::Rc<dyn Fn(&mut crate::app_state::AppState, &crate::chrome::Intent)>;

pub(crate) type ServerDynHandler = std::rc::Rc<
    dyn Fn(crate::chrome::SharedChromeState, &crate::chrome::Intent) -> Vec<crate::chrome::Intent>,
>;

#[derive(Clone)]
enum DynamicHandler {
    Native(super::declared::Handler),
    Window(DynHandler),
    Provider,
    Server(ServerDynHandler),
    /// An extension service's action. Its handler is bound to the service and lives with it in the
    /// server's service host; a window forwards the call there.
    Service,
}

mod registration;
pub(crate) use registration::{
    ActionHandle, DuplicateAction, register_provider, register_window_actions, unregister_dynamic,
};
use registration::{Owner, register_handler};

/// Register a **name-keyed** action: its metadata joins the one [`ActionCatalog`] (so it gets an
/// icon, a label, introspection and a declared policy exactly like a built-in) and its handler —
/// when it has one — joins the [`ActionRegistry`].
///
/// This takes both halves because they live in different places for a borrow reason, not a design
/// one: an action handler is `fn(&mut AppState, …)` and gets **no** registry, so action *metadata*
/// must be reachable from `AppState` (the catalog), while the handler table must be borrowable
/// alongside `&mut AppState` (the registry). Metadata is still stored exactly once.
///
/// `handler: None` registers an action that is declared but that the host cannot run —
/// forwarding it to its owner across the plugin boundary is planned. Providers use
/// `register_provider` so separate placements can retire independently.
pub fn register_dynamic(
    registry: &mut ActionRegistry,
    catalog: &mut ActionCatalog,
    meta: ActionMeta,
    handler: Option<DynHandler>,
) -> Result<ActionHandle, DuplicateAction> {
    register_handler(
        registry,
        catalog,
        meta,
        handler.map(DynamicHandler::Window),
        Owner::Host,
        None,
    )
}

pub(crate) fn register_server_dynamic(
    registry: &mut ActionRegistry,
    catalog: &mut ActionCatalog,
    meta: ActionMeta,
    handler: ServerDynHandler,
) -> Result<ActionHandle, DuplicateAction> {
    register_handler(
        registry,
        catalog,
        meta,
        Some(DynamicHandler::Server(handler)),
        Owner::Extension,
        None,
    )
}

/// Register an extension service's action: its metadata joins the catalog, and a call is forwarded
/// to the service that runs it.
pub(crate) fn register_service_dynamic(
    registry: &mut ActionRegistry,
    catalog: &mut ActionCatalog,
    meta: ActionMeta,
    service: &str,
    index: usize,
) -> Result<ActionHandle, DuplicateAction> {
    register_handler(
        registry,
        catalog,
        meta,
        Some(DynamicHandler::Service),
        Owner::Service(service.into(), index),
        None,
    )
}

impl ActionRegistry {
    /// The handler registered under `id`, if the host can run it.
    fn named_handler(&self, id: &str) -> Option<&DynamicHandler> {
        self.dyn_handlers.get(id)?.handler.as_ref()
    }

    /// Create an empty registry.
    pub fn new() -> Self {
        Self {
            handlers: HashMap::new(),
            dyn_handlers: HashMap::new(),
            sides: super::sides::shared(),
        }
    }

    /// Run a name-keyed action at the placement `target` names. `None` when no handler is
    /// registered under its name: the action is declared but the host cannot run it.
    pub(crate) fn execute_dynamic(
        &self,
        target: &ActionHandle,
        state: &mut crate::app_state::AppState,
        call: super::catalog::PreparedCall<'_>,
    ) -> Option<ActionResult> {
        let intent = call.intent;
        let handler = self.named_handler(&intent.action)?;
        Some(run_then_follow_up(state, |state| {
            match handler {
                DynamicHandler::Native(handler) => {
                    let args = call.native.ok_or("missing checked arguments")?;
                    return handler(state, &args);
                }
                DynamicHandler::Window(handler) => handler(state, intent),
                DynamicHandler::Provider => {
                    let mount = target.mount().ok_or("missing dock")?;
                    let queued = crate::providers::route_to_owner(
                        &state.chrome_host,
                        &state.chrome_state,
                        mount,
                        intent,
                    )?;
                    crate::providers::emit_queued(state, queued);
                }
                DynamicHandler::Server(_) | DynamicHandler::Service => {
                    state.client.invoke(intent.clone())
                }
            }
            Ok(())
        }))
    }

    /// Whether `id` is an extension service's action, which only the server's service host runs.
    pub(crate) fn is_service(&self, id: &str) -> bool {
        matches!(self.named_handler(id), Some(DynamicHandler::Service))
    }

    /// Run a server-owned extension with plain store data, without constructing a window.
    pub(crate) fn execute_server_dynamic(
        &self,
        id: &str,
        store: crate::chrome::SharedChromeState,
        intent: &crate::chrome::Intent,
    ) -> Option<Vec<crate::chrome::Intent>> {
        match self.named_handler(id)? {
            DynamicHandler::Server(handler) => Some(handler(store, intent)),
            DynamicHandler::Native(_)
            | DynamicHandler::Window(_)
            | DynamicHandler::Service
            | DynamicHandler::Provider => None,
        }
    }

    /// Register the handler for every action of `kind` — all of a parameterized variant's values
    /// share one handler, which reads its arguments off the action it is given.
    pub fn register(&mut self, kind: crate::input::WmActionKind, handler: ActionHandler) {
        self.handlers.insert(kind, handler);
    }

    /// Execute the handler for `action`, if one is registered, and then what every action is
    /// followed by ([`after_action`](crate::app::mutations::after_action)) — so no handler has to
    /// remember to ask for a redraw or to refresh what lists the session.
    ///
    /// In debug builds, panics if no handler is registered (this is a bug —
    /// every `WmAction` variant must have a handler in `build_registry()`).
    /// In release builds, silently does nothing.
    pub fn execute(
        &self,
        action: &crate::input::WmAction,
        state: &mut crate::app_state::AppState,
    ) -> ActionResult {
        let disc = action.kind();
        // **Routed by the action's side**: a server action runs on the server when it has been
        // moved there; anything else runs here, as it always has.
        if self.sides.of(disc) == Some(super::Side::Server)
            && crate::server::ServerState::runs(disc)
        {
            let name = self.sides.name_of(disc).unwrap_or_default();
            run_then_follow_up(state, |state| {
                state.run_on_server(action, name);
                Ok(())
            })
        } else if let Some(handler) = self.handlers.get(&disc) {
            let outcome = run_then_follow_up(state, |state| handler(state, action));
            // **Said once, here**, whoever asked — a key, a click or a script — so no handler logs
            // its own failure; a caller that can answer (RPC) also gets it back.
            if let Err(reason) = &outcome {
                eprintln!("[heca] {}: {reason}", crate::actions::describe(action).0);
            }
            outcome
        } else {
            #[cfg(debug_assertions)]
            panic!("no handler registered for action: {:?}", action);
            #[cfg(not(debug_assertions))]
            Ok(())
        }
    }

    /// Whether a handler is registered for the given action.
    #[cfg(test)]
    pub fn has_handler(&self, action: &crate::input::WmAction) -> bool {
        let disc = action.kind();
        self.handlers.contains_key(&disc)
    }

    /// Whether a window handler is registered for this kind of action.
    #[cfg(test)]
    pub fn has_handler_for_kind(&self, kind: crate::input::WmActionKind) -> bool {
        self.handlers.contains_key(&kind)
    }

    /// Whether the host can run the name-keyed action `id` — `false` for one that is only
    /// declared.
    #[cfg(test)]
    pub fn has_dynamic_handler(&self, id: &str) -> bool {
        self.named_handler(id).is_some()
    }
}

/// Run one handler, then what every action is followed by
/// ([`after_action`](crate::app::mutations::after_action)) — the one place both back ends go
/// through, so no handler has to ask for a redraw or refresh what lists the session.
fn run_then_follow_up(
    state: &mut crate::app_state::AppState,
    handler: impl FnOnce(&mut crate::app_state::AppState) -> ActionResult,
) -> ActionResult {
    let before = state.session.shape();
    let outcome = handler(state);
    crate::app::mutations::after_action(state, &before);
    outcome
}

#[cfg(test)]
mod tests;
