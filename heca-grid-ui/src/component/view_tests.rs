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
    fn render(&self) -> impl Component + 'static {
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

/// The text of the label under the keyed place `key`.
fn text_at(root: &mut WidgetModel, key: &str) -> String {
    let path = crate::component::path_where(root.as_ref(), &|base: &Base| {
        base.key.as_deref() == Some(key)
    })
    .expect("the keyed label");
    let node = crate::component::node_at_mut(root.as_mut(), &path).expect("the node");
    node.as_any_mut()
        .downcast_mut::<Label>()
        .map(|label| label.text_signal().get_untracked())
        .expect("a label")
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
        text_at(&mut root, "name"),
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
    let mut old = laid_out(Card::new("First", name));
    // What the user did to the old tree: a keyed child now holds a value of its own.
    let path = crate::component::path_where(old.as_ref(), &|base: &Base| {
        base.key.as_deref() == Some("state")
    })
    .expect("the keyed label");
    let node = crate::component::node_at_mut(old.as_mut(), &path).expect("the node");
    let held = node
        .as_any_mut()
        .downcast_mut::<Label>()
        .map(|label| label.text_signal())
        .expect("a label");
    held.set("typed".into());

    let before = renders();
    let mut new = WidgetModel::new(Flex::column().child(Card::new("Second", name).key("card")));
    crate::reconcile::carry_keyed(old, &mut new);
    LayoutEngine::new().compute(new.as_mut(), Size::new(300.0, 200.0));
    assert_eq!(renders() - before, 1, "new properties render again");
    assert_eq!(
        text_at(&mut new, "state"),
        "typed",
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
    fn render(&self) -> impl Component + 'static {
        Label::new(self.name.get())
    }
}

#[test]
#[should_panic(
    expected = "Reads::render() read a live value at heca-grid-ui/src/component/view_tests.rs"
)]
fn a_value_read_in_render_is_an_error_naming_the_component_and_the_line() {
    let _ = laid_out_any(Reads::new(signal(String::from("a"))));
}

/// A card that reads once, without following, and hands the rest to a builder.
#[crate::view]
#[derive(PartialEq)]
struct Hands {
    name: Signal<String>,
}

impl View for Hands {
    fn render(&self) -> impl Component + 'static {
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
    fn render(&self) -> impl Component + 'static {
        Flex::column().child([
            WidgetModel::new(Label::new(self.title.clone())),
            WidgetModel::new(Label::new(self.subtitle.clone()).key("subtitle")),
        ])
    }
}

#[test]
fn an_optional_property_starts_at_its_default_and_is_set_by_its_builder() {
    let mut plain = laid_out_any(Titled::new("A"));
    assert_eq!(text_at(&mut plain, "subtitle"), "");
    let mut set = laid_out_any(Titled::new("A").subtitle("below"));
    assert_eq!(text_at(&mut set, "subtitle"), "below");
}
