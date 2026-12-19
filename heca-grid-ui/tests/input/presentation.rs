use super::*;

#[test]

fn input_placeholder_shows_only_when_empty_and_unfocused() {
    let theme = Theme::default();
    let texts = |input: &Input| -> Vec<String> {
        let scene = common::paint(input, &theme);
        scene
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Text(t) => Some(t.text.clone()),
                _ => None,
            })
            .collect()
    };

    let mut empty = Input::new().placeholder("CALLSIGN");
    LayoutEngine::new().compute(&mut empty, Size::new(300.0, 60.0));
    assert_eq!(texts(&empty), vec!["CALLSIGN".to_string()]);

    let mut filled = Input::new().default_value("ZED");
    LayoutEngine::new().compute(&mut filled, Size::new(300.0, 60.0));
    assert_eq!(texts(&filled), vec!["ZED".to_string()]);
}

/// **A placeholder that follows a value** changes with it, with nothing rebuilt — what a search
/// field whose hint names what it searches (the palette's modes) needs.
#[test]
fn a_placeholder_follows_the_value_it_was_given() {
    let theme = Theme::default();
    let texts = |input: &Input| -> Vec<String> {
        common::paint(input, &theme)
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Text(t) => Some(t.text.clone()),
                _ => None,
            })
            .collect()
    };
    let hint = signal("Search commands".to_string());
    let mut input = Input::new().placeholder(hint);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));
    assert_eq!(texts(&input), vec!["Search commands".to_string()]);
    assert_eq!(input.placeholder_str(), "Search commands");

    hint.set("Search panes".to_string());
    input.tick(0.0);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));
    assert_eq!(
        texts(&input),
        vec!["Search panes".to_string()],
        "the same field, a new hint"
    );
}

/// **A sized input draws its text at its own font**, once — the size variant is not applied a
/// second time to the text, which would put the glyphs out of step with the caret.
#[test]
fn a_sized_inputs_text_is_drawn_at_the_inputs_font() {
    let mut input = Input::new()
        .default_value("abc")
        .font_size(20.0)
        .size(heca_grid_ui::WidgetSize::Small);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 60.0));
    let font = input.base().font;
    let scene = common::paint(&input, &Theme::default());
    let drawn = scene.iter().find_map(|draw| match draw {
        DrawCommand::Text(t) if t.text == "abc" => Some(t.size),
        _ => None,
    });
    assert_eq!(drawn, Some(font));
}

/// **A click is read from where the text starts**, not from the input's outer edge — with padding
/// around the text, a click just inside the text's first character puts the caret before it.
#[test]
fn a_click_is_read_from_where_the_text_starts() {
    let mut input = Input::new().default_value("abcdef").padding("5");
    give_keyboard(&mut input);
    LayoutEngine::new().compute(&mut input, Size::new(300.0, 80.0));
    let text = input.base().children[0].base().bounds;
    assert!(
        text.loc.x > input.base().bounds.loc.x,
        "the padding moves the text in"
    );
    click_at(
        &mut input,
        Point::new(text.loc.x + 0.5, text.loc.y + text.size.h / 2.0),
        PointerButton::Left,
    );
    type_text(&mut input, "X");
    assert_eq!(input.value_str(), "Xabcdef");
}
