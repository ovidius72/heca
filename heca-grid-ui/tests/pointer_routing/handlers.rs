use super::*;

// ── handlers ──────────────────────────────────────────────────────────────────────────────────

/// The builder side: a handler on any widget, with no widget-specific support for it.
#[test]
fn a_handler_on_any_widget_hears_its_own_clicks() {
    let hits = Rc::new(std::cell::Cell::new(0));
    let h = hits.clone();
    let menus = Rc::new(std::cell::Cell::new(0));
    let m = menus.clone();
    let mut root = Flex::row().child(
        Label::new("plain")
            .width(Length::Px(100.0))
            .height(Length::Px(50.0))
            .on_click(move |_| h.set(h.get() + 1))
            .on_right_click(move |_| m.set(m.get() + 1)),
    );
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 50.0));

    click_at(&mut root, LEFT, PointerButton::Left);
    assert_eq!(hits.get(), 1, "a Label with a handler is a click target");
    let _ = heca_grid_ui::dispatch(
        &mut root,
        &Event::pointer_pressed(LEFT, PointerButton::Right),
    );
    let _ = heca_grid_ui::dispatch(
        &mut root,
        &Event::pointer_released(LEFT, PointerButton::Right),
    );
    assert_eq!(menus.get(), 1, "and it owns its own right-click");
    assert_eq!(hits.get(), 1, "which did not also count as a click");
}

/// `stop_propagation` is the named opt-out: the handler takes the event, and the containers around
/// the widget do not hear it — the DOM's `stopPropagation`.
#[test]
fn stop_propagation_takes_the_event_from_the_widget_itself() {
    let heard = Rc::new(std::cell::Cell::new(false));
    let h = heard.clone();
    let mut dock = heca_grid_ui::widgets::FocusScope::new()
        .child(
            Button::primary("DEREZ")
                .key("derez")
                .on(EventKind::Click, |cx| cx.stop_propagation()),
        )
        .on_click(move |_| h.set(true));
    LayoutEngine::new().compute(&mut dock, Size::new(200.0, 80.0));
    let b = heca_grid_ui::node_with_key(&dock, "derez")
        .expect("the button is in the dock")
        .base()
        .bounds;
    click_at(
        &mut dock,
        Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0),
        PointerButton::Left,
    );
    assert!(!heard.get(), "the handler owned the click");
}

/// Focus is an **event**, not only a signal: the moment it arrives and the moment it leaves are
/// both things a widget can act on.
#[test]
fn focus_and_blur_reach_their_widget() {
    let log: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));
    let (a, b) = (log.clone(), log.clone());
    let mut root = Flex::row()
        .child(
            Button::primary("A")
                .on_focus_gained(move |_| a.borrow_mut().push("focus"))
                .on_focus_lost(move |_| b.borrow_mut().push("blur")),
        )
        .child(Button::primary("B"));
    LayoutEngine::new().compute(&mut root, Size::new(400.0, 80.0));

    let mut focus = FocusManager::new();
    focus.advance(&mut root, true);
    focus.advance(&mut root, true);
    assert_eq!(*log.borrow(), vec!["focus", "blur"]);
}
