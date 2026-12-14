use super::*;

#[test]
fn keyboard_menus_are_centered_on_the_component_that_declares_them() {
    for (width, height) in [(100.0, 40.0), (400.0, 450.0)] {
        let opened = recording_sink();
        let owner = Row::new()
            .at_rect(300.0, 140.0, width, height)
            .context_menu(menu_named("Rename"));
        let mut root = Flex::column().child(owner);
        LayoutEngine::new().compute(&mut root, Size::new(1000.0, 800.0));
        root.base().children[0].base().focus(true);
        assert!(heca_grid_ui::open_for_keyboard(&root, None));
        let mut panels = opened.borrow_mut();
        let menu = &mut panels[0];
        LayoutEngine::new().compute(menu, Size::new(1000.0, 800.0));
        let bounds = menu.panel_bounds();
        assert!((bounds.loc.x + bounds.size.w / 2.0 - (300.0 + width / 2.0)).abs() < 0.5);
        assert!((bounds.loc.y + bounds.size.h / 2.0 - (140.0 + height / 2.0)).abs() < 0.5);
    }
}

#[test]
fn keyboard_menu_uses_its_declaring_ancestor_not_the_small_focused_child() {
    let opened = recording_sink();
    let owner = Row::new()
        .at_rect(300.0, 140.0, 400.0, 450.0)
        .context_menu(menu_named("Rename"))
        .child(Button::from("Input").at_rect(10.0, 20.0, 60.0, 30.0));
    let mut root = Flex::column().child(owner);
    LayoutEngine::new().compute(&mut root, Size::new(1000.0, 800.0));
    root.base().children[0].base().children[0]
        .base()
        .focus(true);
    assert!(heca_grid_ui::open_for_keyboard(&root, None));
    let mut panels = opened.borrow_mut();
    let menu = &mut panels[0];
    LayoutEngine::new().compute(menu, Size::new(1000.0, 800.0));
    let bounds = menu.panel_bounds();
    assert!((bounds.loc.x + bounds.size.w / 2.0 - 500.0).abs() < 0.5);
    assert!((bounds.loc.y + bounds.size.h / 2.0 - 365.0).abs() < 0.5);
}

#[test]
fn resolving_a_keyboard_anchor_does_not_build_the_menu() {
    let built = Rc::new(std::cell::Cell::new(0));
    let seen = built.clone();
    let mut root = Flex::column().child(
        Button::from("Target")
            .at_rect(300.0, 140.0, 400.0, 450.0)
            .context_menu(move |_| {
                seen.set(seen.get() + 1);
                menu_named("Rename")
            }),
    );
    LayoutEngine::new().compute(&mut root, Size::new(1000.0, 800.0));
    let target = root.base().children[0].base();
    target.focus(true);
    assert_eq!(
        heca_grid_ui::menu::keyboard_anchor(&root, None),
        Some(MenuAnchor::Center(target.bounds))
    );
    assert_eq!(built.get(), 0);
}

#[test]
fn a_host_menu_without_a_declaration_uses_the_focused_components_bounds() {
    let mut root = Flex::column().child(Button::from("Target").at_rect(300.0, 140.0, 400.0, 450.0));
    LayoutEngine::new().compute(&mut root, Size::new(1000.0, 800.0));
    let target = root.base().children[0].base();
    target.focus(true);
    assert_eq!(
        heca_grid_ui::menu::keyboard_anchor(&root, None),
        Some(MenuAnchor::Center(target.bounds))
    );
}

#[test]
fn a_keyboard_menu_near_the_viewport_edge_stays_visible_after_resizing() {
    let opened = recording_sink();
    let mut root = Flex::column().child(
        Button::from("Target")
            .at_rect(940.0, 740.0, 40.0, 40.0)
            .context_menu(menu_named("Rename")),
    );
    LayoutEngine::new().compute(&mut root, Size::new(1000.0, 800.0));
    root.base().children[0].base().focus(true);
    assert!(heca_grid_ui::open_for_keyboard(&root, None));
    let mut panels = opened.borrow_mut();
    for viewport in [Size::new(1000.0, 800.0), Size::new(600.0, 400.0)] {
        LayoutEngine::new().compute(&mut panels[0], viewport);
        let bounds = panels[0].panel_bounds();
        assert!(bounds.loc.x >= 0.0 && bounds.loc.y >= 0.0);
        assert!(bounds.loc.x + bounds.size.w <= viewport.w);
        assert!(bounds.loc.y + bounds.size.h <= viewport.h);
    }
}

#[test]
fn a_pointer_reopening_a_keyboard_menu_uses_the_pointer_anchor() {
    let menu = MenuAnchor::Center(heca_grid_ui::Rectangle::new(
        Point::new(300.0, 140.0),
        Size::new(400.0, 450.0),
    ))
    .open(menu_named("Rename"));
    let at = Point::new(40.0, 60.0);
    let mut reopened = MenuAnchor::At(at).open(menu.clone());
    LayoutEngine::new().compute(&mut reopened, Size::new(1000.0, 800.0));
    let bounds = reopened.panel_bounds();
    assert!((bounds.loc.x - at.x).abs() < 5.0);
    assert!((bounds.loc.y - at.y).abs() < 5.0);
}

/// **The anchor comes out of the event.** A pointer event answers with the cursor, a widget-bounds
/// event answers with the widget — and an event carrying neither opens nothing rather than
/// guessing a corner of the screen.
#[test]
fn the_anchor_is_read_from_the_event_that_asked_for_the_menu() {
    use heca_grid_ui::Rectangle;
    use heca_grid_ui::event::PointerEvent;

    let at = Point::new(30.0, 40.0);
    assert_eq!(
        MenuAnchor::from_event(&Event::RightClick(PointerEvent::at(at))),
        Some(MenuAnchor::At(at)),
        "a pointer event anchors at the cursor",
    );

    let bounds = Rectangle::new(Point::new(4.0, 8.0), Size::new(100.0, 20.0));
    let no_pos = Event::Widget(heca_grid_ui::component::WidgetIntent::Activate);
    assert_eq!(
        MenuAnchor::from_event(&no_pos),
        None,
        "an event with neither a position nor a target shows nothing",
    );

    // The panel hangs off the bottom edge, so the row it is *about* stays readable.
    let mut panel = MenuAnchor::Under(bounds).open(menu_named("Rename"));
    LayoutEngine::new().compute(&mut panel, Size::new(1000.0, 800.0));
    let at = panel.panel_bounds().loc;
    assert!((at.x - bounds.loc.x).abs() < 5.0);
    assert!((at.y - (bounds.loc.y + bounds.size.h)).abs() < 5.0);
}

/// **The rows stack.** A menu is a vertical list, and the declared path always clones — so
/// anything `Clone` drops is missing from every declared menu while a directly built one is fine.
///
/// It happened: `Clone` rebuilt a bare `Base`, losing `Direction::Column` (whose default is `Row`),
/// so declared menus laid their rows out **side by side** while the host's own dropdown stayed a
/// vertical list. Two menus, one widget, two shapes on screen. Thirteen tests here passed, because
/// none of them looked at where the rows ended up.
#[test]
fn rows_stack_vertically() {
    let opened = recording_sink();
    let mut root = Flex::row().child(
        Row::new()
            .width(Length::Px(100.0))
            .height(Length::Px(40.0))
            .context_menu(
                ContextMenu::new("pane-menu").child(
                    Menu::new("Pane", "what you can do")
                        .child(MenuItem::new().label("Rename").on_click(|| {}))
                        .child(MenuItem::new().label("Close").on_click(|| {})),
                ),
            ),
    );
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 40.0));
    click_at(&mut root, AT, PointerButton::Right);

    // Laid out **in place**: cloning it again would hand back a fresh, unrealized panel — this is
    // the one the host opened, which is already a clone of what the widget declared.
    let mut panels = opened.borrow_mut();
    let panel = &mut panels[0];
    LayoutEngine::new().compute(panel, Size::new(600.0, 600.0));
    let rows: Vec<_> = panel.rows().iter().map(|c| c.base().bounds).collect();

    assert_eq!(rows.len(), 2, "one child per row");
    assert!(
        rows[1].loc.y > rows[0].loc.y,
        "the second row must sit BELOW the first — a menu is a vertical list. Got {rows:?}",
    );
    assert!(
        (rows[1].loc.x - rows[0].loc.x).abs() < 0.5,
        "rows share a left edge; they are stacked, not side by side. Got {rows:?}",
    );
}

/// **A menu is clamped on its very first frame.** Placement happens during layout, and the
/// viewport used to be learned one pass later, from the paint — so a menu opened near an edge was
/// drawn at the raw anchor and then jumped once it had been clamped. The layout pass publishes the
/// viewport it was given, so the first placement is the right one.
#[test]
fn a_menu_near_the_edge_is_clamped_on_the_first_layout_pass() {
    let viewport = Size::new(400.0, 300.0);
    let mut menu = ContextMenu::new("m")
        .child(
            Menu::new("Pane", "what you can do")
                .child(MenuItem::new().label("Rename").on_click(|| {}))
                .child(MenuItem::new().label("Close").on_click(|| {})),
        )
        .default_open(true)
        // Anchored hard against the bottom-right corner: unclamped, the panel would hang off-screen.
        .anchor(heca_core::layout::Point::new(390.0, 290.0));

    LayoutEngine::new().compute(&mut menu, viewport);

    let b = menu.panel_bounds();
    assert!(
        b.loc.x + b.size.w <= viewport.w + 0.5 && b.loc.y + b.size.h <= viewport.h + 0.5,
        "the panel is inside the viewport on the first pass, with no second frame to correct it: {b:?}",
    );
}

/// **A menu inside a holder still lands at its anchor.** A host mounts the menu in a layer that
/// arranges its children (centres them, here); the menu must be placed once that holder is done
/// moving it, or it is drawn wherever the holder put it — the middle of the window.
#[test]
fn a_menu_mounted_in_a_holder_lands_at_its_anchor() {
    let viewport = Size::new(800.0, 600.0);
    let menu = ContextMenu::new("m")
        .child(
            Menu::new("Pane", "what you can do")
                .child(MenuItem::new().label("Rename").on_click(|| {}))
                .child(MenuItem::new().label("Close").on_click(|| {})),
        )
        .default_open(true)
        .anchor(heca_core::layout::Point::new(120.0, 90.0));
    let anchor = heca_core::layout::Point::new(120.0, 90.0);
    let mut holder = Flex::column()
        .width(Length::Px(800.0))
        .height(Length::Px(600.0))
        .justify("center")
        .align("center")
        .child(menu);
    LayoutEngine::new().compute(&mut holder, viewport);
    // Its top-left at the anchor, the inset the menu keeps from the point (the theme's
    // `widgets.context_menu.anchor_inset`, at the menu's font) away.
    let panel = heca_grid_ui::area(&holder, ContextMenu::PANEL).expect("the menu's panel");
    let at = panel.base().bounds.loc;
    let theme = heca_grid_ui::Theme::default();
    let inset = f64::from(
        theme
            .colors
            .widgets
            .context_menu
            .anchor_inset
            .resolve_in(panel.base().font, &theme.colors),
    );
    let anchor = heca_core::layout::Point::new(anchor.x + inset, anchor.y + inset);
    assert!(
        (at.x - anchor.x).abs() < 0.5 && (at.y - anchor.y).abs() < 0.5,
        "the menu opens where it was asked for, not where its holder put it: {at:?}",
    );
}

/// **A menu opens on the caller's signal, at the point it follows** — a right-click writes where
/// and opens it, the way the showcase's context menu is driven.
#[test]
fn a_menu_opens_on_its_callers_signal_at_the_point_it_follows() {
    use heca_grid_ui::FrameWalk as _;
    use heca_reactive::SignalUpdate as _;
    let open = heca_reactive::signal(false);
    let at = heca_reactive::signal(Point::new(40.0, 60.0));
    let mut menu = menu_named("Rename").open(open).anchor(at);
    let viewport = Size::new(1000.0, 800.0);
    LayoutEngine::new().compute(&mut menu, viewport);
    assert!(
        !menu.is_shown(),
        "closed while the caller's signal is false"
    );

    let point = Point::new(300.0, 200.0);
    at.set(point);
    open.set(true);
    let _ = menu.tick(heca_grid_ui::testing::FRAME_SECONDS);
    LayoutEngine::new().compute(&mut menu, viewport);
    let b = menu.panel_bounds();
    assert!(menu.is_shown(), "up once the caller's signal is true");
    assert!(
        (b.loc.x - point.x).abs() < 5.0 && (b.loc.y - point.y).abs() < 5.0,
        "at the point the caller moved it to: {b:?}",
    );
}
