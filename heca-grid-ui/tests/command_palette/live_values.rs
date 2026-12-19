//! The palette's values the caller gives: the query, shared both ways, and the commands, a list
//! that may change.

use super::*;
use heca_grid_ui::{Command, CommandPalette, WidgetIntent};
use heca_reactive::{SignalGet as _, SignalUpdate as _};
use std::cell::Cell;
use std::rc::Rc;

/// **A text given after the caller's query signal is a prefill, not a new owner** — the caller's
/// signal shows it, then follows what is typed.
#[test]
fn a_prefill_after_the_callers_query_signal_keeps_it_following() {
    let ran = Rc::new(Cell::new(""));
    let (a, b) = (ran.clone(), ran.clone());
    let query = heca_reactive::signal(String::new());
    let mut p = CommandPalette::new()
        .query(query)
        .commands(vec![
            Command::new("Close pane", move || a.set("close")),
            Command::new("Split pane", move || b.set("split")),
        ])
        .query("clo")
        .default_open(true);
    assert_eq!(
        query.get_untracked(),
        "clo",
        "the prefill reaches the caller"
    );
    type_text(&mut p, "s");
    assert_eq!(
        query.get_untracked(),
        "clos",
        "typing still reaches the caller"
    );
    query.set(String::from("spl"));
    heca_grid_ui::dispatch(&mut p, &Event::Widget(WidgetIntent::Activate));
    assert_eq!(
        ran.get(),
        "split",
        "…and writing it is an edit the palette hears"
    );
}

/// **A list the caller changes is followed** — its rows are made again from the new commands, with
/// the palette open and never rebuilt.
#[test]
fn a_command_list_the_caller_changes_is_followed() {
    let ran = Rc::new(Cell::new(""));
    let (a, b) = (ran.clone(), ran.clone());
    let first = Command::new("Close pane", move || a.set("close"));
    let list = heca_reactive::signal(vec![first.clone()]);
    let mut p = CommandPalette::new().commands(list).default_open(true);
    list.set(vec![
        first,
        Command::new("Split pane", move || b.set("split")),
    ]);
    type_text(&mut p, "spl");
    heca_grid_ui::dispatch(&mut p, &Event::Widget(WidgetIntent::Activate));
    assert_eq!(
        ran.get(),
        "split",
        "the command added later is found and run"
    );
}
