use super::*;
use heca_grid_ui::FrameWalk as _;

#[test]
fn a_child_zoom_does_not_scale_its_parents_translation() {
    let theme = Theme::default();
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(&mut scene, &theme);
    let rect = Rectangle::from_size(Size::new(8.0, 8.0));
    cx.with_translate(100.0, 0.0, |cx| {
        cx.with_scale(0.5, rect.loc, |cx| cx.fill(rect, theme.colors.surface));
    });
    let expected = Rectangle::new(Point::new(100.0, 0.0), Size::new(4.0, 4.0));
    assert!(matches!(scene.iter().next(), Some(DrawCommand::Rect(r)) if r.rect == expected));
}

#[test]
fn culling_and_clipping_use_the_picture_that_reaches_the_window() {
    let theme = Theme::default();
    let mut scene = Scene::new();
    let viewport = Size::new(100.0, 100.0);
    let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(viewport);
    let source = Rectangle::new(Point::new(400.0, 0.0), Size::new(16.0, 16.0));
    cx.with_clip(Rectangle::from_size(viewport), |cx| {
        cx.with_scale(0.125, Point::default(), |cx| {
            assert!(!cx.out_of_sight(source));
            cx.fill(source, theme.colors.surface);
        });
    });
    let expected = Rectangle::new(Point::new(50.0, 0.0), Size::new(2.0, 2.0));
    assert!(
        scene
            .iter()
            .any(|cmd| matches!(cmd, DrawCommand::Rect(r) if r.rect == expected))
    );
}

#[test]
fn partial_redraw_covers_both_painted_positions_of_a_sliding_subtree() {
    use heca_grid_ui::{
        Animation,
        animation::Slide,
        collect_damage,
        runtime::{WindowFrame, WindowTree},
    };
    let mut root = Flex::row()
        .animation(Animation::of(Slide::new().distance(300.0)))
        .child(Label::new("Moving"));
    root.show();
    let mut window = WindowTree::new(root, Theme::default());
    let mut frame = |dt| {
        let scene = window.frame(Size::new(800.0, 200.0), dt);
        let text = scene
            .iter()
            .find_map(|cmd| match cmd {
                DrawCommand::Text(t) => Some(t.rect),
                _ => None,
            })
            .expect("visible label");
        (text, collect_damage(window.tree()).expect("moving subtree"))
    };
    let (before, _) = frame(0.0);
    let (after, damage) = frame(0.04);
    assert!(after.loc.x < before.loc.x);
    for text in [before, after] {
        assert_eq!(
            damage.intersection(text),
            Some(text),
            "{text:?} outside {damage:?}"
        );
    }
}

#[test]
fn nested_zooms_keep_each_widgets_own_fixed_point() {
    let theme = Theme::default();
    let mut scene = Scene::new();
    let box_at = Rectangle::new(Point::new(40.0, 40.0), Size::new(8.0, 8.0));
    let mut cx = PaintCx::new(&mut scene, &theme);
    cx.with_scale(0.5, Point::new(10.0, 10.0), |cx| {
        cx.with_scale(2.0, box_at.loc, |cx| cx.fill(box_at, theme.colors.surface));
    });
    cx.fill(box_at, theme.colors.surface);
    let boxes: Vec<_> = scene
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCommand::Rect(rect) => Some(rect.rect),
            _ => None,
        })
        .collect();
    assert_eq!(
        boxes,
        [Rectangle::new(Point::new(25.0, 25.0), box_at.size), box_at]
    );
}

#[test]
fn paint_cx_culls_offscreen_content_but_not_headless() {
    let theme = Theme::default();
    let vp = Size::new(800.0, 600.0);
    let off = Rectangle::new(Point::new(10.0, 5000.0), Size::new(100.0, 40.0)); // far below
    let on = Rectangle::new(Point::new(10.0, 10.0), Size::new(100.0, 40.0));

    // On-screen content is painted.
    let mut scene = Scene::new();
    {
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(vp);
        cx.fill(on, theme.colors.surface);
    }
    assert_eq!(scene.len(), 1, "on-screen rect is painted");

    // Content fully outside the viewport (rect + text) emits nothing.
    let mut scene = Scene::new();
    {
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(vp);
        cx.fill(off, theme.colors.surface);
        cx.text(
            off,
            "hidden",
            theme.colors.foreground,
            15.0,
            TextAlign::Start,
            TextStyle::REGULAR,
        );
    }
    assert!(scene.is_empty(), "content far below the viewport is culled");

    // With no viewport set (headless / tests) nothing is ever culled.
    let mut scene = Scene::new();
    {
        let mut cx = PaintCx::new(&mut scene, &theme);
        cx.fill(off, theme.colors.surface);
    }
    assert_eq!(
        scene.len(),
        1,
        "no viewport ⇒ no culling (headless default)"
    );
}

#[test]
fn with_clip_wraps_body_draws_in_push_and_pop_clip() {
    use heca_grid_ui::PaintCx;

    let theme = Theme::default();
    let mut scene = Scene::new();
    let clip = Rectangle::new(Point::new(0.0, 0.0), Size::new(50.0, 50.0));
    {
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(Size::new(100.0, 100.0));
        cx.with_clip(clip, |cx| {
            cx.rect(
                Rectangle::new(Point::new(5.0, 5.0), Size::new(10.0, 10.0)),
                theme.colors.surface,
                None,
                0.0,
                None,
            );
        });
    }

    let cmds: Vec<&DrawCommand> = scene.iter().collect();
    assert!(
        matches!(cmds.first(), Some(DrawCommand::PushClip(r)) if *r == clip),
        "the body is opened by a PushClip carrying the clip rect"
    );
    assert!(
        matches!(cmds.last(), Some(DrawCommand::PopClip)),
        "the clip is popped after the body"
    );
    assert!(
        cmds.iter().any(|c| matches!(c, DrawCommand::Rect(_))),
        "the clipped rect sits between the push and pop"
    );
}

#[test]
fn focused_input_requests_a_timed_caret_redraw_not_continuous() {
    use heca_grid_ui::{FocusManager, Input};

    let mut input = Input::new().value("hi");
    LayoutEngine::new().compute(&mut input, Size::new(200.0, 60.0));

    // The caret is never a continuous animation: tick reports no animating frame.
    assert!(
        !input.tick(heca_grid_ui::testing::FRAME_SECONDS),
        "an input never drives the continuous redraw loop"
    );
    // Unfocused: nothing to redraw on a timer.
    assert_eq!(
        input.next_redraw(),
        None,
        "an unfocused input asks for no timed redraw"
    );

    // Focused: it schedules a wake at its next caret toggle (within a half period),
    // so the host sleeps until then instead of redrawing every frame.
    let mut focus = FocusManager::new();
    focus.advance(&mut input, true);
    let nr = input
        .next_redraw()
        .expect("a focused input schedules a timed caret redraw");
    assert!(
        nr > 0.0 && nr <= BLINK_PERIOD_HALF + 1e-3,
        "caret wake is within the half blink period, got {nr}"
    );
}
const BLINK_PERIOD_HALF: f32 = 0.5;

#[test]
fn collect_damage_unions_dirty_widgets_then_clears_flags() {
    use heca_grid_ui::{Component, collect_damage};

    let mut ui = Flex::row()
        .child(Button::primary("A"))
        .child(Button::secondary("B"));
    LayoutEngine::new().compute(&mut ui, Size::new(400.0, 100.0));

    // A fresh tree needs its first paint; collecting reports damage and clears flags.
    assert!(
        collect_damage(&ui).is_some(),
        "a fresh tree needs its first paint"
    );
    assert!(
        collect_damage(&ui).is_none(),
        "flags cleared → no damage on the next collect"
    );

    // Marking one widget dirty → damage covers (at least) that widget's bounds.
    let b = ui.base().children[1].base().bounds;
    ui.base().children[1].base().mark_needs_paint();
    let d = collect_damage(&ui).expect("a marked widget reports damage");
    assert!(
        d.loc.x <= b.loc.x && d.loc.x + d.size.w >= b.loc.x + b.size.w,
        "damage horizontally covers the marked widget"
    );
}

#[test]
fn every_surface_animation_frame_damages_the_surface_through_its_final_exit() {
    use heca_grid_ui::{Animation, Component, Overlay, collect_damage};

    let viewport = Size::new(800.0, 600.0);
    let mut ui = Flex::column()
        .width(Length::Px(viewport.w as f32))
        .height(Length::Px(viewport.h as f32))
        .child(Label::new("Unrelated animation"))
        .child(
            Overlay::new()
                .animation(Animation::ZoomFade)
                .panel(Label::new("Animated surface")),
        );
    LayoutEngine::new().compute(&mut ui, viewport);
    collect_damage(&ui);
    ui.base_mut().children[1].show();
    collect_damage(&ui); // The input frame has already painted the opening edge.

    for closing in [false, true] {
        if closing {
            ui.base_mut().children[1].close();
        }
        let mut frames = 0;
        loop {
            let overlay = ui.base_mut().children[1].as_mut();
            let previous = overlay.base().presence.frame();
            let was_shown = overlay.is_shown();
            let moving = overlay.tick(heca_grid_ui::testing::FRAME_SECONDS);
            let changed =
                previous != overlay.base().presence.frame() || was_shown != overlay.is_shown();
            // A spinner elsewhere must not mask a missing surface invalidation.
            ui.base().children[0].base().mark_needs_paint();
            let damage = collect_damage(&ui).expect("the unrelated widget is dirty");
            if changed {
                frames += 1;
                assert!(
                    damage.loc.x <= 0.0
                        && damage.loc.y <= 0.0
                        && damage.loc.x + damage.size.w >= viewport.w
                        && damage.loc.y + damage.size.h >= viewport.h,
                    "every changed surface frame must repaint the viewport, closing={closing}: {damage:?}"
                );
            }
            if !moving {
                break;
            }
        }
        assert!(
            frames > 1,
            "the test must exercise several animation frames"
        );
    }
    assert!(!ui.base().children[1].is_shown());
    assert!(
        collect_damage(&ui).is_none(),
        "settled surfaces must stop invalidating"
    );
}

#[test]
fn resizable_paints_one_editor_and_three_grip_lines() {
    let mut editor =
        heca_grid_ui::Resizable::new().child(Input::new().value("editor").multiline(true));
    LayoutEngine::new().compute(&mut editor, Size::new(400., 300.));
    let scene = common::paint(&editor, &Theme::default());
    let words = scene
        .iter()
        .filter(|cmd| matches!(cmd,DrawCommand::Text(t) if t.text=="editor"))
        .count();
    let lines = scene
        .iter()
        .filter(|cmd| matches!(cmd, DrawCommand::Line(_)))
        .count();
    assert_eq!((words, lines), (1, 3));
}

#[test]
fn inherited_fade_damages_overflow_only_where_painted() {
    use heca_grid_ui::{Animation, Overflow, collect_damage};
    for overflow in [Overflow::Visible, Overflow::Clip] {
        let mut root = Flex::column()
            .width(100.)
            .height(100.)
            .overflow(overflow)
            .animation(Animation::Fade)
            .child(
                Flex::column()
                    .min_width(300.)
                    .height(300.)
                    .shrink(0.)
                    .child(Label::new("child")),
            );
        LayoutEngine::new().compute(&mut root, Size::new(500., 500.));
        root.base_mut().presence.assume_open(true);
        root.base_mut().presence.leave();
        collect_damage(&root);
        root.tick(heca_grid_ui::testing::FRAME_SECONDS);
        let opacity = root.base().presence.frame().opacity;
        assert!(opacity > 0. && opacity < 1.);
        let damage = collect_damage(&root).unwrap();
        assert_eq!(
            damage.contains(Point::new(299., 299.)),
            overflow == Overflow::Visible,
            "{damage:?}"
        );
        assert!(collect_damage(&root).is_none());
    }
}

#[test]
fn hiding_a_fully_clipped_container_erases_its_fixed_layer() {
    use heca_grid_ui::{Overflow, Overlay, collect_damage};
    use heca_reactive::{SignalUpdate, signal};
    let hidden = signal(false);
    let mut root = Flex::column()
        .height(50.)
        .width(500.)
        .overflow(Overflow::Clip)
        .child(Flex::column().height(300.).shrink(0.))
        .child(
            Flex::column()
                .area("holder")
                .height(80.)
                .shrink(0.)
                .hidden(hidden)
                .child(
                    Overlay::new()
                        .default_open(true)
                        .panel(Label::new("Floating")),
                ),
        );
    LayoutEngine::new().compute(&mut root, Size::new(800., 600.));
    assert!(
        heca_grid_ui::area(&root, "holder")
            .unwrap()
            .base()
            .bounds
            .loc
            .y
            >= 300.
    );
    let corner = Point::new(700., 520.);
    assert!(collect_damage(&root).unwrap().contains(corner));
    assert!(collect_damage(&root).is_none());
    hidden.set(true);
    LayoutEngine::new().compute(&mut root, Size::new(800., 600.));
    assert!(collect_damage(&root).is_some_and(|damage| damage.contains(corner)));
    assert!(collect_damage(&root).is_none());
}

#[test]
fn moving_inside_a_clip_damages_even_when_both_halos_cover_the_clip() {
    use heca_grid_ui::{Overflow, collect_damage, shift_subtree};
    let mut root = Flex::column()
        .width(40.)
        .height(32.)
        .overflow(Overflow::Clip)
        .child(Label::new("x").area("word"));
    LayoutEngine::new().compute(&mut root, Size::new(200., 200.));
    collect_damage(&root);
    shift_subtree(
        heca_grid_ui::component::area_slot(root.base_mut(), "word")
            .unwrap()
            .as_mut(),
        4.,
        0.,
    );
    assert!(
        collect_damage(&root)
            .unwrap()
            .contains_rect(root.base().bounds)
    );
}

#[test]
fn moving_a_pane_off_a_clip_edge_clears_the_glow_outside_that_edge() {
    use heca_grid_ui::{Overflow, Pane, collect_damage, shift_subtree};
    let mut root = Flex::column()
        .width(300.)
        .height(200.)
        .overflow(Overflow::Clip)
        .child(Pane::new().area("pane").width(80.).height(80.));
    LayoutEngine::new().compute(&mut root, Size::new(500., 500.));
    collect_damage(&root);
    let pane = heca_grid_ui::component::area_slot(root.base_mut(), "pane").unwrap();
    let edge = pane.base().bounds.loc;
    shift_subtree(pane.as_mut(), 100., 0.);
    let damage = collect_damage(&root).expect("a moved frame");
    assert!(
        damage.contains(Point::new(edge.x - 1., edge.y + 10.)),
        "{damage:?}"
    );
}

#[test]
fn a_sliding_frame_can_glow_through_an_edge_its_layout_box_crosses() {
    use heca_grid_ui::{
        Animation, Overflow, Pane, animation::Slide, collect_damage, shift_subtree,
    };
    let mut root = Flex::column()
        .width(300.)
        .height(200.)
        .overflow(Overflow::Clip)
        .child(
            Pane::new()
                .area("pane")
                .width(80.)
                .height(80.)
                .animation(Animation::of(Slide::new().distance(20.))),
        );
    LayoutEngine::new().compute(&mut root, Size::new(500., 500.));
    let pane = heca_grid_ui::component::area_slot(root.base_mut(), "pane").unwrap();
    let edge = pane.base().bounds.loc;
    shift_subtree(pane.as_mut(), -20., 0.);
    pane.base_mut().presence.assume_open(false);
    pane.base_mut().presence.enter();
    assert_eq!(pane.base().presence.frame().offset.0, 20.);
    collect_damage(&root);
    let pane = heca_grid_ui::component::area_slot(root.base_mut(), "pane").unwrap();
    pane.base_mut().presence.tick(1.0);
    assert_eq!(pane.base().presence.frame().offset.0, 0.);
    let damage = collect_damage(&root).expect("the last frame erases the translated glow");
    assert!(
        damage.contains(Point::new(edge.x - 1., edge.y + 10.)),
        "{damage:?}"
    );
}

#[test]
fn moving_content_damages_the_scroll_regions_painted_bleed() {
    use heca_grid_ui::{ScrollRegion, collect_damage, shift_subtree};
    let mut root = ScrollRegion::new()
        .width(200.)
        .height(100.)
        .child(Flex::row().area("content").width(80.).height(60.));
    LayoutEngine::new().compute(&mut root, Size::new(500., 500.));
    let cut = root.children_clip(&Theme::default()).unwrap().rect;
    assert!(cut.loc.x < root.base().bounds.loc.x);
    let shift = |root: &mut ScrollRegion, dx| {
        let child = heca_grid_ui::component::area_slot(root.base_mut(), "content").unwrap();
        shift_subtree(child.as_mut(), dx, 0.);
    };
    shift(&mut root, -30.);
    collect_damage(&root);
    shift(&mut root, -1.);
    let damage = collect_damage(&root).expect("a moving child");
    assert!(
        damage.contains(Point::new(cut.loc.x + 0.1, cut.loc.y + 10.)),
        "{damage:?}"
    );
}
