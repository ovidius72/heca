use super::*;
use heca_reactive::SignalUpdate as _;

/// The **keyboard** trigger: the same declaration, found from focus rather than from a position,
/// and anchored on the widget instead of on the pointer.
#[test]
fn the_keyboard_trigger_finds_the_same_declaration_from_focus() {
    let opened = recording_sink();
    let mut root = Flex::row().child(
        Row::new()
            .width(Length::Px(100.0))
            .height(Length::Px(40.0))
            .child(Label::new("pane-1"))
            .context_menu(menu_named("Rename")),
    );
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 40.0));

    assert!(
        !heca_grid_ui::open_for_keyboard(&root, None),
        "nothing is focused, so nothing opens — not the root's menu",
    );

    // Focus the label *inside* the row: the menu is still the row's.
    root.base_mut().children[0].base_mut().children[0]
        .base_mut()
        .focused
        .set(true);
    assert!(heca_grid_ui::open_for_keyboard(&root, None));
    assert_eq!(labels(&opened), vec!["Rename"]);
}

/// **The keyboard on a place that hands its keyboard on opens what a right-click there opens.**
/// A pane hands its keyboard to the program it holds; with nothing focused yet, the host only knows
/// the pane, and the menu used to be found on nothing — so the key opened no menu in some panes.
#[test]
fn the_keyboard_on_a_place_that_hands_it_on_opens_the_contents_menu() {
    let opened = recording_sink();
    let mut root = Flex::row().child(
        Flex::column()
            .key("pane")
            .width(Length::Px(100.0))
            .height(Length::Px(40.0))
            .container_context_menu(menu_named("Pane"))
            .keyboard_to("content")
            .child(
                Flex::column().area("content").child(
                    Button::from("program")
                        .width(Length::Px(100.0))
                        .height(Length::Px(40.0))
                        .context_menu(menu_named("Content")),
                ),
            ),
    );
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 40.0));

    assert!(heca_grid_ui::open_for_keyboard(&root, Some("pane")));
    heca_grid_ui::dispatch(&mut root, &Event::pointer_pressed(AT, PointerButton::Right));
    heca_grid_ui::dispatch(
        &mut root,
        &Event::pointer_released(AT, PointerButton::Right),
    );
    assert_eq!(labels(&opened), ["Content", "Content"]);
}

/// A row called `key`, carrying the menu named `menu`.
fn keyed_row(key: &str, menu: &str) -> Row {
    Row::new()
        .key(key)
        .width(Length::Px(100.0))
        .height(Length::Px(20.0))
        .child(Label::new(menu))
        .context_menu(menu_named(menu))
}

/// **The keyboard in the sidebar opens the sidebar row's menu, not the pane's.** A sidebar row and
/// the pane it lists answer to the same key, and the pane comes first in the tree: looking the key
/// up from the root opened the terminal's menu while the keyboard sat on the row.
#[test]
fn a_key_shared_by_a_pane_and_a_sidebar_row_opens_the_menu_where_the_keyboard_is() {
    let opened = recording_sink();
    let mut root = Flex::row().child(keyed_row("pane:1", "Terminal")).child(
        FocusScope::new()
            .keeps_keyboard(true)
            .child(keyed_row("pane:1", "Sidebar row")),
    );
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 20.0));
    root.base().children[1].base().focus(false);

    assert!(heca_grid_ui::open_for_keyboard(&root, Some("pane:1")));
    assert_eq!(labels(&opened), ["Sidebar row"]);
}

/// **A widget focused inside the named place is more precise than the place**, and its menu opens.
#[test]
fn a_widget_focused_inside_the_place_opens_its_own_menu() {
    let opened = recording_sink();
    let root = Flex::row().child(
        keyed_row("pane", "Pane").child(
            Button::from("field")
                .width(Length::Px(40.0))
                .context_menu(menu_named("Field")),
        ),
    );
    root.base().children[0].base().children[1]
        .base()
        .focus(false);

    assert!(heca_grid_ui::open_for_keyboard(&root, Some("pane")));
    assert_eq!(labels(&opened), ["Field"]);
}

/// Any trigger at all: `menu::show` is public, so a left click, a long press or a timer opens a
/// menu through the same path the declaration uses. A parallel path for the convenient case is how
/// one widget's `hide()` came to fade while its `remove()` cut.
#[test]
fn a_menu_can_be_opened_by_any_trigger_the_author_invents() {
    let opened = recording_sink();
    let mut root = Flex::row().child(
        Button::from("More")
            .width(Length::Px(100.0))
            .height(Length::Px(40.0))
            .on_click(|_| {
                heca_grid_ui::menu::show(
                    menu_named("Deploy to staging"),
                    MenuAnchor::At(Point::new(5.0, 5.0)),
                )
            }),
    );
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 40.0));

    let _ = heca_grid_ui::dispatch(&mut root, &Event::pointer_pressed(AT, PointerButton::Left));
    let _ = heca_grid_ui::dispatch(&mut root, &Event::pointer_released(AT, PointerButton::Left));
    assert_eq!(labels(&opened), vec!["Deploy to staging"]);
}

#[test]
fn a_rebound_context_menu_still_draws_and_picks_after_the_old_signal_closes() {
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};
    use heca_grid_ui::{DrawCommand, GridKey};
    use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};

    let first = signal(true);
    let current = signal(false);
    let ran = signal(false);
    let size = Size::new(400.0, 300.0);
    let mut menu = ContextMenu::new("m")
        .area(ContextMenu::PANEL)
        .child(
            Menu::new("Pane", "Actions").child(
                MenuItem::new()
                    .label("Rename")
                    .key('r')
                    .on_click(move || ran.set(true)),
            ),
        )
        .open(first);
    LayoutEngine::new().compute(&mut menu, size);

    let mut window = WindowTree::new(menu.open(current), Theme::default());
    first.set(false);
    current.set(true);
    let scene = window.frame(size, 0.0);
    let active = window.tree();
    assert!(active.overlay_active());
    assert_ne!(active.panel_bounds(), active.base().bounds);
    assert_eq!(active.hit_bounds(), Some(active.panel_bounds()));
    assert!(!active.overlay_occludes(active.panel_bounds().loc));
    assert!(
        scene
            .iter()
            .any(|draw| matches!(draw, DrawCommand::Text(text) if text.text == "Rename"))
    );

    window.handle(&Event::Key {
        key: GridKey::Char('r'),
        pressed: true,
    });
    assert!(ran.get_untracked());
    assert_eq!(window.tree().hit_bounds(), None);
}

/// **An open menu answers the keyboard when it is the root of the dispatch** — which is how a host
/// mounts it: the layer's root *is* the menu. Keys go to the focus owner, and an open menu is one.
#[test]
fn an_open_menu_mounted_as_a_layer_root_answers_dismiss_and_a_quick_pick() {
    use heca_grid_ui::WidgetIntent;
    let dismissed = Rc::new(std::cell::Cell::new(false));
    let d = dismissed.clone();
    let ran = Rc::new(std::cell::Cell::new(0u32));
    let r = ran.clone();

    let mut menu = ContextMenu::new("m")
        .child(
            Menu::new("Pane", "what you can do")
                .child(
                    MenuItem::new()
                        .label("Rename")
                        .key('r')
                        .on_click(move || r.set(1)),
                )
                .child(MenuItem::new().label("Close").on_click(|| {})),
        )
        .on_dismiss(move || d.set(true))
        .default_open(true);
    LayoutEngine::new().compute(&mut menu, Size::new(400.0, 300.0));

    // The quick-pick letter, as a raw key.
    heca_grid_ui::dispatch(
        &mut menu,
        &heca_grid_ui::Event::Key {
            key: heca_grid_ui::GridKey::Char('r'),
            pressed: true,
        },
    );
    assert_eq!(ran.get(), 1, "the quick-pick letter reached the menu");

    // …and the intent the host resolves Esc into, on a menu that is still open (running an entry
    // closes the one above).
    let d2 = dismissed.clone();
    let mut menu = ContextMenu::new("m")
        .child(
            Menu::new("Pane", "what you can do")
                .child(MenuItem::new().label("Rename").on_click(|| {})),
        )
        .on_dismiss(move || d2.set(true))
        .default_open(true);
    LayoutEngine::new().compute(&mut menu, Size::new(400.0, 300.0));
    heca_grid_ui::dispatch(
        &mut menu,
        &heca_grid_ui::Event::Widget(WidgetIntent::Dismiss),
    );
    assert!(dismissed.get(), "Dismiss reached the menu");
}

/// **`on_hint` is one line on the wrapper you were already using**, and the framework does the
/// rest: it finds the widgets that declared one, and running a pick runs the closure the author
/// wrote — no id, no registry, no host type at the call site.
#[test]
fn a_hint_is_declared_on_the_wrapper_and_the_framework_finds_and_runs_it() {
    let picked = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let (a, b) = (picked.clone(), picked.clone());
    let mut root = Flex::column()
        .width(Length::Px(200.0))
        .child(
            heca_grid_ui::widgets::KeyHint::new()
                .child(Row::new().width(Length::Px(200.0)).height(Length::Px(20.0)))
                .on_hint(move || a.borrow_mut().push("first")),
        )
        .child(
            heca_grid_ui::widgets::KeyHint::new()
                .child(
                    Row::new()
                        .width(Length::Px(200.0))
                        .height(Length::Px(20.0))
                        .child(Label::new("nested")),
                )
                .on_hint(move || b.borrow_mut().push("second")),
        )
        // A widget that declares nothing is not a target.
        .child(Row::new().width(Length::Px(200.0)).height(Length::Px(20.0)));
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 60.0));

    let targets = heca_grid_ui::hint::collect_hints(&root);
    assert_eq!(
        targets.len(),
        2,
        "only the widgets that declared one: {targets:?}"
    );
    assert!(
        targets[0].1.size.h > 0.0,
        "each carries the rect its letter goes over"
    );

    assert!(heca_grid_ui::hint::fire_hint(&mut root, &targets[1].0));
    assert_eq!(
        *picked.borrow(),
        vec!["second"],
        "the pick ran the closure that row was built with"
    );

    // A path into a tree that no longer has that widget is not an error.
    assert!(!heca_grid_ui::hint::fire_hint(&mut root, &[99]));
}

/// **The keyboard acts on the item the focused widget names** — `aria-activedescendant`. A search
/// field keeps the focus while the arrows move a selection through the list beside it; the
/// keyboard's menu action opens the *selected row's* menu, not the field's (it has none) and not
/// whatever is behind the field.
#[test]
fn the_keyboard_trigger_opens_the_menu_of_the_item_the_focused_widget_names() {
    use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};
    let opened = recording_sink();
    let selected = signal(Some(1usize));
    let row = |name: &str| {
        Row::new()
            .width(Length::Px(100.0))
            .height(Length::Px(20.0))
            .child(Label::new(name))
            .context_menu(menu_named(name))
    };
    let (first, second) = (row("First"), row("Second"));
    // A row is named by its own identity — no key.
    let ids = [first.base().focus_id(), second.base().focus_id()];
    let mut root = Flex::column()
        .context_menu(menu_named("Behind"))
        .child(
            Input::new()
                .width(Length::Px(100.0))
                .active_descendant(move || selected.get_untracked().map(|i| ids[i])),
        )
        .child(first)
        .child(second);
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 100.0));
    root.base().children[0].base().focus(false);

    assert!(heca_grid_ui::open_for_keyboard(&root, None));
    assert_eq!(labels(&opened), vec!["Second"], "the selected row's menu");

    selected.set(Some(0));
    assert!(heca_grid_ui::open_for_keyboard(&root, None));
    assert_eq!(
        labels(&opened),
        vec!["Second", "First"],
        "it follows the selection"
    );
}

#[test]
fn shift_right_click_opens_the_container_without_reaching_the_content() {
    use heca_grid_ui::Modifiers;
    let opened = recording_sink();
    let received = Rc::new(std::cell::Cell::new(0));
    let count = received.clone();
    let mut root = Flex::row()
        .width(Length::Px(100.0))
        .height(Length::Px(40.0))
        .container_context_menu(menu_named("Pane"))
        .child(
            Row::new()
                .width(Length::Px(100.0))
                .height(Length::Px(40.0))
                .on(heca_grid_ui::EventKind::PointerDown, move |_| {
                    count.set(count.get() + 1)
                })
                .context_menu(menu_named("Content")),
        );
    LayoutEngine::new().compute(&mut root, Size::new(100.0, 40.0));

    for shift in [false, true] {
        heca_grid_ui::dispatch(
            &mut root,
            &Event::ModifiersChanged(Modifiers {
                shift,
                ..Modifiers::default()
            }),
        );
        heca_grid_ui::dispatch(&mut root, &Event::pointer_pressed(AT, PointerButton::Right));
        heca_grid_ui::dispatch(
            &mut root,
            &Event::pointer_released(AT, PointerButton::Right),
        );
    }
    heca_grid_ui::dispatch(&mut root, &Event::ModifiersChanged(Modifiers::default()));
    assert_eq!(labels(&opened), ["Content", "Pane"]);
    assert_eq!(received.get(), 1);
}

#[test]
fn passive_content_and_empty_space_do_not_open_the_container_menu() {
    use heca_grid_ui::Modifiers;
    let opened = recording_sink();
    let mut root = Flex::column()
        .width(Length::Px(200.0))
        .height(Length::Px(100.0))
        .container_context_menu(menu_named("Pane"))
        .child(
            Label::new("Readout")
                .width(Length::Px(100.0))
                .height(Length::Px(40.0)),
        );
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 100.0));

    let mut right_click = |at| {
        heca_grid_ui::dispatch(&mut root, &Event::pointer_pressed(at, PointerButton::Right));
        heca_grid_ui::dispatch(
            &mut root,
            &Event::pointer_released(at, PointerButton::Right),
        );
    };
    right_click(AT);
    right_click(Point::new(150.0, 75.0));
    assert!(labels(&opened).is_empty());

    heca_grid_ui::dispatch(
        &mut root,
        &Event::ModifiersChanged(Modifiers {
            shift: true,
            ..Modifiers::default()
        }),
    );
    heca_grid_ui::dispatch(&mut root, &Event::pointer_pressed(AT, PointerButton::Right));
    heca_grid_ui::dispatch(
        &mut root,
        &Event::pointer_released(AT, PointerButton::Right),
    );
    heca_grid_ui::dispatch(&mut root, &Event::ModifiersChanged(Modifiers::default()));
    assert_eq!(labels(&opened), ["Pane"]);
}
