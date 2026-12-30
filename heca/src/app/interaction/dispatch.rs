//! **Dispatch** — the chokepoint every user-initiated action goes through: overlay control, the focus-then-act composite, and `dispatch_action`.

use super::route::route_interaction;
use super::types::{InteractionIntent, InteractionSource, RouteDecision};
use super::view_intent::{IntentOutcome, dispatch_view_intent};
use crate::actions::ActionRegistry;
use crate::app::overlays;
use crate::app_state::AppState;
use crate::chrome::{Intent as ViewIntent, LayerRegistry, OverlayId};
use crate::input::WmAction;
use crate::keymap::ActionRef;

/// A button answers its own surface. Only a bare key or RPC command targets the front modal.
fn target_overlay(
    layers: &LayerRegistry,
    window: &heca_grid_ui::Flex,
    source: InteractionSource,
    named: Option<OverlayId>,
) -> Option<OverlayId> {
    named.or_else(|| {
        let target = match source {
            // A queued gesture can outlive its surface. It cannot answer another one.
            InteractionSource::Surface(key) => layers.layer_of_surface(key),
            _ => layers.top_modal_id(window),
        };
        target.map(OverlayId)
    })
}

/// Resolve an overlay-control action ([`WmAction::is_overlay_control`]) — the only place they run.
pub(super) fn resolve_overlay_control(
    state: &mut AppState,
    registry: &ActionRegistry,
    source: InteractionSource,
    action: &WmAction,
) {
    let (named, answer) = match action {
        WmAction::SubmitOverlay { overlay, action } => (*overlay, Some(action.clone())),
        WmAction::CloseOverlay { overlay } => (*overlay, None),
        _ => return,
    };
    let Some(overlay) = target_overlay(&state.layers, state.window_root.tree(), source, named)
    else {
        return;
    };
    overlays::resolve(state, registry, overlay, answer);
}

/// **A palette that has closed itself no longer covers anything.** Running a palette row closes the
/// palette in the same step, but its layer is popped by an event queued *after* the row's own
/// intent — so that intent would be judged against a palette still covering the panes, and refused.
/// The palette's own next step was (`command_palette` asking for an action's next argument), and so
/// was any row of a custom palette that acts on what is under it. Settled here, before anything is
/// routed, for every palette: heca's own and an extension's alike. Overlay control is resolved
/// before this, so a row answered through `SubmitOverlay` still reaches its completion.
fn settle_closed_palette(state: &mut AppState, registry: &ActionRegistry) {
    let Some(up) = state.open_palette.as_ref() else {
        return;
    };
    if heca_reactive::SignalGet::get_untracked(&up.open) {
        return;
    }
    overlays::resolve(state, registry, up.id, None);
}

pub(crate) fn dispatch_intent(
    state: &mut AppState,
    registry: &ActionRegistry,
    source: InteractionSource,
    intent: InteractionIntent,
) -> crate::actions::ActionResult {
    // **Every named action reads its arguments as it declared them**, whatever door the call came
    // through — a config binding and the palette carry text, code carries numbers. Once, here,
    // where every window dispatch passes, so no door can forget it.
    let intent = typed(&state.action_catalog, intent);
    // Overlay control: `SubmitOverlay`/`CloseOverlay` are resolved here — not via the
    // `ActionRegistry` — because resolving an overlay runs its completion, which needs the
    // registry to dispatch a follow-up action (a handler gets no registry). Intercepted before
    // routing, like the container composite below. Always allowed (overlay control
    // has no focus-domain policy; the follow-up action it dispatches is routed on its own).
    if let InteractionIntent::ActivateAction(action) = &intent
        && action.is_overlay_control()
    {
        resolve_overlay_control(state, registry, source, action);
        return Ok(());
    }
    settle_closed_palette(state, registry);

    // **Focus a container, then act on it.** Its outcome is dropped here — a click and a menu
    // pick have nowhere to report one — while RPC calls the same function for the answer.
    if let InteractionIntent::FocusContainerThenAction { container, action } = &intent {
        let (container, action) = (container.clone(), action.clone());
        focus_container_then_action(state, registry, source, &container, &action);
        return Ok(());
    }

    // Kept for the debug line below: routing consumes the intent, and a refusal that cannot name
    // what was refused is not actionable.
    #[cfg(debug_assertions)]
    let refused = intent.clone();
    let decision = route_interaction(state, source, intent);

    match decision {
        RouteDecision::Allow(InteractionIntent::ActivateAction(act)) => {
            // Central destructive-action gate: close-pane / delete-column / delete-workspace go
            // through the confirm chokepoint FIRST, so the confirm guard lives on the action and
            // every surface (keyboard, pane-header close button, context menu / dropdown, RPC)
            // confirms identically — never per call site. Returns true when it handled (confirmed
            // or ran) the action; the confirm dialog runs the raw action directly, never re-entering
            // this gate.
            if !crate::handlers::maybe_confirm_destructive(state, &act) {
                return registry.execute(&act, state);
            }
        }
        // Both composites are expanded before routing, so neither reaches here in practice;
        // handled defensively as focus-then-act rather than silently dropped.
        RouteDecision::Allow(InteractionIntent::FocusContainerThenAction { container, action }) => {
            focus_container_then_action(state, registry, source, &container, &action);
        }
        RouteDecision::Allow(InteractionIntent::FocusPane { pane_id }) => {
            return registry.execute(&WmAction::FocusPane { pane_id }, state);
        }
        RouteDecision::Allow(InteractionIntent::StartSidebarDrag { .. }) => {
            #[cfg(debug_assertions)]
            eprintln!(
                "[heca] interaction: StartSidebarDrag intent allowed but not dispatched (drag initiated in mouse layer)"
            );
        }
        RouteDecision::Allow(InteractionIntent::View(vi)) => {
            dispatch_view_intent(state, registry, source, &vi);
        }
        RouteDecision::Block => {
            // **Say WHAT was refused, not only who asked.** The source alone cannot be acted on: a
            // single click can send more than one intent, so identical lines may be different
            // refusals — and one of them being correct says nothing about the others.
            #[cfg(debug_assertions)]
            eprintln!("[heca] interaction: blocked {refused:?} from {source:?}");
        }
    }
    Ok(())
}

/// Focus `container`, then dispatch `action` at it — the one implementation behind
/// [`InteractionIntent::FocusContainerThenAction`], shared by the palette and RPC.
///
/// **The focus half is skipped when that container already holds the keyboard**, and this is not an
/// optimization: `focus_dock` aimed at the focused dock is deliberately a *toggle* (it is the way
/// back out), so focusing unconditionally would release the keyboard and leave the
/// action to be refused by the very policy this exists to satisfy.
///
/// Returns what became of the **action** — the focus half is a means, not the answer a caller asked
/// for. A container that is not mounted is [`IntentOutcome::NotRunnable`]: nothing is focused and
/// nothing runs, rather than the action falling through to whatever else declares that name.
pub(crate) fn focus_container_then_action(
    state: &mut AppState,
    registry: &ActionRegistry,
    source: InteractionSource,
    container: &str,
    action: &ViewIntent,
) -> IntentOutcome {
    if state.chrome_host.provider(container).is_none() {
        #[cfg(debug_assertions)]
        eprintln!("[heca] interaction: no container mounted as '{container}'");
        return IntentOutcome::NotRunnable;
    }
    if !state.action_catalog.accepts_dock(&action.action) {
        return IntentOutcome::NotRunnable;
    }
    if !state.action_catalog.is_builtin(&action.action)
        && registry.target(&action.action, Some(container)).is_none()
    {
        return IntentOutcome::NotRunnable;
    }
    if crate::app::tree_focus::focused_dock(state).as_deref() != Some(container) {
        let _ = dispatch_action(
            state,
            registry,
            source,
            &WmAction::FocusDock {
                dock: Some(container.to_string()),
            },
        );
    }
    super::view_intent::dispatch_at(state, registry, source, action, Some(container))
}

/// The single public entry point for user-initiated WM actions.
///
/// Routes the action through the interaction policy layer. If allowed,
/// executes via the registry. If blocked, silently discards.
///
/// Handler-to-handler calls should use `registry.execute()` directly —
/// they bypass the router because they're inside an already-allowed
/// interaction.
pub(crate) fn dispatch_action(
    state: &mut AppState,
    registry: &ActionRegistry,
    source: InteractionSource,
    action: &WmAction,
) -> crate::actions::ActionResult {
    dispatch_intent(
        state,
        registry,
        source,
        InteractionIntent::ActivateAction(action.clone()),
    )
}

/// Dispatch whatever a key was bound to — the press-time half of [`ActionRef`].
///
/// A `Builtin` was already resolved at config load and dispatches exactly as it always has. A
/// `Dynamic` names an action that may only have been registered *after* config was read (a provider,
/// a plugin); it is resolved **now**, through the same one door as every other named intent, so it
/// is policy-routed identically. Still unknown at press ⇒ a debug warning inside
/// `dispatch_view_intent`, never a crash.
pub(crate) fn dispatch_action_ref(
    state: &mut AppState,
    registry: &ActionRegistry,
    source: InteractionSource,
    action: &ActionRef,
) -> crate::actions::ActionResult {
    match action {
        ActionRef::Builtin(a) => dispatch_action(state, registry, source, a),
        ActionRef::Dynamic(intent) => dispatch_intent(
            state,
            registry,
            source,
            InteractionIntent::View(intent.clone()),
        ),
    }
}

/// `intent` with its named action's arguments turned into the types the action declared
/// ([`ActionMeta::typed_args`](crate::actions::ActionMeta::typed_args)). Only the two kinds that
/// carry a named action change; an action the catalog does not know is left as it is.
pub(super) fn typed(
    catalog: &crate::actions::ActionCatalog,
    intent: InteractionIntent,
) -> InteractionIntent {
    let typed_view = |mut action: crate::chrome::Intent| {
        if let Some(meta) = catalog.find(&action.action) {
            action.args = meta.typed_args(std::mem::take(&mut action.args));
        }
        action
    };
    match intent {
        InteractionIntent::View(action) => InteractionIntent::View(typed_view(action)),
        InteractionIntent::FocusContainerThenAction { container, action } => {
            InteractionIntent::FocusContainerThenAction {
                container,
                action: typed_view(action),
            }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome::{LayerKind, new_window_root};
    use heca_grid_ui::{Flex, WidgetModel};

    #[test]
    fn a_late_button_cannot_answer_the_next_modal() {
        let mut layers = LayerRegistry::default();
        let mut window = new_window_root();
        let mut open = |layers: &mut LayerRegistry| {
            let mut root = WidgetModel::new(Flex::row());
            root.base_mut().captures_keyboard = Some(true);
            layers.add(None, LayerKind::Persistent, root, &mut window)
        };
        let first = open(&mut layers);
        let source = InteractionSource::Surface(layers.surface_key(first));
        let next = open(&mut layers);
        let front = Some(OverlayId(next));
        assert_eq!(
            target_overlay(&layers, &window, source, None),
            Some(OverlayId(first))
        );
        assert_eq!(target_overlay(&layers, &window, source, front), front);
        layers.remove(&mut window, first);
        for bare in [InteractionSource::Keyboard, InteractionSource::Rpc] {
            assert_eq!(target_overlay(&layers, &window, bare, None), front);
        }
        assert_eq!(target_overlay(&layers, &window, source, None), None);
    }
}
