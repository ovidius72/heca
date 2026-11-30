//! **What a bar host decides**, read off what it hands the shell: which items are in each part of
//! each bar, in what order, and with what share. Items are built by the shell, never here, so a test
//! item only has to say its name.

use super::*;
use crate::chrome::WidgetModel;
use crate::chrome::bars::{PlaceBarItem, bars};
use crate::providers::ChromeCtx;
use heca_grid_ui::widgets::Label;

/// An item that says its name, and optionally the order and share it was made with.
struct Named {
    id: &'static str,
    order: Option<Order>,
    flex: Option<f32>,
}

impl Named {
    fn new(id: &'static str) -> Self {
        Self {
            id,
            order: None,
            flex: None,
        }
    }
}

impl BarItem for Named {
    fn id(&self) -> &str {
        self.id
    }
    fn build(&self, _cx: &ChromeCtx<'_>) -> WidgetModel {
        Label::new(self.id).into()
    }
    fn order(&self) -> Option<Order> {
        self.order
    }
    fn flex(&self) -> Option<f32> {
        self.flex
    }
}

/// The ids in one part of one bar, in the order they are shown.
fn shown(host: &BarHost, bar: BarId, side: BarSide) -> Vec<String> {
    host.items(bar, side)
        .iter()
        .map(|slot| slot.item.id().to_string())
        .collect()
}

/// The placement `id` was resolved to, wherever it sits.
fn placement(host: &BarHost, bar: BarId, side: BarSide, id: &str) -> BarPlacement {
    host.items(bar, side)
        .into_iter()
        .find(|slot| slot.item.id() == id)
        .unwrap_or_else(|| panic!("{id} is not in {bar} {side}"))
        .placement
}

/// A host that has applied everything queued, with `entries` as the user's `[[bar_items]]`.
fn started(entries: &[BarItemEntry]) -> BarHost {
    let mut host = BarHost::new();
    host.mount_pending(entries);
    host
}

fn entry(id: &str) -> BarItemEntry {
    BarItemEntry {
        id: id.into(),
        ..Default::default()
    }
}

/// An item added to each part is shown there, parts and bars apart, in the order it was added.
#[test]
fn an_item_added_to_each_part_is_shown_there_in_order() {
    bars("bar.top")
        .start(|| Named::new("a"))
        .start(|| Named::new("b"))
        .center(|| Named::new("c"))
        .end(|| Named::new("d"));
    bars("bar.bottom").end(|| Named::new("e"));
    let host = started(&[]);
    assert_eq!(shown(&host, BarId::Top, BarSide::Start), ["a", "b"]);
    assert_eq!(shown(&host, BarId::Top, BarSide::Center), ["c"]);
    assert_eq!(shown(&host, BarId::Top, BarSide::End), ["d"]);
    assert_eq!(shown(&host, BarId::Bottom, BarSide::End), ["e"]);
    assert!(shown(&host, BarId::Bottom, BarSide::Start).is_empty());
}

/// `remove` takes an item out wherever it is, and `retain` keeps only what the rule says yes to.
#[test]
fn remove_and_retain_take_items_out() {
    bars("bar.top")
        .start(|| Named::new("a"))
        .center(|| Named::new("b"))
        .end(|| Named::new("c"));
    let mut host = started(&[]);
    bars("bar.top").remove("b");
    assert!(host.apply_pending(), "something was applied");
    assert_eq!(
        shown(&host, BarId::Top, BarSide::Center),
        Vec::<String>::new()
    );
    bars("bar.top").retain(|id| id != "c");
    host.apply_pending();
    assert_eq!(shown(&host, BarId::Top, BarSide::Start), ["a"]);
    assert!(shown(&host, BarId::Top, BarSide::End).is_empty());
    assert!(!host.apply_pending(), "nothing queued, nothing done");
}

/// `order` lands an item before, after or between the others — a list picks a slot between two
/// whole numbers without renumbering anyone — and ties keep the order they were added in.
#[test]
fn order_places_an_item_among_the_others_and_ties_keep_the_order_added() {
    bars("bar.top")
        .start(Named::new("a"))
        .start(Named::new("c").order(1))
        .start(Named::new("b").order("0 5"))
        .start(Named::new("first").order(-1))
        .start(Named::new("z"));
    let host = started(&[]);
    assert_eq!(
        shown(&host, BarId::Top, BarSide::Start),
        ["first", "a", "z", "b", "c"],
        "-1, then the two at 0 as added, then 0.5, then 1"
    );
}

/// Whoever adds an item says its share and order on it, and that beats the item's own.
#[test]
fn the_placers_order_and_flex_win_over_the_items_own() {
    let own = Named {
        id: "a",
        order: Some(Order::from(5)),
        flex: Some(1.0),
    };
    bars("bar.top").start(own.order(2).flex(3.0));
    let host = started(&[]);
    let at = placement(&host, BarId::Top, BarSide::Start, "a");
    assert_eq!(at.order, Some(Order::from(2)));
    assert_eq!(at.flex, Some(3.0));
}

/// The user's `[[bar_items]]` says where an item goes and beats what the code said; `"none"`
/// hides it without taking it out, so a reload that drops the entry brings it back.
#[test]
fn the_users_entry_moves_an_item_and_none_hides_it() {
    bars("bar.top").start(Named::new("a").order(5).flex(1.0));
    bars("bar.top").center(|| Named::new("b"));
    let mut host = started(&[
        BarItemEntry {
            id: "a".into(),
            location: Some("bar.bottom".into()),
            side: Some("end".into()),
            order: Some(1),
            flex: Some(2.0),
        },
        BarItemEntry {
            location: Some("none".into()),
            ..entry("b")
        },
    ]);
    assert!(
        shown(&host, BarId::Top, BarSide::Start).is_empty(),
        "moved away"
    );
    let at = placement(&host, BarId::Bottom, BarSide::End, "a");
    assert_eq!(
        (at.order, at.flex),
        (Some(Order::from(1)), Some(2.0)),
        "the user's own order and flex"
    );
    assert!(
        shown(&host, BarId::Top, BarSide::Center).is_empty(),
        "none hides it"
    );

    host.reload(&[]);
    assert_eq!(
        shown(&host, BarId::Top, BarSide::Center),
        ["b"],
        "the entry is gone: it is back"
    );
    assert_eq!(shown(&host, BarId::Top, BarSide::Start), ["a"]);
}

/// A change the RPC asked for beats the user's entry, and a hidden item comes back with `Place`.
#[test]
fn an_rpc_edit_beats_the_users_entry_and_hide_and_place_undo_each_other() {
    bars("bar.top").start(|| Named::new("a"));
    let mut host = started(&[BarItemEntry {
        side: Some("end".into()),
        ..entry("a")
    }]);
    assert_eq!(
        shown(&host, BarId::Top, BarSide::End),
        ["a"],
        "the user's part"
    );

    host.apply_edit(BarEdit::Place {
        id: "a".into(),
        bar: BarId::Bottom,
        side: BarSide::Center,
        order: Some(Order::from(4)),
        flex: None,
    })
    .expect("a known item");
    assert_eq!(
        shown(&host, BarId::Bottom, BarSide::Center),
        ["a"],
        "the RPC's part"
    );
    assert_eq!(
        placement(&host, BarId::Bottom, BarSide::Center, "a").order,
        Some(Order::from(4))
    );

    host.apply_edit(BarEdit::Hide { id: "a".into() }).unwrap();
    assert!(shown(&host, BarId::Bottom, BarSide::Center).is_empty());
    host.apply_edit(BarEdit::Place {
        id: "a".into(),
        bar: BarId::Top,
        side: BarSide::Start,
        order: None,
        flex: None,
    })
    .unwrap();
    assert_eq!(shown(&host, BarId::Top, BarSide::Start), ["a"], "put back");
}

/// An id no item has is answered with the items there are, and nothing changes.
#[test]
fn an_edit_naming_no_item_says_which_items_there_are() {
    bars("bar.top").start(|| Named::new("a"));
    let mut host = started(&[]);
    let error = host
        .apply_edit(BarEdit::Hide { id: "clcok".into() })
        .expect_err("no such item");
    assert!(error.contains("clcok") && error.contains('a'), "{error}");
    assert_eq!(shown(&host, BarId::Top, BarSide::Start), ["a"]);
}

/// An item taken out by a door can be put back by `Place`, made again from the recipe it came from.
#[test]
fn an_item_a_door_took_out_comes_back_from_its_recipe() {
    bars("bar.top").start(|| Named::new("a"));
    let mut host = started(&[]);
    bars("bar.top").remove("a");
    host.apply_pending();
    assert!(shown(&host, BarId::Top, BarSide::Start).is_empty());
    host.apply_edit(BarEdit::Place {
        id: "a".into(),
        bar: BarId::Bottom,
        side: BarSide::End,
        order: None,
        flex: None,
    })
    .expect("a recipe was seen for it");
    assert_eq!(shown(&host, BarId::Bottom, BarSide::End), ["a"]);
}

/// The arrangement the window watches changes when an item moves, and not otherwise — so a move by
/// any path rebuilds the chrome, and an idle frame does not.
#[test]
fn the_arrangement_changes_when_an_item_moves_and_only_then() {
    use std::collections::hash_map::DefaultHasher;
    let hash = |host: &BarHost| {
        let mut hasher = DefaultHasher::new();
        host.arrangement(&mut hasher);
        hasher.finish()
    };
    bars("bar.top")
        .start(|| Named::new("a"))
        .end(|| Named::new("b"));
    let mut host = started(&[]);
    let before = hash(&host);
    assert_eq!(hash(&host), before, "nothing moved");
    host.apply_edit(BarEdit::Place {
        id: "a".into(),
        bar: BarId::Top,
        side: BarSide::Center,
        order: None,
        flex: None,
    })
    .unwrap();
    assert_ne!(hash(&host), before, "a moved");
    let moved = hash(&host);
    host.reload(&[BarItemEntry {
        flex: Some(2.0),
        ..entry("b")
    }]);
    assert_ne!(hash(&host), moved, "a share changed by a reload");
}
