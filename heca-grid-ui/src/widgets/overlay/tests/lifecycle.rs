use super::*;
use crate::FrameWalk as _;

#[test]
fn a_signal_driven_animated_surface_can_open_and_close_repeatedly() {
    let theme = crate::Theme::default();
    let viewport = Size::new(800.0, 600.0);
    let open = heca_reactive::signal(false);
    let mut overlay = Overlay::new()
        .open(open)
        .animation(Animation::ZoomFade)
        .panel(Flex::column().child(Label::new("Repeatable surface")));
    for cycle in 0..3 {
        heca_reactive::SignalUpdate::set(&open, true);
        for _ in 0..60 {
            overlay.tick(crate::testing::FRAME_SECONDS);
        }
        crate::LayoutEngine::new().compute(&mut overlay, viewport);
        let mut scene = Scene::new();
        crate::component::paint_widget(
            &overlay,
            &mut PaintCx::new(&mut scene, &theme).with_viewport(viewport),
        );
        assert!(
            !scene.is_empty(),
            "opening cycle {cycle} must paint the surface"
        );
        assert!(
            overlay.is_shown(),
            "opening cycle {cycle} must participate in input routing"
        );

        heca_reactive::SignalUpdate::set(&open, false);
        for _ in 0..60 {
            overlay.tick(crate::testing::FRAME_SECONDS);
        }
        let mut scene = Scene::new();
        crate::component::paint_widget(
            &overlay,
            &mut PaintCx::new(&mut scene, &theme).with_viewport(viewport),
        );
        assert!(
            scene.is_empty(),
            "closing cycle {cycle} must finish its exit"
        );
        assert!(!overlay.is_shown());
    }
}

/// **A dismissed surface is still on screen, and holds nothing.**
///
/// The whole point of the animation living here: `set_open(false)` begins the exit rather than
/// taking the surface away, and the two halves part company — it keeps *painting* while it
/// leaves, and stops *taking input* the moment it is dismissed. Counting a dissolving map as
/// coverage refused every act on the pane it exists to let you choose.
#[test]
fn a_dismissed_overlay_paints_until_its_exit_has_played_out_and_holds_no_input() {
    let mut o = open_overlay();
    o = o.animation(Animation::Fade);
    o.show(); // the arrival is not our subject here
    crate::testing::settle(|| o.tick(0.05));

    o.close();
    assert!(
        o.presence().is_some_and(|p| p.is_leaving()),
        "the exit begins at once"
    );
    assert!(!o.focusable(), "…and it stops holding the keyboard");
    assert!(
        o.hit_bounds().is_none(),
        "…and every point falls through it"
    );
    assert!(!o.overlay_occludes(Point::new(1.0, 1.0)));

    let mut painted_frames = 0;
    while o.tick(0.05) {
        painted_frames += 1;
        let mut scene = crate::scene::Scene::new();
        let theme = crate::theme::Theme::default();
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(Size::new(800.0, 600.0));
        crate::component::paint_widget(&o, &mut cx);
        assert!(!scene.is_empty(), "a leaving surface is still drawn");
    }
    assert!(
        painted_frames >= 3,
        "it played, rather than cutting: {painted_frames} frames"
    );
    assert!(
        !o.presence().is_some_and(|p| p.is_leaving()),
        "and then it is gone"
    );
}

/// A surface that declared no animation goes the instant it is dismissed — no special case
/// anywhere for "this one does not animate".
#[test]
fn an_overlay_with_no_animation_is_gone_the_moment_it_is_closed() {
    let mut o = open_overlay();
    o.close();
    assert!(
        !o.presence().is_some_and(|p| p.is_leaving()),
        "nothing to wait for"
    );
    let mut scene = crate::scene::Scene::new();
    let theme = crate::theme::Theme::default();
    let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(Size::new(800.0, 600.0));
    crate::component::paint_widget(&o, &mut cx);
    assert!(scene.is_empty(), "and nothing left to draw");
}

/// **Saying "open" to an open surface is not an arrival.** A host re-states the truth on every
/// rebuild — the exposé is re-registered whenever the session changes underneath it — and
/// replaying the arrival there zoomed the map open on every keystroke.
#[test]
fn re_stating_open_does_not_replay_the_arrival() {
    let mut o = open_overlay().animation(Animation::Zoom.from(0.5));
    o.show();
    o.tick(0.05);
    o.tick(0.05);
    let mid = o
        .presence()
        .expect("an overlay has a presence")
        .frame()
        .scale;
    o.show();
    assert_eq!(
        o.presence()
            .expect("an overlay has a presence")
            .frame()
            .scale,
        mid,
        "the arrival carried on from where it was",
    );
}

/// The declarative half is the same door: a described surface names a built-in and gets the
/// same gesture native code gets.
#[test]
fn a_described_overlay_names_its_animation() {
    use crate::{PropInput, SetProp};
    let mut o = Overlay::new()
        .panel(Flex::column())
        .set_prop("animation", &PropInput::Text("fade".into()))
        .default_open(true);
    o.close();
    assert!(
        o.presence().is_some_and(|p| p.is_leaving()),
        "the named animation is playing"
    );

    // Untrusted input stays total: an unknown name leaves the surface as it was.
    let mut unknown = Overlay::new()
        .panel(Flex::column())
        .set_prop("animation", &PropInput::Text("bounce".into()))
        .default_open(true);
    unknown.close();
    assert!(
        !unknown.presence().is_some_and(|p| p.is_leaving()),
        "a cut, not a panic"
    );
}

/// **A surface opens on the name of an action** — the form a key, RPC and a plugin can use, since
/// none of them can hold a signal. Running the action opens it; closing it needs no name.
#[test]
fn a_surface_opens_when_the_action_it_names_runs() {
    let o = Overlay::new()
        .panel(Flex::column().child(Label::new("body")))
        .open("notes.show");
    assert!(!o.base().open.get_untracked());
    assert!(
        crate::fire_action(&o, "notes.show"),
        "the surface declares the action"
    );
    assert!(
        o.base().open.get_untracked(),
        "running it opens the surface"
    );
    heca_reactive::SignalUpdate::set(&o.base().open, false);
    assert!(!o.base().open.get_untracked());
}

/// **A closed surface answers only its opening action** — every other verb it declares, and
/// everything inside it, stays out of reach until it is open, as before.
#[test]
fn a_closed_surface_answers_only_its_opening_action() {
    use crate::builders::EventExt;
    use std::cell::Cell;
    use std::rc::Rc;

    let ran = Rc::new(Cell::new(false));
    let seen = ran.clone();
    let o = Overlay::new()
        .panel(Flex::column().child(Label::new("body")))
        .open("notes.show")
        .on_action("notes.clear", move || seen.set(true));
    assert!(
        !crate::fire_action(&o, "notes.clear"),
        "closed: its other verbs are unreachable"
    );
    assert!(!ran.get());
    assert_eq!(
        crate::hint::collect_actions(&o),
        vec!["notes.show".to_string()]
    );
    assert!(crate::fire_action(&o, "notes.show"));
}

/// **A surface given your signal writes it back when it closes itself**, so the state you hold is
/// never stale — the dismiss key, a choice or a click outside all close through `close()`.
#[test]
fn a_surface_that_closes_itself_writes_your_signal_false() {
    use heca_reactive::{SignalGet, SignalUpdate, signal};

    let editing = signal(true);
    let mut o = Overlay::new()
        .panel(Flex::column().child(Label::new("body")))
        .open(editing);
    editing.set(true);
    o.close();
    assert!(!editing.get_untracked(), "closing wrote your signal false");
}

/// **A surface follows a signal you already hold** — the door state binding needs.
///
/// It owned a signal and lent it out, so a caller could drive *its* state but never hand it
/// *theirs*. This is the other direction: the surface is up exactly when your signal is true.
#[test]
fn a_surface_follows_a_signal_of_your_own() {
    use heca_reactive::{SignalUpdate, signal};

    let editing = signal(false);
    let o = Overlay::new()
        .panel(Flex::column().child(Label::new("body")))
        .open(editing);

    assert!(!o.base().open.get_untracked());
    editing.set(true);
    assert!(
        o.base().open.get_untracked(),
        "your signal is the surface's state, not a copy of it"
    );
    editing.set(false);
    assert!(!o.base().open.get_untracked());
}

/// **A widget that declared no gesture is gone the moment it is closed**, and one that declared a
/// gesture stays until it has played out — the same call either way.
///
/// The point is that a caller never has to know which kind it is holding. Guarded because the
/// tempting shape is a caller asking "does this animate?" before deciding what to do, which is a
/// rule at the call site and therefore the bug.
#[test]
fn closing_cuts_or_plays_out_without_the_caller_knowing_which() {
    use crate::component::Component as _;
    use crate::widgets::Button;

    let mut cut = Button::from("Delete");
    cut.show();
    cut.close();
    assert!(
        !cut.presence().is_some_and(|p| p.is_leaving()),
        "nothing declared, so it is simply gone",
    );

    let mut plays = Overlay::new()
        .panel(Flex::column().child(Label::new("body")))
        .animation(crate::animation::Animation::Fade);
    plays.show();
    plays.close();
    assert!(
        plays.presence().is_some_and(|p| p.is_leaving()),
        "a declared gesture is still playing, so it is still on screen and still inert",
    );
}

/// **`.on_close` hears every close, once each** — written before `.open(signal)`, which replaces
/// the flag it listens to, and still heard: it starts listening on the first tick.
#[test]
fn on_close_hears_each_close_whatever_order_the_builders_were_written_in() {
    use crate::builders::PresenceExt;
    let closed = std::rc::Rc::new(std::cell::Cell::new(0));
    let open = heca_reactive::signal(true);
    let mut o = Overlay::new()
        .on_close({
            let closed = closed.clone();
            move || closed.set(closed.get() + 1)
        })
        .open(open)
        .panel(Label::new("hi"));
    o.tick(0.0);
    assert_eq!(closed.get(), 0, "open: nothing heard yet");
    open.set(false);
    assert_eq!(closed.get(), 1, "the close is heard");
    open.set(false);
    assert_eq!(closed.get(), 1, "staying closed is not another close");
    open.set(true);
    open.set(false);
    assert_eq!(closed.get(), 2, "the next close is heard too");
}

/// **Shown again on its way out, an overlay turns back from where it is** — by the call or by its
/// flag, it never hides on the way, and its exit is not reported as finished.
#[test]
fn reopened_mid_exit_it_turns_back_and_stays_on_screen() {
    use crate::animation::Animation;
    use crate::component::Component as _;
    use heca_reactive::{SignalGet as _, SignalUpdate as _};
    for by_flag in [false, true] {
        let mut o = Overlay::new()
            .panel(Flex::row())
            .animation(Animation::Fade.duration(crate::animation::millis(200)));
        crate::layout::LayoutEngine::new().compute(&mut o, Size::new(800.0, 600.0));
        o.show();
        crate::testing::settle(|| o.tick(0.05));
        o.close();
        o.tick(0.05);
        let mid = o.base().presence.frame().opacity;
        assert!(mid < 1.0, "on its way out: {mid}");

        if by_flag {
            o.base().open.set(true);
            o.tick(0.0);
        } else {
            o.show();
        }
        assert!(o.base().visible.get_untracked(), "it never hid");
        assert!(o.presence().is_some_and(|p| p.is_open() && !p.is_leaving()));
        assert!(
            (o.base().presence.frame().opacity - mid).abs() < 1e-4,
            "from where it was"
        );
        assert!(o.tick(0.049), "coming back");
        assert!(!o.tick(0.002), "in the 50 ms it had gone");
        assert!(o.base().visible.get_untracked(), "and it is up");
    }
}

#[test]
fn rebinding_open_after_layout_discards_the_old_pending_change() {
    use crate::runtime::{WindowFrame, WindowTree};

    let first = heca_reactive::signal(true);
    let current = heca_reactive::signal(true);
    let overlay = Overlay::new()
        .animation(Animation::Fade)
        .open(first)
        .panel(Label::new("body"));
    let mut window = WindowTree::new(overlay, crate::Theme::default());
    let size = Size::new(800.0, 600.0);
    window.frame(size, 0.0);

    first.set(false);
    window.interact(|overlay| Component::follow_open(overlay, current));
    window.frame(size, 0.0);
    assert!(
        current.get_untracked(),
        "the old close cannot write to the new signal"
    );

    current.set(false);
    window.frame(size, 0.0);
    assert!(window.tree().presence().is_some_and(|p| p.is_leaving()));
}

#[test]
fn an_overlay_closed_before_layout_has_no_exit_to_paint() {
    use crate::runtime::{WindowFrame, WindowTree};

    let open = heca_reactive::signal(true);
    let overlay = Overlay::new()
        .open(open)
        .animation(Animation::Fade)
        .panel(Label::new("body"));
    let mut window = WindowTree::new(overlay, crate::Theme::default());
    open.set(false);

    let scene = window.frame(Size::new(800.0, 600.0), 0.0);

    assert!(scene.iter().next().is_none());
    assert!(!window.tree().presence().is_some_and(|p| p.is_leaving()));
}

#[test]
fn replacing_a_derived_open_driver_stops_the_old_source_and_preserves_caller_signals() {
    use std::{cell::Cell, rc::Rc};

    let derived = heca_reactive::signal(false);
    let first = heca_reactive::signal(false);
    let current = heca_reactive::signal(false);
    let reads = Rc::new(Cell::new(0));
    let seen = reads.clone();
    let overlay = Overlay::new()
        .open(first)
        .open(move || {
            seen.set(seen.get() + 1);
            derived.get()
        })
        .open(current);
    let previous_reads = reads.get();

    derived.set(true);

    assert_eq!(reads.get(), previous_reads);
    assert!(!first.get_untracked());
    assert!(!overlay.is_shown());
}

#[test]
fn replacing_a_named_open_driver_retires_its_old_action() {
    let overlay = Overlay::new().open("first.show").open("current.show");

    assert!(!crate::fire_action(&overlay, "first.show"));
    assert!(crate::fire_action(&overlay, "current.show"));
    assert!(overlay.is_shown());
}

#[test]
fn a_mounted_close_callback_follows_the_replacement_source() {
    use crate::builders::PresenceExt;

    let first = heca_reactive::signal(true);
    let next = heca_reactive::signal(true);
    let closed = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut surface = Overlay::new().open(first).on_close({
        let closed = closed.clone();
        move || closed.set(closed.get() + 1)
    });
    surface.tick(0.0);
    let mut surface = surface.open(next);
    surface.tick(0.0);

    first.set(false);
    assert_eq!(closed.get(), 0);
    next.set(false);
    assert_eq!(closed.get(), 1);

    next.set(true);
    let _surface = surface.open(heca_reactive::signal(false));
    next.set(false);
    assert_eq!(closed.get(), 2);
}
