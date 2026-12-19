//! Registered containers factories.

use super::*;
use heca_grid_ui::PresenceExt as _;
use heca_grid_ui::builders::Parent as _;

pub(super) fn v_stack(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    realize_flex(node, Flex::column(), cx)
}

pub(super) fn h_stack(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    realize_flex(node, Flex::row(), cx)
}

pub(super) fn row(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    let emit = cx.emit;
    Ok({
        let mut row = with_props(GridRow::new(), node, theme);
        if let Some(carrier) = press_intent(node) {
            let emit = emit.clone();
            row = row.on_click(move |_| emit(carrier.clone()));
        }
        attach_children(heca_grid_ui::WidgetModel::new(row), node, cx)?
    })
}

pub(super) fn card(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok({
        attach_children(
            heca_grid_ui::WidgetModel::new(Card::new(text_of(node))),
            node,
            cx,
        )?
    })
}

pub(super) fn surface(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let surface = with_props(Surface::new(), node, cx.theme);
    attach_children(heca_grid_ui::WidgetModel::new(surface), node, cx)
}

pub(super) fn panel(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok({
        let panel = with_props(Panel::new().title(text_of(node)), node, theme);
        attach_children(heca_grid_ui::WidgetModel::new(panel), node, cx)?
    })
}

pub(super) fn scroll(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok({
        // `axes` reaches the widget through its own builder, so a declarative region can be
        // horizontal or two-axis — it was vertical-only for as long as this arm named its
        // properties by hand.
        use heca_grid_ui::builders::Parent as _;
        let mut region = with_props(ScrollRegion::new(), node, theme);
        // A child slotted `pinned` stays over the content (`ScrollRegion::pinned`); the rest scroll.
        for (index, child) in node.children.iter().enumerate() {
            let realized = cx.child(node, index)?;
            region = match slot_of(child) {
                Some("pinned") => region.pinned(realized),
                None => region.child(realized),
                other => {
                    warn_unknown_slot(node, child, other, &["pinned"]);
                    region.child(realized)
                }
            };
        }
        heca_grid_ui::WidgetModel::new(region)
    })
}

pub(super) fn resizable(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok({
        let content: heca_grid_ui::WidgetModel = match node.children.len() {
            1 => cx.child(node, 0)?,
            _ => attach_children(heca_grid_ui::WidgetModel::new(Flex::column()), node, cx)?,
        };
        heca_grid_ui::WidgetModel::new(with_props(
            heca_grid_ui::Resizable::new(content),
            node,
            theme,
        ))
    })
}

pub(super) fn tree_layout(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok({
        let parent: heca_grid_ui::WidgetModel = if node.children.is_empty() {
            // No parent described: a place that takes no room.
            heca_grid_ui::WidgetModel::new(Flex::row().hidden(true))
        } else {
            cx.child(node, 0)?
        };
        let mut tree = heca_grid_ui::TreeLayout::new(parent);
        for index in 1..node.children.len() {
            tree = tree.branch(cx.child(node, index)?);
        }
        heca_grid_ui::WidgetModel::new(tree)
    })
}

pub(super) fn message_list(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok({
        let mut list = with_props(heca_grid_ui::MessageList::new(), node, theme);
        for index in 0..node.children.len() {
            list = list.child(cx.child(node, index)?);
        }
        heca_grid_ui::WidgetModel::new(list)
    })
}

pub(super) fn item_group(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    let emit = cx.emit;
    Ok({
        // `expanded` arrives through the surface; the widget already defaults to expanded.
        let mut group = with_props(ItemGroup::new(text_of(node)), node, theme);
        // A fold sends the bound action with the new state; it is delivered through the
        // surface's emitter like every other action the surface sends.
        if let Some(intent) = toggle_intent(node) {
            let emit = emit.clone();
            group = group
                .on_toggle(intent)
                .on_dispatch(move |intent| emit(intent));
        }
        attach_children(heca_grid_ui::WidgetModel::new(group), node, cx)?
    })
}

pub(super) fn marker_group(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok({
        let markers = with_props(MarkerGroup::new(), node, theme);
        // An indicator: no events of its own — the rows inside carry their own intents.
        attach_children(heca_grid_ui::WidgetModel::new(markers), node, cx)?
    })
}

pub(super) fn grid(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    realize_grid(node, cx)
}

pub(super) fn card_grid(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    realize_card_grid(node, cx)
}

pub(super) fn dock_frame(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    let emit = cx.emit;
    Ok({
        // Everything DockFrame exposes arrives through the surface, at the widget's own
        // defaults when unset.
        let mut dock = with_props(DockFrame::new(text_of(node)), node, theme);
        // A fold sends the bound action with the new state; it is delivered through the
        // surface's emitter like every other action the surface sends.
        if let Some(intent) = toggle_intent(node) {
            let emit = emit.clone();
            dock = dock
                .on_toggle(intent)
                .on_dispatch(move |intent| emit(intent));
        }
        // Slots, named as the native builders: `header` is a title row of the plugin's own
        // (the frame still folds), `header_actions` the slot at its right (a search field, a count),
        // everything else is body content — the body is the **default slot**, so an unslotted
        // child lands there.
        for (index, child) in node.children.iter().enumerate() {
            let realized = cx.child(node, index)?;
            match slot_of(child) {
                Some("header") => dock = dock.header(realized),
                Some("header_actions") => dock = dock.header_actions(realized),
                None => dock = dock.child(realized),
                other => {
                    warn_unknown_slot(node, child, other, &["header", "header_actions"]);
                    dock = dock.child(realized);
                }
            }
        }
        // NB: `.rail(..)` is host-only — it binds a host-owned `Signal<RegionMode>`, which
        // static serializable data cannot drive (same rule as `ScrollBar`).
        heca_grid_ui::WidgetModel::new(dock)
    })
}

/// **A described list** — its children are the items, built only when they come into view: each is
/// realized then, by the same registry, owner, theme and emitter as everything else here. A choice
/// sends `activate` and a selection that moved sends `move`, each with the item's position as
/// `index`.
pub(super) fn list(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    use heca_grid_ui::widgets::List;
    use heca_reactive::{SignalGet, create_effect, signal};

    let items: Vec<ViewNode> = node.children.clone();
    let positions = signal((0..items.len()).collect::<Vec<usize>>());
    let later = cx.later();
    let kind = node.kind.clone();
    let mut list = List::new(positions).render_item(move |&at, _| {
        later.build(&items[at]).unwrap_or_else(|error| {
            eprintln!("[heca] a {kind} item could not be built: {error}");
            heca_grid_ui::WidgetModel::new(Flex::row())
        })
    });
    // The row the plugin says is selected, kept by the list in a value of its own here.
    let selected = heca_reactive::signal(
        node.props
            .get("selected")
            .and_then(PropValue::as_float)
            .and_then(|at| (at >= 0.0).then_some(at as usize)),
    );
    list = list.selected(selected);
    let emit = cx.emit().clone();
    if let Some(intent) = node.events.get(ViewEvent::Activate.name()) {
        let (intent, emit) = (intent.clone(), emit.clone());
        list =
            list.on_choose(move |at| emit(intent.clone().arg("index", PropValue::Int(at as i64))));
    }
    if let Some(intent) = node.events.get(ViewEvent::Move.name()) {
        let intent = intent.clone();
        create_effect(move |before: Option<()>| {
            let now = selected.get();
            // The selection it starts with (the first run) is not a move.
            if before.is_some()
                && let Some(at) = now
            {
                emit(intent.clone().arg("index", PropValue::Int(at as i64)));
            }
        });
    }
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        list,
        node,
        cx.theme(),
    )))
}
