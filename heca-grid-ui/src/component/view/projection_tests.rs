//! A view owns its rendered children. A caller owns the children it supplies to a slot.
use super::*;
use crate::builders::{IdentityExt, IntoComponent, MapChildren, Parent, PlaceExt};
use crate::{Flex, Input, Label, Size, WidgetModel};
use heca_reactive::{SignalUpdate as _, signal};

#[derive(PartialEq)]
#[crate::view]
struct Panel {
    version: i32,
}
impl ParentView for Panel {}
impl View for Panel {
    fn render(&self) -> impl Component {
        Flex::column().child(Input::new())
    }
}

fn frame(tree: &mut WidgetModel) {
    crate::testing::frame(tree.as_mut(), Size::new(300., 200.));
}

fn refresh(old: WidgetModel, next: impl IntoComponent) -> WidgetModel {
    let mut next = next.into_component();
    crate::reconcile::carry_keyed(old, &mut next);
    frame(&mut next);
    next
}

fn private_field(tree: &mut WidgetModel) -> Option<&mut Input> {
    if tree.as_mut().as_any_mut().is::<Input>() {
        return tree.as_mut().as_any_mut().downcast_mut();
    }
    tree.base_mut().children.iter_mut().find_map(private_field)
}

#[test]
fn replacing_pending_lists_keeps_the_rendered_private_draft() {
    let panel = |n| Panel::new(n).key("sheet");
    let mut tree = panel(1).into_component();
    frame(&mut tree);
    let input = private_field(&mut tree).unwrap();
    input.set_value("draft");
    input.base().focus(true);
    let mut pending = panel(2)
        .child(signal(vec![1]).keyed(|n| *n, |_| Label::new("other")))
        .into_component();
    crate::reconcile::carry_keyed(tree, &mut pending);
    let mut tree = refresh(pending, panel(1));
    let input = private_field(&mut tree).unwrap();
    assert!(input.base().is_focused());
    assert_eq!(input.value_str(), "draft");
}

fn id(tree: &mut WidgetModel, key: &str) -> u64 {
    crate::node_with_key_mut(tree.as_mut(), key)
        .expect("projected child")
        .base()
        .focus_id()
}

#[derive(PartialEq)]
#[crate::view]
struct WrappedPanel {
    keeps_keyboard: bool,
}

impl ParentView for WrappedPanel {}

impl View for WrappedPanel {
    fn render(&self) -> impl Component {
        crate::FocusScope::new().keeps_keyboard(self.keeps_keyboard)
    }
}

#[test]
fn a_wrapping_view_keeps_projected_siblings_during_a_new_render() {
    let panel = |keeps_keyboard| {
        WrappedPanel::new(keeps_keyboard)
            .key("panel")
            .child([Label::new("one").key("one"), Label::new("two").key("two")])
    };
    let mut tree = panel(false).into_component();
    frame(&mut tree);
    let before = (id(&mut tree, "one"), id(&mut tree, "two"));
    let mut next = refresh(tree, panel(true));
    assert_eq!((id(&mut next, "one"), id(&mut next, "two")), before);
}

#[test]
fn a_wrapping_view_keeps_projected_live_members_during_a_new_render() {
    let rows = signal(vec!["one", "two"]);
    let panel = |keeps_keyboard| {
        WrappedPanel::new(keeps_keyboard)
            .key("panel")
            .child(rows.map(|name| Label::new(*name).key(*name)))
    };
    let mut tree = panel(false).into_component();
    frame(&mut tree);
    let first = id(&mut tree, "one");
    let mut next = refresh(tree, panel(true));
    rows.set(vec!["one"]);
    frame(&mut next);
    assert_eq!(id(&mut next, "one"), first);
}

#[derive(PartialEq)]
#[crate::view]
struct PrivateEdit {
    renders: Rc<std::cell::Cell<usize>>,
}
impl ParentView for PrivateEdit {}
impl View for PrivateEdit {
    fn render(&self) -> impl Component {
        self.renders.set(self.renders.get() + 1);
        Flex::column().child(Input::new().key("edit"))
    }
}

#[test]
fn an_unkeyed_view_with_one_fill_keeps_its_private_keyed_draft() {
    let renders = Rc::new(std::cell::Cell::new(0));
    let make = || PrivateEdit::new(renders.clone()).child(Label::new("caller"));
    let mut tree = make().into_component();
    frame(&mut tree);
    let before = id(&mut tree, "edit");
    let edit = private_field(&mut tree).unwrap();
    edit.set_value("draft");
    edit.base().focus(true);

    let mut next = refresh(tree, make());

    assert_eq!(id(&mut next, "edit"), before);
    let edit = private_field(&mut next).unwrap();
    assert_eq!(edit.value_str(), "draft");
    assert!(edit.base().is_focused());
    assert_eq!(renders.get(), 2);
}

#[test]
fn separately_declared_siblings_keep_their_keys_when_reordered() {
    let panel = |a, b| {
        Panel::new(1)
            .key("sheet")
            .child(Input::new().key(a))
            .child(Input::new().key(b))
    };
    let mut tree = panel("a", "b").into_component();
    frame(&mut tree);
    let first = id(&mut tree, "a");
    let mut tree = refresh(tree, panel("b", "a"));
    assert_eq!(id(&mut tree, "a"), first);
}

#[derive(PartialEq)]
#[crate::view]
struct Outer {
    version: i32,
}
impl ParentView for Outer {}
impl View for Outer {
    fn render(&self) -> impl Component {
        Panel::new(1).key("inner")
    }
}

#[test]
fn a_new_outer_render_can_change_the_retained_inner_projection() {
    let outer = |n| Outer::new(n).key("outer");
    let mut tree = outer(1)
        .child(Label::new("old").key("old"))
        .into_component();
    frame(&mut tree);
    let mut tree = refresh(
        tree,
        outer(2)
            .child(Label::new("new").key("new"))
            .child(Input::new()),
    );
    id(&mut tree, "new");
    let mut empty = refresh(tree, outer(2));
    assert!(crate::node_with_key_mut(empty.as_mut(), "new").is_none());
}

#[derive(PartialEq)]
#[crate::view]
struct SlotView {
    single: bool,
}
impl ParentView for SlotView {}
impl View for SlotView {
    fn render(&self) -> impl Component {
        let mut row = Flex::row().child(Label::new("default").key("default").area("anchor"));
        let base = std::mem::replace(row.base_mut(), Base::container());
        *row.base_mut() = if self.single {
            base.one_child()
        } else {
            base.content_before("anchor")
        };
        row
    }
}

#[test]
fn the_private_anchor_and_single_slot_default_survive_projection() {
    for single in [false, true] {
        let panel = || SlotView::new(single).key("sheet");
        let mut tree = panel()
            .child(Label::new("child").area("anchor"))
            .into_component();
        frame(&mut tree);
        let mut tree = refresh(tree, panel());
        id(&mut tree, "default");
    }
}

#[test]
fn an_input_projected_through_two_views_is_matched_once() {
    let make = || Outer::new(1).key("outer").child(Input::new().key("edit"));
    let mut tree = make().into_component();
    frame(&mut tree);
    let before = id(&mut tree, "edit");
    let field = |tree: &mut WidgetModel| {
        let input = crate::node_with_key_mut(tree.as_mut(), "edit").unwrap();
        input
            .as_any_mut()
            .downcast_mut::<Input>()
            .unwrap()
            .set_value("draft");
        input.base().focus(true);
    };
    field(&mut tree);
    let mut next = refresh(tree, make());
    let edit = crate::node_with_key_mut(next.as_mut(), "edit").unwrap();
    assert!(edit.base().is_focused());
    assert_eq!(
        edit.as_any_mut()
            .downcast_mut::<Input>()
            .unwrap()
            .value_str(),
        "draft"
    );
    assert_eq!(id(&mut next, "edit"), before);
}

#[test]
fn a_moved_child_survives_two_declarations_before_layout() {
    let make = || Flex::row().child(Panel::new(1).key("panel").child(Input::new().key("edit")));
    let mut old = Flex::row().child(Input::new().key("edit")).into_component();
    frame(&mut old);
    let before = id(&mut old, "edit");
    let mut pending = make().into_component();
    crate::reconcile::carry_keyed(old, &mut pending);
    let mut next = refresh(pending, make());
    assert_eq!(id(&mut next, "edit"), before);
}

#[test]
fn only_the_final_single_slot_fill_can_inherit_the_draft() {
    let panel = || {
        SlotView::new(true)
            .key("sheet")
            .child(Input::new().key("edit"))
    };
    let mut tree = panel().into_component();
    frame(&mut tree);
    let before = id(&mut tree, "edit");
    let mut next = refresh(tree, panel().child(Input::new().key("edit")));
    assert_eq!(id(&mut next, "edit"), before);
}

#[test]
fn a_superseded_live_fill_stops_observing() {
    use heca_reactive::{SignalGet, SignalUpdate};
    let changes = signal(vec![1]);
    let reads = Rc::new(std::cell::Cell::new(0));
    let count = reads.clone();
    let items = move || {
        count.set(count.get() + 1);
        changes.get()
    };
    let mut tree = SlotView::new(true)
        .child(crate::builders::BoundChildren::keyed(
            items,
            |i| *i,
            |_| Input::new(),
        ))
        .child(Label::new("winner"))
        .into_component();
    frame(&mut tree);
    let before = reads.get();
    changes.set(vec![2]);
    assert_eq!(reads.get(), before);
}

#[test]
fn a_moved_child_survives_pending_props_on_a_mounted_destination() {
    let make = || Flex::row().child(Panel::new(2).key("panel").child(Input::new().key("edit")));
    let mut old = Flex::row()
        .child(Panel::new(1).key("panel"))
        .child(Input::new().key("edit"))
        .into_component();
    frame(&mut old);
    let before = id(&mut old, "edit");
    let mut pending = make().into_component();
    crate::reconcile::carry_keyed(old, &mut pending);
    let mut next = refresh(pending, make());
    assert_eq!(id(&mut next, "edit"), before);
}

#[test]
fn a_cross_parent_move_sees_only_the_winning_fill() {
    let panel = || SlotView::new(true).key("sheet");
    let field = || Input::new().key("edit");
    let mut tree = Flex::row().child(panel()).child(field()).into_component();
    frame(&mut tree);
    let before = id(&mut tree, "edit");
    let mut next = refresh(
        tree,
        Flex::row().child(panel().child(field()).child(field())),
    );
    assert_eq!(id(&mut next, "edit"), before);
}

#[derive(PartialEq)]
#[crate::view]
struct Defaults {
    changes: heca_reactive::Signal<Vec<i32>>,
    reads: Rc<std::cell::Cell<usize>>,
    nested: bool,
}
impl ParentView for Defaults {}
impl View for Defaults {
    fn render(&self) -> impl Component {
        use heca_reactive::SignalGet;
        let changes = self.changes;
        let reads = self.reads.clone();
        let mut row = Flex::row();
        let base = std::mem::replace(row.base_mut(), Base::container());
        *row.base_mut() = base.one_child();
        let items = crate::builders::BoundChildren::new(
            move || {
                reads.set(reads.get() + 1);
                changes.get()
            },
            |n| Label::new(n.to_string()).key(n.to_string()),
        );
        if self.nested {
            row.child(Flex::row().child(items))
        } else {
            row.child(items)
        }
    }
}

#[test]
fn a_live_default_sleeps_until_it_returns() {
    check_default(false);
    check_default(true);
}

fn check_default(nested: bool) {
    use heca_reactive::SignalUpdate;
    let changes = signal(vec![1]);
    let reads = Rc::new(std::cell::Cell::new(0));
    let panel = || Defaults::new(changes, reads.clone(), nested).key("sheet");
    let mut tree = panel().into_component();
    frame(&mut tree);
    let tree = refresh(tree, panel().child(Label::new("cover")));
    let before = reads.get();
    let tree = refresh(tree, panel().child(Label::new("other")));
    changes.set(vec![2]);
    assert_eq!(reads.get(), before);
    let mut next = refresh(tree, panel());
    id(&mut next, "2");
}

#[test]
fn pending_projection_does_not_hide_a_second_move_or_a_return_to_the_first_props() {
    for outside in [true, false] {
        let field = || Input::new().key("edit");
        let panel = || SlotView::new(true).key("sheet");
        let row = || Flex::row().child(panel()).child(field());
        let mut tree = row().into_component();
        frame(&mut tree);
        let before = id(&mut tree, "edit");
        let mut pending = Flex::row()
            .child(SlotView::new(false).key("sheet").child(field()))
            .into_component();
        crate::reconcile::carry_keyed(tree, &mut pending);
        let target = if outside {
            row()
        } else {
            Flex::row().child(panel().child(field()).child(field()))
        };
        let mut next = refresh(pending, target);
        assert_eq!(id(&mut next, "edit"), before, "outside={outside}");
    }
}

#[test]
fn a_changed_layout_resolves_its_slot_before_a_move() {
    let field = || Input::new().key("edit");
    let mut tree = Flex::row()
        .child(SlotView::new(false).key("sheet"))
        .child(field())
        .into_component();
    frame(&mut tree);
    let before = id(&mut tree, "edit");
    let mut next = refresh(
        tree,
        Flex::row().child(
            SlotView::new(true)
                .key("sheet")
                .child(field())
                .child(field()),
        ),
    );
    assert_eq!(id(&mut next, "edit"), before);
}

#[test]
fn the_winning_fill_receives_a_move_even_when_the_layout_is_new() {
    for pending in [false, true] {
        let field = || Input::new().key("edit");
        let panel = || SlotView::new(true).key("sheet");
        let mut tree = Flex::row().child(field()).into_component();
        frame(&mut tree);
        let before = id(&mut tree, "edit");
        if pending {
            let mut first = Flex::row().child(panel().child(field())).into_component();
            crate::reconcile::carry_keyed(tree, &mut first);
            tree = first;
        }
        let mut next = refresh(
            tree,
            Flex::row().child(panel().child(field()).child(field())),
        );
        assert_eq!(id(&mut next, "edit"), before, "pending={pending}");
    }
}

#[test]
fn an_empty_winning_fill_does_not_hide_the_real_destination() {
    let field = || Input::new().key("edit");
    let mut before = Flex::row()
        .child(Flex::row().key("left").child(field()))
        .into_component();
    frame(&mut before);
    let id_before = id(&mut before, "edit");
    let mut after = refresh(
        before,
        Flex::row()
            .child(
                SlotView::new(true)
                    .key("sheet")
                    .child(field())
                    .child(None::<Input>),
            )
            .child(Flex::row().key("right").child(field())),
    );
    assert_eq!(id(&mut after, "edit"), id_before);
}
