//! **Dispatching a described tree's intents** — a name-keyed intent is judged by the same rules as a built-in action.

use super::dispatch::dispatch_action;
use super::domain::domain_for;
use super::route::{policy_allows, route_interaction};
use super::types::{InteractionIntent, InteractionSource, RouteDecision};
use crate::actions::ActionRegistry;
use crate::app_state::AppState;
use crate::chrome::Intent as ViewIntent;
use crate::input::WmAction;

/// Resolve and dispatch a declarative [`ViewNode`](heca_view::ViewNode) intent.
///
/// A `view::Intent` carries an action *name* (the same identifier config keys and RPC use)
/// plus optional args.
///
/// **This is the one front door** — there is no parallel dispatch path. A name resolves down one of two back ends, and both are policy-routed:
///
/// 1. **Legacy** — [`resolve_action`](crate::input::resolve_action) maps it to a [`WmAction`],
///    which goes through [`dispatch_action`] exactly like a keypress. Policy comes from
///    [`action_policy`](super::policy::action_policy)'s exhaustive match.
/// 2. **Name-keyed** — a native declaration or a contributed action.
///    Policy comes from `ActionMeta.policy`. Both paths converge on [`policy_allows`], so a plugin
///    action is judged by identical rules.
///
/// An unknown name is not a crash: a binding or a menu item may legitimately name an action whose
/// provider is not mounted.
///
/// **Args are carried on both paths.** A name-keyed handler reads them off the `Intent` itself. A
/// built-in **parameterized** variant is constructed from them via
/// [`resolve_action`](crate::input::resolve_action) — so `{"action":"resize","args":{…}}` produces the
/// very same `WmAction` a config binding would. Unit built-ins ignore args, as they always did.
pub(crate) fn dispatch_view_intent(
    state: &mut AppState,
    registry: &ActionRegistry,
    source: InteractionSource,
    intent: &ViewIntent,
) -> IntentOutcome {
    let name = &intent.action;
    // A dock emitting an ordinary gesture supplies its origin, not an
    // explicit destination. Only focus-then-act bypasses local widget verbs.
    if !state.action_catalog.is_builtin(name) {
        if crate::chrome::fire_widget_action(state, name) {
            return IntentOutcome::Ran;
        }
        if source == InteractionSource::Rpc
            && let Some(mount) = crate::providers::owning_mount(state, name)
        {
            return super::dispatch::focus_container_then_action(
                state, registry, source, &mount, intent,
            );
        }
    }
    dispatch_at(state, registry, source, intent, None)
}

pub(super) fn dispatch_at(
    state: &mut AppState,
    registry: &ActionRegistry,
    source: InteractionSource,
    intent: &ViewIntent,
    destination: Option<&str>,
) -> IntentOutcome {
    // Judge the args against what the action DECLARES it takes, and say what is wrong. Without
    // this a misspelled required argument makes `build_action` return `None` (so the intent looks
    // like an unknown action), and a misspelled optional one is dropped in silence, leaving the
    // action to run with a default nobody asked for.
    let call = window_call(intent);
    let checked = match state.action_catalog.prepare_call(&call) {
        Ok(args) => args,
        Err(reason) => {
            eprintln!("[heca] action '{}': {reason}", intent.action);
            return IntentOutcome::Failed(reason);
        }
    };
    let args = intent_args_as_strings(&call);
    let problems = report_arg_problems(&state.action_catalog, &intent.action, &args);
    if !checked.is_native()
        && let Some(action) = builtin_of(&intent.action, &args)
    {
        return match dispatch_action(state, registry, source, &action) {
            Ok(()) => IntentOutcome::Ran,
            Err(reason) => IntentOutcome::Failed(reason),
        };
    }

    // A built-in the caller could not build is an **arity** failure, and saying so is the whole
    // point: without this it fell through to the name-keyed branch below, where the catalog does
    // hold its metadata, no dynamic handler exists, and the answer came back `NotRunnable` —
    // "component not mounted?" about one of the app's own compiled-in actions. `heca action
    // add_pane_to_column` said that; the palette listing it said nothing at all.
    if state.action_catalog.requires_variant(&intent.action) {
        #[cfg(debug_assertions)]
        eprintln!(
            "[heca] interaction: '{}' is a built-in whose arguments could not be built",
            intent.action
        );
        return refused_builtin(&problems);
    }

    let mount = match dynamic_destination(state, source, intent, destination) {
        Ok(mount) => mount,
        Err(IntentOutcome::Unknown) => {
            #[cfg(debug_assertions)]
            eprintln!("[heca] interaction: unknown action '{}'", intent.action);
            return IntentOutcome::Unknown;
        }
        Err(outcome) => return outcome,
    };
    let Some(target) = registry.target(&intent.action, mount.as_deref()) else {
        return IntentOutcome::NotRunnable;
    };
    if crate::handlers::maybe_confirm_dynamic(state, &call, target.mount()) {
        return IntentOutcome::Ran;
    }
    match registry.execute_dynamic(target, state, checked) {
        Some(Ok(())) => IntentOutcome::Ran,
        Some(Err(reason)) => IntentOutcome::Failed(reason),
        None => IntentOutcome::NotRunnable,
    }
}

/// Only a window understands a dock address. Keep the original for routing;
/// validate and deliver the same application arguments, including on confirmation.
fn window_call(intent: &ViewIntent) -> std::borrow::Cow<'_, ViewIntent> {
    let mut call = std::borrow::Cow::Borrowed(intent);
    if call.args.contains_key(crate::providers::SEAT_ARG) {
        call.to_mut().args.remove(crate::providers::SEAT_ARG);
    }
    call
}

/// Pickers and dispatch agree on the destination before a letter or a confirmation
/// is offered. A free action needs no mount; a bad address cannot fall back to focus.
fn dynamic_destination(
    state: &AppState,
    source: InteractionSource,
    intent: &ViewIntent,
    destination: Option<&str>,
) -> Result<Option<String>, IntentOutcome> {
    let name = &intent.action;
    let meta = state
        .action_catalog
        .find(name)
        .ok_or(IntentOutcome::Unknown)?;
    if !policy_allows(
        state.layout(),
        domain_for(state, source),
        source,
        meta.policy,
        None,
    ) {
        return Err(IntentOutcome::Blocked);
    }
    if meta.owner.is_none() {
        return Ok(None);
    }
    let address = match (destination, intent.args.get(crate::providers::SEAT_ARG)) {
        (Some(id), _) => Some(id),
        (None, Some(crate::chrome::PropValue::Text(id))) => Some(id.as_str()),
        (None, Some(_)) => return Err(IntentOutcome::NotRunnable),
        (None, None) => None,
    };
    match address {
        Some(id) => state
            .chrome_host
            .action_mount(name, Some(id), None, None)
            .map(str::to_owned),
        None => crate::providers::owning_mount(state, name),
    }
    .map(Some)
    .ok_or(IntentOutcome::NotRunnable)
}

/// **The `WmAction` a view-intent name means**, built from its args exactly as a `config.toml`
/// binding is.
///
/// Extracted so that *running* an intent and *judging* one resolve it the same way. Two copies of
/// this line would be two answers to "what does this name mean", and the one nobody exercises is
/// the one that drifts.
pub(super) fn builtin_of(
    name: &str,
    args: &std::collections::HashMap<String, String>,
) -> Option<WmAction> {
    crate::input::resolve_action(name, args)
}

/// **Would this intent be allowed to run right now?** — asked *before* a picker spends a letter on
/// it.
///
/// A picker that offers letters which do nothing is a broken picker. With a floating pane active,
/// `prefix+/` lettered every pane and every sidebar row naming one, and pressing a letter did
/// nothing at all, because `ActionPolicy` correctly refuses a `FocusPane` that does not target the
/// active float. This is that refusal, asked one moment earlier.
///
/// This checks catalog policy without invoking a visible widget's local verb:
///
/// 1. a **built-in** → judged by [`route_interaction`], the one gate every surface goes through;
/// 2. a **name-keyed** action → judged by its declared policy, the same [`policy_allows`] call the
///    dispatcher makes;
/// 3. anything else → **allowed**. A verb declared by a widget on screen has no policy of its own
///    (reachability is its gate — it cannot be found when its surface is not visible), and a name
///    nothing knows is not this function's to refuse. `true` here means *"nothing to ask"*, never
///    *"permitted"*: withholding letters from everything the policy cannot see would be a worse
///    picker than the one this fixes.
pub(crate) fn view_intent_allowed(
    state: &AppState,
    source: InteractionSource,
    intent: &ViewIntent,
) -> bool {
    let call = window_call(intent);
    let Ok(checked) = state.action_catalog.prepare_call(&call) else {
        return false;
    };
    if !checked.is_native()
        && let Some(action) = builtin_of(&intent.action, &intent_args_as_strings(&call))
    {
        return matches!(
            route_interaction(state, source, InteractionIntent::ActivateAction(action)),
            RouteDecision::Allow(_)
        );
    }
    !state.action_catalog.requires_variant(&intent.action)
        && matches!(
            dynamic_destination(state, source, intent, None),
            Ok(_) | Err(IntentOutcome::Unknown)
        )
}

/// What became of a dispatched intent — the answer a **scripted** caller needs.
///
/// A click can afford to fail silently; a script cannot be told "ok" when nothing happened. The
/// three failures are genuinely different: a name nothing knows, a name the domain refuses right
/// now, and an action whose owner is not mounted (or lives across the plugin boundary).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IntentOutcome {
    /// Dispatched — a built-in ran, or a name-keyed handler did.
    Ran,
    /// No such action, in the built-ins or the catalog.
    Unknown,
    /// Known, but its policy does not permit it in the current domain.
    Blocked,
    /// A **built-in whose required arguments were not supplied** — `close_pane_by_id` with no
    /// `pane_id`, `add_pane_to_column` with no column. Its own answer, because the caller's mistake
    /// is fixable and none of the other three say what is wrong: the name is real, the domain has
    /// no opinion, and the action is perfectly runnable with arguments.
    MissingArgs,
    /// Declared, but nothing here can run it: its component is not mounted, or it is a plugin's to
    /// run across a boundary that does not exist yet.
    NotRunnable,
    /// It ran and could not do what it was asked — a dock id nobody mounted, a region it may not
    /// go to — with the reason, which a script is answered with.
    Failed(String),
}

/// Report a dispatched intent's argument mistakes against the action's declared
/// [`args`](crate::actions::ActionMeta::args).
///
/// Built-in and name-keyed actions alike — they share one catalog, so they are judged by one rule,
/// the same way [`policy_allows`] judges them by one rule. An action the catalog does not know is
/// not this function's business: the caller already reports an unresolved name.
///
/// This reports and does not decide. A missing required argument stops the action anyway (nothing
/// can build it); an unknown or malformed one costs only itself and the rest of the call still
/// stands — the rule the declarative UI model already applies to a widget property. The problems
/// are returned so that a built-in whose arguments could not be built names the one at fault.
pub(super) fn report_arg_problems(
    catalog: &crate::actions::ActionCatalog,
    name: &str,
    args: &std::collections::HashMap<String, String>,
) -> Vec<crate::args::ArgProblem> {
    let Some(meta) = catalog.find(name) else {
        return Vec::new();
    };
    let problems = crate::args::check_args(&meta.args, args);
    for problem in &problems {
        eprintln!("[heca] action '{name}': {problem}");
    }
    problems
}

/// **The answer for a built-in whose arguments could not be built.** An unknown or malformed argument
/// is named — `command_palette action=… argumnts=…` says "did you mean 'arguments'?" — and only a
/// call with nothing else wrong is reported as missing arguments.
pub(super) fn refused_builtin(problems: &[crate::args::ArgProblem]) -> IntentOutcome {
    let named: Vec<String> = problems
        .iter()
        .filter(|problem| !matches!(problem, crate::args::ArgProblem::Missing { .. }))
        .map(ToString::to_string)
        .collect();
    if named.is_empty() {
        IntentOutcome::MissingArgs
    } else {
        IntentOutcome::Failed(named.join("; "))
    }
}

/// Flatten an [`Intent`](crate::chrome::Intent)'s typed args into the `name -> string` map
/// [`resolve_action`](crate::input::resolve_action) parses, so a declarative intent and a `config.toml`
/// binding construct a parameterized built-in through **one** code path.
pub(crate) fn intent_args_as_strings(
    intent: &ViewIntent,
) -> std::collections::HashMap<String, String> {
    use crate::chrome::PropValue;
    intent
        .args
        .iter()
        .map(|(k, v)| {
            let s = match v {
                PropValue::Bool(b) => b.to_string(),
                PropValue::Int(i) => i.to_string(),
                PropValue::Float(f) => f.to_string(),
                PropValue::Text(t) | PropValue::Color(t) | PropValue::Glyph(t) => t.clone(),
                PropValue::Map(fields) => {
                    serde_json::to_string(fields).expect("widget properties are serializable")
                }
                other => serde_json::to_string(other).expect("widget properties are serializable"),
            };
            (k.clone(), s)
        })
        .collect()
}
