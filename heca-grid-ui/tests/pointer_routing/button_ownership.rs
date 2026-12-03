use super::*;

// ── which button a control owns ───────────────────────────────────────────────────────────────

/// **A control claims the primary press and nothing else.** A right-click has to reach whatever
/// answers one — the widget itself, or the host behind it — and a control that swallowed every
/// button is how a right-click on a sidebar row opened no menu at all while the pane behind it
/// worked fine.
#[test]
fn a_control_takes_the_left_press_and_lets_every_other_button_past() {
    let mut root = Flex::row().child(
        Button::primary("DEREZ")
            .width(Length::Px(100.0))
            .height(Length::Px(50.0)),
    );
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 50.0));

    assert_eq!(
        heca_grid_ui::dispatch(
            &mut root,
            &Event::pointer_pressed(LEFT, PointerButton::Left)
        ),
        Handled::Yes,
        "the button owns the press that would activate it",
    );
    let _ = heca_grid_ui::dispatch(
        &mut root,
        &Event::pointer_released(LEFT, PointerButton::Left),
    );
    assert_eq!(
        heca_grid_ui::dispatch(
            &mut root,
            &Event::pointer_pressed(LEFT, PointerButton::Right)
        ),
        Handled::No,
        "a right press carries on to whoever answers right-clicks",
    );
}

/// The claim is a **declaration**, not nine copies of a match arm: it lives on `Base`, the router
/// applies it, and a widget that declares it never writes the claim out.
#[test]
fn one_click_target_is_declared_not_written_out() {
    let button = Button::primary("A");
    let row = Row::new().on_click(|_| {});
    let plain = Label::new("text");
    assert!(heca_grid_ui::is_one_click_target(&button));
    assert!(
        heca_grid_ui::is_one_click_target(&row),
        "an interactive row is one too"
    );
    assert!(
        !heca_grid_ui::is_one_click_target(&plain),
        "and a plain leaf claims nothing",
    );
}

/// A button holding a label that would answer the pointer itself, both recording into `log`.
fn button_over_a_listening_label(log: &Rc<RefCell<Vec<&'static str>>>) -> Flex {
    let (down, click, moved) = (log.clone(), log.clone(), log.clone());
    let (b_click, b_moved) = (log.clone(), log.clone());
    Flex::row().child(
        Button::empty()
            .key("button")
            .child(
                Label::new("Inner")
                    .area("inner")
                    .on_pointer_down(move |_| down.borrow_mut().push("label press"))
                    .on_click(move |_| click.borrow_mut().push("label click"))
                    .on_pointer_move(move |_| moved.borrow_mut().push("label move")),
            )
            .on_click(move |_| b_click.borrow_mut().push("button click"))
            .on_pointer_move(move |_| b_moved.borrow_mut().push("button move"))
            .width(Length::Px(100.0))
            .height(Length::Px(50.0)),
    )
}

/// The middle of the label inside the button — a point over the content, not the button's edge.
fn over_the_label(root: &Flex) -> Point {
    let r = heca_grid_ui::area(root, "inner")
        .expect("the inner label")
        .base()
        .bounds;
    Point::new(r.loc.x + r.size.w / 2.0, r.loc.y + r.size.h / 2.0)
}

/// **A click on a control's content is aimed at the content and rises to the control**, as a
/// click on a `<span>` inside a `<button>` does: the label, using nothing, still hears it; the
/// button uses it and shows the press.
#[test]
fn a_click_on_a_controls_content_rises_to_the_control_which_uses_it() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut root = button_over_a_listening_label(&log);
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 50.0));
    let at = over_the_label(&root);
    click_at(&mut root, at, PointerButton::Left);
    assert_eq!(*log.borrow(), ["label click", "button click"]);
    let button = heca_grid_ui::node_with_key(&root, "button").expect("the button");
    assert!(button.base().press_amount() > 0.0, "the button used it");
}

/// **The press itself stops at the control** — its content starts no press of its own — **and the
/// moves after it come back to where it began, rising to the control** wherever the cursor goes.
#[test]
fn the_moves_after_a_press_on_a_controls_content_rise_to_the_control() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut root = button_over_a_listening_label(&log);
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 50.0));
    let at = over_the_label(&root);
    press_at(&mut root, at, PointerButton::Left);
    let away = Point::new(190.0, at.y);
    let _ = heca_grid_ui::dispatch(&mut root, &Event::pointer_moved(away));
    assert_eq!(*log.borrow(), ["label move", "button move"]);
}

/// **A control built from other controls lets them take their own press.** A clickable toast is a
/// control, yet what it holds — its action, its × — takes its own press: the card does not claim
/// the press for its whole box, so the press and the click on its action are the action's.
#[test]
fn a_clickable_toast_lets_what_it_holds_take_the_press() {
    use heca_grid_ui::widgets::Toast;
    let log = Rc::new(RefCell::new(Vec::new()));
    let (down, click, card) = (log.clone(), log.clone(), log.clone());
    let action = Label::new("Undo")
        .on_pointer_down(move |_| down.borrow_mut().push("action press"))
        .on_click(move |_| click.borrow_mut().push("action click"));
    let mut toast = Toast::new("Saved")
        .action(action)
        .on_click(move |_| card.borrow_mut().push("card click"));
    LayoutEngine::new().compute(&mut toast, Size::new(400.0, 120.0));
    let r = heca_grid_ui::area(&toast, "action")
        .expect("the action part")
        .base()
        .bounds;
    let at = Point::new(r.loc.x + r.size.w / 2.0, r.loc.y + r.size.h / 2.0);
    click_at(&mut toast, at, PointerButton::Left);
    assert_eq!(
        log.borrow()[..2],
        ["action press", "action click"],
        "the action took its press and its click"
    );
}

/// **Click away to close.** A press that lands anywhere else reaches an open menu through its own
/// hooks — the same two the widget uses for everything — so a popup dismisses itself with no
/// geometry of its own and nothing for the host to arrange.
#[test]
fn a_press_outside_an_open_menu_dismisses_it() {
    use heca_grid_ui::widgets::{ContextMenu, Menu, MenuItem};
    let dismissed = Rc::new(std::cell::Cell::new(false));
    let d = dismissed.clone();
    let mut menu = ContextMenu::new("test-menu")
        .child(Menu::new("Test", "a menu").child(MenuItem::new().label("Close").on_click(|| {})))
        .anchor(Point::new(40.0, 40.0))
        .on_dismiss(move || d.set(true))
        .default_open(true);
    LayoutEngine::new().compute(&mut menu, Size::new(400.0, 300.0));
    // Paint once so the menu caches a viewport and places its panel, as a host frame would.
    let theme = Theme::default();
    let _ = common::paint_in(&menu, &theme, Size::new(400.0, 300.0));

    press_at(&mut menu, Point::new(380.0, 290.0), PointerButton::Left);
    assert!(dismissed.get(), "a press away from the panel closed it");
}
