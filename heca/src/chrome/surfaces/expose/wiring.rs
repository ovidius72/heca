//! **The map's acts, as the app's intents** — [`callbacks`] turns the four acts a card can ask for
//! into the intents and actions that already exist; [`open_on`] decides where the cursor opens, from
//! plain data. Gathering `AppState` is the surface controller's, in `mod.rs` ([`register`](super::register)).

use heca_core::layout::PaneId;

use super::{DispatchAction, ExposeCallbacks, ExposeDeleteKeys};

/// **Wire the map's seams to the host**, once — the four acts every component in it can ask for.
///
/// Separate from [`map`](super::map) because a component test needs exactly these and nothing else: they are
/// the only things in the surface that reach the app, so a test that supplies them can build any
/// part of the map on its own.
pub(super) fn callbacks(keys: ExposeDeleteKeys) -> ExposeCallbacks {
    use crate::chrome::{Intent, PropValue};
    use heca_grid_ui::intent::send;
    // Each act names its action and `send`s it: the map is a layer, and the layer registry's seat
    // listens for it, so every action goes out as the map's own gesture with nothing handed in.
    //
    // **Deleting is the card's own key handler, dispatching the actions that already exist.** No
    // new `WidgetIntent`, no new `ActionPolicy` arm, no host-side key match: a handler on the
    // widget, exactly as a click is. The action carries the confirm with it —
    // `close`, `delete_column` and `delete_workspace` all declare a `ConfirmSpec`
    // (`actions::builtin_confirm_specs`), so the central destructive gate raises the same prompt
    // the sidebar and a header button raise, and this surface neither asks for it nor can skip it.
    let delete: DispatchAction = std::rc::Rc::new(|action: &str, args: &[(&str, i64)]| {
        send(Intent::new(action).args(args.iter().map(|(k, v)| (*k, PropValue::Int(*v)))));
    });
    // Moving the map's highlight is its own action — what an arrow key on the map does — so
    // handing the cursor on before a delete goes through the one door that already exists.
    let cursor_to: std::rc::Rc<dyn Fn(PaneId)> = std::rc::Rc::new(|pane_id: PaneId| {
        send(Intent::new(CURSOR_ACTION).arg("pane_id", PropValue::Int(pane_id.0 as i64)));
    });
    let choose: std::rc::Rc<dyn Fn(PaneId)> = std::rc::Rc::new(|pane_id: PaneId| {
        // **Choosing a card is activate-and-leave**, the same three-part act the sidebar
        // performs when you pick a pane from it:
        //
        //   focus the pane → hand the keyboard back → put the surface away.
        //
        // The middle step is the one that is invisible until it is missing. `focus_pane`
        // changes which pane is *active* and deliberately nothing else — it does not release
        // container focus, because whether the keyboard should follow is a property of what
        // the user asked for, not of a pane being focused (a hint focuses without leaving).
        // Without it the map focused the right pane and the keyboard stayed where it was, so
        // choosing a card looked like it had done nothing at all.
        send(Intent::new("focus_pane").arg("pane_id", PropValue::Int(pane_id.0 as i64)));
        send(Intent::new("unfocus_dock"));
        send(Intent::new("close_overlay"));
    });
    // **An empty workspace is chosen the same way**: go to it, hand the keyboard back, put the map
    // away. `focus_workspace_<n>` counts from one, as its key does.
    let choose_workspace: std::rc::Rc<dyn Fn(usize)> = std::rc::Rc::new(|ws_idx: usize| {
        send(Intent::new(format!("focus_workspace_{}", ws_idx + 1)));
        send(Intent::new("unfocus_dock"));
        send(Intent::new("close_overlay"));
    });
    // Dismissal goes through the **action**, not a bespoke hide: `close_overlay` is in the registry,
    // so it is bindable, rebindable in config, listed in the palette and reachable over RPC.
    let dismiss: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(|| send(Intent::new("close_overlay")));
    ExposeCallbacks {
        choose,
        choose_workspace,
        delete,
        cursor_to,
        dismiss,
        keys,
    }
}

/// **Where the map's cursor goes when the layer is built.** Two different questions, and reading
/// them as one is what this function exists to stop:
///
/// - **Opening the map** — the cursor goes to the pane the session is focused on. The map is a
///   picture of where you are, so it opens where you are. Preferring the remembered highlight
///   instead would open the map where you last browsed while the session is on another pane, so
///   its cursor and its `active` styling would sit on different cards.
/// - **Rebuilding it while it is up** — the cursor stays exactly where it is. The layer is rebuilt
///   from scratch whenever the session changes underneath it, and a rebuild that moved the
///   highlight would fight the user: reading the *active workspace's* slot here is what made
///   deleting a pane in one row jump the map to another.
///
/// Pure, and takes the `Layout` rather than the `AppState` around it, so both answers are testable
/// without a window — this resolution has now been got wrong three times.
pub(super) fn open_on(
    layout: heca_core::layout::Layout<'_>,
    already_up: bool,
    cursor_ws: Option<heca_core::layout::WorkspaceId>,
    cursor_per_ws: &std::collections::HashMap<heca_core::layout::WorkspaceId, PaneId>,
) -> Option<PaneId> {
    if already_up {
        // The row the cursor is in, which is not necessarily the active workspace's.
        let row =
            cursor_ws.or_else(|| layout.session().workspace_id(layout.active_workspace_idx()));
        let remembered = row
            .and_then(|row| cursor_per_ws.get(&row).copied())
            // A pane that has since been deleted is no answer at all — fall through to the
            // session's, which is exactly what the cursor was handed on to before it went.
            .filter(|id| crate::app::focus::find_pane_workspace(layout.session(), *id).is_some());
        if remembered.is_some() {
            return remembered;
        }
    }
    // `active_pane` answers for both domains — the focused float when one is active, the tiled
    // pane otherwise — which is the same rule the model marks a card `active` by.
    layout
        .active_workspace()
        .and_then(|ws| ws.active_pane())
        .map(|p| p.id)
}

/// The action that moves the map's cursor onto a pane — what an arrow key on the map and handing
/// the cursor on before a delete both do.
pub(crate) const CURSOR_ACTION: &str = "expose_cursor_to";

/// **Register `expose_cursor_to`**, so the map's cursor is moved by name: from a card's own widget
/// (`ev.dispatch`), a script, a plugin. It was an internal message only the map could send.
pub(crate) fn register_cursor_action(
    registry: &mut crate::actions::ActionRegistry,
    catalog: &mut crate::actions::ActionCatalog,
) -> Result<crate::actions::ActionHandle, crate::actions::DuplicateAction> {
    use crate::args::{ArgKind, ArgSpec};
    crate::actions::register_dynamic(
        registry,
        catalog,
        crate::actions::ActionMeta {
            name: CURSOR_ACTION.into(),
            label: "Exposé: Move Cursor to Pane".into(),
            description: "Move the exposé map's cursor onto a pane.".into(),
            category: crate::actions::ActionCategory::Chrome,
            owner: None,
            icon: None,
            // The map covers the panes whenever this is used, so refusing it while an overlay is up
            // would refuse it always — the same reason its message was always allowed.
            policy: crate::app::interaction::ActionPolicy::Global,
            args: vec![ArgSpec {
                name: "pane_id".into(),
                kind: ArgKind::Int,
                required: true,
                description: "The pane the cursor moves to.".into(),
                values: Vec::new(),
            }],
            show_in_palette: false,
            confirm: None,
        },
        Some(std::rc::Rc::new(|state, intent| {
            // Declared `Int`, so it arrives as one from every door (`ActionMeta::typed_args`).
            let pane = match intent.args.get("pane_id") {
                Some(heca_view::PropValue::Int(id)) => u64::try_from(*id).ok(),
                _ => None,
            };
            if let Some(pane) = pane {
                super::record_expose_cursor(state, PaneId(pane));
            }
        })),
    )
}
