use super::*;

#[test]
fn input_typing_emits_change_and_builds_text() {
    use std::cell::RefCell;
    use std::rc::Rc;

    let log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    let mut input = Input::new().on_change(move |text| sink.borrow_mut().push(text));
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));

    type_text(&mut input, "H");
    type_text(&mut input, "i");
    type_text(&mut input, " ");
    type_text(&mut input, "5");

    assert_eq!(input.value_str(), "Hi 5");
    assert_eq!(log.borrow().last().map(String::as_str), Some("Hi 5"));
}

#[test]
fn input_backspace_and_midword_insert_respect_cursor() {
    let mut input = Input::new().default_value("abc");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));

    // Caret starts at end (after 'c'). Move left → between 'b' and 'c'.
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::ArrowLeft,
            pressed: true,
        },
    );
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::Backspace,
            pressed: true,
        },
    );
    assert_eq!(
        input.value_str(),
        "ac",
        "backspace removes char before caret"
    );

    type_text(&mut input, "X");
    assert_eq!(input.value_str(), "aXc", "insert lands at the caret");
}

#[test]
fn input_typing_replaces_selection() {
    let mut input = Input::new().default_value("hello");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));
    let pos = Point::new(
        input.base().bounds.loc.x + 14.0,
        input.base().bounds.loc.y + 5.0,
    );

    click_at(&mut input, pos, PointerButton::Left); // caret
    click_at(&mut input, pos, PointerButton::Left); // word = whole "hello"
    assert_eq!(input.selected_text().as_deref(), Some("hello"));

    type_text(&mut input, "X");
    assert_eq!(input.value_str(), "X", "typing replaces the selection");
    assert_eq!(input.selection(), None, "selection cleared after replace");
}

#[test]
fn input_ctrl_backspace_deletes_previous_word() {
    use heca_grid_ui::Modifiers;
    let mut input = Input::new().default_value("alpha beta");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));

    heca_grid_ui::dispatch(
        &mut input,
        &Event::ModifiersChanged(Modifiers {
            ctrl: true,
            ..Default::default()
        }),
    );
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::Backspace,
            pressed: true,
        },
    );
    assert_eq!(input.value_str(), "alpha ", "deletes the word at the caret");
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::Backspace,
            pressed: true,
        },
    );
    assert_eq!(
        input.value_str(),
        "",
        "again removes the word + preceding space"
    );
}

#[test]
fn input_alt_delete_removes_next_word() {
    use heca_grid_ui::Modifiers;
    let mut input = Input::new().default_value("alpha beta");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));
    for _ in 0..20 {
        heca_grid_ui::dispatch(
            &mut input,
            &Event::Key {
                key: GridKey::ArrowLeft,
                pressed: true,
            },
        );
    }
    // On macOS the word modifier is Alt/Option — accepted cross-platform.
    heca_grid_ui::dispatch(
        &mut input,
        &Event::ModifiersChanged(Modifiers {
            alt: true,
            ..Default::default()
        }),
    );
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::Delete,
            pressed: true,
        },
    );
    assert_eq!(
        input.value_str(),
        " beta",
        "forward word delete from the start"
    );
}

#[test]
fn meta_backspace_and_delete_clear_to_boundary() {
    use heca_grid_ui::Modifiers;
    let arrow_left = |i: &mut Input| {
        heca_grid_ui::dispatch(
            &mut *i,
            &Event::Key {
                key: GridKey::ArrowLeft,
                pressed: true,
            },
        );
    };

    // Meta+Backspace deletes from the caret to the start.
    let mut a = Input::new().default_value("alpha beta");
    give_keyboard(&mut a);
    LayoutEngine::new().compute(&mut a, Size::new(400.0, 60.0));
    for _ in 0..4 {
        arrow_left(&mut a); // caret 10 → 6 (start of "beta")
    }
    heca_grid_ui::dispatch(
        &mut a,
        &Event::ModifiersChanged(Modifiers {
            meta: true,
            ..Default::default()
        }),
    );
    heca_grid_ui::dispatch(
        &mut a,
        &Event::Key {
            key: GridKey::Backspace,
            pressed: true,
        },
    );
    assert_eq!(a.value_str(), "beta", "meta+backspace deletes to start");
    // **Meta comes back up.** Modifiers are device state the framework keeps once, not a copy each
    // widget owns, so a second field built here still sees what is held — exactly as a second field
    // in the real app does. Releasing is the host's next event, so the test sends it.
    heca_grid_ui::dispatch(&mut a, &Event::ModifiersChanged(Modifiers::default()));

    // Meta+Delete deletes from the caret to the end.
    let mut b = Input::new().default_value("alpha beta");
    give_keyboard(&mut b);
    LayoutEngine::new().compute(&mut b, Size::new(400.0, 60.0));
    for _ in 0..5 {
        arrow_left(&mut b); // caret 10 → 5 (after "alpha")
    }
    heca_grid_ui::dispatch(
        &mut b,
        &Event::ModifiersChanged(Modifiers {
            meta: true,
            ..Default::default()
        }),
    );
    heca_grid_ui::dispatch(
        &mut b,
        &Event::Key {
            key: GridKey::Delete,
            pressed: true,
        },
    );
    assert_eq!(b.value_str(), "alpha", "meta+delete deletes to end");
    heca_grid_ui::dispatch(&mut b, &Event::ModifiersChanged(Modifiers::default()));
}

#[test]
fn disabled_input_ignores_typing() {
    let mut input = Input::new().disabled(true);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));
    type_text(&mut input, "x");
    assert!(input.value_str().is_empty(), "disabled input ignores keys");
    assert!(!input.focusable(), "disabled input is unfocusable");
}

#[test]
fn input_edit_deletes_char_and_deletes_to_line_start() {
    use heca_grid_ui::{Input, WidgetIntent};
    // The readline shortcuts are host-configured (`edit_delete_back` / `edit_delete_to_line_start`,
    // default Ctrl+h / Ctrl+u) and arrive as semantic `Edit*` intents, not a raw key.
    let mut inp = Input::new().default_value("hello world");
    give_keyboard(&mut inp);

    heca_grid_ui::dispatch(&mut inp, &Event::Widget(WidgetIntent::EditDeleteBack));
    assert_eq!(
        inp.value_str(),
        "hello worl",
        "EditDeleteBack removes one char back"
    );
    heca_grid_ui::dispatch(
        &mut inp,
        &Event::Widget(WidgetIntent::EditDeleteToLineStart),
    );
    assert_eq!(
        inp.value_str(),
        "",
        "EditDeleteToLineStart clears to the start of the line"
    );
}

#[test]
fn cmd_backspace_is_not_clear_input() {
    use heca_grid_ui::{GridKey, Keymap, Modifiers, WidgetIntent};
    let meta = Modifiers {
        meta: true,
        ..Default::default()
    };
    assert!(
        !Keymap::with_defaults()
            .resolve(GridKey::Backspace, meta)
            .contains(&WidgetIntent::ClearInput),
        "Cmd+Backspace is not bound to clear_input"
    );
}
