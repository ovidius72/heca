//! The handle: what a caller asks of a terminal by its id.

use super::*;

/// The handle's `run` and `kill` say what they mean, about the terminal they belong to — and say
/// nothing until there is a process to mean it about.
#[test]
fn the_handle_runs_and_kills_by_id() {
    let told: Rc<RefCell<Vec<(u64, TerminalCommand)>>> = Rc::default();
    let seen = told.clone();
    let t = Terminal::unbound();
    t.bind(Seams {
        scroll: super::super::super::viewport::ScrollTarget {
            pane: None,
            terminal: super::super::super::TerminalId(1),
        },
        input: Box::new(|_| {}),
        command: Box::new(move |id, c| seen.borrow_mut().push((id.0, c))),
    });
    t.run("ls");
    assert!(
        told.borrow().is_empty(),
        "no process yet, so nothing to run in"
    );

    t.attach(TerminalId(5));
    t.run("ls -la");
    t.kill();
    assert_eq!(
        *told.borrow(),
        vec![
            (
                5,
                TerminalCommand::Run {
                    text: "ls -la".into(),
                    enter: true
                }
            ),
            (5, TerminalCommand::Kill),
        ]
    );
}

/// **The window is asked whether a terminal holds the keyboard**: the terminal says which node of
/// it is on screen, and the window says whether that node holds the keyboard. One not drawn has no
/// node on screen, so it is never the answer.
#[test]
fn the_window_says_whether_a_terminal_on_screen_holds_the_keyboard() {
    let t = Terminal::unbound();
    t.bind(recording().0);
    t.show(&scrolled(0));
    let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(t.clone()), 300.0, 200.0);
    let _ = painted(root.as_ref());
    t.place(Some(root.base().bounds));
    assert_ne!(
        heca_grid_ui::keyboard_holder(root.as_ref()),
        t.node(),
        "not focused yet"
    );

    heca_grid_ui::dispatch(
        root.as_mut(),
        &Event::pointer_pressed(heca_grid_ui::Point::new(45.0, 61.0), PointerButton::Left),
    );
    assert!(t.node().is_some());
    assert_eq!(
        heca_grid_ui::keyboard_holder(root.as_ref()),
        t.node(),
        "a click gives it the keyboard"
    );

    t.place(None);
    assert_eq!(t.node(), None, "not drawn: nothing of it on screen");
}

/// **A terminal told to take the keyboard takes it** — at once when it is on screen, and the first
/// time it is drawn when it is not yet: a pane's terminal is told when the pane becomes the focused
/// one, which may be before its first frame.
#[test]
fn a_terminal_told_to_take_the_keyboard_takes_it_on_screen_or_once_drawn() {
    let other = Terminal::unbound();
    let t = Terminal::unbound();
    for terminal in [&other, &t] {
        terminal.bind(recording().0);
        terminal.show(&scrolled(0));
    }
    let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(other.clone()), 300.0, 200.0);
    let _ = painted(root.as_ref());
    other.place(Some(root.base().bounds));
    other.take_keyboard(root.as_mut());
    assert_eq!(
        heca_grid_ui::keyboard_holder(root.as_ref()),
        other.node(),
        "on screen: at once"
    );

    // Not drawn yet: it takes the keyboard when it is.
    t.take_keyboard(root.as_mut());
    assert_eq!(heca_grid_ui::keyboard_holder(root.as_ref()), other.node());
    let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(t.clone()), 300.0, 200.0);
    let _ = painted(root.as_ref());
    heca_grid_ui::settle_focus(root.as_mut());
    t.place(Some(root.base().bounds));
    assert_eq!(
        heca_grid_ui::keyboard_holder(root.as_ref()),
        t.node(),
        "once drawn"
    );
}

/// **A terminal asked for the keyboard while off screen does not take it later** once the keyboard
/// has been given to another: drawing it again — a window refocused, a pane scrolled back into view
/// — used to hand the keyboard back to it, so a paste went into the pane before the current one.
#[test]
fn an_earlier_request_for_the_keyboard_does_not_win_over_a_later_one() {
    let earlier = Terminal::unbound();
    let current = Terminal::unbound();
    for terminal in [&earlier, &current] {
        terminal.bind(recording().0);
        terminal.show(&scrolled(0));
    }
    let mut root = laid_out_in(
        heca_grid_ui::WidgetModel::new(current.clone()),
        300.0,
        200.0,
    );
    let _ = painted(root.as_ref());
    current.place(Some(root.base().bounds));

    earlier.take_keyboard(root.as_mut());
    current.take_keyboard(root.as_mut());
    assert_eq!(heca_grid_ui::keyboard_holder(root.as_ref()), current.node());

    let mut elsewhere = laid_out_in(
        heca_grid_ui::WidgetModel::new(earlier.clone()),
        300.0,
        200.0,
    );
    let _ = painted(elsewhere.as_ref());
    heca_grid_ui::settle_focus(elsewhere.as_mut());
    assert_eq!(
        heca_grid_ui::keyboard_holder(elsewhere.as_ref()),
        None,
        "drawn again, the terminal asked first does not take the keyboard"
    );
}

/// **A terminal asked for the keyboard while off screen does not take it** once the keyboard is
/// wanted by a pane whose terminal is not made yet. Focusing a new pane happens before the server
/// sends its process; the terminal asked before it used to take the keyboard when next drawn, so the
/// focused pane was lit and the keys went into the pane before it.
#[test]
fn an_earlier_request_does_not_win_over_a_pane_whose_terminal_is_not_made_yet() {
    let earlier = Terminal::unbound();
    earlier.bind(recording().0);
    earlier.show(&scrolled(0));
    let mut root = laid_out_in(
        heca_grid_ui::WidgetModel::new(heca_grid_ui::widgets::Flex::row()),
        300.0,
        200.0,
    );
    earlier.take_keyboard(root.as_mut());
    Terminal::keyboard_wanted_elsewhere();

    let mut drawn = laid_out_in(
        heca_grid_ui::WidgetModel::new(earlier.clone()),
        300.0,
        200.0,
    );
    let _ = painted(drawn.as_ref());
    heca_grid_ui::settle_focus(drawn.as_mut());
    assert_eq!(
        heca_grid_ui::keyboard_holder(drawn.as_ref()),
        None,
        "the keyboard waits for the new pane's terminal"
    );
}
