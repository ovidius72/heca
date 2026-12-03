use super::*;
use crate::builders::EventExt;
use crate::component::{Component, Event, Handled, dispatch};
use crate::event::WidgetIntent;
use heca_reactive::SignalUpdate;
use std::cell::Cell;
use std::rc::Rc;

/// **A focused button answers the activate key**.
///
/// It answered `Event::Click` and nothing else. `Dialog` documented this as the way it works —
/// "when a button itself is focused, Enter is delivered straight to it (it consumes it)" — and
/// fell back to firing its **primary** action for the case where it was not consumed. It never
/// was consumed, so every Enter went to the primary action instead of the focused button: Tab
/// to Cancel, press Enter, and you got OK.
///
/// Keys reach the focus owner, so this needs no focus test of its own.
#[test]
fn a_focused_button_answers_the_activate_key() {
    let fired = Rc::new(Cell::new(0));
    let count = fired.clone();
    let mut b = Button::new("Cancel").on_click(move |_| count.set(count.get() + 1));
    b.base().focus(false);

    assert_eq!(
        dispatch(&mut b, &Event::Widget(WidgetIntent::Activate)),
        Handled::Yes,
    );
    assert_eq!(fired.get(), 1, "the key ran the button's own click");
}

/// **A disabled button answers nothing**, by the key as by the mouse.
#[test]
fn a_disabled_button_ignores_the_activate_key() {
    let fired = Rc::new(Cell::new(0));
    let count = fired.clone();
    let mut b = Button::new("Cancel").on_click(move |_| count.set(count.get() + 1));
    b.base().focus(false);
    b.base_mut().disabled.set(true);

    assert_eq!(
        dispatch(&mut b, &Event::Widget(WidgetIntent::Activate)),
        Handled::No,
    );
    assert_eq!(fired.get(), 0);
}

/// How far two hover amounts may differ and still be the same frame's.
const SAME: f32 = 1e-3;

fn laid_out_button() -> Button {
    use crate::FrameWalk as _;
    let mut button = Button::new("Save");
    crate::layout::LayoutEngine::new()
        .compute(&mut button, heca_core::layout::Size::new(200.0, 100.0));
    button.tick(0.0);
    button
}

/// The theme's time for the whole hover, in seconds.
fn full_hover() -> f32 {
    let metrics = crate::layout::metrics();
    metrics.seconds(metrics.button.hover_duration)
}

/// **The hover lights at an even pace and fades back from wherever it got to.**
#[test]
fn the_hover_lights_and_fades_from_where_it_is() {
    use crate::FrameWalk as _;
    let full = full_hover();
    let mut button = laid_out_button();
    button.base().pointer.hovered.set(true);
    assert!(button.tick(full / 4.0));
    assert!(
        (button.hover.get() - 0.25).abs() < SAME,
        "even pace: {}",
        button.hover.get()
    );
    button.base().pointer.hovered.set(false);
    assert!(button.tick(full / 8.0));
    assert!(
        (button.hover.get() - 0.125).abs() < SAME,
        "{}",
        button.hover.get()
    );
    button.tick(full / 8.0 + SAME);
    assert!(
        button.hover.get().abs() < SAME,
        "at rest after the way it undid"
    );
}

/// **A disabled button does not light**, hovered or not.
#[test]
fn a_disabled_button_does_not_light() {
    use crate::FrameWalk as _;
    let mut button = laid_out_button();
    button.base().disabled.set(true);
    button.base().pointer.hovered.set(true);
    assert!(!button.tick(full_hover()), "nothing moves");
    assert!(button.hover.get().abs() < SAME);
}
