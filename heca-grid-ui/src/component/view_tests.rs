//! A component's `render()`: once per mount, again only for new properties, keyed children kept,
//! and no live value read inside it.

use std::cell::Cell;

use heca_reactive::{Signal, SignalGet, SignalUpdate, SignalWith, signal};

use crate::builders::{IdentityExt, IntoComponent, Parent, PresenceExt};
use crate::component::{Base, Component, Mounted, View};
use crate::widgets::{Flex, Label};
use crate::{LayoutEngine, Size, WidgetModel};

thread_local! {
    static RENDERS: Cell<u32> = const { Cell::new(0) };
}

/// A card that counts its renders and shows its title, with a name line kept by its key.
#[crate::view]
#[derive(PartialEq)]
struct Card {
    title: String,
    name: Signal<String>,
}

impl View for Card {
    fn render(&self) -> impl Component {
        RENDERS.with(|renders| renders.set(renders.get() + 1));
        let name = self.name;
        Flex::column().child([
            WidgetModel::new(Label::new(self.title.clone())),
            WidgetModel::new(Label::new(move || name.get()).key("name")),
            WidgetModel::new(Label::new("kept").key("state")),
        ])
    }
}

fn renders() -> u32 {
    RENDERS.with(Cell::get)
}

fn laid_out(card: Mounted<Card>) -> WidgetModel {
    let mut root = WidgetModel::new(Flex::column().child(card.key("card")));
    LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 200.0));
    root
}

/// The node at the keyed place `key`.
fn keyed<'a>(root: &'a WidgetModel, key: &str) -> &'a dyn Component {
    let path = crate::component::path_where(root.as_ref(), &|base: &Base| {
        base.key.as_deref() == Some(key)
    })
    .expect("the keyed node");
    crate::component::node_at(root.as_ref(), &path).expect("the node")
}

/// The text of the label at the keyed place `key`.
fn text_at(root: &WidgetModel, key: &str) -> String {
    keyed(root, key).text_summary().expect("a label")
}

#[test]
fn render_runs_once_however_often_its_values_change() {
    let name = signal(String::from("a"));
    let before = renders();
    let mut root = laid_out(Card::new("Card", name));
    for next in ["b", "c", "d"] {
        name.set(next.into());
        LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 200.0));
    }
    assert_eq!(renders() - before, 1);
    assert_eq!(
        text_at(&root, "name"),
        "d",
        "the value is followed, not read once"
    );
}

#[test]
fn equal_properties_do_not_render_again() {
    let name = signal(String::from("a"));
    let old = laid_out(Card::new("Card", name));
    let before = renders();
    let mut new = WidgetModel::new(Flex::column().child(Card::new("Card", name).key("card")));
    crate::reconcile::carry_keyed(old, &mut new);
    LayoutEngine::new().compute(new.as_mut(), Size::new(300.0, 200.0));
    assert_eq!(renders(), before, "the old tree stayed");
}

#[test]
fn new_properties_render_again_and_keep_the_keyed_children() {
    let name = signal(String::from("a"));
    let old = laid_out(Card::new("First", name));
    // The keyed child of the old tree, by its identity: kept, it is the same node, with whatever
    // value the user left in it.
    let kept = keyed(&old, "state").base().focus_id();

    let before = renders();
    let mut new = WidgetModel::new(Flex::column().child(Card::new("Second", name).key("card")));
    crate::reconcile::carry_keyed(old, &mut new);
    LayoutEngine::new().compute(new.as_mut(), Size::new(300.0, 200.0));
    assert_eq!(renders() - before, 1, "new properties render again");
    assert_eq!(
        keyed(&new, "state").base().focus_id(),
        kept,
        "the keyed child was kept"
    );
}

/// A card that reads its value in `render()` instead of handing it to a builder.
#[crate::view]
#[derive(PartialEq)]
struct Reads {
    name: Signal<String>,
}

impl View for Reads {
    fn render(&self) -> impl Component {
        Label::new(self.name.get())
    }
}

#[test]
fn a_value_read_in_render_is_an_error_naming_the_component_and_the_line() {
    let panic = std::panic::catch_unwind(|| {
        let _ = laid_out_any(Reads::new(signal(String::from("a"))));
    })
    .expect_err("render must reject a followed read");
    let message = panic.downcast::<String>().expect("render diagnostic");
    let prefix = concat!("Reads::render() read a live value at ", file!(), ":");
    assert!(message.starts_with(prefix), "{message}");
}

/// A card that reads once, without following, and hands the rest to a builder.
#[crate::view]
#[derive(PartialEq)]
struct Hands {
    name: Signal<String>,
}

impl View for Hands {
    fn render(&self) -> impl Component {
        let name = self.name;
        Label::new(name.get_untracked()).hidden(move || name.with(String::is_empty))
    }
}

#[test]
fn a_read_once_and_a_builders_function_are_not_errors() {
    let _ = laid_out_any(Hands::new(signal(String::from("a"))));
}

fn laid_out_any(view: impl IntoComponent) -> WidgetModel {
    let mut root = WidgetModel::new(Flex::column().child(view));
    LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 200.0));
    root
}

/// A card whose subtitle is optional: left out of `new`, set by a builder of its own name.
#[crate::view]
#[derive(PartialEq)]
struct Titled {
    title: String,
    #[optional]
    subtitle: String,
}

impl View for Titled {
    fn render(&self) -> impl Component {
        Flex::column()
            .child(Label::new(self.title.clone()))
            .child(Label::new(self.subtitle.clone()).key("subtitle"))
    }
}

#[test]
fn an_optional_property_starts_at_its_default_and_is_set_by_its_builder() {
    let plain = laid_out_any(Titled::new("A"));
    assert_eq!(text_at(&plain, "subtitle"), "");
    let set = laid_out_any(Titled::new("A").subtitle("below"));
    assert_eq!(text_at(&set, "subtitle"), "below");
}

#[crate::view]
#[derive(PartialEq)]
struct Changing {
    step: usize,
    clicked: Signal<bool>,
}

thread_local! {
    static VALUES: std::cell::RefCell<Vec<Signal<usize>>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl View for Changing {
    fn render(&self) -> impl Component {
        use crate::EventExt;
        let clicked = self.clicked;
        let value = signal(self.step);
        VALUES.with_borrow_mut(|values| values.push(value));
        let action = if self.step == 0 {
            WidgetModel::new(Label::new("old").key("action"))
        } else {
            WidgetModel::new(
                crate::Button::from("new")
                    .key("action")
                    .on_click(move |_| clicked.set(true)),
            )
        };
        Flex::column()
            .child(action)
            .child(Label::new(move || value.get().to_string()).key("stable"))
    }
}

fn update(old: Option<WidgetModel>, step: usize, clicked: Signal<bool>) -> WidgetModel {
    let mut next = WidgetModel::new(Flex::column().child(Changing::new(step, clicked).key("view")));
    if let Some(old) = old {
        crate::reconcile::carry_keyed(old, &mut next);
    }
    LayoutEngine::new().compute(next.as_mut(), Size::new(300., 200.));
    next
}

#[test]
fn same_key_different_control_replaces_the_label_and_accepts_a_click() {
    let clicked = signal(false);
    let old = update(None, 0, clicked);
    let id = keyed(&old, "action").base().focus_id();
    let mut next = update(Some(old), 1, clicked);
    let action = keyed(&next, "action").base();
    assert_ne!(id, action.focus_id());
    click_action(&mut next);
    assert!(clicked.get_untracked());
}

fn click_action(next: &mut WidgetModel) {
    use crate::{Event, Point, PointerButton};
    let b = keyed(next, "action").base().bounds;
    let pos = Point::new(b.loc.x + b.size.w / 2., b.loc.y + b.size.h / 2.);
    crate::dispatch(
        next.as_mut(),
        &Event::pointer_pressed(pos, PointerButton::Left),
    );
    crate::dispatch(
        next.as_mut(),
        &Event::pointer_released(pos, PointerButton::Left),
    );
}

#[test]
fn only_renders_with_surviving_nodes_keep_their_values() {
    VALUES.with_borrow_mut(Vec::clear);
    let clicked = signal(false);
    let mut root = update(None, 0, clicked);
    for step in 1..32 {
        root = update(Some(root), step, clicked);
    }
    let live = || {
        VALUES.with_borrow(|values| {
            values
                .iter()
                .filter_map(|v| v.try_get_untracked())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(live(), [31]);
    assert_eq!(text_at(&root, "stable"), "31");
    drop(root);
    assert!(live().is_empty());
}

#[derive(PartialEq)]
#[crate::view]
struct Dynamic {
    bound: bool,
    deferred: bool,
}

impl View for Dynamic {
    fn render(&self) -> impl Component {
        use crate::builders::MapChildren;
        let local = signal(String::from("retained"));
        if self.deferred {
            let slot = crate::widgets::Keyed::new();
            slot.show("row", move || Some(Label::new(local).key("dynamic")));
            Flex::column().child(slot)
        } else if self.bound {
            let items = signal(vec![1]);
            Flex::column().child(items.keyed(
                |n| *n,
                move |item| {
                    Label::new(move || format!("{} {}", local.get(), item.get())).key("dynamic")
                },
            ))
        } else {
            Flex::column().child(Label::new("fresh").key("dynamic"))
        }
    }
}

#[test]
fn moving_out_of_a_bound_collection_keeps_identity_and_refreshes_content() {
    check_carried(false, "retained 1");
}

#[test]
fn moving_out_of_a_deferred_collection_keeps_identity_and_refreshes_content() {
    check_carried(true, "retained");
}

fn check_carried(deferred: bool, expected: &str) {
    let old = laid_out_any(Dynamic::new(true, deferred).key("view"));
    assert_eq!(text_at(&old, "dynamic"), expected);
    let id = keyed(&old, "dynamic").base().focus_id();
    let mut next = WidgetModel::new(Flex::column().child(Dynamic::new(false, false).key("view")));
    crate::reconcile::carry_keyed(old, &mut next);
    LayoutEngine::new().compute(next.as_mut(), Size::new(300., 200.));
    assert_eq!(keyed(&next, "dynamic").base().focus_id(), id);
    assert_eq!(text_at(&next, "dynamic"), "fresh");
}

#[test]
fn repeated_keys_in_separate_lists_keep_independent_drafts_and_focus() {
    fn pair() -> WidgetModel {
        let list = || Flex::column().child(crate::Input::new().key("1"));
        WidgetModel::new(Flex::row().child([list(), list()]))
    }
    fn fields(root: &mut WidgetModel) -> impl Iterator<Item = &mut crate::Input> {
        root.base_mut()
            .children
            .iter_mut()
            .flat_map(|list| list.base_mut().children.iter_mut())
            .map(|w| {
                w.as_mut()
                    .as_any_mut()
                    .downcast_mut::<crate::Input>()
                    .unwrap()
            })
    }
    let mut old = pair();
    for (field, draft) in fields(&mut old).zip(["first", "second"]) {
        field.set_value(draft);
    }
    fields(&mut old).next().unwrap().base().focus(true);
    let mut next = pair();
    crate::reconcile::carry_keyed(old, &mut next);
    assert_eq!(
        fields(&mut next)
            .map(|field| (field.value_str(), field.base().is_focused()))
            .collect::<Vec<_>>(),
        [("first".into(), true), ("second".into(), false)]
    );
}

#[test]
fn a_retained_button_dispatches_the_new_handler() {
    let first = signal(false);
    let second = signal(false);
    let old = update(None, 1, first);
    let id = keyed(&old, "action").base().focus_id();
    let mut next = update(Some(old), 2, second);
    assert_eq!(keyed(&next, "action").base().focus_id(), id);
    click_action(&mut next);
    assert!(second.get_untracked());
    assert!(!first.get_untracked());
}

#[test]
fn adjacent_live_lists_have_distinct_key_spaces_on_render() {
    use crate::builders::MapChildren;
    fn pair() -> WidgetModel {
        let list = || signal(vec![1]).keyed(|n| *n, |_| crate::Input::new().key("1"));
        WidgetModel::new(Flex::column().child(list()).child(list()))
    }
    let mut old = pair();
    crate::reconcile::settle_children(old.base_mut());
    let ids = |tree: &WidgetModel| {
        tree.base()
            .children
            .iter()
            .map(|n| n.base().focus_id())
            .collect::<Vec<_>>()
    };
    let before = ids(&old);
    assert_eq!(before.len(), 2);
    let mut next = pair();
    crate::reconcile::carry_keyed(old, &mut next);
    crate::reconcile::settle_children(next.base_mut());
    assert_eq!(ids(&next), before);
}

#[test]
fn a_new_external_binding_wins_over_the_previous_draft() {
    let old = WidgetModel::new(crate::Input::new().default_value("draft").key("input"));
    let live = signal(String::from("new"));
    let mut next = WidgetModel::new(crate::Input::new().value(live).key("input"));
    crate::reconcile::carry_keyed(old, &mut next);
    let field = next
        .as_mut()
        .as_any_mut()
        .downcast_mut::<crate::Input>()
        .unwrap();
    assert_eq!(field.value_str(), "new");
    live.set("updated".into());
    assert_eq!(field.value_str(), "updated");
}

#[test]
fn same_view_props_still_refresh_the_wrapper() {
    use crate::builders::PlaceExt;
    let name = signal(String::from("a"));
    let old = laid_out(Card::new("First", name));
    let before = renders();
    let mut next = WidgetModel::new(
        Flex::column().child(
            Card::new("First", name)
                .key("card")
                .area("details")
                .hidden(true),
        ),
    );
    crate::reconcile::carry_keyed(old, &mut next);
    let wrapper = keyed(&next, "card").base();
    assert!(wrapper.is_hidden());
    assert_eq!(wrapper.grid_area.as_deref(), Some("details"));
    assert_eq!(renders(), before);
}

#[derive(PartialEq)]
#[crate::view]
struct Draft {
    initial: String,
    bound: bool,
}

impl View for Draft {
    fn render(&self) -> impl Component {
        let local = signal(self.initial.clone());
        use crate::builders::MapChildren;
        let field = move || crate::Input::new().key("field").value(local);
        let form = if self.bound {
            Flex::column().child(signal(vec![1]).keyed(|n| *n, move |_| field()))
        } else {
            Flex::column().child(field())
        };
        form.child(Label::new(local).key("echo"))
    }
}

#[test]
fn fixed_prop_changes_rebind_the_new_render_to_the_local_draft() {
    for bound in [false, true] {
        check_draft(bound);
    }
}

fn check_draft(bound: bool) {
    let mut old = laid_out_any(Draft::new("one", bound).key("view"));
    let field =
        crate::component::path_where(old.as_ref(), &|b| b.key.as_deref() == Some("field")).unwrap();
    crate::component::node_at_mut(old.as_mut(), &field)
        .unwrap()
        .as_any_mut()
        .downcast_mut::<crate::Input>()
        .unwrap()
        .set_value("draft");
    assert_eq!(text_at(&old, "echo"), "draft");
    let mut next = WidgetModel::new(Flex::column().child(Draft::new("two", bound).key("view")));
    crate::reconcile::carry_keyed(old, &mut next);
    LayoutEngine::new().compute(next.as_mut(), Size::new(300., 200.));
    assert_eq!(text_at(&next, "echo"), "draft");
}

#[test]
fn a_new_animation_takes_over_after_the_in_flight_gesture() {
    for elapsed in [crate::testing::FRAME_SECONDS, 2.0] {
        let mut old = WidgetModel::new(Label::new("x").key("x").animation(crate::Animation::Fade));
        old.show();
        old.base_mut().tick_presence(elapsed);
        let frame = old.base().presence.frame();
        let mut next =
            WidgetModel::new(Label::new("x").key("x").animation(crate::Animation::Slide));
        crate::reconcile::carry_keyed(old, &mut next);
        assert_eq!(next.base().presence.frame(), frame);
        next.base_mut().tick_presence(2.);
        next.close();
        next.base_mut().tick_presence(crate::testing::FRAME_SECONDS);
        assert_ne!(next.base().presence.frame().offset, (0., 0.));
    }
}

#[test]
fn an_open_widget_can_gain_an_exit_animation() {
    let mut old = WidgetModel::new(Label::new("before").key("x"));
    old.show();
    let mut next = WidgetModel::new(
        Label::new("after")
            .key("x")
            .animation(crate::Animation::Fade),
    );
    crate::reconcile::carry_keyed(old, &mut next);
    next.close();
    assert!(next.base().presence.is_leaving());
}

#[test]
fn translated_button_accepts_only_the_painted_position() {
    use crate::{Event, EventExt, Point, PointerButton};
    let clicked = signal(false);
    let mut button = crate::Button::from("click")
        .animation(crate::Animation::Slide)
        .on_click(move |_| clicked.set(true));
    button.show();
    LayoutEngine::new().compute(&mut button, Size::new(100., 50.));
    let bounds = button.base().bounds;
    let pos = Point::new(
        bounds.loc.x + bounds.size.w / 2.,
        bounds.loc.y + bounds.size.h / 2.,
    );
    let offset = button.base().presence.frame().offset;
    assert!(offset.0.abs() > bounds.size.w);
    for (point, expected) in [
        (pos, false),
        (Point::new(pos.x + offset.0, pos.y + offset.1), true),
    ] {
        crate::dispatch(
            &mut button,
            &Event::pointer_pressed(point, PointerButton::Left),
        );
        crate::dispatch(
            &mut button,
            &Event::pointer_released(point, PointerButton::Left),
        );
        assert_eq!(clicked.get_untracked(), expected);
    }
}

#[test]
fn a_settled_dismissal_survives_a_keyed_refresh() {
    let mut old = WidgetModel::new(Label::new("one").key("x").animation(crate::Animation::Fade));
    old.show();
    old.close();
    old.base_mut().tick_presence(2.);
    assert!(!old.is_shown());
    let mut next = WidgetModel::new(Label::new("two").key("x"));
    crate::reconcile::carry_keyed(old, &mut next);
    assert!(!next.is_shown());
    next.show();
    assert!(next.is_shown());
}

#[crate::view]
#[derive(PartialEq)]
struct Sheet {}

impl crate::component::ParentView for Sheet {}

impl View for Sheet {
    fn render(&self) -> impl Component {
        Flex::column()
    }
}

#[test]
fn parent_view_projects_updated_children_and_can_be_emptied_without_changing_props() {
    let frame = |node: &mut WidgetModel| {
        LayoutEngine::new().compute(node.as_mut(), Size::new(300.0, 200.0));
    };
    let sheet = |name| {
        Sheet::new()
            .key("sheet")
            .child(Label::new(name).key("text"))
            .into_component()
    };
    let mut before = sheet("first");
    frame(&mut before);
    let id = keyed(&before, "text").base().focus_id();
    let mut next = sheet("second");
    crate::reconcile::carry_keyed(before, &mut next);
    frame(&mut next);
    assert_eq!(text_at(&next, "text"), "second");
    assert_eq!(keyed(&next, "text").base().focus_id(), id);
    // A window can prepare its frame before replacing a seat to restore focus.
    let mut prepared = sheet("third");
    frame(&mut prepared);
    crate::reconcile::carry_keyed(next, &mut prepared);
    frame(&mut prepared);
    assert_eq!(text_at(&prepared, "text"), "third");
    assert_eq!(keyed(&prepared, "text").base().focus_id(), id);
    let mut empty = Sheet::new().key("sheet").into_component();
    crate::reconcile::carry_keyed(prepared, &mut empty);
    frame(&mut empty);
    assert!(crate::node_with_key_mut(empty.as_mut(), "text").is_none());
}

#[test]
fn parent_view_binds_a_live_list_to_its_rendered_container() {
    use crate::builders::MapChildren;
    let items = signal(vec![1]);
    let mut sheet = Sheet::new()
        .child(items.keyed(|n| *n, |item| Label::new(move || item.get().to_string())))
        .into_component();
    let mut layout = LayoutEngine::new();
    for count in 1..4 {
        items.set((1..=count).collect());
        layout.compute(sheet.as_mut(), Size::new(300.0, 200.0));
        let labels: Vec<_> = sheet
            .base()
            .children
            .iter()
            .flat_map(|container| &container.base().children)
            .filter_map(|row| row.text_summary())
            .collect();
        assert_eq!(
            labels,
            (1..=count).map(|n| n.to_string()).collect::<Vec<_>>()
        );
    }
}

#[test]
fn moving_an_input_between_keyed_containers_keeps_its_draft_and_focus() {
    fn pair(right: bool) -> WidgetModel {
        let input = || crate::Input::new().key("editor");
        // Keep both containers under the same retained parent. Only the editor moves.
        Flex::row()
            .key("frame")
            .child(Flex::column().key("left").child((!right).then(input)))
            .child(Flex::column().key("right").child(right.then(input)))
            .into_component()
    }
    fn editor(root: &mut WidgetModel) -> &mut crate::Input {
        crate::node_with_key_mut(root.as_mut(), "editor")
            .unwrap()
            .as_any_mut()
            .downcast_mut()
            .unwrap()
    }
    use crate::component::TreeEvent;
    use std::{cell::RefCell, rc::Rc};
    struct Moves(Rc<RefCell<Vec<TreeEvent>>>);
    impl crate::runtime::MountContext for Moves {
        fn publish(&self, event: TreeEvent) {
            self.0.borrow_mut().push(event);
        }
    }
    let changes = Rc::new(RefCell::new(Vec::new()));
    crate::WindowContext::install_mount_context(Moves(changes.clone()));
    let size = Size::new(300.0, 200.0);
    let mut before = pair(false);
    crate::testing::frame(before.as_mut(), size);
    let id = editor(&mut before).base().focus_id();
    editor(&mut before).set_value("draft");
    editor(&mut before).base().focus(true);
    let mut after = pair(true);
    crate::reconcile::carry_keyed(before, &mut after);
    crate::testing::frame(after.as_mut(), size);
    crate::testing::frame(after.as_mut(), size);
    let changes = changes.borrow();
    let [
        TreeEvent::ParentChanged {
            component,
            previous_parent,
            current_parent,
        },
    ] = changes.as_slice()
    else {
        panic!("one move expected, got {changes:?}");
    };
    assert_eq!(component.id, id);
    assert_eq!(previous_parent.name.as_deref(), Some("left"));
    assert_eq!(current_parent.name.as_deref(), Some("right"));
    assert_eq!(editor(&mut after).value_str(), "draft");
    assert!(editor(&mut after).base().is_focused());
}

#[crate::view]
#[derive(PartialEq)]
struct NestedSheet {}
impl crate::component::ParentView for NestedSheet {}
impl View for NestedSheet {
    fn render(&self) -> impl Component {
        Sheet::new().key("inner")
    }
}

#[test]
fn nested_parent_views_retain_rows_by_the_list_key_alone() {
    use crate::builders::MapChildren;
    fn list(items: Vec<i32>) -> WidgetModel {
        NestedSheet::new()
            .key("outer")
            .child(signal(items).keyed(|n| *n, |_| crate::Input::new()))
            .into_component()
    }
    fn field(root: &mut WidgetModel) -> &mut crate::Input {
        let path =
            crate::component::path_where(root.as_ref(), &|base: &Base| base.item_key.is_some())
                .unwrap();
        assert_eq!(path.len(), 3);
        crate::component::node_at_mut(root.as_mut(), &path)
            .unwrap()
            .as_any_mut()
            .downcast_mut()
            .unwrap()
    }
    let size = Size::new(300., 200.);
    let mut before = list(vec![7]);
    crate::testing::frame(before.as_mut(), size);
    field(&mut before).set_value("draft");
    field(&mut before).base().focus(true);
    let mut after = list(vec![7, 8]);
    crate::reconcile::carry_keyed(before, &mut after);
    crate::testing::frame(after.as_mut(), size);
    assert_eq!(
        keyed(&after, "inner")
            .base()
            .children
            .iter()
            .flat_map(|c| &c.base().children)
            .count(),
        2
    );
    assert_eq!(field(&mut after).value_str(), "draft");
    assert!(field(&mut after).base().is_focused());
}

#[test]
fn deferred_parent_children_can_move_before_first_layout() {
    let pair = |right: bool| {
        let field = || crate::Input::new().key("field");
        Flex::row()
            .child(Sheet::new().key("left").child((!right).then(field)))
            .child(Sheet::new().key("right").child(right.then(field)))
            .into_component()
    };
    let mut before = pair(false);
    let size = Size::new(300., 200.);
    crate::testing::frame(before.as_mut(), size);
    let id = keyed(&before, "field").base().focus_id();
    let mut after = pair(true);
    crate::reconcile::carry_keyed(before, &mut after);
    crate::testing::frame(after.as_mut(), size);
    assert_eq!(keyed(&after, "field").base().focus_id(), id);
}

#[test]
fn an_item_key_is_local_even_when_only_one_list_contains_it() {
    use crate::builders::MapChildren;
    fn pair(right: bool) -> WidgetModel {
        let list = |shown: bool| {
            signal(if shown { vec![7] } else { vec![] }).keyed(|n| *n, |_| crate::Input::new())
        };
        Flex::row()
            .child(list(!right))
            .child(list(right))
            .into_component()
    }
    let id = |root: &WidgetModel| root.base().children.first().unwrap().base().focus_id();
    let mut before = pair(false);
    crate::reconcile::settle_children(before.base_mut());
    let original = id(&before);
    let mut after = pair(true);
    crate::reconcile::carry_keyed(before, &mut after);
    assert_ne!(id(&after), original);
}
