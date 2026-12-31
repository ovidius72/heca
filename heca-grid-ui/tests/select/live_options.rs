//! Membership, focus and input regressions for changing option children.

use super::options::{LiveChoice, ROOM, nav, open};
use super::*;
use heca_grid_ui::{FrameWalk as _, WidgetIntent};
use heca_reactive::{SignalGet as _, SignalUpdate as _};
use std::{cell::RefCell, rc::Rc};

#[test]
fn tabs_skip_a_choice_removed_before_the_next_layout() {
    let names = heca_reactive::signal(vec!["A", "B", "C"]);
    let chosen = heca_reactive::signal("A".to_owned());
    let mut tabs = Tabs::new()
        .child(names.map(|name| Choice::labeled(*name, *name)))
        .value(chosen);
    give_keyboard(&mut tabs);
    LayoutEngine::new().compute(&mut tabs, ROOM);

    nav(&mut tabs, WidgetIntent::ItemPrevious);
    assert_eq!(chosen.get_untracked(), "A");
    names.set(vec!["A", "C"]);
    nav(&mut tabs, WidgetIntent::ItemNext);
    assert_eq!(chosen.get_untracked(), "C");
}

#[test]
fn tabs_see_an_animated_choice_restored_before_layout() {
    let names = heca_reactive::signal(vec!["A", "B", "C"]);
    let chosen = heca_reactive::signal("A".to_owned());
    let mut tabs = Tabs::new()
        .child(names.map(|name| {
            Choice::labeled(*name, *name)
                .area(*name)
                .animation(heca_grid_ui::Animation::Fade)
        }))
        .value(chosen);
    give_keyboard(&mut tabs);
    LayoutEngine::new().compute(&mut tabs, ROOM);
    heca_grid_ui::component::area_slot(tabs.base_mut(), "B")
        .unwrap()
        .show();
    tabs.tick(0.3);
    nav(&mut tabs, WidgetIntent::ItemPrevious);
    heca_grid_ui::take_needs_layout(&tabs);

    names.set(vec!["A", "C"]);
    nav(&mut tabs, WidgetIntent::ItemPrevious);
    assert!(
        heca_grid_ui::area(&tabs, "B")
            .unwrap()
            .base()
            .presence
            .is_leaving()
    );
    names.set(vec!["A", "B", "C"]);
    nav(&mut tabs, WidgetIntent::ItemNext);
    assert_eq!(chosen.get_untracked(), "B");
}

#[test]
fn an_exiting_tab_cannot_commit_a_click_and_can_be_picked_when_it_returns() {
    let names = heca_reactive::signal(vec!["A", "B", "C"]);
    let chosen = heca_reactive::signal("A".to_owned());
    let mut tabs = Tabs::new().value(chosen).child(names.map(|name| {
        Choice::labeled(*name, *name)
            .area(*name)
            .animation(heca_grid_ui::Animation::Fade)
    }));
    LayoutEngine::new().compute(&mut tabs, ROOM);
    heca_grid_ui::component::area_slot(tabs.base_mut(), "B")
        .unwrap()
        .show();
    tabs.tick(0.3);
    let b = heca_grid_ui::area(&tabs, "B").unwrap().base().bounds;
    let at = Point::new(b.loc.x + b.size.w / 2., b.loc.y + b.size.h / 2.);
    names.set(vec!["A", "C"]);
    click_at(&mut tabs, at, PointerButton::Left);
    assert_eq!(chosen.get_untracked(), "A");
    names.set(vec!["A", "B", "C"]);
    click_at(&mut tabs, at, PointerButton::Left);
    assert_eq!(chosen.get_untracked(), "B");
}

#[test]
fn an_exiting_duplicate_tab_cannot_select_its_enabled_namesake() {
    let names = heca_reactive::signal(vec!["A", "B", "duplicate"]);
    let chosen = heca_reactive::signal("A".to_owned());
    let mut tabs = Tabs::new().value(chosen).child(names.map(|name| {
        let value = if *name == "duplicate" { "B" } else { *name };
        Choice::labeled(value, *name)
            .area(*name)
            .animation(heca_grid_ui::Animation::Fade)
    }));
    LayoutEngine::new().compute(&mut tabs, ROOM);
    heca_grid_ui::component::area_slot(tabs.base_mut(), "B")
        .unwrap()
        .show();
    tabs.tick(0.3);
    let b = heca_grid_ui::area(&tabs, "B").unwrap().base().bounds;
    names.set(vec!["A", "duplicate"]);
    click_at(
        &mut tabs,
        Point::new(b.loc.x + b.size.w / 2., b.loc.y + b.size.h / 2.),
        PointerButton::Left,
    );
    assert_eq!(chosen.get_untracked(), "A");
}

#[test]
fn a_retained_choice_picks_only_in_its_current_tabs_parent() {
    let left = heca_reactive::signal("left".to_owned());
    let right = heca_reactive::signal("right".to_owned());
    let mut root = Flex::row()
        .child(
            Tabs::new()
                .key("left")
                .value(left)
                .child(Choice::labeled("moved", "Moved").key("moved")),
        )
        .child(
            Tabs::new()
                .key("right")
                .value(right)
                .child(Choice::labeled("right", "Right")),
        );
    LayoutEngine::new().compute(&mut root, ROOM);
    let source = heca_grid_ui::node_with_key_mut(&mut root, "left").unwrap();
    let [moved]: [heca_grid_ui::WidgetModel; 1] = std::mem::take(&mut source.base_mut().children)
        .try_into()
        .ok()
        .unwrap();
    let id = moved.base().focus_id();
    let dest = heca_grid_ui::node_with_key_mut(&mut root, "right").unwrap();
    dest.base_mut().fill_content(None, moved);
    LayoutEngine::new().compute(&mut root, ROOM);
    let choice = heca_grid_ui::node_with_key(&root, "moved").unwrap();
    assert_eq!(choice.base().focus_id(), id);
    let b = choice.base().bounds;
    click_at(
        &mut root,
        Point::new(b.loc.x + b.size.w / 2., b.loc.y + b.size.h / 2.),
        PointerButton::Left,
    );
    assert_eq!(
        (left.get_untracked(), right.get_untracked()),
        ("left".into(), "moved".into())
    );
}

#[test]
fn a_retained_choice_moved_out_of_tabs_releases_the_parent_click() {
    let mut root = Flex::row().child(Flex::row().key("destination")).child(
        Tabs::new()
            .key("source")
            .child(Choice::labeled("A", "A").key("moved")),
    );
    LayoutEngine::new().compute(&mut root, ROOM);
    let choice = heca_grid_ui::node_with_key(&root, "moved").unwrap();
    assert!(choice.base().activatable);
    assert!(choice.focusable());
    let id = choice.base().focus_id();

    let source = heca_grid_ui::node_with_key_mut(&mut root, "source").unwrap();
    let [moved]: [heca_grid_ui::WidgetModel; 1] = std::mem::take(&mut source.base_mut().children)
        .try_into()
        .ok()
        .unwrap();
    heca_grid_ui::node_with_key_mut(&mut root, "destination")
        .unwrap()
        .base_mut()
        .fill_content(None, moved);
    LayoutEngine::new().compute(&mut root, ROOM);

    let choice = heca_grid_ui::node_with_key(&root, "moved").unwrap();
    assert_eq!(choice.base().focus_id(), id);
    assert!(!choice.base().activatable);
    assert!(!choice.focusable());
}

#[test]
fn a_hint_before_layout_cannot_pick_in_a_detached_former_tabs_parent() {
    assert_hint_cannot_pick_in_former_tabs(false);
}

#[test]
fn a_hint_on_a_parentless_choice_cannot_pick_in_its_former_tabs() {
    assert_hint_cannot_pick_in_former_tabs(true);
}

fn assert_hint_cannot_pick_in_former_tabs(detached_root: bool) {
    let chosen = heca_reactive::signal("B".to_owned());
    let changes = Rc::new(RefCell::new(Vec::new()));
    let mut root = Flex::row().child(Flex::row().key("destination")).child(
        Tabs::new()
            .key("source")
            .value(chosen)
            .on_change({
                let changes = changes.clone();
                move |value| changes.borrow_mut().push(value)
            })
            .child(Choice::labeled("A", "A").key("moved"))
            .child(Choice::labeled("B", "B")),
    );
    LayoutEngine::new().compute(&mut root, ROOM);

    let source = heca_grid_ui::node_with_key_mut(&mut root, "source").unwrap();
    let mut moved = source.base_mut().children.remove(0);
    let _retained_source = heca_grid_ui::component::unmount_child(&mut root, 1).unwrap();
    if detached_root {
        assert!(heca_grid_ui::hint::fire_hint(moved.as_mut(), &[]));
    } else {
        heca_grid_ui::node_with_key_mut(&mut root, "destination")
            .unwrap()
            .base_mut()
            .fill_content(None, moved);
        assert!(heca_grid_ui::hint::fire_hint(&mut root, &[0, 0]));
    }
    assert_eq!(chosen.get_untracked(), "B");
    assert!(changes.borrow().is_empty());
}

#[test]
fn a_retained_choice_moved_out_of_select_recovers_its_own_padding() {
    assert_moved_choice_recovers_its_padding(false);
}

#[test]
fn a_choice_moved_with_its_transparent_wrapper_recovers_its_own_padding() {
    assert_moved_choice_recovers_its_padding(true);
}

fn assert_moved_choice_recovers_its_padding(wrapped: bool) {
    let choice = Choice::new("A")
        .key("moved")
        .child(Label::new("A").area("label"));
    let choice: heca_grid_ui::WidgetModel = if wrapped {
        heca_grid_ui::widgets::Visibility::new()
            .child(choice)
            .into()
    } else {
        choice.into()
    };
    let mut root = Flex::row()
        .child(
            Flex::row().key("destination").child(
                Choice::new("standalone")
                    .key("standalone")
                    .child(Label::new("A").area("label")),
            ),
        )
        .child(
            Select::new()
                .default_open(true)
                .area("source")
                .child(choice),
        );
    let inset = |choice: &dyn Component| {
        heca_grid_ui::area(choice, "label")
            .unwrap()
            .base()
            .bounds
            .loc
            .x
            - choice.base().bounds.loc.x
    };
    LayoutEngine::new().compute(&mut root, ROOM);
    let choice = heca_grid_ui::node_with_key(&root, "moved").unwrap();
    let id = choice.base().focus_id();
    let standalone = heca_grid_ui::node_with_key(&root, "standalone").unwrap();
    assert_ne!(inset(choice), inset(standalone));

    let source = heca_grid_ui::component::area_slot(root.base_mut(), "source").unwrap();
    let list = heca_grid_ui::component::area_slot(source.base_mut(), "list").unwrap();
    let [moved]: [heca_grid_ui::WidgetModel; 1] = std::mem::take(&mut list.base_mut().children)
        .try_into()
        .ok()
        .unwrap();
    heca_grid_ui::node_with_key_mut(&mut root, "destination")
        .unwrap()
        .base_mut()
        .fill_content(None, moved);
    let _retained_source = heca_grid_ui::component::unmount_child(&mut root, 1).unwrap();
    LayoutEngine::new().compute(&mut root, ROOM);

    let choice = heca_grid_ui::node_with_key(&root, "moved").unwrap();
    let standalone = heca_grid_ui::node_with_key(&root, "standalone").unwrap();
    assert_eq!(choice.base().focus_id(), id);
    assert_eq!(inset(choice), inset(standalone));
}

#[test]
fn a_choice_retains_an_authored_listener_added_while_it_was_a_tab() {
    let mut root = Flex::row()
        .child(
            Tabs::new()
                .key("source")
                .child(Choice::labeled("A", "A").key("moved")),
        )
        .child(
            Select::new()
                .key("destination")
                .child(Choice::labeled("B", "B")),
        );
    LayoutEngine::new().compute(&mut root, ROOM);
    let moved = heca_grid_ui::node_with_key_mut(&mut root, "moved").unwrap();
    heca_grid_ui::builders::listen(moved, heca_grid_ui::EventKind::Click, |_| {});
    let source = heca_grid_ui::node_with_key_mut(&mut root, "source").unwrap();
    let [moved]: [heca_grid_ui::WidgetModel; 1] = std::mem::take(&mut source.base_mut().children)
        .try_into()
        .ok()
        .unwrap();
    heca_grid_ui::node_with_key_mut(&mut root, "destination")
        .unwrap()
        .base_mut()
        .fill_content(None, moved);
    LayoutEngine::new().compute(&mut root, ROOM);
    let choice = heca_grid_ui::node_with_key(&root, "moved").unwrap();
    assert!(choice.base().activatable);
    assert!(choice.focusable());
}

#[test]
fn a_departing_select_row_keeps_its_dropdown_padding() {
    let names = heca_reactive::signal(vec!["A", "B", "C"]);
    let mut select = Select::new().child(names.map(|name| {
        Choice::new(*name)
            .area(*name)
            .animation(heca_grid_ui::Animation::Fade)
            .child(Label::new(*name).area("label"))
    }));
    give_keyboard(&mut select);
    LayoutEngine::new().compute(&mut select, ROOM);
    open(&mut select);
    LayoutEngine::new().compute(&mut select, ROOM);
    heca_grid_ui::component::area_slot(select.base_mut(), "B")
        .unwrap()
        .show();
    select.tick(0.3);
    let inset = |select: &Select| {
        let row = heca_grid_ui::area(select, "B").unwrap();
        heca_grid_ui::area(row, "label")
            .unwrap()
            .base()
            .bounds
            .loc
            .x
            - row.base().bounds.loc.x
    };
    let before = inset(&select);
    names.set(vec!["A", "C"]);
    LayoutEngine::new().compute(&mut select, ROOM);
    nav(&mut select, WidgetIntent::MenuUp);
    LayoutEngine::new().compute(&mut select, ROOM);
    assert!(
        heca_grid_ui::area(&select, "B")
            .unwrap()
            .base()
            .presence
            .is_leaving()
    );
    assert_eq!(inset(&select), before);
}

#[test]
fn a_picker_uses_real_letters_after_tabs_membership_changes() {
    let names = heca_reactive::signal(vec!["A", "B", "C", "D"]);
    let chosen = heca_reactive::signal("A".to_owned());
    let tabs = Tabs::new().value(chosen).child(names.map(|name| {
        Choice::labeled(*name, *name)
            .area(*name)
            .disabled(*name == "B")
    }));
    let mut picker = heca_grid_ui::widgets::KeyHintGroup::new()
        .child(tabs)
        .open("tabs.pick");
    LayoutEngine::new().compute(&mut picker, ROOM);
    names.set(vec!["A", "B", "D"]);
    LayoutEngine::new().compute(&mut picker, ROOM);
    assert!(heca_grid_ui::fire_action(&picker, "tabs.pick"));
    picker.tick(0.0);
    let letter = heca_grid_ui::area(&picker, "D")
        .unwrap()
        .base()
        .hint_label
        .get_untracked()
        .unwrap();
    heca_grid_ui::dispatch(&mut picker, &Event::TextInput(letter));
    assert_eq!(chosen.get_untracked(), "D");
}

#[test]
fn a_letter_already_showing_cannot_pick_a_departing_tab() {
    let names = heca_reactive::signal(vec!["A", "B", "C"]);
    let chosen = heca_reactive::signal("A".to_owned());
    let tabs = Tabs::new().value(chosen).child(names.map(|name| {
        Choice::labeled(*name, *name)
            .key(*name)
            .area(*name)
            .animation(heca_grid_ui::Animation::Fade)
    }));
    let mut picker = heca_grid_ui::widgets::KeyHintGroup::new()
        .child(tabs)
        .open("tabs.pick");
    LayoutEngine::new().compute(&mut picker, ROOM);
    heca_grid_ui::node_with_key_mut(&mut picker, "B")
        .unwrap()
        .show();
    picker.tick(0.3);
    assert!(heca_grid_ui::fire_action(&picker, "tabs.pick"));
    picker.tick(0.0);
    let letter = heca_grid_ui::area(&picker, "B")
        .unwrap()
        .base()
        .hint_label
        .get_untracked()
        .unwrap();

    names.set(vec!["A", "C"]);
    heca_grid_ui::dispatch(&mut picker, &Event::TextInput(letter));
    assert_eq!(chosen.get_untracked(), "A");
}

#[test]
fn an_empty_transparent_widget_does_not_defer_tabs_navigation() {
    let names = heca_reactive::signal(vec!["A", "B"]);
    let chosen = heca_reactive::signal("A".to_owned());
    let mut tabs = Tabs::new()
        .child(names.map(|name| -> heca_grid_ui::WidgetModel {
            if *name == "empty" {
                heca_grid_ui::widgets::Visibility::new().into()
            } else {
                Choice::labeled(*name, *name).into()
            }
        }))
        .value(chosen);
    give_keyboard(&mut tabs);
    LayoutEngine::new().compute(&mut tabs, ROOM);
    nav(&mut tabs, WidgetIntent::ItemPrevious);

    names.set(vec!["A", "empty", "B"]);
    nav(&mut tabs, WidgetIntent::ItemNext);
    assert_eq!(chosen.get_untracked(), "B");
}

#[test]
fn a_boundary_arrow_does_not_commit_a_fallback_after_removal() {
    let names = heca_reactive::signal(vec!["A", "B", "C"]);
    let chosen = heca_reactive::signal("B".to_owned());
    let changes = Rc::new(RefCell::new(Vec::new()));
    let mut tabs = Tabs::new()
        .child(names.map(|name| Choice::labeled(*name, *name)))
        .value(chosen)
        .on_change({
            let changes = changes.clone();
            move |value| changes.borrow_mut().push(value)
        });
    give_keyboard(&mut tabs);
    LayoutEngine::new().compute(&mut tabs, ROOM);

    names.set(vec!["A", "C"]);
    nav(&mut tabs, WidgetIntent::ItemPrevious);
    assert_eq!(chosen.get_untracked(), "B");
    assert!(changes.borrow().is_empty());
}

#[test]
fn a_temporarily_missing_selected_option_does_not_lose_the_callers_value() {
    let names = heca_reactive::signal(vec!["A", "B"]);
    let chosen = heca_reactive::signal("B".to_owned());
    let mut select = Select::new()
        .child(names.map(|name| Choice::labeled(*name, *name)))
        .value(chosen);
    let text_is = |select: &Select, name| {
        common::paint(select, &Theme::default())
            .iter()
            .any(|command| matches!(command, DrawCommand::Text(text) if text.text == name))
    };
    LayoutEngine::new().compute(&mut select, ROOM);
    names.set(vec!["A"]);
    LayoutEngine::new().compute(&mut select, ROOM);
    assert!(text_is(&select, "A"));
    assert_eq!(chosen.get_untracked(), "B");
    names.set(vec!["A", "B"]);
    LayoutEngine::new().compute(&mut select, ROOM);
    assert!(text_is(&select, "B"));
}

#[test]
fn keyboard_navigation_skips_live_disabled_choices_in_both_controls() {
    let disabled = heca_reactive::signal(false);
    let tab_value = heca_reactive::signal("A".to_owned());
    let mut tabs = Tabs::new()
        .value(tab_value)
        .child(Choice::labeled("A", "A"))
        .child(Choice::labeled("B", "B").disabled(disabled))
        .child(Choice::labeled("C", "C"));
    let select_value = heca_reactive::signal("A".to_owned());
    let mut select = Select::new()
        .value(select_value)
        .child(Choice::labeled("A", "A"))
        .child(Choice::labeled("B", "B").disabled(disabled))
        .child(Choice::labeled("C", "C"));
    give_keyboard(&mut tabs);
    give_keyboard(&mut select);
    LayoutEngine::new().compute(&mut tabs, ROOM);
    LayoutEngine::new().compute(&mut select, ROOM);
    open(&mut select);
    LayoutEngine::new().compute(&mut select, ROOM);

    disabled.set(true);
    nav(&mut tabs, WidgetIntent::ItemNext);
    nav(&mut select, WidgetIntent::MenuDown);
    nav(&mut select, WidgetIntent::Activate);
    assert_eq!(
        (tab_value.get_untracked(), select_value.get_untracked()),
        ("C".into(), "C".into())
    );
}

#[test]
fn keyboard_navigation_and_commit_skip_hidden_choices() {
    let visible = heca_reactive::signal(true);
    let tab_value = heca_reactive::signal("A".to_owned());
    let mut tabs = Tabs::new()
        .value(tab_value)
        .child(Choice::labeled("A", "A"))
        .child(
            heca_grid_ui::widgets::Visibility::new()
                .visible(visible)
                .child(Choice::labeled("B", "B")),
        )
        .child(Choice::labeled("C", "C"));
    let select_value = heca_reactive::signal("A".to_owned());
    let mut select = Select::new()
        .value(select_value)
        .child(Choice::labeled("A", "A"))
        .child(Choice::labeled("B", "B").visible(visible))
        .child(Choice::labeled("C", "C"));
    give_keyboard(&mut tabs);
    give_keyboard(&mut select);
    LayoutEngine::new().compute(&mut tabs, ROOM);
    LayoutEngine::new().compute(&mut select, ROOM);
    open(&mut select);
    LayoutEngine::new().compute(&mut select, ROOM);
    nav(&mut select, WidgetIntent::MenuDown);

    visible.set(false);
    LayoutEngine::new().compute(&mut tabs, ROOM);
    nav(&mut tabs, WidgetIntent::ItemNext);
    nav(&mut select, WidgetIntent::Activate);
    assert_eq!(
        (tab_value.get_untracked(), select_value.get_untracked()),
        ("C".into(), "A".into())
    );
}

#[test]
fn keyboard_navigation_reaches_choices_through_a_widget_with_no_box_only() {
    let names = heca_reactive::signal(vec!["B", "C"]);
    let leading = || Choice::labeled("A", "A");
    let wrapped =
        || heca_grid_ui::FocusScope::new().child(names.map(|name| Choice::labeled(*name, *name)));
    let separate = || Flex::column().child(Choice::labeled("unrelated", "Unrelated"));
    let tab_value = heca_reactive::signal("A".to_owned());
    let mut tabs = Tabs::new()
        .value(tab_value)
        .child(leading())
        .child(separate())
        .child(wrapped());
    let select_value = heca_reactive::signal("A".to_owned());
    let mut select = Select::new()
        .value(select_value)
        .child(leading())
        .child(separate())
        .child(wrapped());
    give_keyboard(&mut tabs);
    give_keyboard(&mut select);
    let mut tab_layout = LayoutEngine::new();
    let mut select_layout = LayoutEngine::new();
    tab_layout.compute(&mut tabs, ROOM);
    select_layout.compute(&mut select, ROOM);
    open(&mut select);
    select_layout.compute(&mut select, ROOM);

    nav(&mut tabs, WidgetIntent::ItemNext);
    nav(&mut select, WidgetIntent::MenuDown);
    nav(&mut select, WidgetIntent::Activate);
    assert_eq!(
        (tab_value.get_untracked(), select_value.get_untracked()),
        ("B".into(), "B".into())
    );

    names.set(vec!["B", "D"]);
    tab_layout.compute(&mut tabs, ROOM);
    select_layout.compute(&mut select, ROOM);
    open(&mut select);
    select_layout.compute(&mut select, ROOM);
    nav(&mut tabs, WidgetIntent::ItemNext);
    nav(&mut select, WidgetIntent::MenuDown);
    nav(&mut select, WidgetIntent::Activate);
    assert_eq!(
        (tab_value.get_untracked(), select_value.get_untracked()),
        ("D".into(), "D".into())
    );
}

#[test]
fn a_letter_picks_a_tab_inside_a_widget_with_no_box() {
    let chosen = heca_reactive::signal("A".to_owned());
    let mut picker =
        heca_grid_ui::KeyHintGroup::new()
            .open("tabs.pick")
            .child(
                Tabs::new()
                    .value(chosen)
                    .child(heca_grid_ui::FocusScope::new().child([
                        Choice::labeled("A", "A"),
                        Choice::labeled("B", "B").area("B"),
                    ])),
            );
    LayoutEngine::new().compute(&mut picker, ROOM);
    assert!(heca_grid_ui::fire_action(&picker, "tabs.pick"));
    picker.tick(0.0);
    let letter = heca_grid_ui::area(&picker, "B")
        .and_then(|choice| choice.base().hint_label.get_untracked())
        .expect("the second choice is offered a letter");
    heca_grid_ui::dispatch(&mut picker, &Event::TextInput(letter));
    assert_eq!(chosen.get_untracked(), "B");
}

#[test]
fn enter_uses_the_same_eligible_cursor_as_the_highlight() {
    let disabled = heca_reactive::signal(false);
    let chosen = heca_reactive::signal("A".to_owned());
    let mut select = Select::new()
        .value(chosen)
        .child(Choice::labeled("A", "A"))
        .child(
            Choice::labeled("B", "First B")
                .area("first-b")
                .disabled(disabled),
        )
        .child(Choice::labeled("B", "Second B"));
    give_keyboard(&mut select);
    LayoutEngine::new().compute(&mut select, ROOM);
    open(&mut select);
    LayoutEngine::new().compute(&mut select, ROOM);
    let b = heca_grid_ui::area(&select, "first-b")
        .unwrap()
        .base()
        .bounds;
    heca_grid_ui::dispatch(
        &mut select,
        &Event::pointer_moved(Point::new(b.loc.x + b.size.w / 2., b.loc.y + b.size.h / 2.)),
    );
    disabled.set(true);

    nav(&mut select, WidgetIntent::Activate);
    assert_eq!(chosen.get_untracked(), "A");
}

#[test]
fn an_exiting_pending_view_does_not_block_the_remaining_choices() {
    let names = heca_reactive::signal(vec!["A", "B", "C"]);
    let chosen = heca_reactive::signal("A".to_owned());
    let tabs = |new_label| {
        heca_grid_ui::WidgetModel::new(Tabs::new().key("tabs").value(chosen).child(names.map(
            move |name| {
                let label = if *name == "B" { new_label } else { *name };
                LiveChoice::new(label)
                    .key(*name)
                    .area(*name)
                    .animation(heca_grid_ui::Animation::Fade)
            },
        )))
    };
    let mut before = tabs("B");
    give_keyboard(before.as_mut());
    LayoutEngine::new().compute(before.as_mut(), ROOM);
    heca_grid_ui::component::area_slot(before.base_mut(), "B")
        .unwrap()
        .show();
    before.tick(0.3);
    let mut after = tabs("Updated");
    assert!(heca_grid_ui::reconcile::carry_keyed(before, &mut after));

    names.set(vec!["A", "C"]);
    nav(after.as_mut(), WidgetIntent::ItemNext);
    assert!(
        heca_grid_ui::area(after.as_ref(), "B")
            .unwrap()
            .base()
            .presence
            .is_leaving()
    );
    assert_eq!(chosen.get_untracked(), "C");
}
