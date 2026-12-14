//! How `Select` and `Tabs` hold their options: real `Choice` children, found by type at each
//! layout — also from a list that changes — and a value that is the chosen option's `value`.

use super::*;
use heca_grid_ui::WidgetIntent;
use heca_reactive::{SignalGet as _, SignalUpdate as _};

const ROOM: Size = Size::new(600.0, 300.0);

fn nav(widget: &mut dyn Component, intent: WidgetIntent) {
    heca_grid_ui::dispatch(widget, &Event::Widget(intent));
}

fn open(sel: &mut Select) {
    heca_grid_ui::dispatch(
        &mut *sel,
        &Event::Key {
            key: GridKey::Enter,
            pressed: true,
        },
    );
}

/// **A value naming no option is the first option** — shown, and written where the widget may write
/// it, so a form reading the value reads what the user sees (a `<select>`'s value is never empty).
#[test]
fn a_value_naming_no_option_becomes_the_first_option() {
    let chosen = heca_reactive::signal(String::new());
    let mut sel = Select::from(["LOW", "HIGH"]).value(chosen);
    LayoutEngine::new().compute(&mut sel, ROOM);
    assert_eq!(chosen.get_untracked(), "LOW", "a select");

    let chosen = heca_reactive::signal(String::from("gone"));
    let mut tabs = Tabs::from(["FILES", "LOG"]).value(chosen);
    LayoutEngine::new().compute(&mut tabs, ROOM);
    assert_eq!(chosen.get_untracked(), "FILES", "a tab strip");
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

/// **A tab inside a transparent wrapper is still a tab** — the strip finds its options by type,
/// not by where they sit.
#[test]
fn a_tab_inside_a_transparent_wrapper_is_still_a_tab() {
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
