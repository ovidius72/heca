//! How `Select` and `Tabs` hold their options: real `Choice` children, found by type at each
//! layout — also from a list that changes — and a value that is the chosen option's `value`.

use super::*;
use heca_grid_ui::WidgetIntent;
use heca_reactive::{SignalGet as _, SignalUpdate as _};

pub(super) const ROOM: Size = Size::new(600.0, 300.0);

pub(super) fn nav(widget: &mut dyn Component, intent: WidgetIntent) {
    heca_grid_ui::dispatch(widget, &Event::Widget(intent));
}

pub(super) fn open(sel: &mut Select) {
    heca_grid_ui::dispatch(
        &mut *sel,
        &Event::Key {
            key: GridKey::Enter,
            pressed: true,
        },
    );
}

/// The first option is a display fallback. Writing a caller's value requires a user edit.
#[test]
fn an_initial_missing_value_stays_with_its_caller() {
    let chosen = heca_reactive::signal(String::new());
    let mut sel = Select::from(["LOW", "HIGH"]).value(chosen);
    LayoutEngine::new().compute(&mut sel, ROOM);
    assert_eq!(chosen.get_untracked(), "", "a select");

    let chosen = heca_reactive::signal(String::from("gone"));
    let mut tabs = Tabs::from(["FILES", "LOG"]).value(chosen);
    LayoutEngine::new().compute(&mut tabs, ROOM);
    assert_eq!(chosen.get_untracked(), "gone", "a tab strip");
}

/// **Options from a list that changes are options** — one that arrives later is found at the next
/// layout and can be chosen like the first ones.
#[test]
fn tabs_from_a_changing_list_choose_a_tab_that_arrived_later() {
    let names = heca_reactive::signal(vec!["FILES", "LOG"]);
    let chosen = heca_reactive::signal(String::from("LOG"));
    let mut tabs = Tabs::new()
        .child(names.map(|name: &&'static str| Choice::labeled(*name, *name)))
        .value(chosen);
    give_keyboard(&mut tabs);
    LayoutEngine::new().compute(&mut tabs, ROOM);
    nav(&mut tabs, WidgetIntent::ItemNext);
    assert_eq!(chosen.get_untracked(), "LOG", "LOG is the last tab yet");

    names.set(vec!["FILES", "LOG", "ISSUES"]);
    LayoutEngine::new().compute(&mut tabs, ROOM);
    nav(&mut tabs, WidgetIntent::ItemNext);
    assert_eq!(chosen.get_untracked(), "ISSUES", "the new tab is a tab");
}

#[test]
fn a_select_from_a_changing_list_picks_an_option_that_arrived_later() {
    let names = heca_reactive::signal(vec!["LOW"]);
    let chosen = heca_reactive::signal(String::from("LOW"));
    let mut sel = Select::new()
        .child(names.map(|name: &&'static str| Choice::labeled(*name, *name)))
        .value(chosen);
    give_keyboard(&mut sel);
    LayoutEngine::new().compute(&mut sel, ROOM);

    names.set(vec!["LOW", "HIGH"]);
    LayoutEngine::new().compute(&mut sel, ROOM);
    open(&mut sel);
    LayoutEngine::new().compute(&mut sel, ROOM);
    nav(&mut sel, WidgetIntent::MenuDown);
    nav(&mut sel, WidgetIntent::Activate);
    assert_eq!(chosen.get_untracked(), "HIGH");
}

/// **A tab inside a widget with no box of its own is still a tab** — the strip finds its options
/// by type, not by where they sit.
#[test]
fn a_tab_inside_a_widget_with_no_box_is_still_a_tab() {
    let chosen = heca_reactive::signal(String::from("a"));
    let mut tabs = Tabs::new()
        .child(Choice::labeled("a", "A"))
        .child(
            heca_grid_ui::widgets::Visibility::new()
                .visible(true)
                .child(Choice::labeled("b", "B")),
        )
        .value(chosen);
    give_keyboard(&mut tabs);
    LayoutEngine::new().compute(&mut tabs, ROOM);
    nav(&mut tabs, WidgetIntent::ItemNext);
    assert_eq!(chosen.get_untracked(), "b");
}

#[test]
fn only_choices_count_for_pointer_echo_and_navigation() {
    let value = heca_reactive::signal(String::from("a"));
    let mut sel = Select::new()
        .value(value)
        .child(Choice::labeled("a", "A"))
        .child(Separator::horizontal())
        .child(
            heca_grid_ui::widgets::Visibility::new()
                .visible(true)
                .child(Choice::labeled("b", "B").area("second")),
        )
        .child(Choice::labeled("c", "C"));
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, ROOM);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    let b = heca_grid_ui::area(&sel, "second").unwrap().base().bounds;
    click_at(
        &mut sel,
        Point::new(b.loc.x + b.size.w / 2., b.loc.y + b.size.h / 2.),
        PointerButton::Left,
    );
    assert_eq!(value.get_untracked(), "b");
    layout.compute(&mut sel, ROOM);
    assert!(
        common::paint(&sel, &Theme::default())
            .iter()
            .any(|cmd| matches!(cmd,DrawCommand::Text(t) if t.text=="B"))
    );
    give_keyboard(&mut sel);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    for _ in 0..3 {
        nav(&mut sel, WidgetIntent::MenuDown);
    }
    nav(&mut sel, WidgetIntent::Activate);
    assert_eq!(value.get_untracked(), "c");
}

#[test]
fn separators_do_not_push_the_last_choice_out_of_a_roomy_popup() {
    let mut sel = Select::new()
        .child(Choice::labeled("A", "A"))
        .child(Separator::horizontal())
        .child(Choice::labeled("B", "B").area("last"));
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, ROOM);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    let bounds = |name| heca_grid_ui::area(&sel, name).unwrap().base().bounds;
    assert_eq!(
        bounds("list").intersection(bounds("last")),
        Some(bounds("last"))
    );
}

#[test]
fn a_live_removal_before_layout_cannot_commit_a_stale_row() {
    let items = heca_reactive::signal(vec!["A", "B", "C"]);
    let value = heca_reactive::signal("A".to_string());
    let mut sel = Select::new()
        .value(value)
        .child(items.map(|name: &&'static str| Choice::labeled(*name, *name).area(*name)));
    let mut layout = LayoutEngine::new();
    give_keyboard(&mut sel);
    layout.compute(&mut sel, ROOM);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    let b = heca_grid_ui::area(&sel, "C").unwrap().base().bounds;
    items.set(vec!["A", "C"]);
    click_at(
        &mut sel,
        Point::new(b.loc.x + b.size.w / 2., b.loc.y + b.size.h / 2.),
        PointerButton::Left,
    );
    assert_eq!(value.get_untracked(), "C");
}

#[test]
fn the_list_reserves_room_for_intervening_content_before_adding_a_choice() {
    let mut sel = Select::new()
        .child(Choice::labeled("A", "A").area("first"))
        .child(Flex::column().min_height(80.).shrink(0.).area("separator"))
        .child(Choice::labeled("B", "B").area("last"));
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    let room = Size::new(500., 150.);
    layout.compute(&mut sel, room);
    open(&mut sel);
    layout.compute(&mut sel, room);
    let bounds = |name| heca_grid_ui::area(&sel, name).unwrap().base().bounds;
    let list = bounds("list");
    assert_eq!(list.intersection(bounds("first")), Some(bounds("first")));
    assert!(list.loc.y + list.size.h <= room.h, "{list:?}");
    assert!(
        list.intersection(bounds("last")).is_none(),
        "{list:?} {:?} {:?} {:?}",
        bounds("first"),
        bounds("separator"),
        bounds("last")
    );
}

#[test]
fn live_edits_preserve_the_keyboard_choice_or_return_to_the_selected_value() {
    for (remaining, expected) in [
        (vec!["B", "C"], "B"),
        (vec!["C", "A", "B"], "B"),
        (vec!["A", "C"], "A"),
    ] {
        let items = heca_reactive::signal(vec!["A", "B", "C"]);
        let value = heca_reactive::signal("A".to_owned());
        let mut sel = Select::new()
            .value(value)
            .child(items.map(|name: &&'static str| Choice::labeled(*name, *name)));
        give_keyboard(&mut sel);
        let mut layout = LayoutEngine::new();
        layout.compute(&mut sel, ROOM);
        open(&mut sel);
        layout.compute(&mut sel, ROOM);
        nav(&mut sel, WidgetIntent::MenuDown);
        items.set(remaining);
        nav(&mut sel, WidgetIntent::Activate);
        assert_eq!(value.get_untracked(), expected);
    }
}

#[test]
fn a_departing_choice_is_painted_but_no_longer_committable() {
    let items = heca_reactive::signal(vec!["A", "B", "C"]);
    let value = heca_reactive::signal("A".to_owned());
    let mut sel = Select::new()
        .value(value)
        .child(items.map(|name: &&'static str| {
            Choice::labeled(*name, *name)
                .area(*name)
                .animation(heca_grid_ui::Animation::Fade)
        }));
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, ROOM);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    nav(&mut sel, WidgetIntent::MenuDown);
    heca_grid_ui::component::area_slot(sel.base_mut(), "B")
        .unwrap()
        .base_mut()
        .presence
        .assume_open(true);
    items.set(vec!["A", "C"]);
    nav(&mut sel, WidgetIntent::Activate);
    let b = heca_grid_ui::area(&sel, "B").expect("present during its exit");
    assert!(b.base().presence.is_leaving());
    assert_eq!(value.get_untracked(), "A");
}

#[test]
fn a_tall_heading_before_the_first_choice_cannot_extend_the_popup_past_the_window() {
    let mut sel = Select::new()
        .child(Flex::column().min_height(140.).shrink(0.))
        .child(Choice::labeled("A", "A"));
    let room = Size::new(500., 150.);
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, room);
    open(&mut sel);
    layout.compute(&mut sel, room);
    let list = heca_grid_ui::area(&sel, "list").unwrap().base().bounds;
    assert!(
        list.size.h > 0. && list.loc.y + list.size.h <= room.h,
        "{list:?}"
    );
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct LiveChoice {
    name: &'static str,
}

impl heca_grid_ui::component::View for LiveChoice {
    fn render(&self) -> impl Component {
        Choice::labeled(self.name, self.name)
    }
}

#[test]
fn an_event_before_layout_does_not_discard_a_choice_waiting_to_render() {
    let items = heca_reactive::signal(vec!["A"]);
    let value = heca_reactive::signal("A".to_owned());
    let mut sel = Select::new()
        .value(value)
        .child(items.map(|name: &&'static str| LiveChoice::new(*name)));
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, ROOM);
    items.set(vec!["A", "B"]);
    value.set("B".to_owned());
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    assert_eq!(value.get_untracked(), "B");
    nav(&mut sel, WidgetIntent::Activate);
    assert_eq!(value.get_untracked(), "B");
}

#[test]
fn replacing_mounted_choices_keeps_the_open_list_and_its_cursor_until_layout() {
    let items = heca_reactive::signal(vec![(1, "A"), (2, "B")]);
    let value = heca_reactive::signal("A".to_owned());
    let mut sel = Select::new()
        .value(value)
        .child(items.map(|item: &(i32, &'static str)| LiveChoice::new(item.1)));
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, ROOM);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    nav(&mut sel, WidgetIntent::MenuDown);
    items.set(vec![(3, "C"), (4, "B")]);
    heca_grid_ui::dispatch(
        &mut sel,
        &Event::Key {
            key: GridKey::Enter,
            pressed: false,
        },
    );
    assert!(sel.overlay_active());
    layout.compute(&mut sel, ROOM);
    nav(&mut sel, WidgetIntent::Activate);
    assert_eq!(value.get_untracked(), "B");
}

#[test]
fn keyboard_crosses_duplicate_values_in_both_directions() {
    for (start, direction, expected) in [
        ("A", WidgetIntent::MenuDown, "C"),
        ("C", WidgetIntent::MenuUp, "A"),
    ] {
        let value = heca_reactive::signal(start.to_owned());
        let mut sel = Select::from(["A", "B", "B", "C"]).value(value);
        give_keyboard(&mut sel);
        let mut layout = LayoutEngine::new();
        layout.compute(&mut sel, ROOM);
        open(&mut sel);
        layout.compute(&mut sel, ROOM);
        for _ in 0..3 {
            nav(&mut sel, direction);
        }
        nav(&mut sel, WidgetIntent::Activate);
        assert_eq!(value.get_untracked(), expected);
    }
}

#[test]
fn activation_waits_for_a_replacement_view_before_using_a_fallback() {
    let items = heca_reactive::signal(vec![(1, "A"), (2, "B")]);
    let value = heca_reactive::signal("A".to_owned());
    let mut sel = Select::new()
        .value(value)
        .child(items.map(|item: &(i32, &'static str)| LiveChoice::new(item.1)));
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, ROOM);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    nav(&mut sel, WidgetIntent::MenuDown);
    items.set(vec![(1, "A"), (3, "B")]);
    nav(&mut sel, WidgetIntent::Activate);
    assert!(sel.overlay_active());
    layout.compute(&mut sel, ROOM);
    nav(&mut sel, WidgetIntent::Activate);
    assert_eq!(value.get_untracked(), "B");
}

#[test]
fn opening_during_total_replacement_survives_until_the_views_render() {
    let items = heca_reactive::signal(vec!["A"]);
    let mut sel = Select::new().child(items.map(|name: &&'static str| LiveChoice::new(*name)));
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, ROOM);
    items.set(vec!["B"]);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    assert!(sel.overlay_active());
}

#[test]
fn a_replaced_keyboard_choice_is_revealed_at_its_new_position() {
    let names = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L"];
    let items = heca_reactive::signal(names.into_iter().map(|name| (1, name)).collect::<Vec<_>>());
    let mut sel = Select::new()
        .child(items.map(|item: &(i32, &'static str)| LiveChoice::new(item.1).area(item.1)));
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, ROOM);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    nav(&mut sel, WidgetIntent::MenuDown);
    layout.compute(&mut sel, ROOM);
    items.set(names.into_iter().rev().map(|name| (2, name)).collect());
    layout.compute(&mut sel, ROOM);
    let bounds = |name| heca_grid_ui::area(&sel, name).unwrap().base().bounds;
    assert_eq!(bounds("list").intersection(bounds("B")), Some(bounds("B")));
}

#[test]
fn an_open_list_reveals_a_controlled_selection_until_the_cursor_moves() {
    let value = heca_reactive::signal("A".to_owned());
    let mut sel =
        Select::from(["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L"]).value(value);
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, ROOM);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    let last_visible = |sel: &Select| {
        let list = heca_grid_ui::area(sel, "list").unwrap().base().bounds;
        let last = common::select_rows(sel).last().unwrap().base().bounds;
        list.intersection(last) == Some(last)
    };
    assert!(!last_visible(&sel));
    heca_grid_ui::take_needs_layout(&sel);
    value.set("L".to_owned());
    if heca_grid_ui::take_needs_layout(&sel) {
        layout.compute(&mut sel, ROOM);
    }
    assert!(last_visible(&sel));
    nav(&mut sel, WidgetIntent::MenuUp);
    layout.compute(&mut sel, ROOM);
    value.set("A".to_owned());
    nav(&mut sel, WidgetIntent::Activate);
    assert_eq!(value.get_untracked(), "K");
}

#[test]
fn menu_keys_follow_visual_order_but_commit_the_corresponding_choice() {
    for (start, direction) in [("a", WidgetIntent::MenuDown), ("b", WidgetIntent::MenuUp)] {
        let value = heca_reactive::signal(start.to_owned());
        let mut sel = Select::new()
            .value(value)
            .child(Choice::labeled("a", "A"))
            .child(Choice::labeled("b", "B").order(1))
            .child(Separator::horizontal())
            .child(Choice::labeled("c", "C"));
        give_keyboard(&mut sel);
        let mut layout = LayoutEngine::new();
        layout.compute(&mut sel, ROOM);
        open(&mut sel);
        layout.compute(&mut sel, ROOM);
        nav(&mut sel, direction);
        nav(&mut sel, WidgetIntent::Activate);
        assert_eq!(value.get_untracked(), "c");
    }
}

#[test]
fn keyboard_skips_a_hidden_choice_inside_a_transparent_wrapper() {
    let value = heca_reactive::signal("a".to_owned());
    let mut sel = Select::new()
        .value(value)
        .child(Choice::labeled("a", "A"))
        .child(
            heca_grid_ui::widgets::Visibility::new()
                .visible(true)
                .child(Choice::labeled("b", "B").hidden(true)),
        )
        .child(Choice::labeled("c", "C"));
    give_keyboard(&mut sel);
    let mut layout = LayoutEngine::new();
    layout.compute(&mut sel, ROOM);
    open(&mut sel);
    layout.compute(&mut sel, ROOM);
    nav(&mut sel, WidgetIntent::MenuDown);
    nav(&mut sel, WidgetIntent::Activate);
    assert_eq!(value.get_untracked(), "c");
}

#[test]
fn a_leading_margin_is_part_of_the_popup_height() {
    let height = |margin: f32| {
        let mut sel = Select::new()
            .child(Choice::labeled("a", "A").margin_top(margin))
            .child(Choice::labeled("b", "B"));
        give_keyboard(&mut sel);
        let mut layout = LayoutEngine::new();
        layout.compute(&mut sel, ROOM);
        open(&mut sel);
        layout.compute(&mut sel, ROOM);
        heca_grid_ui::area(&sel, "list")
            .unwrap()
            .base()
            .bounds
            .size
            .h
    };
    assert_eq!(height(12.), height(0.) + 12.);
}

#[test]
fn withdrawing_a_replacement_preserves_whether_the_previous_choice_was_placed() {
    use heca_grid_ui::{WidgetModel, reconcile::carry_keyed};

    // Keep the option identity as its label and value change. Without this,
    // a different value and a different row would release the highlight.
    #[heca_grid_ui::view]
    #[derive(PartialEq)]
    struct Candidate {
        name: &'static str,
    }

    impl heca_grid_ui::component::View for Candidate {
        fn render(&self) -> impl Component {
            Choice::labeled(self.name, self.name).key("candidate")
        }
    }

    for placed in [false, true] {
        let value = heca_reactive::signal("A".to_owned());
        let shown = heca_reactive::signal(true);
        let picker = |name| {
            WidgetModel::new(
                Select::new()
                    .key("picker")
                    .value(value)
                    .open(shown)
                    .child(Choice::labeled("A", "A"))
                    .child(Candidate::new(name).key("candidate-view")),
            )
        };
        let hand = |old, name| {
            let mut next = picker(name);
            assert!(carry_keyed(old, &mut next));
            next
        };
        let mut layout = LayoutEngine::new();
        let mut root = picker("B");
        give_keyboard(root.as_mut());
        layout.compute(root.as_mut(), ROOM);
        nav(root.as_mut(), WidgetIntent::MenuDown);
        layout.compute(root.as_mut(), ROOM);
        root = hand(root, "C");
        heca_grid_ui::dispatch(
            root.as_mut(),
            &Event::Key {
                key: GridKey::Enter,
                pressed: false,
            },
        );
        if placed {
            layout.compute(root.as_mut(), ROOM);
        }
        root = hand(hand(root, "D"), "C");
        nav(root.as_mut(), WidgetIntent::Activate);
        assert_eq!(shown.get_untracked(), !placed);
        if !placed {
            assert_eq!(value.get_untracked(), "A");
            layout.compute(root.as_mut(), ROOM);
            nav(root.as_mut(), WidgetIntent::Activate);
        }
        assert_eq!(value.get_untracked(), "C");
        assert!(!shown.get_untracked());
    }
}
