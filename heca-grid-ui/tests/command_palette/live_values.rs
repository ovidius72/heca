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

#[test]
fn rebinding_open_cancels_the_old_palettes_queued_close() {
    let first = heca_reactive::signal(true);
    let current = heca_reactive::signal(true);
    let query = heca_reactive::signal(String::new());
    let mut palette = CommandPalette::new().open(first).query(query);
    type_text(&mut palette, "work");
    first.set(false);
    let mut palette = palette.open(current);

    type_text(&mut palette, "space");

    assert_eq!(query.get_untracked(), "workspace");
}

#[test]
fn rebinding_open_ignores_later_closures_of_the_old_signal() {
    let first = heca_reactive::signal(true);
    let current = heca_reactive::signal(true);
    let query = heca_reactive::signal(String::new());
    let mut palette = CommandPalette::new().open(first).open(current).query(query);
    type_text(&mut palette, "work");
    first.set(false);

    type_text(&mut palette, "space");

    assert_eq!(query.get_untracked(), "workspace");
}

#[test]
fn rebinding_open_to_closed_finishes_the_reset() {
    let first = heca_reactive::signal(false);
    let query = heca_reactive::signal(String::new());
    let mut palette = CommandPalette::new().open(first).query(query);
    first.set(true);
    type_text(&mut palette, "work");
    first.set(false);
    let mut palette = palette.open(heca_reactive::signal(false));

    type_text(&mut palette, "ignored");

    assert_eq!(query.get_untracked(), "");
}

#[test]
fn rebinding_a_palette_that_never_opened_preserves_its_prefill() {
    let open = heca_reactive::signal(false);
    let query = heca_reactive::signal(String::new());
    let mut palette = CommandPalette::new()
        .open(heca_reactive::signal(false))
        .query(query)
        .query("prefill")
        .open(open);

    type_text(&mut palette, "ignored");

    assert_eq!(query.get_untracked(), "prefill");
}

#[test]
fn closing_a_palette_born_open_clears_its_prefill_before_first_input() {
    let open = heca_reactive::signal(true);
    let query = heca_reactive::signal(String::new());
    let mut palette = CommandPalette::new()
        .open(open)
        .query(query)
        .query("prefill");

    open.set(false);
    type_text(&mut palette, "ignored");

    assert_eq!(query.get_untracked(), "");
}

#[test]
fn rebinding_a_palette_born_open_to_closed_clears_its_prefill() {
    let first = heca_reactive::signal(true);
    let query = heca_reactive::signal(String::new());
    let palette = CommandPalette::new()
        .open(first)
        .query(query)
        .query("prefill");
    first.set(false);
    let mut palette = palette.open(heca_reactive::signal(false));

    type_text(&mut palette, "ignored");

    assert_eq!(query.get_untracked(), "");
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct SearchPage {
    query: heca_reactive::Signal<String>,
    result: heca_reactive::Signal<Option<String>>,
}

impl heca_grid_ui::component::View for SearchPage {
    fn render(&self) -> impl Component {
        live_palette(self.query, self.result)
    }
}

fn live_palette(
    query: heca_reactive::Signal<String>,
    result: heca_reactive::Signal<Option<String>>,
) -> CommandPalette {
    CommandPalette::new()
        .query(query)
        .commands(move || {
            let term = query.get();
            vec![Command::new(format!("path/{term}"), move || {
                result.set(Some(term.clone()))
            })]
        })
        .default_open(true)
}

#[test]
fn a_newly_inserted_palette_filters_before_the_first_layout_of_its_rows() {
    use heca_reactive::signal;
    for in_view in [false, true] {
        let shown = signal(Vec::<usize>::new());
        let query = signal(String::new());
        let result = signal(None);
        let mut page = Flex::column().child(shown.map(move |_| {
            if in_view {
                WidgetModel::new(SearchPage::new(query, result))
            } else {
                WidgetModel::new(live_palette(query, result))
            }
        }));
        LayoutEngine::new().compute(&mut page, Size::new(700., 500.));
        shown.set(vec![1]);
        type_text(&mut page, "new");
        heca_grid_ui::dispatch(&mut page, &Event::Widget(WidgetIntent::Activate));
        assert_eq!(result.get_untracked().as_deref(), Some("new"));
    }
}

#[test]
fn removing_a_palette_releases_its_command_source_even_if_retained() {
    use heca_reactive::signal;
    let input = signal(0);
    let reads = Rc::new(Cell::new(0));
    let counted = reads.clone();
    let mut page = Flex::column().child(CommandPalette::new().commands(move || {
        counted.set(counted.get() + 1);
        vec![Command::new(input.get().to_string(), || {})]
    }));
    let room = Size::new(420., 300.);
    frame(&mut page, room);
    let before = reads.get();
    input.set(1);
    frame(&mut page, room);
    assert!(reads.get() > before);
    let retained = heca_grid_ui::unmount_child(&mut page, 0).unwrap();
    let after = reads.get();
    input.set(2);
    frame(&mut page, room);
    assert_eq!(reads.get(), after);
    drop(retained);
}

#[test]
fn a_moved_palette_follows_the_command_identity_in_the_new_order() {
    use heca_reactive::signal;
    let result = signal(None);
    let open = signal(true);
    let page = |side: &'static str, order: [&'static str; 2]| {
        let commands = order
            .into_iter()
            .map(|name| Command::new(name, move || result.set(Some((side, name)))))
            .collect::<Vec<_>>();
        WidgetModel::new(
            Flex::column().child(
                Flex::row().key(side).child(
                    CommandPalette::new()
                        .key("quality")
                        .commands(commands)
                        .open(open),
                ),
            ),
        )
    };
    let mut layout = LayoutEngine::new();
    let room = Size::new(460., 310.);
    let mut before = page("left", ["low", "high"]);
    layout.compute(before.as_mut(), room);
    heca_grid_ui::dispatch(before.as_mut(), &Event::Widget(WidgetIntent::MenuDown));
    layout.compute(before.as_mut(), room);
    let mut after = page("right", ["high", "low"]);
    assert!(heca_grid_ui::reconcile::carry_keyed(before, &mut after));
    layout.compute(after.as_mut(), room);
    heca_grid_ui::dispatch(after.as_mut(), &Event::Widget(WidgetIntent::Activate));
    assert_eq!(result.get_untracked(), Some(("right", "high")));
}
