use super::*;
use crate::builders::{IdentityExt, Parent};
use crate::component::Component;
use crate::widgets::{Flex, Label};
use crate::{LayoutEngine, Size};
use heca_reactive::{SignalUpdate, signal};

fn frame(root: &mut Flex) {
    LayoutEngine::new().compute(root, Size::new(300.0, 300.0));
}

fn keys(root: &Flex) -> Vec<String> {
    root.base()
        .children
        .iter()
        .map(|c| c.base().key.clone().unwrap_or_default())
        .collect()
}

fn mark_all(root: &mut Flex) {
    for child in root.base_mut().children.iter_mut() {
        child.base_mut().set_hidden(true);
    }
}

fn kept(root: &Flex, at: usize) -> bool {
    root.base().children[at].base().style.layout.hidden
}

fn items(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

fn row(name: &str) -> Label {
    Label::new(name).key(name)
}

#[test]
fn a_discarded_list_no_longer_reads_the_source_or_requests_frames() {
    let source = signal(items(&["a"]));
    let reads = Rc::new(Cell::new(0));
    let seen = reads.clone();
    let mut list = Flex::column().child(BoundChildren::new(
        move || {
            seen.set(seen.get() + 1);
            source.get()
        },
        |name| row(name),
    ));
    frame(&mut list);
    source.set(items(&["b"]));
    frame(&mut list);
    assert_eq!(keys(&list), ["b"]);
    drop(list);
    let before = reads.get();
    source.set(items(&["c"]));
    assert_eq!(reads.get(), before, "the reader outlived its container");
}

#[test]
fn a_keyed_child_can_read_its_item_during_teardown_of_the_whole_list() {
    #[crate::view]
    #[derive(PartialEq)]
    struct Entry {
        item: Signal<String>,
        last: Rc<RefCell<Option<String>>>,
    }

    #[crate::lifecycle]
    impl Entry {
        fn on_unmount(&self) {
            *self.last.borrow_mut() = self.item.try_get_untracked();
        }
    }

    impl crate::component::View for Entry {
        fn render(&self) -> impl Component {
            Label::new(self.item)
        }
    }

    let input = signal(items(&["mounted"]));
    let last = Rc::new(RefCell::new(None));
    let recorded = last.clone();
    let mut list = Flex::column().child(input.keyed(String::clone, move |item| {
        Entry::new(item, recorded.clone())
    }));
    frame(&mut list);
    drop(list);
    assert_eq!(last.borrow().as_deref(), Some("mounted"));
}

/// **A list that changed asks for a layout** — put in step by a frame's tick, between two
/// layouts, its new child has no box until the tree is laid out again.
#[test]
fn a_list_put_in_step_between_layouts_asks_for_a_layout() {
    use crate::FrameWalk as _;
    let source = signal(items(&["a"]));
    let mut root = Flex::column().child(source.map(|name: &String| row(name)));
    frame(&mut root);
    let _ = crate::component::take_needs_layout(&root);
    source.set(items(&["a", "b"]));
    root.tick(0.0);
    assert!(
        crate::component::take_needs_layout(&root),
        "the new child asks for its box"
    );
}

/// **The children follow the value**: added, removed and moved, with every unchanged one kept.
#[test]
fn the_children_follow_the_value_and_unchanged_ones_are_kept() {
    let source = signal(items(&["a", "b", "c"]));
    let mut root = Flex::column().child(source.map(|name: &String| row(name)));
    frame(&mut root);
    assert_eq!(keys(&root), ["a", "b", "c"]);
    mark_all(&mut root);

    source.set(items(&["c", "a", "d"]));
    frame(&mut root);
    assert_eq!(
        keys(&root),
        ["c", "a", "d"],
        "b removed, d added, c moved first"
    );
    assert!(
        kept(&root, 0) && kept(&root, 1),
        "c and a are the same widgets, moved"
    );
    assert!(!kept(&root, 2), "d is new");
}

/// **An optional live list**: `Some` follows its value like any bound list, `None` attaches
/// nothing — and the children around it are untouched either way.
#[test]
fn an_optional_live_list_is_a_child_or_nothing() {
    let source = signal(items(&["a"]));
    let present: Option<Signal<Vec<String>>> = Some(source);
    let absent: Option<Signal<Vec<String>>> = None;
    let mut root = Flex::column()
        .child(Label::new("head").key("head"))
        .child(present.map(|list| list.map(|name: &String| row(name))))
        .child(absent.map(|list| list.map(|name: &String| row(name))))
        .child(Label::new("foot").key("foot"));
    frame(&mut root);
    assert_eq!(keys(&root), ["head", "a", "foot"]);
    source.set(items(&["a", "b"]));
    frame(&mut root);
    assert_eq!(
        keys(&root),
        ["head", "a", "b", "foot"],
        "the present one still follows its value"
    );
}

/// **An item whose data changed is a new item.**
#[test]
fn a_changed_item_is_made_again() {
    let source = signal(items(&["a", "b"]));
    let mut root = Flex::column().child(source.map(|name: &String| row(name)));
    frame(&mut root);
    mark_all(&mut root);
    source.set(items(&["a", "b2"]));
    frame(&mut root);
    assert!(kept(&root, 0));
    assert!(!kept(&root, 1), "b2 is not b");
}

/// **The value's children sit among the container's own** — in the place they were added, with
/// the children written before and after them left alone.
#[test]
fn the_children_sit_between_the_ones_written_around_them() {
    let source = signal(items(&["a"]));
    let mut root = Flex::column()
        .child(Label::new("head").key("head"))
        .child(source.map(|name: &String| row(name)))
        .child(Label::new("foot").key("foot"));
    frame(&mut root);
    assert_eq!(keys(&root), ["head", "a", "foot"]);
    source.set(items(&["a", "b", "c"]));
    frame(&mut root);
    assert_eq!(keys(&root), ["head", "a", "b", "c", "foot"]);
    source.set(Vec::new());
    frame(&mut root);
    assert_eq!(keys(&root), ["head", "foot"]);
}

/// **The very next frame shows the change** — the container asks for a layout pass itself, so
/// nothing else has to happen first (a second click once did).
#[test]
fn the_next_frame_asks_for_layout_and_shows_the_change() {
    let source = signal(items(&["a"]));
    let mut root = Flex::column().child(source.map(|name: &String| row(name)));
    frame(&mut root);
    assert!(!crate::component::take_needs_layout(&root));
    source.set(items(&["a", "b"]));
    assert!(
        crate::component::take_needs_layout(&root),
        "a changed value asks for a layout pass"
    );
    frame(&mut root);
    assert_eq!(keys(&root), ["a", "b"]);
}

/// **A keyed child is made once and follows its data in place** — a row whose data changes is
/// the same widget (its state kept), a new key mounts a child and a gone key unmounts one, and
/// the children follow the list's order.
#[test]
fn a_keyed_child_is_made_once_follows_its_data_and_mounts_and_unmounts_with_its_key() {
    #[derive(Clone, PartialEq)]
    struct Item {
        id: &'static str,
        text: &'static str,
    }
    #[crate::view]
    #[derive(PartialEq)]
    struct ItemRow {
        id: &'static str,
        text: crate::builders::LiveValue<String>,
        gone: Rc<RefCell<Vec<&'static str>>>,
    }
    #[crate::lifecycle]
    impl ItemRow {
        fn on_unmount(&self) {
            self.gone.borrow_mut().push(self.id);
        }
    }
    impl crate::component::View for ItemRow {
        fn render(&self) -> impl Component {
            Label::new(self.text.clone())
        }
    }
    let item = |id, text| Item { id, text };
    let source = signal(vec![item("a", "one"), item("b", "two")]);
    let made = Rc::new(Cell::new(0));
    let gone = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let mut root = Flex::column().child(source.keyed(|i: &Item| i.id, {
        let (made, gone) = (made.clone(), gone.clone());
        move |value: Signal<Item>| {
            made.set(made.get() + 1);
            let id = value.get_untracked().id;
            ItemRow::new(id, move || value.get().text.to_string(), gone.clone()).key(id)
        }
    }));
    frame(&mut root);
    assert_eq!(keys(&root), ["a", "b"]);
    assert_eq!(made.get(), 2);
    mark_all(&mut root);

    source.set(vec![item("b", "TWO"), item("a", "one"), item("c", "three")]);
    frame(&mut root);
    assert_eq!(keys(&root), ["b", "a", "c"], "c added, b moved first");
    assert_eq!(
        made.get(),
        3,
        "only c is made; b changed its data and stayed"
    );
    assert!(
        kept(&root, 0) && kept(&root, 1),
        "b and a are the same widgets"
    );
    assert_eq!(
        root.base().children[0].text_summary().as_deref(),
        Some("TWO"),
        "b follows its new data in place"
    );

    source.set(vec![item("c", "three")]);
    frame(&mut root);
    assert_eq!(keys(&root), ["c"]);
    let mut unmounted = gone.borrow().clone();
    unmounted.sort();
    assert_eq!(unmounted, ["a", "b"], "the gone keys unmount");
}

/// **Two items sharing a key each get a child of their own** — never one child for both.
#[test]
fn two_items_sharing_a_key_each_get_their_own_child() {
    let source = signal(items(&["a", "a"]));
    let mut root = Flex::column().child(source.keyed(
        |name: &String| name.clone(),
        |value| Label::new(move || value.get()),
    ));
    frame(&mut root);
    assert_eq!(root.base().children.len(), 2, "one child per item");
}

/// **A key that leaves frees its values** — the item value and whatever its child made: a list
/// that churns for hours does not grow the reactive runtime.
#[test]
fn a_key_that_leaves_frees_its_values() {
    let source = signal(items(&["a"]));
    let seen: Rc<RefCell<Vec<Signal<String>>>> = Rc::new(RefCell::new(Vec::new()));
    let mut root = Flex::column().child(source.keyed(|name: &String| name.clone(), {
        let seen = seen.clone();
        move |value: Signal<String>| {
            seen.borrow_mut().push(value);
            // Something the child makes of its own, in the key's scope too.
            seen.borrow_mut().push(signal(String::new()));
            Label::new(move || value.get())
        }
    }));
    frame(&mut root);
    for round in 0..50 {
        source.set(items(&[if round % 2 == 0 { "b" } else { "a" }]));
        frame(&mut root);
    }
    let seen = seen.borrow();
    let alive = seen
        .iter()
        .filter(|value| heca_reactive::SignalGet::try_get_untracked(*value).is_some())
        .count();
    assert_eq!(
        alive,
        2,
        "only the shown key's two values are alive, of {}",
        seen.len()
    );
}

/// A toast per key: a child with an arrival and an exit of its own.
fn toasts(items: Signal<Vec<u64>>) -> Flex {
    use crate::builders::MapChildren as _;
    Flex::column().child(items.keyed(
        |n| *n,
        |n| {
            let name = format!("t{}", n.get_untracked());
            crate::widgets::Toast::info(name.clone()).key(name)
        },
    ))
}

fn presence_of(root: &Flex, key: &str) -> Option<(bool, bool)> {
    crate::node_with_key(root, key)
        .and_then(|c| c.presence().map(|p| (p.is_open(), p.is_leaving())))
}

/// **A child whose key left plays its exit where it stood, then goes**; one that arrives later
/// plays its arrival; the first fill is simply there.
#[test]
fn a_keyed_child_plays_its_exit_and_a_later_one_its_arrival() {
    use crate::FrameWalk as _;
    let items = signal(vec![1u64]);
    let mut column = toasts(items);
    let step = |column: &mut Flex| {
        let moving = column.tick(crate::testing::FRAME_SECONDS);
        crate::testing::frame(column, Size::new(300.0, 600.0));
        moving
    };
    step(&mut column);
    assert!(
        !step(&mut column),
        "the first fill is simply there: nothing moves"
    );

    items.set(vec![1, 2]);
    step(&mut column);
    assert!(
        step(&mut column),
        "the toast that arrived plays its arrival"
    );
    crate::testing::settle(|| step(&mut column));

    items.set(vec![2]);
    step(&mut column);
    assert_eq!(
        presence_of(&column, "t1"),
        Some((false, true)),
        "the gone key's toast is still there, leaving"
    );
    assert_eq!(keys(&column), ["t1", "t2"], "where it stood");
    crate::testing::settle(|| step(&mut column));
    assert_eq!(keys(&column), ["t2"], "and goes once its exit has played");
}

#[test]
fn returning_during_exit_reopens_the_same_child_alongside_new_siblings() {
    use crate::FrameWalk as _;
    let items = signal(vec![1, 2]);
    let mut list = toasts(items);
    let frame = |list: &mut Flex| {
        list.tick(crate::testing::FRAME_SECONDS);
        crate::testing::frame(list, Size::new(300., 600.));
    };
    frame(&mut list);
    let id = crate::node_with_key(&list, "t1").unwrap().base().focus_id();
    items.set(vec![2]);
    frame(&mut list);
    assert_eq!(presence_of(&list, "t1"), Some((false, true)));
    items.set(vec![2, 1, 3]);
    frame(&mut list);
    assert_eq!(keys(&list), ["t2", "t1", "t3"]);
    assert_eq!(presence_of(&list, "t1"), Some((true, false)));
    assert_eq!(
        crate::node_with_key(&list, "t1").unwrap().base().focus_id(),
        id
    );
}
