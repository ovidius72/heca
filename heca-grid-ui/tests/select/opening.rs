use super::*;
use heca_reactive::{SignalGet as _, SignalUpdate as _};

#[test]
fn a_caller_can_open_select_and_dismissal_writes_its_signal() {
    let open = heca_reactive::signal(false);
    let mut select = Select::from(["LOW", "HIGH"]).area("list").open(open);
    let room = Size::new(300.0, 200.0);
    give_keyboard(&mut select);
    LayoutEngine::new().compute(&mut select, room);
    assert!(!select.overlay_active());
    assert_eq!(select.hit_bounds(), Some(select.base().bounds));

    open.set(true);
    LayoutEngine::new().compute(&mut select, room);
    assert!(select.overlay_active());
    let trigger = select.base().bounds;
    let hit = select.hit_bounds().expect("open dropdown");
    assert!(hit.size.h > trigger.size.h);
    assert!(!select.overlay_occludes(trigger.loc));
    assert!(select.overlay_occludes(Point::new(
        hit.loc.x + hit.size.w / 2.0,
        hit.loc.y + hit.size.h - 1.0,
    )));
    heca_grid_ui::dispatch(
        &mut select,
        &Event::Widget(heca_grid_ui::WidgetIntent::Dismiss),
    );
    assert!(!open.get_untracked());
    assert!(!select.overlay_active());
    assert_eq!(select.hit_bounds(), Some(trigger));
}

#[test]
fn a_fixed_open_value_keeps_control_when_the_user_dismisses() {
    let mut select = Select::from(["LOW", "HIGH"]).open(true);
    let room = Size::new(300.0, 200.0);
    give_keyboard(&mut select);
    LayoutEngine::new().compute(&mut select, room);
    heca_grid_ui::dispatch(
        &mut select,
        &Event::Widget(heca_grid_ui::WidgetIntent::Dismiss),
    );
    assert!(select.overlay_active());
}

#[test]
fn reopening_from_a_signal_resets_the_cursor_to_the_chosen_value() {
    let open = heca_reactive::signal(true);
    let chosen = heca_reactive::signal("LOW".to_owned());
    let mut select = Select::from(["LOW", "HIGH"]).open(open).value(chosen);
    let room = Size::new(300.0, 200.0);
    give_keyboard(&mut select);
    LayoutEngine::new().compute(&mut select, room);
    heca_grid_ui::dispatch(
        &mut select,
        &Event::Widget(heca_grid_ui::WidgetIntent::MenuDown),
    );
    open.set(false);
    LayoutEngine::new().compute(&mut select, room);
    open.set(true);
    LayoutEngine::new().compute(&mut select, room);
    heca_grid_ui::dispatch(
        &mut select,
        &Event::Widget(heca_grid_ui::WidgetIntent::Activate),
    );
    assert_eq!(chosen.get_untracked(), "LOW");
    assert!(!open.get_untracked());
}

#[test]
fn programmatic_open_routes_navigation_and_dismissal_from_a_sibling() {
    let open = heca_reactive::signal(false);
    let chosen = heca_reactive::signal("LOW".to_owned());
    let mut root = Flex::column()
        .child(heca_grid_ui::Input::new().area("sibling"))
        .child(Select::from(["LOW", "HIGH"]).open(open).value(chosen));
    let room = Size::new(300.0, 200.0);
    LayoutEngine::new().compute(&mut root, room);
    heca_grid_ui::area(&root, "sibling")
        .unwrap()
        .base()
        .focus(false);

    open.set(true);
    heca_grid_ui::dispatch(
        &mut root,
        &Event::Widget(heca_grid_ui::WidgetIntent::MenuDown),
    );
    heca_grid_ui::dispatch(
        &mut root,
        &Event::Widget(heca_grid_ui::WidgetIntent::Activate),
    );
    assert_eq!(chosen.get_untracked(), "HIGH");
    assert!(!open.get_untracked());
}

#[test]
fn a_disabled_select_opened_by_its_caller_leaves_keyboard_focus_with_the_sibling() {
    let open = heca_reactive::signal(false);
    let draft = heca_reactive::signal(String::new());
    let mut root = Flex::column()
        .child(heca_grid_ui::Input::new().area("sibling").value(draft))
        .child(Select::from(["LOW", "HIGH"]).open(open).disabled(true));
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 200.0));
    heca_grid_ui::area(&root, "sibling")
        .unwrap()
        .base()
        .focus(false);

    open.set(true);
    heca_grid_ui::dispatch(&mut root, &Event::TextInput("a".into()));

    assert_eq!(draft.get_untracked(), "a");
}

#[test]
fn a_default_open_select_receives_keyboard_navigation_on_its_first_frame() {
    let chosen = heca_reactive::signal("LOW".to_owned());
    let mut root = Flex::column()
        .child(heca_grid_ui::Input::new().area("sibling"))
        .child(
            Select::from(["LOW", "HIGH"])
                .default_open(true)
                .value(chosen),
        );
    heca_grid_ui::area(&root, "sibling")
        .unwrap()
        .base()
        .focus(false);
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 200.0));

    heca_grid_ui::dispatch(
        &mut root,
        &Event::Widget(heca_grid_ui::WidgetIntent::MenuDown),
    );
    heca_grid_ui::dispatch(
        &mut root,
        &Event::Widget(heca_grid_ui::WidgetIntent::Activate),
    );
    assert_eq!(chosen.get_untracked(), "HIGH");
}

#[test]
fn select_opens_and_paints_options_in_overlay_layer() {
    let theme = Theme::default();
    let mut sel = Select::from(["LOW", "MEDIUM", "HIGH"]);
    LayoutEngine::new().compute(&mut sel, Size::new(300.0, 200.0));

    let texts = |s: &Select| -> Vec<String> {
        let scene = common::paint(s, &theme);
        scene
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Text(t) => Some(t.text.clone()),
                _ => None,
            })
            .collect()
    };

    // Closed: only the selected label shows; not overlay-active.
    assert!(!sel.overlay_active(), "closed select is not overlay-active");
    assert_eq!(
        texts(&sel),
        vec!["LOW".to_string()],
        "closed shows only the trigger label"
    );

    // Open via click on the trigger.
    let b = sel.base().bounds;
    click_at(
        &mut sel,
        Point::new(b.loc.x + 5.0, b.loc.y + 5.0),
        PointerButton::Left,
    );
    assert!(
        sel.overlay_active(),
        "clicking the trigger opens + grabs input"
    );
    let open_texts = texts(&sel);
    assert!(open_texts.contains(&"MEDIUM".to_string()) && open_texts.contains(&"HIGH".to_string()));
}

#[test]
fn select_click_row_commits_and_closes() {
    use std::cell::RefCell;
    use std::rc::Rc;

    let log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    let chosen = heca_reactive::signal(String::from("LOW"));
    let mut sel = Select::from(["LOW", "MEDIUM", "HIGH"])
        .value(chosen)
        .on_change(move |value| sink.borrow_mut().push(value));
    LayoutEngine::new().compute(&mut sel, Size::new(300.0, 200.0));

    let b = sel.base().bounds;
    click_at(
        &mut sel,
        Point::new(b.loc.x + 5.0, b.loc.y + 5.0),
        PointerButton::Left,
    ); // open

    // Click the third row (HIGH) **where it actually is**: the options are child components, and
    // opening the list placed them in the panel, so their bounds are the rows on screen. No row
    // arithmetic — what is drawn is what is clicked.
    let row2 = common::select_rows(&sel)[2].base().bounds;
    assert!(
        row2.loc.y > b.loc.y + b.size.h,
        "the rows are placed in the panel, below the trigger"
    );
    click_at(
        &mut sel,
        Point::new(row2.loc.x + 10.0, row2.loc.y + row2.size.h / 2.0),
        PointerButton::Left,
    );
    assert_eq!(chosen.get_untracked(), "HIGH", "clicking a row selects it");
    assert!(!sel.overlay_active(), "selection closes the dropdown");
    assert_eq!(log.borrow().last().map(String::as_str), Some("HIGH"));
}

#[test]
fn select_sugar_builds_choice_children_and_composed_options_carry_their_content() {
    let theme = Theme::default();

    // The string constructor is sugar: every option is a `Choice` child whose value is the text.
    let sugar = Select::from(["LOW", "HIGH"]);
    assert_eq!(common::select_rows(&sugar).len(), 2, "one child per option");
    assert_eq!(
        common::select_rows(&sugar)[1].text_summary().as_deref(),
        Some("HIGH"),
        "the option's content is a Label the widget can name",
    );

    // A composed option: any content, plus a value that is not the text.
    let chosen = heca_reactive::signal(String::from("high"));
    let mut sel = Select::new()
        .child(Choice::new("low").child(Flex::row().child(Label::new("LOW"))))
        .child(
            Choice::new("high").child(
                Flex::row()
                    .child(Icon::new(Glyph::Warning))
                    .child(Label::new("HIGH")),
            ),
        )
        .value(chosen);
    LayoutEngine::new().compute(&mut sel, Size::new(300.0, 200.0));

    // The closed trigger shows the chosen option **itself** — an image of its content, so the
    // icon comes with it. Its value is the chosen option's `value` — as the DOM's `select.value`,
    // never its words.
    assert_eq!(chosen.get_untracked(), "high");
    let scene = common::paint(&sel, &theme);
    let closed: Vec<String> = scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        closed.contains(&"HIGH".to_string()),
        "the closed trigger shows the chosen option's label",
    );
    assert!(
        closed.len() > 1,
        "…and its Icon child, painted with it: {closed:?}",
    );
    // Opening draws the options' own content — including the icon, which no `Vec<String>` of
    // options could ever have carried.
    let press = Point::new(sel.base().bounds.loc.x + 5.0, sel.base().bounds.loc.y + 5.0);
    click_at(&mut sel, press, PointerButton::Left);
    let scene = common::paint(&sel, &theme);
    let runs: Vec<(String, Color)> = scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some((t.text.clone(), t.color)),
            _ => None,
        })
        .collect();
    let texts: Vec<&str> = runs.iter().map(|(t, _)| t.as_str()).collect();
    assert!(
        texts.contains(&"LOW") && texts.contains(&"HIGH"),
        "the open list paints each option's Label child",
    );
    assert!(
        runs.len() > 3,
        "beyond the trigger + the two labels, the option's Icon child draws its glyph too",
    );
    // The chosen row tints its whole content: the `Choice` publishes the accent as the inherited
    // content color, and its unstyled Label picks it up — with no wiring from the Select.
    let high_row = runs
        .iter()
        .rposition(|(t, _)| t == "HIGH")
        .expect("the HIGH row is painted");
    assert_eq!(
        runs[high_row].1, theme.colors.accent,
        "the selected option's content is accent-tinted",
    );

    // …and the trigger keeps showing the chosen option — icon *and* label — while the list is open.
    // The option itself is in the list now, so the trigger draws a second image of its content,
    // translated back into the trigger. Two runs land inside the trigger: the glyph and the word.
    let trigger = sel.base().bounds;
    let in_trigger: Vec<String> = scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some((t.rect, t.text.clone())),
            _ => None,
        })
        .filter(|(r, _)| {
            trigger.contains(Point::new(
                r.loc.x + r.size.w / 2.0,
                r.loc.y + r.size.h / 2.0,
            ))
        })
        .map(|(_, t)| t)
        .collect();
    assert!(
        in_trigger.contains(&"HIGH".to_string()),
        "the open trigger still names the chosen option: {in_trigger:?}",
    );
    assert!(
        in_trigger.len() > 1,
        "…and still shows its icon, not just the word: {in_trigger:?}",
    );
}

/// **Opening a list does not move the page under it.** The row chosen inside the open list asks to
/// be kept in view; the list draws over the page, so its own scrolling answers — the page stays
/// where the reader left it, as a native `<select>` does.
#[test]
fn opening_a_select_low_on_the_page_does_not_scroll_the_page() {
    let options: Vec<String> = (1..=20).map(|n| format!("WORKSPACE {n:02}")).collect();
    let offset = heca_reactive::signal(0.0_f32);
    let mut page = ScrollRegion::new()
        .scroll_offset(offset)
        .width(Length::FULL)
        .height(Length::FULL)
        .child(Flex::column().height(800.0).shrink(0.0))
        .child(Select::from(options).value("WORKSPACE 04").area("choice"))
        .child(Flex::column().height(3000.0).shrink(0.0));
    let viewport = Size::new(600.0, 900.0);
    LayoutEngine::new().compute(&mut page, viewport);
    let before = offset.get_untracked();
    fn select(page: &ScrollRegion) -> &dyn Component {
        heca_grid_ui::area(page, "choice").expect("the select")
    }
    let trigger = select(&page).base().bounds;
    let at = Point::new(trigger.loc.x + 5.0, trigger.loc.y + 5.0);
    heca_grid_ui::dispatch(&mut page, &Event::pointer_pressed(at, PointerButton::Left));
    LayoutEngine::new().compute(&mut page, viewport);
    assert!(select(&page).overlay_active(), "the press opened the list");
    assert_eq!(offset.get_untracked(), before);
}

#[test]
fn an_open_select_keeps_keyboard_selection_when_moved() {
    use heca_reactive::{SignalGet, signal};
    let open = signal(true);
    let quality = signal("low".to_owned());
    let place = |side: &'static str| {
        WidgetModel::new(
            Flex::column().child(
                Flex::row().key(side).child(
                    Select::from(["low", "high"])
                        .key("quality")
                        .open(open)
                        .value(quality),
                ),
            ),
        )
    };
    let mut before = place("left");
    let mut layout = LayoutEngine::new();
    let room = Size::new(460., 310.);
    layout.compute(before.as_mut(), room);
    heca_grid_ui::dispatch(before.as_mut(), &Event::Widget(WidgetIntent::MenuDown));
    layout.compute(before.as_mut(), room);
    let mut after = place("right");
    assert!(heca_grid_ui::reconcile::carry_keyed(before, &mut after));
    layout.compute(after.as_mut(), room);
    heca_grid_ui::dispatch(after.as_mut(), &Event::Widget(WidgetIntent::Activate));
    assert_eq!(quality.get_untracked(), "high");
    assert!(!open.get_untracked());
}
