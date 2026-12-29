use crate::{RealizeCx, RealizeError, style::with_props};
use heca_grid_ui::widgets::{CardGrid, GridCell};
use heca_grid_ui::{Flex, Row as GridRow};
use heca_view::{PropValue, ViewEvent, ViewNode};

/// **A grid of cards with a cursor**,
/// described.
///
/// Each child is one card, and its own `key` is what activation hands back — the same key the
/// caller reads in `on_activate`, so a plugin's grid answers in its own vocabulary.
///
/// ⚠️ **The realizer makes the connection a description cannot.** Natively a caller gives each card
/// a cursor signal of its own and hands the same signal to the grid
/// (`GridCell::new(key, nav)` beside `Row::new().nav_selected(nav)`), which a description has no
/// way to express: it cannot name another node's signal. This side *builds both halves*, so it
/// makes each card's signal itself and wires the cell. That is the whole reason a `CardGrid` can be
/// described while a `ScrollBar` cannot — there, the signal genuinely comes from outside.
///
/// Every card is wrapped in a `Row`, which is what holds the cursor state and the hover a grid
/// moves its cursor with. A card that is already a `Row` keeps its own behaviour: the wrapper is
/// transparent to layout and passes focus and drag straight through, the same trade the exposé's
/// own cards make.
pub(crate) fn realize_card_grid(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    let emit = cx.emit;
    use heca_grid_ui::builders::Parent as _;

    let mut columns: Vec<Vec<GridCell>> = Vec::new();
    let mut layout = Flex::row();
    let mut derived = std::collections::HashMap::<String, usize>::new();
    for (index, child) in node.children.iter().enumerate() {
        let body = cx.child(node, index)?;
        // **A card never has to be named** — `key` is optional everywhere in this library, so it is
        // optional here. Gating on it is the mistake `.draggable()` made: silently dead on every
        // widget nobody had reason to name, and an internal rule an author had to learn before
        // anything worked.
        //
        // The fallback is not a rule this file invents. `Component::text_summary` IS the library's
        // accessible-name algorithm — the same one [`nav::identity_of`] reads at its second level —
        // so an unnamed `Icon` + `Label("nginx")` card is `nginx` with nothing wired, and the name
        // a plugin gets back is the name the card reads by on screen. Reading the node's own
        // `"text"` prop instead names a bare `Label` and leaves every real card anonymous: a card
        // is a subtree, and its text is nested inside it.
        //
        // Repeats carry the index `identity_of` uses, spelled the same way (`nginx`, `nginx[1]`),
        // so two identically-worded cards stay two cards rather than collapsing into one.
        let key = match child.declared_key() {
            Some(k) => k.to_owned(),
            None => {
                let name = body.text_summary().unwrap_or_default();
                let count = derived.entry(name.clone()).or_default();
                let n = *count;
                *count += 1;
                if n == 0 { name } else { format!("{name}[{n}]") }
            }
        };
        // The card's cursor: the grid writes it, the card shows it.
        let nav = heca_reactive::signal(false);
        let card = GridRow::new().nav_selected(nav).child(body);
        // **One column per card, because the layout draws them side by side.** `CardGrid::row`
        // takes columns and states the contract itself: the cards must be in the same left-to-right
        // order the layout draws them. Putting them all in ONE column instead left arrow-right
        // doing nothing while arrow-down walked a visual row — the cursor and the picture
        // disagreeing, which is the one thing that doc warns about and which nothing fails on.
        columns.push(vec![GridCell::new(key, nav).hovered(card.hovered())]);
        layout = layout.child(card);
    }
    let mut grid = with_props(CardGrid::new().row(columns, layout), node, theme);
    // Behaviour is an Intent, as everywhere: the chosen card's key travels as an argument, so one
    // described action serves every card rather than a binding per card.
    if let Some(intent) = node.events.get(ViewEvent::Activate.name()) {
        let (intent, emit) = (intent.clone(), emit.clone());
        grid = grid.on_activate(move |key| {
            emit(intent.clone().arg("key", PropValue::Text(key.to_string())))
        });
    }
    if let Some(intent) = node.events.get(ViewEvent::Move.name()) {
        let (intent, emit) = (intent.clone(), emit.clone());
        grid = grid
            .on_move(move |key| emit(intent.clone().arg("key", PropValue::Text(key.to_string()))));
    }
    if let Some(intent) = node.events.get(ViewEvent::Dismiss.name()) {
        let (intent, emit) = (intent.clone(), emit.clone());
        grid = grid.on_dismiss(move || emit(intent.clone()));
    }
    Ok(heca_grid_ui::WidgetModel::new(grid))
}
