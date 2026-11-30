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
