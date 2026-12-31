use super::*;
use crate::builders::{IdentityExt, Parent, PlaceExt, PresenceExt};
use crate::component::{Base, Event, Handled};
use crate::widgets::{Flex, FocusScope};
use heca_reactive::SignalUpdate;

/// A widget the keyboard can land on.
struct Control {
    base: Base,
}

impl Control {
    fn new() -> Self {
        let mut base = Base::new();
        base.focusable = true;
        Self { base }
    }
}

impl Component for Control {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn on_event(&mut self, _: &Event) -> Handled {
        Handled::No
    }
}

/// A pane called `key` that hands its keyboard to the control in its content.
fn pane(key: &str) -> Flex {
    Flex::column()
        .key(key)
        .keyboard_to("content")
        .child(Flex::column().area("content").child(Control::new()))
}

/// **The keyboard goes where the place hands it** when nothing inside holds it.
#[test]
fn the_keyboard_goes_where_the_place_hands_it() {
    let root = Flex::row().child(pane("pane"));
    assert_eq!(keyboard_within(&root, &[0]), Some(vec![0, 0, 0]));
}

/// **A widget already holding the keyboard inside the place keeps it**, wherever the place would
/// hand it.
#[test]
fn the_holder_inside_the_place_keeps_the_keyboard() {
    let root = Flex::row().child(pane("pane").child(Control::new()));
    root.base().children[0].base().children[1]
        .base()
        .focus(false);
    assert_eq!(keyboard_within(&root, &[0]), Some(vec![0, 1]));
}

/// **A region inside the place that keeps the keyboard takes it** in place of the control it
/// holds, as a press there would.
#[test]
fn a_region_that_keeps_the_keyboard_takes_it_inside_the_place() {
    let root = Flex::row().child(
        Flex::column().keyboard_to("content").child(
            FocusScope::new()
                .area("content")
                .keeps_keyboard(true)
                .child(Control::new()),
        ),
    );
    assert_eq!(keyboard_within(&root, &[0]), Some(vec![0, 0]));
}

/// A hidden place takes nothing.
#[test]
fn a_hidden_place_takes_nothing() {
    let shown = heca_reactive::signal(true);
    let root = Flex::row().child(Flex::column().visible(shown).child(pane("pane")));
    shown.set(false);
    assert_eq!(keyboard_within(&root, &[0, 0]), None);
}

/// **The place nearest the keyboard wins over the first one in the tree**: a sidebar row and the
/// pane it lists answer to the same key, and with the keyboard in the sidebar the row is meant.
#[test]
fn the_place_nearest_the_keyboard_wins_a_shared_key() {
    let root = Flex::row()
        .child(pane("pane:1"))
        .child(FocusScope::new().keeps_keyboard(true).child(pane("pane:1")));
    assert_eq!(
        place_near_keyboard(&root, "pane:1"),
        Some(vec![0]),
        "no holder"
    );

    root.base().children[1].base().focus(false);
    assert_eq!(place_near_keyboard(&root, "pane:1"), Some(vec![1, 0]));
}
