//! What the pointer says to the terminal: the wheel, the buttons, the moves.

use super::*;

/// The wheel over a terminal is the terminal's own: it says where in the grid it turned, and
/// nothing beneath it is offered the turn.
#[test]
fn the_wheel_says_which_cell_it_turned_over() {
    let (seams, said) = recording();
    let t = Terminal::unbound();
    t.bind(seams);
    t.show(&scrolled(0));
    let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(t.clone()), 300.0, 200.0);
    let _ = painted(root.as_ref()); // the terminal counts its cells from where it was painted
    let at = heca_grid_ui::Point::new(45.0, 61.0);
    let ev = Event::wheel(at, 0.0, 3.0);
    assert_eq!(heca_grid_ui::dispatch(root.as_mut(), &ev), Handled::Yes);
    // A trackpad's pixels ride along, so the owner can scroll by its own unit.
    let mut pad = heca_grid_ui::RawPointer::new(heca_grid_ui::RawPointerKind::Wheel, at);
    pad.delta_y = 0.7;
    pad.delta_pixels = Some((0.0, 14.0));
    assert_eq!(
        heca_grid_ui::dispatch(root.as_mut(), &Event::Raw(pad)),
        Handled::Yes
    );
    let said = pointer_input(&said);
    let [
        TerminalInput::Wheel { x, y, cell, .. },
        TerminalInput::Wheel { pixels, .. },
    ] = said.as_slice()
    else {
        panic!("two wheel messages, got {said:?}");
    };
    assert_eq!(*pixels, Some((0.0, 14.0)));
    assert_eq!((*x, *y), (0.0, 3.0));
    let cell = cell.expect("on the grid");
    assert_eq!((cell.row, cell.col), (3, 4));
}

/// A terminal nobody has bound lets the wheel carry on outward, rather than swallowing it.
#[test]
fn an_unbound_terminal_leaves_the_wheel_alone() {
    let mut root = laid_out_in(
        heca_grid_ui::WidgetModel::new(Terminal::unbound()),
        300.0,
        200.0,
    );
    let ev = Event::wheel(heca_grid_ui::Point::new(5.0, 5.0), 0.0, 1.0);
    assert_eq!(heca_grid_ui::dispatch(root.as_mut(), &ev), Handled::No);
}

#[test]
fn pointer_cells_follow_the_rendered_terminal_after_subtree_shifts() {
    for (top, left) in [(0.0, 0.0), (8.0, 6.0)] {
        let (seams, said) = recording();
        let t = Terminal::unbound();
        t.bind(seams);
        t.set_content_padding(top, 0.0, left, 0.0);
        t.show(&scrolled(0));
        let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(t.clone()), 300.0, 200.0);

        for (dx, dy) in [(50.0, 60.0), (-20.0, -30.0)] {
            heca_grid_ui::component::shift_subtree(root.as_mut(), dx, dy);
            let _ = painted(root.as_ref());
            said.borrow_mut().clear();
            let origin = root.base().bounds.loc;
            let at = Point::new(origin.x + left + 5.0, origin.y + top + 10.0);
            heca_grid_ui::dispatch(
                root.as_mut(),
                &Event::pointer_pressed(at, PointerButton::Right),
            );
            let emitted = pointer_input(&said);
            let Some(TerminalInput::Press {
                cell: Some(cell), ..
            }) = emitted.first()
            else {
                panic!("expected a grid press: {emitted:?}");
            };
            assert_eq!(
                (cell.row, cell.col),
                (0, 0),
                "first drawn cell; padding=({top},{left}), origin={origin:?}"
            );
        }
    }
}

/// A press, a release and a move on the terminal itself say where in the grid they were — and
/// none of them takes the event, so a window gesture can still decide about the same press.
#[test]
fn the_terminal_forwards_right_button_events_and_declares_its_menu() {
    let (seams, said) = recording();
    let t = Terminal::unbound();
    t.bind(seams);
    t.show(&scrolled(0));
    let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(t.clone()), 300.0, 200.0);
    let _ = painted(root.as_ref());
    let at = heca_grid_ui::Point::new(45.0, 61.0);
    for (event, expected) in [
        (Event::pointer_moved(at), Handled::No),
        (
            Event::pointer_pressed(at, PointerButton::Right),
            Handled::No,
        ),
        (
            Event::pointer_released(at, PointerButton::Right),
            Handled::Yes,
        ),
    ] {
        assert_eq!(heca_grid_ui::dispatch(root.as_mut(), &event), expected);
    }
    let said = pointer_input(&said);
    let want = Some(GridCell {
        row: 3,
        col: 4,
        x_offset: 5,
        y_offset: 1,
    });
    assert!(
        matches!(said[0], TerminalInput::Move { cell, .. } if cell == want),
        "{said:?}"
    );
    assert!(
        matches!(said[1], TerminalInput::Press { button: PointerButton::Right, cell, .. } if cell == want),
        "{said:?}"
    );
    assert!(
        matches!(said[2], TerminalInput::Release { button: PointerButton::Right, cell, .. } if cell == want),
        "{said:?}"
    );
}

/// **A terminal an extension placed hears the pointer move only while it holds the keyboard** —
/// the rule a pane follows by being the focused pane. A click gives it the keyboard (the
/// framework's rule for every focusable); until then a pointer passing over a panel does not
/// drive the program's mouse tracking.
#[test]
fn a_placed_terminal_hears_the_pointer_move_only_while_it_holds_the_keyboard() {
    let (seams, said) = recording();
    let t = Terminal::unbound();
    t.declare("demo.pad".into());
    t.bind(seams);
    t.show(&scrolled(0));
    let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(t.clone()), 300.0, 200.0);
    let _ = painted(root.as_ref());
    let at = heca_grid_ui::Point::new(45.0, 61.0);

    heca_grid_ui::dispatch(root.as_mut(), &Event::pointer_moved(at));
    assert!(pointer_input(&said).is_empty(), "not focused: nothing said");

    // A click on it gives it the keyboard — nothing declared anywhere.
    heca_grid_ui::dispatch(
        root.as_mut(),
        &Event::pointer_pressed(at, PointerButton::Left),
    );
    heca_grid_ui::dispatch(root.as_mut(), &Event::pointer_moved(at));
    let said = pointer_input(&said);
    assert!(
        said.iter().any(|i| matches!(i, TerminalInput::Move { .. })),
        "focused: the move is said {said:?}"
    );
}

/// The terminal answers "which cell is here" and "where is that cell" for everyone who asks,
/// from the box it was drawn in — and says nothing when it was not drawn.
#[test]
fn the_terminal_says_which_cell_is_where() {
    let t = Terminal::unbound();
    t.show(&scrolled(0));
    let root = laid_out_in(heca_grid_ui::WidgetModel::new(t.clone()), 300.0, 200.0);
    let _ = painted(root.as_ref());
    let on_screen = Rectangle::new(heca_grid_ui::Point::new(0.0, 0.0), Size::new(300.0, 200.0));
    t.place(Some(on_screen));
    assert_eq!(
        t.cell_at((45.0, 61.0)).map(|c| (c.row, c.col)),
        Some((3, 4))
    );
    assert_eq!(t.cell_at((301.0, 5.0)), None, "off the grid");

    t.place(None);
    assert_eq!(t.cell_at((45.0, 61.0)), None, "not drawn: no cell");
}

/// **A selection dragged past the terminal scrolls its history, with the mouse still** — the
/// terminal holds the pointer from the press, so a move above it still reaches it, and each frame
/// it says how many rows to scroll and the edge cell to stretch the selection to. Whoever places
/// the terminal wires none of it.
#[test]
fn a_drag_past_the_edge_scrolls_and_names_the_edge_cell() {
    let (seams, said) = recording();
    let t = Terminal::unbound();
    t.bind(seams);
    t.show(&scrolled(0));
    let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(t.clone()), 300.0, 200.0);
    let _ = painted(root.as_ref());
    let speed = heca_grid_ui::EdgeScroll {
        distance: 30.0,
        speed: 60.0,
    };
    heca_grid_ui::dispatch(
        root.as_mut(),
        &Event::pointer_pressed(Point::new(45.0, 61.0), PointerButton::Left),
    );
    heca_grid_ui::dispatch(
        root.as_mut(),
        &Event::pointer_moved(Point::new(45.0, -30.0)),
    );
    said.borrow_mut().clear();
    assert!(
        heca_grid_ui::edge_scroll(root.as_mut(), 1.0, speed),
        "above the terminal, it scrolls"
    );
    let emitted = pointer_input(&said);
    let [
        TerminalInput::EdgeScroll {
            lines,
            cell: Some(cell),
            ..
        },
    ] = emitted.as_slice()
    else {
        panic!("one edge scroll, got {emitted:?}");
    };
    assert!(*lines < 0, "above: back into the history");
    assert_eq!(
        (cell.row, cell.col),
        (0, 4),
        "the top row, under the pointer's column"
    );

    heca_grid_ui::dispatch(
        root.as_mut(),
        &Event::pointer_moved(Point::new(45.0, 400.0)),
    );
    said.borrow_mut().clear();
    heca_grid_ui::edge_scroll(root.as_mut(), 1.0, speed);
    let emitted = pointer_input(&said);
    let [
        TerminalInput::EdgeScroll {
            lines,
            cell: Some(cell),
            ..
        },
    ] = emitted.as_slice()
    else {
        panic!("one edge scroll, got {emitted:?}");
    };
    assert!(*lines > 0, "below: towards the live bottom");
    assert!(cell.row > 0, "the bottom row");

    heca_grid_ui::dispatch(
        root.as_mut(),
        &Event::pointer_released(Point::new(45.0, 400.0), PointerButton::Left),
    );
    assert!(
        !heca_grid_ui::edge_scroll(root.as_mut(), 1.0, speed),
        "the button is up: it stops"
    );
}

#[test]
fn a_program_tracking_the_mouse_keeps_its_right_click() {
    let (seams, said) = recording();
    let terminal = Terminal::unbound();
    terminal.bind(seams);
    terminal.show(&scrolled(0));
    terminal.set_mouse_grabbed(true);
    let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(terminal), 300.0, 200.0);
    let _ = painted(root.as_ref());
    let point = heca_grid_ui::Point::new(45.0, 61.0);
    heca_grid_ui::dispatch(
        root.as_mut(),
        &Event::pointer_pressed(point, PointerButton::Right),
    );
    assert_eq!(
        heca_grid_ui::dispatch(
            root.as_mut(),
            &Event::pointer_released(point, PointerButton::Right)
        ),
        Handled::No,
    );
    assert!(pointer_input(&said).iter().any(|event| matches!(
        event,
        TerminalInput::Release {
            button: PointerButton::Right,
            ..
        }
    )));
}
