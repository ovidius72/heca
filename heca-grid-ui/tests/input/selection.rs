use super::*;

#[test]
fn input_click_cycle_selects_word_then_all_then_clears() {
    let mut input = Input::new().default_value("alpha beta gamma");
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));
    let y = input.base().bounds.loc.y + 5.0;
    // x inside the word "beta" (chars 6..10) — ~char 7 at advance 8.4, PAD 10.
    let x = input.base().bounds.loc.x + 10.0 + 60.0;
    // Consecutive clicks with no tick share the clock → counted as one run. Full clicks: the run
    // is press-and-release pairs, which is what the framework counts.
    let press = |i: &mut Input| click_at(i, Point::new(x, y), PointerButton::Left);

    press(&mut input); // 1: caret
    assert_eq!(input.selection(), None, "single click places a caret");
    press(&mut input); // 2: word
    assert_eq!(
        input.selected_text().as_deref(),
        Some("beta"),
        "double-click selects the word"
    );
    press(&mut input); // 3: all
    assert_eq!(
        input.selected_text().as_deref(),
        Some("alpha beta gamma"),
        "triple-click selects all"
    );
    press(&mut input); // 4: clear
    assert_eq!(input.selection(), None, "fourth click clears the selection");
}

#[test]
fn shift_arrow_extends_and_shrinks_char_selection() {
    use heca_grid_ui::Modifiers;
    let mut input = Input::new().default_value("hello");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));
    let left = |i: &mut Input| {
        heca_grid_ui::dispatch(
            &mut *i,
            &Event::Key {
                key: GridKey::ArrowLeft,
                pressed: true,
            },
        )
    };
    let right = |i: &mut Input| {
        heca_grid_ui::dispatch(
            &mut *i,
            &Event::Key {
                key: GridKey::ArrowRight,
                pressed: true,
            },
        )
    };

    heca_grid_ui::dispatch(
        &mut input,
        &Event::ModifiersChanged(Modifiers {
            shift: true,
            ..Default::default()
        }),
    );
    left(&mut input);
    assert_eq!(input.selected_text().as_deref(), Some("o"));
    left(&mut input);
    assert_eq!(input.selected_text().as_deref(), Some("lo"));
    right(&mut input);
    assert_eq!(input.selected_text().as_deref(), Some("o"));
    right(&mut input);
    assert_eq!(
        input.selection(),
        None,
        "shrinking onto the anchor deselects"
    );
}

#[test]
fn shift_ctrl_arrow_selects_to_boundary() {
    use heca_grid_ui::Modifiers;
    let mut input = Input::new().default_value("alpha beta");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));

    heca_grid_ui::dispatch(
        &mut input,
        &Event::ModifiersChanged(Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        }),
    );
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::ArrowLeft,
            pressed: true,
        },
    );
    assert_eq!(
        input.selected_text().as_deref(),
        Some("alpha beta"),
        "shift+ctrl+left selects to the start"
    );
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::ArrowRight,
            pressed: true,
        },
    );
    assert_eq!(
        input.selection(),
        None,
        "extending back to the end deselects"
    );
}

#[test]
fn shift_alt_arrow_selects_by_word() {
    use heca_grid_ui::Modifiers;
    let mut input = Input::new().default_value("alpha beta gamma");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(400.0, 60.0));

    heca_grid_ui::dispatch(
        &mut input,
        &Event::ModifiersChanged(Modifiers {
            alt: true,
            shift: true,
            ..Default::default()
        }),
    );
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::ArrowLeft,
            pressed: true,
        },
    );
    assert_eq!(
        input.selected_text().as_deref(),
        Some("gamma"),
        "first word back"
    );
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::ArrowLeft,
            pressed: true,
        },
    );
    assert_eq!(
        input.selected_text().as_deref(),
        Some("beta gamma"),
        "extends by another word"
    );
}

#[test]
fn input_edit_select_all_selects_without_typing() {
    use heca_grid_ui::WidgetIntent;
    // Select-all is host-configured (`edit_select_all`, default Ctrl+a / Cmd+a) and arrives as
    // the semantic `WidgetIntent::EditSelectAll`; a raw modified 'a' is never typed (separately).
    let mut input = Input::new().default_value("hello world");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(400.0, 60.0));

    heca_grid_ui::dispatch(&mut input, &Event::Widget(WidgetIntent::EditSelectAll));
    assert_eq!(
        input.selected_text().as_deref(),
        Some("hello world"),
        "SelectAll selects the whole field"
    );
    assert_eq!(input.value_str(), "hello world", "nothing is typed");
}

#[test]
fn home_end_move_caret_to_bounds() {
    let mut input = Input::new().default_value("hello");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(400.0, 60.0));

    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::Home,
            pressed: true,
        },
    );
    type_text(&mut input, "X");
    assert_eq!(
        input.value_str(),
        "Xhello",
        "Home moves the caret to the start"
    );

    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::End,
            pressed: true,
        },
    );
    type_text(&mut input, "Y");
    assert_eq!(
        input.value_str(),
        "XhelloY",
        "End moves the caret to the end"
    );
}

#[test]
fn shift_home_end_select_to_bounds() {
    use heca_grid_ui::Modifiers;
    let mut input = Input::new().default_value("hello");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(400.0, 60.0));

    heca_grid_ui::dispatch(
        &mut input,
        &Event::ModifiersChanged(Modifiers {
            shift: true,
            ..Default::default()
        }),
    );
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::Home,
            pressed: true,
        },
    );
    assert_eq!(
        input.selected_text().as_deref(),
        Some("hello"),
        "Shift+Home selects to start"
    );
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::End,
            pressed: true,
        },
    );
    assert_eq!(
        input.selection(),
        None,
        "Shift+End back to the end deselects"
    );
}
