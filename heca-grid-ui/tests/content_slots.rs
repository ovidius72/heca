//! Where a caller's children go (HTML `<slot>` / `<slot name="..">`) and a part that leaves the
//! layout while it holds nothing (CSS `:empty { display: none }`).

use heca_grid_ui::builders::{MapChildren as _, Parent, PlaceExt, PresenceExt};
use heca_grid_ui::component::Base;
use heca_grid_ui::prelude::*;
use heca_grid_ui::{Component, LayoutEngine, Size, WidgetModel};
use heca_reactive::{SignalUpdate as _, signal};

const INSIDE: &str = "inside";
const END: &str = "end";

/// A card holding a body and an end row of its own, and saying where its callers' children go.
struct Card {
    base: Base,
}

impl Card {
    fn new() -> Self {
        Self {
            base: Base::new()
                .child([
                    WidgetModel::new(Flex::column().area(INSIDE)),
                    WidgetModel::new(Flex::row().area(END)),
                ])
                .content_area(INSIDE)
                .named_content_area("end", END),
        }
    }
}

impl Component for Card {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl Parent for Card {}

fn part<'a>(card: &'a Card, area: &str) -> &'a dyn Component {
    heca_grid_ui::component::area(card, area).expect("the card's own part")
}

/// **A caller's children land in the part the card names**, never beside it.
#[test]
fn children_go_in_the_default_slot() {
    let card = Card::new().child([Label::new("one"), Label::new("two")]);
    assert_eq!(part(&card, INSIDE).base().children.len(), 2);
    assert_eq!(
        card.base().children.len(),
        2,
        "the card keeps only its own two parts"
    );
}

/// **A named slot is filled through the same door**, and only it.
#[test]
fn children_for_a_named_slot_go_in_its_part() {
    let card = Card::new()
        .child(Label::new("body"))
        .child_in_slot("end", Label::new("done"));
    assert_eq!(part(&card, END).base().children.len(), 1);
    assert_eq!(part(&card, INSIDE).base().children.len(), 1);
}

/// **A part hidden while empty follows its children** — a list that fills brings it in, one that
/// empties takes it out, on the next layout.
#[test]
fn a_part_hidden_while_empty_follows_its_children() {
    let items = signal(Vec::<&'static str>::new());
    let mut root = Flex::column().child(
        Flex::row()
            .area("list")
            .hidden_while_empty(true)
            .child(items.map(|item: &&'static str| Label::new(*item))),
    );
    let list_hidden = |root: &Flex| {
        heca_grid_ui::component::area(root, "list")
            .expect("the list")
            .base()
            .style
            .layout
            .hidden
    };
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 200.0));
    assert!(list_hidden(&root), "empty: out of the layout");
    items.set(vec!["a", "b"]);
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 200.0));
    assert!(!list_hidden(&root), "filled: back in");
    items.set(Vec::new());
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 200.0));
    assert!(list_hidden(&root), "emptied: out again");
}

/// A toolbar whose own ⋮ stays after whatever its callers add.
struct Toolbar {
    base: Base,
}

const MORE: &str = "more";

impl Toolbar {
    fn new() -> Self {
        Self {
            base: Base::new()
                .child(WidgetModel::new(Label::new("⋮").area(MORE)))
                .content_before(MORE),
        }
    }
}

impl Component for Toolbar {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl Parent for Toolbar {}

/// The words of `toolbar`'s children, in tree order.
fn words(toolbar: &Toolbar) -> Vec<String> {
    toolbar
        .base()
        .children
        .iter()
        .filter_map(|c| c.text_summary())
        .collect()
}

/// **A caller's children go before the widget's own part** — added one by one, a list that follows
/// a value among them, and the part is still last in the tree: Tab and the picker's letters reach
/// it after them.
#[test]
fn children_go_before_the_part_the_slot_precedes() {
    let items = signal(vec![String::from("b")]);
    let mut toolbar = Toolbar::new()
        .child(Label::new("a"))
        .child(items.map(|word| Label::new(word.clone())))
        .child(Label::new("c"));
    LayoutEngine::new().compute(&mut toolbar, Size::new(400.0, 40.0));
    assert_eq!(words(&toolbar), ["a", "b", "c", "⋮"]);
    items.set(vec![String::from("b"), String::from("b2")]);
    LayoutEngine::new().compute(&mut toolbar, Size::new(400.0, 40.0));
    assert_eq!(
        words(&toolbar),
        ["a", "b", "b2", "c", "⋮"],
        "the list grows where it was given, and the ⋮ stays last"
    );
}

/// **A list of the widget's own after the part keeps following its value** when a caller's
/// children are put in before the part — its place moves with what was added.
#[test]
fn an_own_list_after_the_part_still_follows_its_value() {
    let tail = signal(vec![String::from("x")]);
    let mut toolbar = Toolbar {
        base: Base::new()
            .child(WidgetModel::new(Label::new("⋮").area(MORE)))
            .child(tail.map(|word| Label::new(word.clone())))
            .content_before(MORE),
    }
    .child(Label::new("a"));
    LayoutEngine::new().compute(&mut toolbar, Size::new(400.0, 40.0));
    assert_eq!(words(&toolbar), ["a", "⋮", "x"]);
    tail.set(vec![String::from("x"), String::from("y")]);
    LayoutEngine::new().compute(&mut toolbar, Size::new(400.0, 40.0));
    assert_eq!(words(&toolbar), ["a", "⋮", "x", "y"]);
}
