//! An item group: its rows fold away while it is closed, and a click on its header writes the new
//! state into the caller's value and sends the caller's action with it.

use heca_reactive::{SignalGet as _, SignalUpdate as _};

mod common;
use common::click_at;
use heca_grid_ui::prelude::*;
use heca_grid_ui::{ItemGroup, LayoutEngine, Point, PointerButton, Size};
use heca_view::{Intent, PropValue};

fn row() -> Row {
    Row::new()
        .variant(RowVariant::List)
        .child(Label::new("row"))
}

#[test]
fn a_closed_group_takes_its_rows_out_of_the_layout() {
    let open = heca_reactive::signal(true);
    let mut group = ItemGroup::new("GROUP").open(open).child(row()).child(row());
    LayoutEngine::new().compute(&mut group, Size::new(200.0, 400.0));
    let expanded_h = group.base().bounds.size.h;

    open.set(false);
    LayoutEngine::new().compute(&mut group, Size::new(200.0, 400.0));
    let collapsed_h = group.base().bounds.size.h;
    assert!(
        collapsed_h < expanded_h,
        "closed group is shorter ({collapsed_h} < {expanded_h})"
    );
}

#[test]
fn a_click_on_the_header_folds_the_callers_value_and_sends_its_action() {
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Intent>::new()));
    let sink = sent.clone();
    heca_grid_ui::intent::install_intent_sink(move |intent| sink.borrow_mut().push(intent));
    let open = heca_reactive::signal(true);
    let mut group = ItemGroup::new("GROUP")
        .open(open)
        .on_toggle(Intent::new("fold"))
        .child(row());
    LayoutEngine::new().compute(&mut group, Size::new(200.0, 400.0));

    // The header is the group's first line: a point just inside its top-left corner is on it.
    let at = group.base().bounds.loc;
    click_at(
        &mut group,
        Point::new(at.x + 2.0, at.y + 2.0),
        PointerButton::Left,
    );

    assert!(
        !open.get_untracked(),
        "the fold is written into the caller's value"
    );
    assert_eq!(
        sent.borrow().last(),
        Some(&Intent::new("fold").arg("expanded", PropValue::Bool(false))),
        "the action goes with the new state",
    );
}
