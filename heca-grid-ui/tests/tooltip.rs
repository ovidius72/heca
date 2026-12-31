use heca_reactive::{SignalUpdate as _, signal};
mod common;

use heca_grid_ui::FrameWalk as _;
use heca_grid_ui::prelude::*;
use heca_grid_ui::{Base, DrawCommand, Event, LayoutEngine, PaintCx, Point, Scene, Size, Theme};

#[test]
fn the_hovered_fields_tooltip_wins_over_its_rows_general_help() {
    let mut row = Flex::row()
        .tooltip("General row help")
        .tooltip_delay(heca_grid_ui::Motion::Time(
            std::time::Duration::from_millis(0),
        ))
        .child(
            Label::new("Short path")
                .tooltip("/the/complete/folder/path")
                .tooltip_delay(heca_grid_ui::Motion::Time(
                    std::time::Duration::from_millis(0),
                )),
        )
        .child(Label::new("Other field"));
    LayoutEngine::new().compute(&mut row, Size::new(600.0, 100.0));
    for (index, expected, absent) in [
        (0, "/the/complete/folder/path", "General row help"),
        (1, "General row help", "/the/complete/folder/path"),
    ] {
        let rect = row.base().children[index].base().bounds;
        let point = Point::new(
            rect.loc.x + rect.size.w / 2.0,
            rect.loc.y + rect.size.h / 2.0,
        );
        heca_grid_ui::dispatch(&mut row, &Event::pointer_moved(point));
        let scene = common::paint_via_child(&row, &Theme::default());
        let shown = |word| {
            scene
                .iter()
                .any(|cmd| matches!(cmd, DrawCommand::Text(text) if text.text == word))
        };
        assert!(shown(expected), "missing {expected}");
        assert!(
            !shown(absent),
            "wrong tooltip covered the hovered field: {absent}"
        );
        assert_eq!(
            row.next_redraw(),
            None,
            "the covered tooltip does not book frames"
        );
    }
}

#[test]
fn tooltip_reveals_after_a_hover_delay_and_hides_on_leave() {
    use heca_grid_ui::Tooltip;

    // Reveal is wall-clock timed (like the Input caret), so the test sleeps past a
    // short delay rather than feeding simulated `dt`.
    let mut tip = Tooltip::from("HELP")
        .child(Row::new().variant(RowVariant::List).child(Label::new("X")))
        .delay(heca_grid_ui::Motion::Time(
            std::time::Duration::from_millis(50),
        ));

    // Render + report whether the bubble text was painted.
    let shows_help = |tip: &mut Tooltip| -> bool {
        LayoutEngine::new().compute(tip, Size::new(300.0, 200.0));
        let theme = Theme::default();
        // **`paint_via_child`, the way a host paints a tree** — the bubble is drawn by the
        // framework from the declaration on the widget's base, beside the hint letter and the
        // drag feedback, so a bare `.paint(cx)` shows the widget and none of the three.
        let scene = common::paint_via_child(tip, &theme);
        scene
            .iter()
            .any(|c| matches!(c, DrawCommand::Text(t) if t.text == "HELP"))
    };

    // Idle: no bubble.
    assert!(!shows_help(&mut tip), "hidden before hover");

    // Hover, but not past the delay yet.
    LayoutEngine::new().compute(&mut tip, Size::new(300.0, 200.0));
    let b = tip.base().bounds;
    let center = Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    heca_grid_ui::dispatch(&mut tip, &Event::pointer_moved(center));
    assert!(
        !shows_help(&mut tip),
        "still hidden before the delay elapses"
    );

    // Past the delay: the bubble shows.
    std::thread::sleep(std::time::Duration::from_millis(120));
    assert!(shows_help(&mut tip), "bubble reveals after the hover delay");

    // Pointer leaves: hidden again immediately.
    heca_grid_ui::dispatch(&mut tip, &Event::pointer_moved(Point::new(-50.0, -50.0)));
    assert!(!shows_help(&mut tip), "hidden once the pointer leaves");
}

/// **A tooltip is a property of the widget, not a box around it** — declared with one builder on
/// any widget, revealed and drawn by the framework.
///
/// This is the capability the wrapper used to be the only way to get, and it is what lets a widget
/// held by a typed container (a `ButtonGroup` takes `Button` children) carry one at all: wrapping
/// it would change what it is, so the container would refuse it.
#[test]
fn any_widget_declares_its_own_tooltip_without_being_wrapped() {
    use heca_grid_ui::TooltipExt;

    let mut button = Button::from("Close")
        .tooltip("Close the pane")
        .tooltip_delay(heca_grid_ui::Motion::Time(
            std::time::Duration::from_millis(20),
        ));

    let shows = |b: &mut Button| -> bool {
        LayoutEngine::new().compute(b, Size::new(300.0, 200.0));
        let theme = Theme::default();
        let scene = common::paint_via_child(b, &theme);
        scene
            .iter()
            .any(|c| matches!(c, DrawCommand::Text(t) if t.text == "Close the pane"))
    };

    assert!(
        !shows(&mut button),
        "nothing is said before the pointer arrives"
    );

    LayoutEngine::new().compute(&mut button, Size::new(300.0, 200.0));
    let b = button.base().bounds;
    let center = Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    heca_grid_ui::dispatch(&mut button, &Event::pointer_moved(center));
    std::thread::sleep(std::time::Duration::from_millis(60));
    assert!(
        shows(&mut button),
        "the bubble reveals once the pointer has rested"
    );

    heca_grid_ui::dispatch(&mut button, &Event::pointer_moved(Point::new(-50.0, -50.0)));
    assert!(
        !shows(&mut button),
        "and goes as soon as the pointer leaves"
    );
}

/// **The host is woken to show a bubble the pointer is already resting on.** Without this the
/// reveal waits for the next unrelated event — the user nudging the mouse a second time — because
/// a still pointer produces no frames of its own.
#[test]
fn a_pending_tooltip_asks_the_host_to_wake_for_it() {
    use heca_grid_ui::TooltipExt;

    let mut button = Button::from("Close").tooltip("Close the pane");
    LayoutEngine::new().compute(&mut button, Size::new(300.0, 200.0));
    assert_eq!(
        button.next_redraw(),
        None,
        "nothing pending while unhovered"
    );

    let b = button.base().bounds;
    let center = Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    heca_grid_ui::dispatch(&mut button, &Event::pointer_moved(center));
    let wake = button
        .next_redraw()
        .expect("a pending reveal wakes the host");
    assert!(
        wake > 0.0 && wake <= 0.5,
        "it wakes at the reveal, not sooner or later (got {wake})"
    );
}

#[test]
fn tooltip_is_transparent_to_child_events() {
    use heca_grid_ui::{FocusManager, Tooltip};
    use std::cell::Cell;
    use std::rc::Rc;

    let clicks = Rc::new(Cell::new(0u32));
    let sink = clicks.clone();
    let mut tip = Tooltip::from("open").child(
        Row::new()
            .variant(RowVariant::List)
            .child(Label::new("file"))
            .on_click(move |_| sink.set(sink.get() + 1)),
    );
    LayoutEngine::new().compute(&mut tip, Size::new(200.0, 60.0));

    let mut focus = FocusManager::new();
    focus.advance(&mut tip, true);
    assert_eq!(
        focus.focused(&mut tip),
        Some(0),
        "wrapped child is reachable by Tab"
    );
    common::press_key(&mut tip, heca_grid_ui::GridKey::Enter);
    assert_eq!(
        clicks.get(),
        1,
        "Enter activates the wrapped child through the tooltip"
    );
}

#[test]
fn tooltip_flips_to_fit_the_viewport() {
    use heca_grid_ui::{Component, DrawCommand, Tooltip, TooltipSide};

    // A `Bottom` tooltip whose target sits near the viewport's bottom edge has no
    // room below → it must flip above the target.
    let vp = Size::new(300.0, 100.0);
    let mut tip = Tooltip::from("HELP")
        .child(Row::new().variant(RowVariant::List).child(Label::new("X")))
        .side(TooltipSide::Bottom)
        .delay(heca_grid_ui::Motion::Time(
            std::time::Duration::from_millis(0),
        ));
    LayoutEngine::new().compute(&mut tip, vp);

    // Shove the whole subtree down so the target is near the bottom edge.
    fn shift(c: &mut dyn Component, dy: f64) {
        c.base_mut().bounds.loc.y += dy;
        for ch in c.base_mut().children.iter_mut() {
            shift(ch.as_mut(), dy);
        }
    }
    shift(&mut tip, 82.0);

    let b = tip.base().bounds;
    let center = Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    heca_grid_ui::dispatch(&mut tip, &Event::pointer_moved(center));

    let theme = Theme::default();
    let mut scene = Scene::new();
    {
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(vp);
        heca_grid_ui::paint_child(&tip, &mut cx);
    }
    let bubble = scene
        .iter()
        .find_map(|c| match c {
            DrawCommand::Text(t) if t.text == "HELP" => Some(t.rect),
            _ => None,
        })
        .expect("tooltip bubble is painted");
    assert!(
        bubble.loc.y < b.loc.y,
        "Bottom tooltip with no room below flips above the target (bubble {} < target {})",
        bubble.loc.y,
        b.loc.y
    );
}

/// **A quick tooltip is a name for a shorter rest**, on every widget: the library's own quick
/// delay, shorter than the default, and nothing at all on a widget that declared no tooltip.
#[test]
fn a_quick_tooltip_rests_for_the_librarys_quick_delay() {
    use heca_grid_ui::widgets::tooltip::{QUICK_SHARE, default_delay};

    let plain = Label::new("main").tooltip("feat/long-branch-name");
    let quick = Label::new("main")
        .tooltip("feat/long-branch-name")
        .tooltip_quick(true);
    assert_eq!(
        plain.base().tooltip.as_ref().map(|t| t.delay()),
        Some(default_delay())
    );
    assert_eq!(
        quick.base().tooltip.as_ref().map(|t| t.delay()),
        Some(default_delay() * QUICK_SHARE)
    );
    const { assert!(QUICK_SHARE < 1.0) };

    let none = Label::new("main").tooltip_quick(true);
    assert!(
        none.base().tooltip.is_none(),
        "no tooltip declared: nothing to speed up"
    );
}

/// The bubble around a widget's tooltip, and every text it drew — hovered, past the delay.
fn hovered_tip(
    mut widget: impl Component,
) -> (
    heca_grid_ui::Rectangle,
    Vec<(String, heca_grid_ui::Rectangle)>,
) {
    use heca_grid_ui::DrawCommand;
    let vp = Size::new(600.0, 400.0);
    LayoutEngine::new().compute(&mut widget, vp);
    let b = widget.base().bounds;
    heca_grid_ui::dispatch(
        &mut widget,
        &Event::pointer_moved(Point::new(
            b.loc.x + b.size.w / 2.0,
            b.loc.y + b.size.h / 2.0,
        )),
    );
    let theme = Theme::default();
    let mut scene = Scene::new();
    {
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(vp);
        heca_grid_ui::paint_child(&widget, &mut cx);
    }
    let texts: Vec<_> = scene
        .overlay_layer()
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some((t.text.clone(), t.rect)),
            _ => None,
        })
        .collect();
    let bubble = scene
        .overlay_layer()
        .iter()
        .find_map(|c| match c {
            DrawCommand::Rect(r)
                if r.rect.size.w > 0.0 && texts.iter().all(|(_, t)| contains(r.rect, *t)) =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("the bubble's panel is drawn around what it holds");
    (bubble, texts)
}

fn contains(outer: heca_grid_ui::Rectangle, inner: heca_grid_ui::Rectangle) -> bool {
    inner.loc.x >= outer.loc.x - 0.5
        && inner.loc.y >= outer.loc.y - 0.5
        && inner.loc.x + inner.size.w <= outer.loc.x + outer.size.w + 0.5
        && inner.loc.y + inner.size.h <= outer.loc.y + outer.size.h + 0.5
}

/// **A tooltip of two lines is two lines inside a bubble two lines tall** — the bubble is laid out
/// around its words, never measured by counting characters on one line.
#[test]
fn a_multi_line_tooltip_stays_inside_its_bubble() {
    let (one, one_texts) = hovered_tip(Button::from("X").tooltip("zsh").tooltip_delay(
        heca_grid_ui::Motion::Time(std::time::Duration::from_millis(0)),
    ));
    let (two, two_texts) = hovered_tip(Button::from("X").tooltip("zsh\npane-1").tooltip_delay(
        heca_grid_ui::Motion::Time(std::time::Duration::from_millis(0)),
    ));
    assert_eq!(
        one_texts
            .iter()
            .map(|(t, _)| t.as_str())
            .collect::<Vec<_>>(),
        ["zsh"]
    );
    assert_eq!(
        two_texts
            .iter()
            .map(|(t, _)| t.as_str())
            .collect::<Vec<_>>(),
        ["zsh", "pane-1"]
    );
    assert!(
        two_texts.iter().all(|(_, rect)| contains(two, *rect)),
        "every line inside the bubble"
    );
    // One line more: the bubble grows by that line's height, its edge and padding the same.
    let line = two_texts[1].1.size.h;
    assert!(
        (two.size.h - one.size.h - line).abs() < 1.0,
        "two lines make a bubble one line taller ({} vs {}, a line {line})",
        two.size.h,
        one.size.h
    );
}

/// **A tooltip can be a widget** — the same `.tooltip(..)`, handed a segmented `Tag`, shows the tag
/// inside the bubble.
#[test]
fn a_tooltip_holds_a_widget() {
    let tag = Tag::new("claude")
        .segment_text("opus")
        .segment_text("~/projects/heca");
    let (bubble, texts) = hovered_tip(Button::from("X").tooltip(tag).tooltip_delay(
        heca_grid_ui::Motion::Time(std::time::Duration::from_millis(0)),
    ));
    for word in ["claude", "opus", "~/projects/heca"] {
        let (_, rect) = texts
            .iter()
            .find(|(t, _)| t == word)
            .unwrap_or_else(|| panic!("{word} is shown"));
        assert!(contains(bubble, *rect), "{word} inside the bubble");
    }
}

/// **A tooltip handed a signal follows it** — the words change without the widget being rebuilt.
#[test]
fn a_tooltip_follows_the_signal_it_was_given() {
    let words = signal("before".to_string());
    let mut button = Button::from("X")
        .tooltip(words)
        .tooltip_delay(heca_grid_ui::Motion::Time(
            std::time::Duration::from_millis(0),
        ));
    assert_eq!(
        hovered_tip(
            Button::from("X")
                .tooltip(words)
                .tooltip_delay(heca_grid_ui::Motion::Time(
                    std::time::Duration::from_millis(0)
                ))
        )
        .1[0]
            .0,
        "before"
    );
    words.set("after".into());
    LayoutEngine::new().compute(&mut button, Size::new(600.0, 400.0));
    assert_eq!(hovered_tip(button).1[0].0, "after");
}

/// **A bubble that appears, or goes, is a change to repaint — with nothing marking it.** It comes
/// on a timed wake, when no event touched the widget; a host that repaints only what changed
/// (`collect_damage`) must still get the bubble's whole rect, or it draws the bubble cut to
/// whatever else changed, or not at all. Going, the old rect is repainted too, so no ghost stays.
///
/// A host paints and then asks what changed (the showcase), so the bubble may come due between the
/// two: then it is not on screen yet, and the widget asks for one more frame at once.
#[test]
fn a_bubble_appearing_or_going_is_damage_with_its_whole_rect() {
    use heca_grid_ui::Component as _;
    let vp = Size::new(600.0, 400.0);
    let theme = Theme::default();
    let paint = |root: &Flex| {
        let mut scene = Scene::new();
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(vp);
        heca_grid_ui::paint_child(root, &mut cx);
    };
    let mut root = Flex::row().child(Button::from("X").tooltip("zsh\npane-1").tooltip_delay(
        heca_grid_ui::Motion::Time(std::time::Duration::from_millis(50)),
    ));
    LayoutEngine::new().compute(&mut root, vp);
    let b = root.base().children[0].base().bounds;
    heca_grid_ui::dispatch(
        &mut root,
        &Event::pointer_moved(Point::new(
            b.loc.x + b.size.w / 2.0,
            b.loc.y + b.size.h / 2.0,
        )),
    );
    paint(&root);
    let _ = heca_grid_ui::collect_damage(&root); // the hover itself
    let (bubble, _) = hovered_tip(Button::from("X").tooltip("zsh\npane-1").tooltip_delay(
        heca_grid_ui::Motion::Time(std::time::Duration::from_millis(0)),
    ));
    let covers = |damage: heca_grid_ui::Rectangle| damage.size.h >= b.size.h + bubble.size.h;

    // Painted before the delay ran out, asked after: the bubble is due but not on screen.
    std::thread::sleep(std::time::Duration::from_millis(100));
    let _ = heca_grid_ui::collect_damage(&root);
    assert_eq!(
        root.next_redraw(),
        Some(0.0),
        "a due bubble not painted yet asks for a frame now"
    );
    paint(&root);
    let shown = heca_grid_ui::collect_damage(&root)
        .expect("the frame that paints the bubble repaints its rect");
    assert!(
        covers(shown),
        "the damage covers the bubble, not only the button: {shown:?}"
    );
    paint(&root);
    assert!(
        heca_grid_ui::collect_damage(&root).is_none(),
        "a bubble already on screen is not damage again"
    );
    assert_eq!(root.next_redraw(), None, "and asks for nothing");

    heca_grid_ui::dispatch(&mut root, &Event::pointer_moved(Point::new(-50.0, -50.0)));
    paint(&root);
    let gone = heca_grid_ui::collect_damage(&root).expect("the bubble going is damage");
    assert!(covers(gone), "its old place is repainted: {gone:?}");
}

/// **A bubble near the window's right edge stays inside the window** — shifted left along its side,
/// as it flips between top and bottom (a tip on a row in the right sidebar).
#[test]
fn a_bubble_by_the_right_edge_is_kept_inside_the_window() {
    let vp = Size::new(400.0, 300.0);
    let mut root = Flex::row().width("100%").justify("end").child(
        Button::from("X")
            .tooltip("a long tooltip near the right edge")
            .tooltip_delay(heca_grid_ui::Motion::Time(
                std::time::Duration::from_millis(0),
            )),
    );
    LayoutEngine::new().compute(&mut root, vp);
    let b = root.base().children[0].base().bounds;
    // Its frame, drawn just outside it, touches the edge.
    let frame = f64::from(heca_grid_ui::frame_reach(
        heca_grid_ui::theme::FrameStyle::Bordered,
        heca_grid_ui::theme::edge_width(&heca_theme::Theme::default()),
    ));
    assert!(
        b.loc.x + b.size.w + frame > vp.w - 1.0,
        "the button sits at the right edge"
    );
    heca_grid_ui::dispatch(
        &mut root,
        &Event::pointer_moved(Point::new(
            b.loc.x + b.size.w / 2.0,
            b.loc.y + b.size.h / 2.0,
        )),
    );
    let theme = Theme::default();
    let mut scene = Scene::new();
    {
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(vp);
        heca_grid_ui::paint_child(&root, &mut cx);
    }
    let texts: Vec<_> = scene
        .overlay_layer()
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some(t.rect),
            _ => None,
        })
        .collect();
    assert!(!texts.is_empty(), "the tip is drawn");
    for t in texts {
        assert!(
            t.loc.x >= 0.0 && t.loc.x + t.size.w <= vp.w + 0.5,
            "inside the window: {t:?}"
        );
    }
}

/// **The bubble is a light layer of its own**: a long tip wraps inside the window rather than
/// running off it, and its frame is the accent edge and halo of a hover bubble.
#[test]
fn a_long_tip_wraps_inside_the_window_in_a_framed_bubble() {
    let window = Size::new(300.0, 200.0);
    let long = "a tip much too long to sit on one line in a window this narrow, so it wraps";
    let mut row = Flex::row().child(
        Row::new()
            .variant(RowVariant::List)
            .child(Label::new("X"))
            .tooltip(long)
            .tooltip_delay(heca_grid_ui::Motion::Time(
                std::time::Duration::from_millis(0),
            )),
    );
    LayoutEngine::new().compute(&mut row, window);
    let b = row.base().children[0].base().bounds;
    heca_grid_ui::dispatch(
        &mut row,
        &Event::pointer_moved(Point::new(b.loc.x + 2.0, b.loc.y + 2.0)),
    );
    let theme = Theme::default();
    let mut scene = Scene::new();
    {
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(window);
        heca_grid_ui::paint_child(&row, &mut cx);
    }
    let overlay = scene.overlay_layer();
    let lines: Vec<_> = overlay
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some(t.rect),
            _ => None,
        })
        .collect();
    assert!(lines.len() > 1, "the long tip wraps: {lines:?}");
    assert!(
        lines
            .iter()
            .all(|r| r.loc.x >= 0.0 && r.loc.x + r.size.w <= window.w),
        "every line stays inside the window: {lines:?}"
    );
    assert!(
        overlay.iter().any(|c| matches!(c,
            DrawCommand::Rect(r) if r.border.is_some() && r.glow.is_some())),
        "the bubble has its edge and its halo"
    );
}

#[test]
fn dropping_the_last_bubble_releases_its_words() {
    use heca_reactive::SignalGet as _;
    let tip = heca_grid_ui::widgets::tooltip::Tip::new("temporary");
    let words = tip.text;
    let retained = tip.clone();
    drop(tip);
    assert_eq!(words.get_untracked(), "temporary");
    drop(retained);
    assert!(words.try_get_untracked().is_none());
}

#[test]
fn changed_words_repaint_a_stationary_bubble() {
    let vp = Size::new(600., 400.);
    let words = signal(String::from("git +111"));
    let mut button = Button::from("X")
        .tooltip(words)
        .tooltip_delay(heca_grid_ui::Motion::Time(std::time::Duration::ZERO));
    LayoutEngine::new().compute(&mut button, vp);
    let b = button.base().bounds;
    heca_grid_ui::dispatch(
        &mut button,
        &Event::pointer_moved(Point::new(b.loc.x + b.size.w / 2., b.loc.y + b.size.h / 2.)),
    );
    let paint = |expected: &str| {
        let mut scene = Scene::new();
        let theme = Theme::default();
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(vp);
        heca_grid_ui::paint_child(&button, &mut cx);
        scene
            .iter()
            .find_map(|cmd| match cmd {
                DrawCommand::Text(t) if t.text == expected => Some(t.rect),
                _ => None,
            })
            .expect("the visible bubble paints its current words")
    };
    let initial = paint("git +111");
    let _ = heca_grid_ui::collect_damage(&button);
    assert!(heca_grid_ui::collect_damage(&button).is_none());
    words.set("git +222".to_owned());
    assert_eq!(paint("git +222"), initial);
    let damage = heca_grid_ui::collect_damage(&button).expect("new words invalidate the bubble");
    assert_eq!(damage.intersection(initial), Some(initial));
    assert!(heca_grid_ui::collect_damage(&button).is_none());
    // A paint can change the bubble again before the host collects the next damage.
    let longer = "git +222 and a longer branch name";
    words.set(longer.to_owned());
    let latest = paint(longer);
    assert!(latest.size.w > initial.size.w);
    button.base_mut().tooltip = None;
    let removed = heca_grid_ui::collect_damage(&button).expect("a removed tooltip leaves damage");
    assert_eq!(removed.intersection(initial), Some(initial));
    assert_eq!(removed.intersection(latest), Some(latest));
    assert!(heca_grid_ui::collect_damage(&button).is_none());
}

#[test]
fn a_stationary_tooltip_reuses_its_measured_geometry() {
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};
    use std::{cell::Cell, rc::Rc};

    struct MeasuredLabel {
        label: Label,
        layouts: Rc<Cell<usize>>,
    }

    impl Component for MeasuredLabel {
        fn base(&self) -> &Base {
            self.label.base()
        }

        fn base_mut(&mut self) -> &mut Base {
            self.label.base_mut()
        }

        fn on_layout(&mut self) {
            self.layouts.set(self.layouts.get() + 1);
        }
    }

    let layouts = Rc::new(Cell::new(0));
    let button = Button::from("Button")
        .tooltip(MeasuredLabel {
            label: Label::new("tip").height(20.0).width(40.0),
            layouts: layouts.clone(),
        })
        .tooltip_delay(heca_grid_ui::Motion::Time(std::time::Duration::ZERO));
    let mut window = WindowTree::new(button, Theme::default());
    let size = Size::new(600.0, 400.0);
    window.frame(size, 0.0);
    let bounds = window.tree().base().bounds;
    window.handle(&Event::pointer_moved(Point::new(
        bounds.loc.x + bounds.size.w / 2.0,
        bounds.loc.y + bounds.size.h / 2.0,
    )));
    window.frame(size, 0.0);
    let first = layouts.get();
    assert!(first > 0);

    window.next_redraw();
    heca_grid_ui::collect_damage(window.tree());
    window.frame(size, 0.0);

    assert_eq!(layouts.get(), first);
}

#[test]
fn painting_in_a_smaller_viewport_repositions_a_retained_tooltip() {
    use heca_grid_ui::TooltipSide;
    let mut button = Button::from("Button")
        .margin_top(70.0)
        .tooltip("HELP")
        .tooltip_side(TooltipSide::Bottom)
        .tooltip_delay(heca_grid_ui::Motion::Time(std::time::Duration::ZERO));
    LayoutEngine::new().compute(&mut button, Size::new(400.0, 400.0));
    let bounds = button.base().bounds;
    heca_grid_ui::dispatch(
        &mut button,
        &Event::pointer_moved(Point::new(
            bounds.loc.x + bounds.size.w / 2.0,
            bounds.loc.y + bounds.size.h / 2.0,
        )),
    );
    let theme = Theme::default();
    let paint = |viewport| {
        let mut scene = Scene::new();
        heca_grid_ui::paint_child(
            &button,
            &mut PaintCx::new(&mut scene, &theme).with_viewport(viewport),
        );
        scene
    };
    let _ = paint(Size::new(400.0, 400.0));

    let smaller = Size::new(400.0, bounds.loc.y + bounds.size.h + 4.0);
    let scene = paint(smaller);
    let text = scene.iter().find_map(|draw| match draw {
        DrawCommand::Text(text) if text.text == "HELP" => Some(text.rect),
        _ => None,
    });

    assert!(text.is_some_and(|text| text.loc.y < bounds.loc.y));
}

#[test]
fn a_stationary_widget_tooltip_applies_its_pending_style_reaction() {
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};

    let variant = signal(ButtonVariant::Ghost);
    let trigger = Button::from("Trigger")
        .tooltip(Button::from("Action").variant(variant))
        .tooltip_delay(heca_grid_ui::Motion::Time(std::time::Duration::ZERO));
    let theme = Theme::default();
    let mut window = WindowTree::new(trigger, theme.clone());
    let size = Size::new(300.0, 200.0);
    window.frame(size, 0.0);
    let bounds = window.tree().base().bounds;
    window.handle(&Event::pointer_moved(Point::new(
        bounds.loc.x + bounds.size.w / 2.0,
        bounds.loc.y + bounds.size.h / 2.0,
    )));
    let filled = |scene: Scene| {
        scene
            .iter()
            .filter(
                |draw| matches!(draw, DrawCommand::Rect(rect) if rect.fill == theme.colors.surface),
            )
            .count()
    };
    let before = filled(window.frame(size, 0.0));

    variant.set(ButtonVariant::Primary);

    assert_eq!(filled(window.frame(size, 0.0)), before + 1);
}
