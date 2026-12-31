//! Groups: item groups and marker groups.

use heca_view::WidgetId;

use super::*;

// ── Groups (ItemGroup / MarkerGroup) ──

/// An `ItemGroup` node realizes its header from `text` and its rows from its children, which fold
/// away under the header while the group is closed.
#[test]
fn item_group_node_realizes_its_header_and_rows() {
    use heca_core::layout::Size;
    use heca_grid_ui::LayoutEngine;

    let node = ViewNode::new(WidgetId::ItemGroup)
        .text("EXPLORER")
        .prop("open", PropValue::Bool(false))
        .child(
            ViewNode::new(WidgetId::Row)
                .prop("variant", PropValue::Text("list".into()))
                .child(ViewNode::new(WidgetId::Label).text("src")),
        )
        .child(
            ViewNode::new(WidgetId::Row)
                .prop("variant", PropValue::Text("list".into()))
                .child(ViewNode::new(WidgetId::Label).text("tests")),
        );

    let mut group = realize(
        &node,
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    // The group applies its expanded state during layout (`remeasure`), like the native widget.
    LayoutEngine::new().compute(group.as_mut(), Size::new(300.0, 200.0));
    // Collapsed: the rows leave layout (`display: none`), the header stays.
    assert_eq!(
        folded(group.as_ref(), "EXPLORER", false),
        Some(false),
        "the header stays"
    );
    for row in ["src", "tests"] {
        assert_eq!(
            folded(group.as_ref(), row, false),
            Some(true),
            "`open: false` folds {row}"
        );
    }
}

/// **`toggle`** — the third canonical event name, alongside `press` and `change`. A toggle is
/// only meaningful with its new state, so the intent carries `args["expanded"]`: an author binds
/// one action and learns which way it went.
#[test]
fn the_toggle_intent_carries_the_new_expanded_state() {
    use heca_core::layout::{Point, Size};
    use heca_grid_ui::{Event, LayoutEngine};
    use std::cell::RefCell;

    let fired: Rc<RefCell<Vec<Intent>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = fired.clone();
    let emit: IntentEmitter = Rc::new(move |i| sink.borrow_mut().push(i));

    let node = ViewNode::new(WidgetId::ItemGroup)
        .text("EXPLORER")
        .on("toggle", Intent::new("fold_group"))
        .child(
            ViewNode::new(WidgetId::Row)
                .prop("variant", PropValue::Text("list".into()))
                .child(ViewNode::new(WidgetId::Label).text("src")),
        );
    let mut group = realize(
        &node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    LayoutEngine::new().compute(group.as_mut(), Size::new(300.0, 200.0));

    // Click the header (it starts expanded) → it collapses.
    let header = group.base().children[0].base().bounds;
    let at = Point::new(header.loc.x + 5.0, header.loc.y + header.size.h / 2.0);
    heca_grid_ui::dispatch(
        group.as_mut(),
        &Event::pointer_pressed(at, heca_grid_ui::PointerButton::Left),
    );
    heca_grid_ui::dispatch(
        group.as_mut(),
        &Event::pointer_released(at, heca_grid_ui::PointerButton::Left),
    );

    let fired = fired.borrow();
    let [intent] = fired.as_slice() else {
        panic!("expected exactly one intent, got {fired:?}");
    };
    assert_eq!(intent.action, "fold_group");
    assert_eq!(
        intent.args.get("expanded"),
        Some(&PropValue::Bool(false)),
        "the toggle reports the state it moved to",
    );
}

/// A `MarkerGroup` is an indicator: bools + children, no events of its own (the rows inside carry
/// their own intents).
#[test]
fn marker_group_node_realizes_its_rows_and_flags() {
    let node = ViewNode::new(WidgetId::MarkerGroup)
        .prop("current", PropValue::Bool(true))
        .prop("nav_selected", PropValue::Bool(true))
        .child(
            ViewNode::new(WidgetId::Row)
                .prop("variant", PropValue::Text("list".into()))
                .child(ViewNode::new(WidgetId::Label).text("pane 1")),
        )
        .child(
            ViewNode::new(WidgetId::Row)
                .prop("variant", PropValue::Text("list".into()))
                .child(ViewNode::new(WidgetId::Label).text("pane 2")),
        );

    let markers = realize(
        &node,
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    // The group's own grip comes first (its gutter, a child the library hovers), then the rows.
    assert_eq!(
        markers.base().children.len(),
        3,
        "the grip and the two realized rows"
    );
    assert!(
        hints(markers.as_ref()).is_empty(),
        "an indicator is not a pick target"
    );
}

/// Whether the node showing `text` is under a part out of the layout — `None` when no node shows it.
fn folded(node: &dyn heca_grid_ui::Component, text: &str, above: bool) -> Option<bool> {
    let hidden = above || node.base().style.layout.hidden;
    if node.text_summary().as_deref() == Some(text) {
        return Some(hidden);
    }
    node.base()
        .children
        .iter()
        .find_map(|child| folded(child.as_ref(), text, hidden))
}

/// **A described button with an icon has one icon** — its `icon` property reaches the button more
/// than once while it is realized, and each must set the icon, never add another.
#[test]
fn a_described_button_has_one_icon() {
    use heca_view::build::{self, Parent as _};
    let node: ViewNode = build::ButtonGroup::new()
        .display_mode(heca_view::ViewDisplayMode::IconOnly)
        .child(
            build::Button::new()
                .text("Close")
                .icon(heca_view::ViewGlyph::Close),
        )
        .into();
    let built = realize(
        &node,
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .unwrap();
    // The button is the node that holds the "Close" label itself.
    fn button(c: &dyn heca_grid_ui::Component) -> Option<&dyn heca_grid_ui::Component> {
        let holds_label = c.base().children.iter().any(|ch| {
            ch.base().children.is_empty() && ch.text_summary().as_deref() == Some("Close")
        });
        if holds_label {
            return Some(c);
        }
        c.base().children.iter().find_map(|ch| button(ch.as_ref()))
    }
    let button = button(built.as_ref()).expect("the button is realized");
    let icons = button
        .base()
        .children
        .iter()
        .filter(|c| c.text_summary().is_none())
        .count();
    assert_eq!(icons, 1, "one icon, however often its property was applied");
}
