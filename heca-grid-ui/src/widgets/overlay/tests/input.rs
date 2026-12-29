use super::*;
use crate::builders::EventExt;

#[test]
fn closed_overlay_is_inert() {
    let mut o = Overlay::new().panel(Flex::column());
    assert!(!o.overlay_active());
    assert!(!o.focusable());
    assert!(!o.overlay_occludes(Point::new(1.0, 1.0)));
    assert_eq!(
        crate::component::dispatch(
            &mut o,
            &Event::pointer_pressed(Point::new(1.0, 1.0), PointerButton::Left)
        ),
        Handled::No
    );
}

#[test]
fn scrim_tracks_the_current_layout_before_paint_and_yields_to_the_panel() {
    let mut layer = open_overlay();
    for viewport in [Size::new(380.0, 250.0), Size::new(700.0, 420.0)] {
        crate::layout::LayoutEngine::new().compute(&mut layer, viewport);
        assert_eq!(layer.hit_bounds(), Some(Rectangle::from_size(viewport)));
    }
    let layer = layer.blocking(false);
    assert_eq!(layer.hit_bounds(), Some(layer.panel_bounds()));
}

#[test]
fn blocking_overlay_occludes_everywhere_and_swallows_outside_input() {
    let mut o = open_overlay();
    assert!(
        o.overlay_occludes(Point::new(-500.0, -500.0)),
        "scrim owns every point"
    );
    // A press on the scrim: inside the viewport the layer covers, outside the panel it holds.
    let outside = Point::new(4.0, 4.0);
    assert!(
        !o.panel_bounds().contains(outside),
        "the corner is scrim, not panel"
    );
    assert_eq!(
        crate::component::dispatch(
            &mut o,
            &Event::pointer_pressed(outside, PointerButton::Left)
        ),
        Handled::Yes,
        "modal swallows the outside press"
    );
    assert_eq!(
        crate::component::dispatch(&mut o, &Event::wheel(outside, 0.0, 1.0)),
        Handled::Yes
    );
}

#[test]
fn non_blocking_overlay_occludes_only_its_panel_and_lets_outside_fall_through() {
    use std::cell::Cell;
    use std::rc::Rc;
    let dismissed = Rc::new(Cell::new(false));
    let d = dismissed.clone();
    let mut o = Overlay::new()
        .blocking(false)
        .panel(Flex::column().child(Label::new("hi")))
        .default_open(true)
        .on_outside_click(move || d.set(true));
    // Give the panel real bounds (as layout would).
    o.base.children[0].base_mut().bounds =
        Rectangle::new(Point::new(100.0, 100.0), Size::new(50.0, 20.0));
    assert!(
        o.overlay_occludes(Point::new(110.0, 110.0)),
        "panel point occludes"
    );
    assert!(
        !o.overlay_occludes(Point::new(0.0, 0.0)),
        "outside point does not"
    );
    assert_eq!(
        crate::component::dispatch(
            &mut o,
            &Event::pointer_pressed(Point::new(0.0, 0.0), PointerButton::Left)
        ),
        Handled::No,
        "light layer lets the outside press fall through"
    );
    assert!(dismissed.get(), "outside press fired the dismissal hook");
}

/// **The dismiss key closes a surface that said what dismissal means.**
#[test]
fn the_dismiss_key_runs_the_dismissal_a_surface_declared() {
    use crate::event::WidgetIntent;
    use std::cell::Cell;
    use std::rc::Rc;

    let closed = Rc::new(Cell::new(false));
    let flag = closed.clone();
    let mut o = Overlay::new()
        .panel(Flex::column().child(Label::new("body")))
        .on_dismiss(move || flag.set(true));
    o.show();

    assert_eq!(
        crate::component::dispatch(&mut o, &Event::Widget(WidgetIntent::Dismiss)),
        Handled::Yes,
    );
    assert!(
        closed.get(),
        "Escape ran what the surface said dismissal means"
    );
}

/// **A surface that declared none leaves the key alone.**
///
/// The half that matters more: `Dialog`, `ContextMenu` and `CommandPalette` each answer this key
/// themselves and set no dismissal on their inner overlay. An overlay that swallowed it regardless
/// would have taken Escape from all three at once — three shipped surfaces broken by a fix aimed
/// at a fourth.
#[test]
fn an_overlay_with_no_dismissal_declared_does_not_swallow_the_key() {
    use crate::event::WidgetIntent;

    let mut o = Overlay::new().panel(Flex::column().child(Label::new("body")));
    o.show();
    assert_eq!(
        crate::component::dispatch(&mut o, &Event::Widget(WidgetIntent::Dismiss)),
        Handled::No,
        "the key passes to whatever composes this overlay, untouched",
    );
}

#[test]
fn an_overlay_born_open_focuses_its_named_control_without_a_key() {
    use crate::runtime::{WindowFrame, WindowTree};
    use crate::widgets::Button;

    let overlay = Overlay::new()
        .default_open(true)
        .default_focus("Cancel")
        .panel(Flex::row().child(Button::from("Cancel")));
    let mut window = WindowTree::new(overlay, crate::Theme::default());

    window.frame(Size::new(800.0, 600.0), 0.0);

    let cancel = crate::area(window.tree(), Overlay::PANEL)
        .expect("overlay panel")
        .base()
        .children
        .iter()
        .find(|child| child.text_summary().as_deref() == Some("Cancel"))
        .expect("Cancel control");
    assert!(cancel.base().is_focused());
}

#[test]
fn a_keyboard_passive_overlay_never_places_default_focus() {
    use crate::runtime::{WindowFrame, WindowTree};
    use crate::widgets::Button;

    let open = heca_reactive::signal(false);
    let overlay = Overlay::new()
        .default_focus("Cancel")
        .keyboard(false)
        .open(open)
        .panel(Flex::row().child(Button::from("Cancel")));
    let mut window = WindowTree::new(overlay, crate::Theme::default());
    let size = Size::new(800.0, 600.0);
    window.frame(size, 0.0);

    open.set(true);
    window.frame(size, 0.0);

    assert!(!crate::holds_keyboard(window.tree()));
}

/// **Taking the caller's signal rebinds the keyboard to it.**
///
/// The keyboard follows whichever signal says whether the surface is up — that binding is
/// the whole of how keys reach a panel. Adopting the caller's without rebinding would leave the
/// keyboard following a signal nobody writes any more, so an overlay that was visibly open would
/// answer nothing.
#[test]
fn following_your_signal_rebinds_the_keyboard_to_it() {
    use heca_reactive::{SignalUpdate, signal};

    let editing = signal(false);
    let o = Overlay::new()
        .panel(Flex::column().child(Label::new("body")))
        .open(editing);

    editing.set(true);
    assert!(
        crate::holds_keyboard(&o),
        "an open surface holds the keyboard, whichever signal says it is open",
    );
}

/// **The same, for a signal the caller owns.** A host binding its own state gets the keyboard
/// placed too; the surface does not care who set the flag.
#[test]
fn following_your_own_signal_also_places_the_keyboard() {
    use crate::runtime::{WindowFrame, WindowTree};
    use crate::widgets::Button;
    use heca_reactive::{SignalUpdate, signal};

    let editing = signal(false);
    let overlay = Overlay::new()
        .default_focus("Cancel")
        .panel(Button::from("Cancel"))
        .open(editing);
    let mut window = WindowTree::new(overlay, crate::Theme::default());
    let size = Size::new(800.0, 600.0);
    window.frame(size, 0.0);

    editing.set(true);
    window.frame(size, 0.0);

    assert!(
        crate::area(window.tree(), Overlay::PANEL)
            .expect("overlay panel")
            .base()
            .is_focused()
    );
}

/// **Placing the keyboard happens once per arrival, not every frame.**
///
/// Tab moves off the default control and later frames preserve the new focus.
#[test]
fn a_surface_places_the_keyboard_once_and_then_leaves_it_alone() {
    use crate::component::Component as _;
    use crate::runtime::{WindowFrame, WindowTree};
    use crate::widgets::Button;
    use heca_reactive::SignalGet;

    let open = heca_reactive::signal(false);
    let overlay = Overlay::new().open(open).default_focus("Cancel").panel(
        Flex::row()
            .child(Button::from("Cancel"))
            .child(Button::from("Delete")),
    );
    let mut window = WindowTree::new(overlay, crate::Theme::default());
    let size = Size::new(800.0, 600.0);
    window.frame(size, 0.0);
    open.set(true);
    window.frame(size, 0.0);
    window.handle(&Event::Key {
        key: crate::component::GridKey::Tab,
        pressed: true,
    });
    let moved = |o: &Overlay| {
        o.base().children[0].base().children[1]
            .base()
            .focused
            .get_untracked()
    };
    assert!(
        moved(window.tree()),
        "the keyboard moved off the default control"
    );

    window.frame(size, 0.0);
    window.frame(size, 0.0);
    assert!(
        moved(window.tree()),
        "and stayed there — settling reacts to the arrival, not to being open",
    );
}

/// **A closed surface is gone to every walk** — not lettered, not under the pointer — whether it
/// was never opened or was opened and closed. It keeps its box for the next showing, so being laid
/// out is not being shown: a closed map of the panes, built at startup, was lettered over the whole
/// window and hid every other letter behind it.
#[test]
fn a_closed_overlay_is_not_lettered_or_hit() {
    let panel = || Flex::column().child(crate::widgets::Button::from("go").on_click(|_| {}));
    let at = Point::new(400.0, 300.0);
    let laid_out = |mut o: Overlay| {
        crate::layout::LayoutEngine::new().compute(&mut o, Size::new(800.0, 600.0));
        o
    };

    let never_opened = laid_out(Overlay::new().panel(panel()));
    assert!(crate::hint::collect_hints(&never_opened).is_empty());
    assert_eq!(crate::pointer::hit_test(&never_opened, at), None);

    let mut closed = laid_out(Overlay::new().panel(panel()).default_open(true));
    assert_eq!(
        crate::hint::collect_hints(&closed).len(),
        1,
        "open, its button is lettered"
    );
    closed.close();
    assert!(crate::hint::collect_hints(&closed).is_empty());
    assert_eq!(crate::pointer::hit_test(&closed, at), None);
}

/// **A flag raised before the first layout is not lost.** The caller's signal turns true after it
/// was handed over but before the surface was ever laid out; the first frame after layout brings
/// the surface up, as a flip afterwards would.
#[test]
fn a_flag_raised_before_layout_arrives_at_the_first_frame() {
    use crate::EventExt as _;
    use crate::component::Component as _;
    use crate::runtime::{WindowFrame, WindowTree};
    use crate::widgets::Button;
    use heca_reactive::{SignalUpdate, signal};

    let open = signal(false);
    let cancel = signal(false);
    let overlay = Overlay::new()
        .animation(Animation::Fade)
        .default_focus("Cancel")
        .panel(Button::from("Cancel").on_click(move |_| cancel.set(true)))
        .open(open);
    let mut window = WindowTree::new(overlay, crate::Theme::default());
    open.set(true);

    window.frame(Size::new(800.0, 600.0), 0.0);
    let presence = window.tree().presence().expect("overlay presence");
    assert!(presence.is_open());
    assert_eq!(
        presence.frame().opacity,
        0.0,
        "the declared fade begins on the first frame"
    );
    window.handle(&Event::Widget(crate::event::WidgetIntent::Activate));
    assert!(
        cancel.get_untracked(),
        "the first key reaches the default focus"
    );
}

#[test]
fn first_layout_focus_uses_the_mounted_intent_route() {
    use crate::runtime::{WindowFrame, WindowTree};
    use crate::widgets::Button;
    use heca_reactive::{SignalUpdate, signal};

    let received = signal(false);
    let root = Flex::column()
        .on_dispatch(move |intent| received.set(intent.action == "panel.focused"))
        .child(
            Overlay::new()
                .default_open(true)
                .default_focus("Cancel")
                .panel(Button::from("Cancel").on_focus_gained(|event| {
                    event.dispatch(heca_view::Intent::new("panel.focused"));
                })),
        );
    let mut window = WindowTree::new(root, crate::Theme::default());

    window.frame(Size::new(800.0, 600.0), 0.0);

    assert!(received.get_untracked());
}

#[test]
fn an_overlay_in_a_hidden_branch_waits_to_place_focus() {
    use crate::builders::PresenceExt as _;
    use crate::runtime::{WindowFrame, WindowTree};
    use crate::widgets::Button;
    use heca_reactive::{SignalUpdate, signal};

    let hidden = signal(true);
    let received = signal(false);
    let root = Flex::column()
        .hidden(hidden)
        .on_dispatch(move |intent| received.set(intent.action == "panel.focused"))
        .child(
            Overlay::new()
                .default_open(true)
                .default_focus("Cancel")
                .panel(Button::from("Cancel").on_focus_gained(|event| {
                    event.dispatch(heca_view::Intent::new("panel.focused"));
                })),
        );
    let mut window = WindowTree::new(root, crate::Theme::default());
    let size = Size::new(800.0, 600.0);
    window.frame(size, 0.0);
    assert!(!received.get_untracked());

    hidden.set(false);
    window.frame(size, 0.0);

    assert!(received.get_untracked());
}

#[test]
fn opening_while_an_ancestor_hides_waits_to_place_focus() {
    use crate::builders::PresenceExt as _;
    use crate::runtime::{WindowFrame, WindowTree};
    use crate::widgets::Button;
    use heca_reactive::{SignalUpdate, signal};

    for wrapped in [false, true] {
        let hidden = signal(false);
        let open = signal(false);
        let received = signal(false);
        let action = Button::from("Cancel").on_focus_gained(|event| {
            event.dispatch(heca_view::Intent::new("panel.focused"));
        });
        let surface = if wrapped {
            crate::WidgetModel::new(
                crate::widgets::Dialog::new("Confirm")
                    .open(open)
                    .action(action)
                    .default_action("Cancel"),
            )
        } else {
            crate::WidgetModel::new(
                Overlay::new()
                    .open(open)
                    .default_focus("Cancel")
                    .panel(action),
            )
        };
        let root = Flex::column()
            .hidden(hidden)
            .on_dispatch(move |intent| received.set(intent.action == "panel.focused"))
            .child(surface);
        let mut window = WindowTree::new(root, crate::Theme::default());
        let size = Size::new(800.0, 600.0);
        window.frame(size, 0.0);

        hidden.set(true);
        open.set(true);
        window.frame(size, 0.0);
        assert!(!received.get_untracked());

        hidden.set(false);
        window.frame(size, 0.0);
        assert!(received.get_untracked());
    }
}

#[test]
fn refreshing_a_keyed_open_overlay_keeps_the_control_reached_by_tab() {
    use crate::builders::IdentityExt as _;
    use crate::widgets::Button;
    use heca_reactive::{SignalUpdate, signal};

    let activated = signal(0);
    let build = |revision| {
        crate::WidgetModel::new(
            Overlay::new()
                .key("confirm")
                .default_open(true)
                .default_focus("Cancel")
                .panel(
                    Flex::row()
                        .child(
                            Button::from("Cancel")
                                .key("cancel")
                                .on_click(move |_| activated.set(1)),
                        )
                        .child(
                            Button::from("Continue")
                                .key("continue")
                                .on_click(move |_| activated.set(2)),
                        )
                        .child(Label::new(format!("Revision {revision}"))),
                ),
        )
    };
    let mut before = build(0);
    let size = Size::new(800.0, 600.0);
    crate::testing::frame(before.as_mut(), size);
    let focus_id = crate::nav::node_with_key(before.as_ref(), "continue")
        .expect("continue action")
        .base()
        .focus_id();
    crate::dispatch(
        before.as_mut(),
        &Event::Key {
            key: crate::component::GridKey::Tab,
            pressed: true,
        },
    );

    let mut after = build(1);
    assert!(crate::reconcile::carry_keyed(before, &mut after));
    crate::testing::frame(after.as_mut(), size);
    let mut scene = Scene::new();
    crate::paint_child(
        after.as_ref(),
        &mut PaintCx::new(&mut scene, &crate::Theme::default()).with_viewport(size),
    );
    assert!(
        scene
            .iter()
            .any(|draw| matches!(draw, DrawCommand::Text(text) if text.text == "Revision 1"))
    );
    let updated = crate::nav::node_with_key(after.as_ref(), "continue").expect("continue action");
    assert_eq!(updated.base().focus_id(), focus_id);
    crate::dispatch(
        after.as_mut(),
        &Event::Widget(crate::event::WidgetIntent::Activate),
    );

    assert_eq!(activated.get_untracked(), 2);
}

#[test]
fn wrapped_modals_report_the_same_open_state_before_and_after_layout() {
    use heca_reactive::{SignalUpdate as _, signal};
    let open = signal(false);
    let mut dialog = crate::Dialog::new("Details").open(open);
    let mut palette = crate::CommandPalette::new().open(open);
    let point = Point::new(1., 1.);
    for widget in [&mut dialog as &mut dyn Component, &mut palette] {
        for mounted in [false, true] {
            if mounted {
                crate::testing::frame(widget, crate::Size::new(600., 400.));
            }
            for up in [true, false] {
                open.set(up);
                assert_eq!(widget.overlay_active(), up);
                assert_eq!(widget.overlay_occludes(point), up);
            }
        }
    }
}
