//! The widgets that take more than props: flex containers, buttons, options, card grids, grids and
//! toggles.

use heca_grid_ui::builders::EventExt;
mod card_grid;
pub(crate) use card_grid::realize_card_grid;
use heca_grid_ui::{Button, Choice, Component, Flex, Grid, LayoutExt, Track};
use heca_view::{PropValue, ViewEvent, ViewNode, WidgetId};

use crate::intents::press_intent;
use crate::props::{glyph_prop, size_prop, text_of, value_prop, value_string, variant_prop};
use crate::{IntentEmitter, RealizeCx, RealizeError, RealizeErrorKind};

/// Realize a container node onto a base [`Flex`] (row or column), applying layout props and
/// recursively realizing + attaching children.
pub(crate) fn realize_flex(
    node: &ViewNode,
    mut flex: Flex,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    // `gap`, `align` and every other layout property are applied generically by
    // `merge_layout_props` in `realize`, for every kind — not read per-arm here.
    for index in 0..node.children.len() {
        // `child()` takes an `impl Component` and boxes it; a `heca_grid_ui::WidgetModel` isn't
        // `Component`, so push the already-boxed child directly.
        flex.base_mut().fill_content(None, cx.child(node, index)?);
    }
    Ok(heca_grid_ui::WidgetModel::new(flex))
}

/// Realize a [`Button`], wiring its `"press"` intent to both a click handler and a hint
/// target (the same intent for either input path — a click emits it, the picker fires it).
///
/// **The button's content is its children** (the widget composes, it does not draw text), so a
/// node can carry an arbitrary subtree — `Button > Column > [Row > [Icon, Label], Label]` — and it
/// is realized and mounted like any other content.
///
/// Precedence, so the two spellings never fight: **children win.** A node *with* children is
/// realized as an empty button holding them; a **childless** node falls back to the scalar sugar
/// (`text` → a bold `Label`, plus an optional leading `icon`), which is the common case and what
/// every existing caller writes. The sugar produces exactly the children the explicit form
/// would — there is one content model underneath.
pub(crate) fn realize_button(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok(heca_grid_ui::WidgetModel::new(button_of(node, cx)?))
}

/// The same button, **typed** — what a container holding `Button`s needs.
///
/// [`ButtonGroup::child`](heca_grid_ui::widgets::ButtonGroup::child) takes a `Button`, not a boxed
/// component, because it reads the button's label, glyph and click out of it to build the overflow
/// menu — a box would have erased all three. Same reason [`realize_choice`] is typed.
///
/// Split out rather than written twice: a second button-building path is exactly the drift this
/// project forbids, and the group's buttons must be the buttons a description asked for, down to
/// the press intent and the composed-children precedence.
pub(crate) fn button_of(node: &ViewNode, cx: &mut RealizeCx<'_>) -> Result<Button, RealizeError> {
    let emit = cx.emit;
    let mut button = if node.children.is_empty() {
        // Sugar: the scalar props describe the content.
        let mut b = Button::from(text_of(node));
        if let Some(glyph) = glyph_prop(node) {
            b = b.icon(glyph);
        }
        b
    } else {
        // Composed: the children are the content.
        Button::new()
    };
    if let Some(variant) = variant_prop(node) {
        button = button.variant(variant);
    }
    if let Some(size) = size_prop(node) {
        button = button.size(size);
    }
    if let Some(carrier) = press_intent(node) {
        let emit = emit.clone();
        button = button.on_click(move |_| emit(carrier.clone()));
    }
    // Attach the composed content. (`heca_grid_ui::WidgetModel` isn't `Component`, so it can't go
    // through `Parent::child`; push it the way every other container here does.)
    for index in 0..node.children.len() {
        button.base_mut().fill_content(None, cx.child(node, index)?);
    }
    Ok(button)
}

/// Realize one [`Choice`] — an option: a **value** plus composed content.
///
/// Typed to `Choice` (not `heca_grid_ui::WidgetModel`) because that is what `Select::option` /
/// `Tabs::tab` take: those containers keep the option's state signals to drive selection in place,
/// which a boxed component would have erased.
///
/// Precedence mirrors [`Button`](realize_button): **children win**; a *childless* node falls back
/// to the `text` sugar (→ one `Label` child, exactly the child the explicit form would build). The
/// `value` prop is what the option *means*, independently of what it shows; with no `value`, the
/// text stands in for it, so `Choice { text: "HIGH" }` behaves like the native `Choice::labeled`.
pub(crate) fn realize_choice(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<Choice, RealizeError> {
    let value = value_prop(node)
        .map(|v| value_string(&v))
        .unwrap_or_else(|| text_of(node));
    let mut choice = if node.children.is_empty() {
        // Sugar: the scalar prop describes the content.
        Choice::labeled(value, text_of(node))
    } else {
        Choice::new(value)
    };
    for index in 0..node.children.len() {
        choice.base_mut().fill_content(None, cx.child(node, index)?);
    }
    Ok(choice)
}

/// Realize the `Choice` children of a `Select`/`Tabs`, in order.
///
/// A child of another kind is an [`InvalidChild`](RealizeErrorKind::InvalidChild) error naming
/// it: the registry reports it and leaves it out, and the valid options stay, in order.
pub(crate) fn realize_options(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<Vec<Choice>, RealizeError> {
    let mut options = Vec::new();
    for (index, child) in node.children.iter().enumerate() {
        if child.kind != WidgetId::Choice {
            return Err(RealizeError::new(RealizeErrorKind::InvalidChild {
                widget: node.kind.clone(),
                index,
                detail: "options must be Choice nodes".into(),
            }));
        }
        options.push(cx.typed_child(node, index, realize_choice)?);
    }
    Ok(options)
}

/// **An option picker's value as the plugin wrote it** — what a `Select`/`Tabs` node's chosen value
/// (the text the widget holds) is worth to the author: the chosen `Choice`'s `value` prop in its own
/// type (`"high"`, or a number), its text when it has none. A value naming no option is the first
/// option's, as the widget shows the first — a form submits what the user sees. The one mapping
/// both the `change` intent and a form field read, so the two never disagree.
pub(crate) fn option_value(node: &ViewNode) -> impl Fn(&str) -> PropValue + Clone + 'static {
    let values: std::rc::Rc<[PropValue]> = node
        .children
        .iter()
        .filter(|child| child.kind == WidgetId::Choice)
        .map(|child| value_prop(child).unwrap_or_else(|| PropValue::Text(text_of(child))))
        .collect();
    move |chosen: &str| {
        values
            .iter()
            .find(|value| value_string(value) == chosen)
            .or_else(|| values.first())
            .cloned()
            .unwrap_or_else(|| PropValue::Text(chosen.to_owned()))
    }
}

/// The change handler for an option picker (`Select`/`Tabs`) — **this is where the chosen value
/// reaches the author**: the bound intent is dispatched with `args["value"]` set to the chosen
/// option's [`option_value`].
pub(crate) fn option_change(
    node: &ViewNode,
    emit: &IntentEmitter,
) -> Option<impl Fn(String) + 'static> {
    let intent = node.intent(ViewEvent::Change)?.clone();
    let worth = option_value(node);
    let emit = emit.clone();
    Some(move |picked: String| {
        let mut intent = intent.clone();
        intent.args.insert("value".into(), worth(&picked));
        emit(intent);
    })
}

/// Realize a [`Grid`] — the one kind whose configuration is genuinely **list-shaped**: its track
/// templates.
///
/// Tracks are **CSS-like strings** (`"1fr"`, `"22px"`, `"auto"`), because CSS grid already has this
/// vocabulary and plugin authors know it — no new schema is invented. Areas are one string per grid
/// row, exactly as `grid-template-areas` writes them.
///
/// **Placement is a prop on the child**, not a structure in the parent: a child carries `area` (a
/// name from the template) *or* `col`/`row` (+ optional `col_span`/`row_span`); a child with
/// neither gets taffy's auto-placement. This keeps `ViewNode`'s shape flat — no second child
/// vector, no placement table to keep in sync with the children.
pub(crate) fn realize_grid(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let mut grid = Grid::new();
    if let Some(columns) = track_list(node, "columns") {
        grid = grid.template_column(columns);
    }
    if let Some(rows) = track_list(node, "rows") {
        grid = grid.template_row(rows);
    }
    // Areas must be defined before a child can be placed into one by name.
    if let Some(areas) = string_list(node, "areas") {
        grid = grid.template_area(areas);
    }
    // How the items sit inside their cells — `align` vertically, `justify_items` horizontally —
    // arrives through the generic layout merge in `realize`, like every other layout property.
    // Both default to `Stretch`, which pins an explicitly-sized item to the top-left of its cell,
    // so a row of mixed-height content needs `align: center` to share a centre line.
    // **A described child places itself, exactly as a native one does.** `area`, `column`/`row`
    // and the spans are properties of the CHILD — CSS's `grid-area` and `grid-column`/`grid-row` —
    // so the grid only holds them. A name is resolved during layout, against whichever template
    // ends up holding the child.
    for (index, child) in node.children.iter().enumerate() {
        let realized = placed(cx.child(node, index)?, child);
        grid.base_mut().fill_content(None, realized);
    }
    Ok(heca_grid_ui::WidgetModel::new(grid))
}

/// **Where a described child sits in its grid**, said through the native placement builders — one
/// door, so a described child and a native one cannot be placed differently.
///
/// The words and spellings are the native ones: `area` names a template area, `column` / `row` take
/// a CSS line (`"2"`, `"1 / -1"`, `"1 / span 2"`) or a number, and `column_span` / `row_span` a
/// count, `"span 2"` or `"all"`. The older `col` / `col_span` spellings are still read, so no
/// description already sent breaks.
fn placed(mut child: heca_grid_ui::WidgetModel, node: &ViewNode) -> heca_grid_ui::WidgetModel {
    use heca_grid_ui::builders::PlaceExt;
    use heca_grid_ui::style::{GridLine, Span};
    let line = |key: &str| match node.props.get(key)? {
        PropValue::Text(s) => Some(GridLine::from(s.as_str())),
        PropValue::Int(n) => Some(GridLine::from(i32::try_from(*n).ok()?)),
        _ => None,
    };
    let span = |key: &str| match node.props.get(key)? {
        PropValue::Text(s) => Some(Span::from(s.as_str())),
        PropValue::Int(n) => Some(Span::from(i32::try_from(*n).ok()?)),
        _ => None,
    };
    if let Some(area) = node.props.get("area").and_then(PropValue::as_text) {
        child = child.area(area);
    }
    // Lines before spans: a line carries a span of its own, and a span said separately refines it.
    if let Some(at) = line("column").or_else(|| line("col")) {
        child = child.column(at);
    }
    if let Some(at) = line("row") {
        child = child.row(at);
    }
    if let Some(n) = span("column_span").or_else(|| span("col_span")) {
        child = child.column_span(n);
    }
    if let Some(n) = span("row_span") {
        child = child.row_span(n);
    }
    child
}

/// A [`PropValue::List`] of track strings, parsed to [`Track`]s (`"columns"` / `"rows"`).
pub(crate) fn track_list(node: &ViewNode, key: &str) -> Option<Vec<Track>> {
    let PropValue::List(items) = node.props.get(key)? else {
        return None;
    };
    Some(items.iter().map(parse_track).collect())
}

/// A [`PropValue::List`] of strings (`"areas"`). Non-text items are skipped.
pub(crate) fn string_list(node: &ViewNode, key: &str) -> Option<Vec<String>> {
    let PropValue::List(items) = node.props.get(key)? else {
        return None;
    };
    Some(
        items
            .iter()
            .filter_map(PropValue::as_text)
            .map(str::to_string)
            .collect(),
    )
}

/// Read one grid track from a described value — **through [`Track`]'s own parser**, never a second
/// copy of it.
///
/// A string goes to [`Track::from_str`](std::str::FromStr::from_str) and a bare number is pixels.
/// This function used to hold the whole vocabulary itself, which meant native Rust could not reach
/// any of it: a plugin wrote `"1fr"` while a `Grid` in the app had to write `Track::Fr(1.0)` by
/// hand, one variant per track. The parser lives on the type now, so both sides read the same word
/// the same way.
///
/// **Anything unrecognised degrades to [`Track::Auto`]** — never a panic, never an error. The model
/// is untrusted input (a plugin, an RPC caller), so a typo costs that author a differently-sized
/// track, not a broken host.
pub(crate) fn parse_track(value: &PropValue) -> Track {
    match value {
        PropValue::Text(s) => Track::from(s.as_str()),
        PropValue::Int(i) => Track::Px(*i as f32),
        PropValue::Float(f) => Track::from(*f as f32),
        _ => Track::Auto,
    }
}

/// The node's `"toggle"` intent — what a fold sends; the widget adds `expanded`, the new state.
pub(crate) fn toggle_intent(node: &ViewNode) -> Option<heca_view::Intent> {
    node.intent(ViewEvent::Toggle).cloned()
}
