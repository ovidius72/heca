use super::*;

#[test]
fn resolve_at_finds_a_drop_target_and_side() {
    // A single drop-target surface at (0,0)-(100,90).
    let mut root = Flex::column();
    root.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 90.0));
    root.base_mut().children.push(at(
        Surface::new().key("pane:5").drop_target(),
        0.0,
        0.0,
        100.0,
        90.0,
    ));

    // Top third → Before, middle → Onto, bottom third → After.
    assert_eq!(
        resolve_at(&root, Point::new(50.0, 10.0)).map(|h| h.side),
        Some(DropSide::Before)
    );
    assert_eq!(
        resolve_at(&root, Point::new(50.0, 45.0)).map(|h| h.side),
        Some(DropSide::Onto)
    );
    assert_eq!(
        resolve_at(&root, Point::new(50.0, 80.0)).map(|h| h.side),
        Some(DropSide::After)
    );
    assert_eq!(
        resolve_at(&root, Point::new(50.0, 45.0)).map(|h| h.key),
        Some("pane:5".to_string())
    );
}

#[test]
fn resolve_at_returns_the_deepest_target() {
    // Outer target contains an inner target; a hit inside the inner returns it.
    let mut inner = Surface::new().key("pane:2").drop_target();
    inner.base_mut().bounds = Rectangle::new(Point::new(10.0, 10.0), Size::new(30.0, 30.0));
    let mut outer = Surface::new().key("col:1").drop_target();
    outer.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0));
    outer
        .base_mut()
        .children
        .push(crate::WidgetModel::new(inner));

    assert_eq!(
        resolve_at(&outer, Point::new(20.0, 20.0)).map(|h| h.key),
        Some("pane:2".to_string())
    );
    // Outside the inner but inside the outer → the outer.
    assert_eq!(
        resolve_at(&outer, Point::new(80.0, 80.0)).map(|h| h.key),
        Some("col:1".to_string())
    );
}

#[test]
fn resolve_at_filtered_falls_through_rejected_nested_target_to_accepted_ancestor() {
    // Outer accepted target (1) contains an inner rejected target (2) — like a
    // column MarkerGroup containing pane cards. A hit inside the inner must skip it
    // and resolve to the outer, so dragging a column targets the column, not a pane.
    let mut inner = Surface::new().key("pane:2").drop_target();
    inner.base_mut().bounds = Rectangle::new(Point::new(10.0, 10.0), Size::new(30.0, 30.0));
    let mut outer = Surface::new().key("col:1").drop_target();
    outer.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0));
    outer
        .base_mut()
        .children
        .push(crate::WidgetModel::new(inner));

    let accept = |key: &str| key != "pane:2";
    assert_eq!(
        resolve_at_filtered(&outer, Point::new(20.0, 20.0), &accept).map(|h| h.key),
        Some("col:1".to_string()),
        "a hit inside the rejected inner target resolves to the accepted outer one",
    );
    // Unfiltered still returns the deepest (inner).
    assert_eq!(
        resolve_at(&outer, Point::new(20.0, 20.0)).map(|h| h.key),
        Some("pane:2".to_string()),
    );
}

/// **Nothing hovers under a drag.** A row lit as the pointer crossed it reads as "you may drop
/// here", while the drop is decided by the rules and lands elsewhere.
#[test]
fn a_drag_in_flight_clears_hover() {
    use crate::component::dispatch;
    use crate::event::{Event, PointerButton};

    let mut root = Flex::column();
    root.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 80.0));
    let mut a = Surface::new().key("row:a").draggable();
    a.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 40.0));
    let mut b = Surface::new().key("row:b").drop_target();
    b.base_mut().bounds = Rectangle::new(Point::new(0.0, 40.0), Size::new(100.0, 40.0));
    root.base_mut().children.push(crate::WidgetModel::new(a));
    root.base_mut().children.push(crate::WidgetModel::new(b));

    let at = |y: f64| Point::new(50.0, y);
    dispatch(&mut root, &Event::pointer_moved(at(60.0)));
    assert!(
        root.base().children[1].base().pointer.is_hovered(),
        "with no drag, the row under the pointer hovers",
    );

    dispatch(
        &mut root,
        &Event::pointer_pressed(at(20.0), PointerButton::Left),
    );
    dispatch(&mut root, &Event::pointer_moved(at(60.0)));
    assert!(
        !root.base().children[1].base().pointer.is_hovered(),
        "while a drag is in flight nothing under the pointer may light up",
    );
}

/// **What is being carried is not somewhere to put it**, and neither is anything inside it.
///
/// Dropping a column on itself or on one of its own panes can only mean nothing happens, and a
/// target that will do nothing must not light up as though it will. Skipping the subtree lets
/// the walk reach what encloses it — the workspace — which is a real place to drop it.
#[test]
fn the_thing_being_dragged_is_not_a_target_for_itself() {
    use crate::component::dispatch;
    use crate::event::{Event, PointerButton};

    let mut ws = Surface::new().key("ws:0").accepts(["column"]);
    ws.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0));
    let mut col = Surface::new()
        .key("col:1")
        .draggable_as("column")
        .accepts_beside(["column"]);
    col.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 60.0));
    ws.base_mut().children.push(crate::WidgetModel::new(col));

    // Not dragging: the column is the nearest target under the point.
    assert_eq!(
        resolve_at_for(&ws, Point::new(50.0, 30.0), Some("column")).map(|h| h.key),
        Some("col:1".to_string()),
    );

    // Picked up and moved: it is no longer a place to put itself, so the walk reaches the
    // workspace that holds it.
    dispatch(
        &mut ws,
        &Event::pointer_pressed(Point::new(50.0, 30.0), PointerButton::Left),
    );
    dispatch(&mut ws, &Event::pointer_moved(Point::new(50.0, 50.0)));
    assert_eq!(
        resolve_at_for(&ws, Point::new(50.0, 30.0), Some("column")).map(|h| h.key),
        Some("ws:0".to_string()),
    );
}

/// **A reorder has no middle.** A target that takes something *beside* it reads as two halves,
/// so the answer flips at the midpoint and is never a silent third choice.
#[test]
fn a_sibling_target_is_two_halves_and_a_container_is_three_bands() {
    let mut sibling = Surface::new().key("col:1").accepts_beside(["column"]);
    sibling.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(90.0, 90.0));
    for (y, want) in [
        (20.0, DropSide::Before),
        (44.0, DropSide::Before),
        (46.0, DropSide::After),
        (70.0, DropSide::After),
    ] {
        assert_eq!(
            resolve_at_for(&sibling, Point::new(45.0, y), Some("column")).map(|h| h.side),
            Some(want),
            "a sibling at y={y} flips at the midpoint",
        );
    }

    let mut container = Surface::new().key("pane:1").accepts(["pane"]);
    container.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(90.0, 90.0));
    assert_eq!(
        resolve_at_for(&container, Point::new(45.0, 45.0), Some("pane")).map(|h| h.side),
        Some(DropSide::Onto),
        "a container keeps a real middle — a pane dropped onto a pane means something",
    );
}

/// **A target that will not take it is never offered** — so a line is never drawn over
/// something a release would then ignore.
///
/// A column could be dropped above a pane, the insertion line
/// appeared, and releasing did nothing. The drawing and the rule lived in different places —
/// the widget drew, and the app refused afterwards. A target says what it takes, and the walk
/// keeps going outward past one that does not.
#[test]
fn a_target_that_refuses_the_kind_is_skipped_for_the_one_that_takes_it() {
    let mut outer = Surface::new().key("col:1").accepts(["column"]);
    outer.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0));
    let mut inner = Surface::new().key("pane:2").accepts(["pane"]);
    inner.base_mut().bounds = Rectangle::new(Point::new(10.0, 10.0), Size::new(30.0, 30.0));
    outer
        .base_mut()
        .children
        .push(crate::WidgetModel::new(inner));

    // Dragging a column over the pane card lands on the column that contains it.
    assert_eq!(
        resolve_at_for(&outer, Point::new(20.0, 20.0), Some("column")).map(|h| h.key),
        Some("col:1".to_string()),
    );
    // Dragging a pane over the same point lands on the pane card itself.
    assert_eq!(
        resolve_at_for(&outer, Point::new(20.0, 20.0), Some("pane")).map(|h| h.key),
        Some("pane:2".to_string()),
    );
    // A drag that says nothing about itself is taken by the nearest target, as before.
    assert_eq!(
        resolve_at_for(&outer, Point::new(20.0, 20.0), None).map(|h| h.key),
        Some("pane:2".to_string()),
    );
}

/// **A drop nobody took reaches the host, with both names already resolved** — the same shape
/// as an unclaimed right-click, so a row that can be dropped on writes no handler and a
/// plugin's row writes none either.
#[test]
fn an_unclaimed_drop_is_handed_to_the_host() {
    use crate::component::dispatch;
    use crate::event::{Event, PointerButton};
    use crate::widgets::Label;
    use std::cell::RefCell;
    use std::rc::Rc;

    let seen: Rc<RefCell<Vec<crate::drag::Dropped>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    crate::drag::install_drop_sink(move |d| sink.borrow_mut().push(d));

    let mut root = Flex::column();
    root.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 80.0));
    let mut a = Surface::new().key("row:a").draggable();
    a.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 40.0));
    a.base_mut()
        .children
        .push(crate::WidgetModel::new(Label::new("A")));
    let mut b = Surface::new().key("row:b").drop_target();
    b.base_mut().bounds = Rectangle::new(Point::new(0.0, 40.0), Size::new(100.0, 40.0));
    root.base_mut().children.push(crate::WidgetModel::new(a));
    root.base_mut().children.push(crate::WidgetModel::new(b));

    let at = |x: f64, y: f64| Point::new(x, y);
    dispatch(
        &mut root,
        &Event::pointer_pressed(at(50.0, 20.0), PointerButton::Left),
    );
    dispatch(&mut root, &Event::pointer_moved(at(50.0, 60.0)));
    dispatch(
        &mut root,
        &Event::pointer_released(at(50.0, 60.0), PointerButton::Left),
    );

    let got = seen.borrow();
    assert_eq!(got.len(), 1, "exactly one drop reached the host");
    assert_eq!(got[0].source, "row:a");
    assert_eq!(got[0].target, "row:b");
}

/// **`.draggable()` on its own is enough** — a widget that never named itself is still
/// draggable, because its identity is derived from its content the way the picker's remembered
/// letters are.
///
/// Requiring a name here would put an internal rule in front of an author before they could
/// drag anything, and would make `.draggable()` silently do nothing on every widget that had no
/// reason to be named.
#[test]
fn an_unnamed_widget_is_still_draggable() {
    use crate::widgets::Label;

    let mut root = Flex::column();
    root.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 40.0));
    let mut row = Surface::new().draggable();
    row.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 40.0));
    row.base_mut()
        .children
        .push(crate::WidgetModel::new(Label::new("Containers")));
    root.base_mut().children.push(crate::WidgetModel::new(row));

    assert!(
        source_at(&root, Point::new(50.0, 20.0)).is_some(),
        "an unnamed draggable widget must still be picked up",
    );
}

#[test]
fn resolve_at_misses_outside_all_targets() {
    let mut root = Surface::new().key("col:1").drop_target();
    root.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0));
    assert!(resolve_at(&root, Point::new(50.0, 50.0)).is_none());
}

#[test]
fn source_at_finds_the_topmost_drag_source() {
    // Two overlapping sources; the later child (top z-order) wins.
    let mut root = Flex::column();
    root.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0));
    root.base_mut().children.push(at(
        Surface::new().key("row:1").draggable(),
        0.0,
        0.0,
        100.0,
        100.0,
    ));
    root.base_mut().children.push(at(
        Surface::new().key("row:2").draggable(),
        0.0,
        0.0,
        100.0,
        100.0,
    ));
    assert_eq!(
        source_at(&root, Point::new(50.0, 50.0)),
        Some("row:2".to_string())
    );
}

#[test]
fn source_at_ignores_drop_only_widgets() {
    let mut root = Surface::new().key("row:9").drop_target();
    root.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0));
    assert!(source_at(&root, Point::new(50.0, 50.0)).is_none());
}
