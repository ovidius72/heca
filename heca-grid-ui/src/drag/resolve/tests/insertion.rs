use super::*;

/// **Before and after follow the way the list runs.** In a row of tabs the left half of a tab
/// is before it and the right half after; in a column it is the top and bottom; in a list laid
/// out back to front it is the other way round. Nothing declares the direction: it is read
/// from where the neighbours are drawn.
#[test]
fn before_and_after_follow_the_way_the_list_runs() {
    let list = |positions: [(f64, f64); 2]| {
        let mut root = Flex::row();
        root.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(400.0, 400.0));
        for (i, (x, y)) in positions.into_iter().enumerate() {
            root.base_mut().children.push(at(
                Surface::new()
                    .key(format!("tab:{i}"))
                    .accepts_beside(["tab"]),
                x,
                y,
                100.0,
                100.0,
            ));
        }
        root
    };
    let side = |root: &Flex, x: f64, y: f64| {
        resolve_at_for(root, Point::new(x, y), Some("tab")).map(|h| (h.side, h.flow))
    };

    let row = list([(0.0, 0.0), (100.0, 0.0)]);
    assert_eq!(
        side(&row, 120.0, 90.0),
        Some((DropSide::Before, Flow::Right))
    );
    assert_eq!(
        side(&row, 180.0, 10.0),
        Some((DropSide::After, Flow::Right))
    );
    assert_eq!(
        side(&row, 20.0, 50.0),
        Some((DropSide::Before, Flow::Right)),
        "the first tab reads its next one"
    );

    let column = list([(0.0, 0.0), (0.0, 100.0)]);
    assert_eq!(
        side(&column, 90.0, 120.0),
        Some((DropSide::Before, Flow::Down))
    );
    assert_eq!(
        side(&column, 10.0, 180.0),
        Some((DropSide::After, Flow::Down))
    );

    let back_to_front = list([(100.0, 0.0), (0.0, 0.0)]);
    assert_eq!(
        side(&back_to_front, 20.0, 50.0),
        Some((DropSide::After, Flow::Left)),
        "the second item drawn to the left of the first: its left half is after it",
    );

    let alone = list([(0.0, 0.0), (0.0, 0.0)]);
    let mut alone = alone;
    alone.base_mut().children.truncate(1);
    assert_eq!(
        side(&alone, 50.0, 20.0),
        Some((DropSide::Before, Flow::Down)),
        "no neighbour: a column"
    );
}

/// **A row that is only sometimes dragged needs no branch.** The drag builders take an
/// `Option`: `None` leaves the widget as it was, `Some` is the same as the plain value.
#[test]
fn the_drag_builders_take_an_option() {
    let kind: Option<&str> = None;
    let plain = Surface::new()
        .key("room:a")
        .draggable_as(kind)
        .accepts_beside(kind.map(|k| [k]));
    assert!(!plain.base().draggable, "None: not draggable");
    assert!(!plain.is_drop_target(), "None: not a drop target");

    let kind = Some("room");
    let reorderable = Surface::new()
        .key("room:a")
        .draggable_as(kind)
        .accepts_beside(kind.map(|k| [k]));
    assert_eq!(reorderable.base().drag_kind.as_deref(), Some("room"));
    assert!(reorderable.is_drop_target());
    assert!(reorderable.accepts_drag(Some("room")));
    assert!(!reorderable.accepts_drag(Some("pane")));
}

/// **What a press picks up**: a frame dragged by its handle starts only from the handle; a
/// handle in a frame that is not draggable never reaches past it; a source picked up by its
/// key wins over the rows inside it while the key is held.
#[test]
fn a_press_picks_up_by_handle_and_by_key() {
    let frame = |draggable: bool| {
        let mut frame = Flex::column()
            .key("room:a")
            .drag_by_handle(true)
            .draggable_as(draggable.then_some("room"));
        frame
            .base_mut()
            .children
            .push(crate::WidgetModel::new(Surface::new().drag_handle()));
        frame
            .base_mut()
            .children
            .push(crate::WidgetModel::new(Surface::new()));
        frame
    };
    let mut seat = Flex::column()
        .key("dock")
        .draggable_as("dock")
        .draggable_when(|m| m.meta);
    seat.base_mut()
        .children
        .push(crate::WidgetModel::new(frame(true)));
    let at = |root: &Flex, press: &[usize]| source_on(root, press).map(|(_, id)| id);

    assert_eq!(
        at(&seat, &[0, 0]),
        Some("room:a".into()),
        "the grip picks up the room"
    );
    assert_eq!(
        at(&seat, &[0, 1]),
        None,
        "the room's body does not, and the dock waits for its key"
    );

    let mut seat_plain = Flex::column()
        .key("dock")
        .draggable_as("dock")
        .draggable_when(|m| m.meta);
    seat_plain
        .base_mut()
        .children
        .push(crate::WidgetModel::new(frame(false)));
    assert_eq!(
        at(&seat_plain, &[0, 0]),
        None,
        "a grip on a frame that is not draggable never picks up what holds it",
    );

    crate::event::remember_modifiers(crate::event::Modifiers {
        meta: true,
        ..Default::default()
    });
    let held = at(&seat, &[0, 0]);
    crate::event::remember_modifiers(crate::event::Modifiers::default());
    assert_eq!(
        held,
        Some("dock".into()),
        "the move key held: the dock, not the room"
    );
}

/// **A source with a handle and a key is picked up either way**: by its handle with no key, and
/// from anywhere in it while the key is held — a dock with a header and the move key.
#[test]
fn a_handle_and_a_key_each_pick_the_source_up() {
    let mut seat = Flex::column()
        .key("dock")
        .draggable_as("dock")
        .draggable_when(|m| m.meta)
        .drag_by_handle(true);
    seat.base_mut()
        .children
        .push(crate::WidgetModel::new(Surface::new().drag_handle()));
    seat.base_mut()
        .children
        .push(crate::WidgetModel::new(Surface::new()));
    let at = |press: &[usize]| source_on(&seat, press).map(|(_, id)| id);
    assert_eq!(at(&[0]), Some("dock".into()), "the handle, no key");
    assert_eq!(at(&[1]), None, "the body, no key");
    crate::event::remember_modifiers(crate::event::Modifiers {
        meta: true,
        ..Default::default()
    });
    let held = at(&[1]);
    crate::event::remember_modifiers(crate::event::Modifiers::default());
    assert_eq!(held, Some("dock".into()), "the body, key held");
}

/// **A target can refuse some sources**, by what is carried: the space between two docks takes
/// any dock but the two it sits between. A refused source is not offered the place at all.
#[test]
fn a_target_can_refuse_some_sources() {
    let mut gap = Surface::new()
        .key("gap")
        .accepts(["dock"])
        .accepts_when(|source| source != "above" && source != "below");
    gap.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(90.0, 20.0));
    let at = |source| {
        resolve_at_carrying(&gap, Point::new(45.0, 10.0), Some("dock"), Some(source)).map(|h| h.key)
    };
    assert_eq!(at("other"), Some("gap".into()));
    assert_eq!(at("above"), None, "a neighbour dropped here would not move");
    assert_eq!(at("below"), None);
}

/// **Onto or beside is said per kind.** A workspace row takes a pane onto itself (a real middle)
/// and another workspace only beside itself (two halves): the same point in its middle is
/// "onto" for one and "after" for the other.
#[test]
fn onto_or_beside_is_said_per_kind() {
    let mut row = Surface::new()
        .key("ws:1")
        .accepts(["pane"])
        .accepts_beside(["workspace"]);
    row.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(90.0, 90.0));
    let middle = Point::new(45.0, 50.0);
    assert_eq!(
        resolve_at_for(&row, middle, Some("pane")).map(|h| h.side),
        Some(DropSide::Onto)
    );
    assert_eq!(
        resolve_at_for(&row, middle, Some("workspace")).map(|h| h.side),
        Some(DropSide::After)
    );
    assert!(
        resolve_at_for(&row, middle, Some("column")).is_none(),
        "it takes neither"
    );
}

/// **The line turns with the list.** In a row it stands on the edge the drop lands on; in a
/// column it lies along it.
#[test]
fn the_insertion_line_turns_with_the_list() {
    let theme = crate::Theme::default();
    let bounds = Rectangle::new(Point::new(100.0, 0.0), Size::new(100.0, 40.0));
    let line = |side, flow| {
        let mut scene = crate::Scene::new();
        crate::PaintCx::new(&mut scene, &theme).drop_indicator(bounds, side, flow);
        scene
            .iter()
            .find_map(|c| match c {
                crate::DrawCommand::Rect(r) => Some(r.rect),
                _ => None,
            })
            .expect("a line is drawn")
    };
    let after_in_row = line(DropSide::After, Flow::Right);
    assert!(
        after_in_row.size.h > after_in_row.size.w,
        "standing up in a row"
    );
    assert!(
        after_in_row.loc.x > 190.0,
        "on the right edge: {after_in_row:?}"
    );
    let before_in_row = line(DropSide::Before, Flow::Right);
    assert!(
        before_in_row.loc.x < 101.0,
        "on the left edge: {before_in_row:?}"
    );
    let after_in_column = line(DropSide::After, Flow::Down);
    assert!(
        after_in_column.size.w > after_in_column.size.h,
        "lying down in a column"
    );
    assert!(
        after_in_column.loc.y > 35.0,
        "on the bottom edge: {after_in_column:?}"
    );
}
