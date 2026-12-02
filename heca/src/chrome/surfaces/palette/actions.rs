//! Pure action rows, argument choices and focused-first ordering.

use super::*;

/// Build the palette's rows from the catalog — **pure**, so the ordering and labelling rules are
/// testable without a window.
///
/// `owners` maps an action name to the placement that would receive it; an action absent from the
/// map is the app's own. The order is: the focused component's actions first, then everything else
/// in the catalog's stable order. An action remains listed when its component is unfocused,
/// because choosing it focuses that component first.
pub(crate) fn entries(
    catalog: &crate::actions::ActionCatalog,
    owners: &std::collections::HashMap<String, OwnerInfo>,
    shortcuts: &ActionShortcuts,
) -> Vec<PaletteEntry> {
    let mut rows: Vec<(bool, PaletteEntry)> = catalog
        .palette_actions()
        .flat_map(|meta| {
            let offered = offers(meta);
            // An action the palette cannot run with a word alone is still listed: choosing it asks
            // for its arguments, one step each (`arguments.rs`).
            let rows = if offered.is_empty() {
                vec![Row::Ask]
            } else {
                offered.into_iter().map(Row::Run).collect()
            };
            rows.into_iter().map(move |row| (meta, row))
        })
        .map(|(meta, row)| {
            let owner = owners.get(&meta.name);
            let choice = match &row {
                Row::Run(choice) => choice.clone(),
                Row::Ask => None,
            };
            let base = match (&choice, &row) {
                (Some((_, value)), _) => format!("{} › {value}", meta.label),
                (None, Row::Ask) => format!("{}…", meta.label),
                (None, Row::Run(_)) => meta.label.clone(),
            };
            let label = match owner {
                Some(o) => format!("{} › {base}", o.title),
                None => base,
            };
            let mut action = Intent::new(&meta.name);
            if let Some((arg, value)) = &choice {
                action = action.arg(arg.clone(), PropValue::Text(value.clone()));
            }
            let intent = match (owner, &row) {
                (_, Row::Ask) => super::arguments::ask_again(&meta.name, &[]),
                (Some(o), _) => InteractionIntent::FocusContainerThenAction {
                    container: o.mount.clone(),
                    action,
                },
                (None, _) => InteractionIntent::View(action),
            };
            // A name alone, or the name and the one word chosen — unique, and the same tomorrow.
            let id = match &choice {
                Some((arg, value)) => format!("{} {arg}={value}", meta.name),
                None => meta.name.clone(),
            };
            (
                owner.is_some_and(|o| o.focused),
                PaletteEntry {
                    id: id.clone(),
                    rank_id: Some(id),
                    pane: None,
                    current: false,
                    preselect: false,
                    label,
                    description: meta.description.clone(),
                    description_path: false,
                    detail: None,
                    // Through the catalog, not off the meta: the catalog answers with the action's
                    // own glyph *or its category's*, so no row is ever blank and the palette makes
                    // no decision of its own about iconography.
                    icon: catalog.icon(&meta.name),
                    // Only the keys that work from the window, where the palette was opened: a mode's
                    // key (`prefix+r Ctrl+l`, resize mode's) is not one the user can press there.
                    shortcuts: shortcuts.chords_from_window(&meta.name).to_vec(),
                    actions: Vec::new(),
                    intent: Some(intent),
                },
            )
        })
        .collect();
    // Stable: within each group the catalog's own order survives.
    rows.sort_by_key(|(focused, _)| !*focused);
    rows.into_iter().map(|(_, entry)| entry).collect()
}

/// One palette row of an action: run it (bare, or with the one word chosen), or ask for its
/// arguments first.
enum Row {
    Run(Option<(String, String)>),
    Ask,
}

/// The focused component's actions lead while the query is empty.
///
/// The focused-first rule exists so that focusing a component puts *its* verbs at hand, and
/// with nothing typed that focus is the only context there is. Once something is typed the query is
/// better context and the widget drops the blocks entirely — an action whose name the user spelled
/// correctly must not sit below one they did not, merely because its component holds focus.
pub(super) fn group_of(
    entry: &PaletteEntry,
    owners: &std::collections::HashMap<String, OwnerInfo>,
) -> u16 {
    match owners.get(&entry.id) {
        Some(o) if o.focused => 0,
        _ => 1,
    }
}

/// The ways a palette can run this action — **one row each**. A palette offers a name and nothing
/// else, so what it can run is decided by what the action requires:
///
/// - **Nothing required** → one row, run bare (`None`).
/// - **Exactly one required argument, and it is a fixed word list** → one row per word, the word
///   supplied (`Some((arg, word))`) — `set_region_visible` is offered once per region. Aliases of
///   one word (`sidebar.left`, `left-sidebar`, `left`) would be the same command three times, so a
///   word is kept only when it builds an action no earlier word built; the parser is the judge, and
///   there is no second list of "canonical" spellings to keep in step.
/// - **Anything else** → nothing to run with a word alone (empty): [`entries`] lists it as one row
///   that asks for its arguments, a step each, before running it (`arguments.rs`).
///
/// This is arity, **not policy**: what the current domain permits is judged at dispatch, and what an
/// action takes is fixed at its declaration — so the rule reads the `args` every action is already
/// required to declare, and no hand-written list can drift from it.
pub(super) fn offers(meta: &crate::actions::ActionMeta) -> Vec<Option<(String, String)>> {
    let mut required = meta.args.iter().filter(|a| a.required);
    let (Some(only), None) = (required.next(), required.next()) else {
        return if meta.args.iter().any(|a| a.required) {
            Vec::new()
        } else {
            vec![None]
        };
    };
    if only.kind != crate::args::ArgKind::Enum {
        return Vec::new();
    }
    let mut built: Vec<crate::input::WmAction> = Vec::new();
    only.values
        .iter()
        .filter(|value| {
            let args = std::collections::HashMap::from([(only.name.clone(), (*value).clone())]);
            // A name-keyed (component or plugin) action has no `WmAction` to compare; its words are
            // its own and are all offered.
            match crate::input::resolve_action(&meta.name, &args) {
                Some(action) if built.contains(&action) => false,
                Some(action) => {
                    built.push(action);
                    true
                }
                None => true,
            }
        })
        .map(|value| Some((only.name.clone(), value.clone())))
        .collect()
}
