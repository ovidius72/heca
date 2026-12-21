use super::*;
use crate::FrameWalk as _;
use crate::{Color, Component, DrawCommand, FlashExt, LayoutEngine, Scene, Size, Theme};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

struct CustomWidget {
    base: Base,
}

impl Component for CustomWidget {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

fn widget(handle: FlashHandle) -> CustomWidget {
    laid_out(CustomWidget { base: Base::new() }.flash(handle))
}

fn laid_out(mut widget: CustomWidget) -> CustomWidget {
    widget.base.style.layout.width = crate::style::Length::Px(120.0);
    widget.base.style.layout.height = crate::style::Length::Px(40.0);
    LayoutEngine::new().compute(&mut widget, Size::new(120.0, 40.0));
    widget
}

fn scene(widget: &impl Component, theme: &Theme) -> Scene {
    let mut scene = Scene::new();
    crate::paint_child(widget, &mut PaintCx::new(&mut scene, theme));
    scene
}

fn borders(scene: &Scene) -> Vec<Color> {
    scene
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCommand::Rect(rect) => rect.border.map(|border| border.color),
            _ => None,
        })
        .collect()
}

#[test]
fn direct_flash_binding_draws_and_follows_the_current_handle() {
    let theme = Theme::default();
    let mut widget = laid_out(CustomWidget { base: Base::new() });
    let handle = FlashHandle::new();
    widget.base.flash = Some(handle);
    handle.trigger(Tone::Success);
    assert!(!borders(&scene(&widget, &theme)).is_empty());
    assert!(widget.next_redraw().is_some());

    let replacement = FlashHandle::new();
    replacement.trigger(Tone::Success);
    widget.base.flash = Some(replacement);
    assert!(widget.next_redraw().is_none());
    assert!(!borders(&scene(&widget, &theme)).is_empty());
    assert!(widget.next_redraw().is_some());

    widget.base.flash = None;
    assert!(borders(&scene(&widget, &theme)).is_empty());
    assert!(widget.next_redraw().is_none());
}

#[test]
fn restarting_a_cleared_flash_waits_for_its_own_paint() {
    let theme = Theme::default();
    let handle = FlashHandle::new();
    let widget = widget(handle);
    handle.trigger(Tone::Success);
    assert!(!borders(&scene(&widget, &theme)).is_empty());
    assert!(widget.next_redraw().is_some());
    handle.clear();
    handle.trigger(Tone::Success);
    assert!(widget.next_redraw().is_none());
    assert!(!borders(&scene(&widget, &theme)).is_empty());
    assert!(widget.next_redraw().is_some());
}

#[test]
fn pulses_have_a_dark_interval_and_finite_bursts_stop() {
    let start = Instant::now();
    let request = Request {
        generation: 0,
        started: start,
        tone: Tone::Success,
        playback: Playback::Burst,
    };
    let style = heca_theme::FlashStyle {
        duration: crate::animation::millis(1000),
        pause: crate::animation::millis(500),
        pulses: 2,
        ..Default::default()
    };
    assert_eq!(amount(request, style, start), Some(1.0));
    assert_eq!(
        amount(request, style, start + Duration::from_millis(500)),
        Some(0.5)
    );
    assert_eq!(
        amount(request, style, start + Duration::from_millis(1250)),
        Some(0.0)
    );
    assert_eq!(
        amount(request, style, start + Duration::from_millis(1500)),
        Some(1.0)
    );
    assert_eq!(amount(request, style, start + Duration::from_secs(3)), None);
    let repeating = Request {
        playback: Playback::Repeat { duration: None },
        ..request
    };
    assert_eq!(
        amount(repeating, style, start + Duration::from_millis(300500)),
        Some(1.0)
    );
    assert_eq!(
        amount(
            request,
            heca_theme::FlashStyle {
                duration: crate::animation::millis(0),
                ..style
            },
            start
        ),
        None,
        "no time at all is no flash"
    );
    assert_eq!(
        amount(
            request,
            heca_theme::FlashStyle {
                enabled: false,
                ..style
            },
            start
        ),
        None
    );
}

#[test]
fn a_custom_widget_needs_no_animation_tick_or_paint_forwarding() {
    let frames = Arc::new(AtomicUsize::new(0));
    let requested = frames.clone();
    crate::install_frame_request(move || {
        requested.fetch_add(1, Ordering::Relaxed);
    });
    let handle = FlashHandle::new();
    let mut widget = widget(handle);
    let theme = Theme::default();
    assert!(borders(&scene(&widget, &theme)).is_empty());
    handle.trigger(Tone::Success);
    assert!(
        !widget.tick(0.0),
        "the custom widget owns no flash animation"
    );
    let painted = scene(&widget, &theme);
    assert_eq!(
        borders(&painted)[0].with_alpha(255),
        theme.colors.success.with_alpha(255)
    );
    assert!(
        painted
            .iter()
            .any(|cmd| matches!(cmd, DrawCommand::Rect(rect)
        if rect.fill.a > 0 && rect.fill.a <= theme.colors.flash.fill_alpha)),
        "soft light follows the theme"
    );
    assert!(
        widget.next_redraw().is_some(),
        "pulses use the widget deadline path"
    );
    let before = frames.load(Ordering::Relaxed);
    crate::request_frame();
    assert_eq!(frames.load(Ordering::Relaxed), before + 1);
    crate::request_frame();
    assert_eq!(
        frames.load(Ordering::Relaxed),
        before + 1,
        "pending frame requests coalesce"
    );
    scene(&widget, &theme);
    crate::request_frame();
    assert_eq!(
        frames.load(Ordering::Relaxed),
        before + 2,
        "painting automatically re-arms the next frame"
    );
    handle.request.set(Some(Request {
        generation: 0,
        tone: Tone::Success,
        playback: Playback::Burst,
        started: Instant::now()
            - (theme.colors.flash.duration.duration(&theme.colors)
                + theme.colors.flash.pause.duration(&theme.colors))
                * theme.colors.flash.pulses
            - Duration::from_secs(1),
    }));
    let before = frames.load(Ordering::Relaxed);
    assert!(borders(&scene(&widget, &theme)).is_empty());
    assert_eq!(
        frames.load(Ordering::Relaxed),
        before,
        "a completed flash stops requesting frames"
    );
    assert_eq!(widget.next_redraw(), None);
}

#[test]
fn one_pulse_stops_after_the_themed_duration_even_when_bursts_have_many_pulses() {
    let handle = FlashHandle::new();
    handle.pulse(Tone::Warning);
    let request = handle.request.get_untracked().unwrap();
    let style = heca_theme::FlashStyle {
        duration: crate::animation::millis(1000),
        pause: crate::animation::millis(500),
        pulses: 8,
        ..Default::default()
    };
    assert_eq!(amount(request, style, request.started), Some(1.0));
    assert_eq!(
        amount(request, style, request.started + Duration::from_millis(500)),
        Some(0.5)
    );
    assert_eq!(
        amount(request, style, request.started + Duration::from_secs(1)),
        None
    );
    assert_eq!(
        amount(request, style, request.started + Duration::from_secs(3)),
        None
    );
}

#[test]
fn clearing_attention_during_a_fade_removes_only_the_fading_border() {
    use crate::{Animation, PresenceExt};

    crate::clock::hold();
    let handle = FlashHandle::new();
    let mut target =
        widget(handle).animation(Animation::Fade.duration(crate::animation::millis(200)));
    let theme = Theme::default();
    target.show();
    target.tick(0.2);
    assert!(borders(&scene(&target, &theme)).is_empty());

    handle.pulse(Tone::Warning);
    let [full] = borders(&scene(&target, &theme))[..] else {
        panic!("expected one attention border")
    };
    target.close();
    target.tick(0.1);
    let fading = borders(&scene(&target, &theme));
    handle.clear();
    let cleared = borders(&scene(&target, &theme));
    crate::clock::release();

    assert_eq!(
        fading,
        [full.with_alpha((f32::from(full.a) * 0.5).round() as u8)]
    );
    assert!(cleared.is_empty());
    assert!(target.presence().unwrap().is_leaving());
    target.tick(0.1);
    assert!(!target.is_shown());
}

#[test]
fn repeating_flash_sleeps_through_the_dark_interval() {
    let frames = Arc::new(AtomicUsize::new(0));
    let requested = frames.clone();
    crate::install_frame_request(move || {
        requested.fetch_add(1, Ordering::Relaxed);
    });
    let handle = FlashHandle::new();
    let widget = widget(handle);
    let mut theme = Theme::default();
    theme.colors.flash.duration = crate::animation::millis(1000);
    theme.colors.flash.pause = crate::animation::millis(10000);
    handle.repeat(Tone::Warning);
    handle
        .request
        .update(|request| request.as_mut().unwrap().started -= Duration::from_secs(2));
    let before = frames.load(Ordering::Relaxed);
    assert!(borders(&scene(&widget, &theme)).is_empty());
    assert_eq!(
        frames.load(Ordering::Relaxed),
        before,
        "paint must not start a busy redraw loop"
    );
    assert!(
        widget.next_redraw().unwrap() > 8.0,
        "the dark phase sleeps until the next pulse"
    );
    handle.request.update(|request| {
        request.as_mut().unwrap().started = Instant::now() - Duration::from_millis(500)
    });
    assert!(!borders(&scene(&widget, &theme)).is_empty());
    handle.clear();
    let before = frames.load(Ordering::Relaxed);
    assert!(borders(&scene(&widget, &theme)).is_empty());
    assert_eq!(frames.load(Ordering::Relaxed), before);
    assert_eq!(widget.next_redraw(), None);
}

#[test]
fn repeating_pulses_rise_and_fall_softly_and_obey_the_total_duration() {
    let handle = FlashHandle::new();
    handle.repeat_for(Tone::Warning, Duration::from_millis(3500));
    let request = handle.request.get_untracked().unwrap();
    let style = heca_theme::FlashStyle {
        duration: crate::animation::millis(2000),
        pause: crate::animation::millis(1000),
        ..Default::default()
    };
    assert_eq!(amount(request, style, request.started), Some(0.0));
    assert!(
        (amount(request, style, request.started + Duration::from_millis(500)).unwrap() - 0.5).abs()
            < 0.001
    );
    assert_eq!(
        amount(request, style, request.started + Duration::from_secs(1)),
        Some(1.0)
    );
    assert!(
        (amount(
            request,
            style,
            request.started + Duration::from_millis(1500)
        )
        .unwrap()
            - 0.5)
            .abs()
            < 0.001
    );
    assert_eq!(
        amount(
            request,
            style,
            request.started + Duration::from_millis(2500)
        ),
        Some(0.0)
    );
    assert_eq!(
        amount(
            request,
            style,
            request.started + Duration::from_millis(3500)
        ),
        None
    );
}

#[test]
fn a_timed_repeat_expires_even_during_the_dark_pause() {
    let handle = FlashHandle::new();
    let widget = widget(handle);
    let mut theme = Theme::default();
    theme.colors.flash.duration = crate::animation::millis(1000);
    theme.colors.flash.pause = crate::animation::millis(10000);
    handle.repeat_for(Tone::Warning, Duration::from_millis(2500));
    handle
        .request
        .update(|request| request.as_mut().unwrap().started -= Duration::from_secs(2));
    scene(&widget, &theme);
    assert!(
        widget.next_redraw().unwrap() <= 0.5,
        "timeout wins over the next pulse"
    );
    handle
        .request
        .update(|request| request.as_mut().unwrap().started -= Duration::from_secs(1));
    assert!(borders(&scene(&widget, &theme)).is_empty());
    assert_eq!(widget.next_redraw(), None);
}

#[test]
fn updating_a_repeat_timeout_preserves_its_original_start() {
    let handle = FlashHandle::new();
    handle.repeat(Tone::Warning);
    let started = handle.request.get_untracked().unwrap().started;
    handle.set_repeat_duration(Some(Duration::from_secs(3)));
    let timed = handle.request.get_untracked().unwrap();
    assert_eq!(timed.started, started);
    assert_eq!(
        amount(timed, Default::default(), started + Duration::from_secs(4)),
        None
    );
    handle.set_repeat_duration(None);
    let endless = handle.request.get_untracked().unwrap();
    assert_eq!(endless.started, started);
    assert!(
        amount(
            endless,
            Default::default(),
            started + Duration::from_secs(400)
        )
        .is_some()
    );
}

#[test]
fn row_and_flash_share_the_configured_radius_without_clipping_the_outer_stroke() {
    use crate::builders::{LayoutExt, StyleExt};
    for radius in [0.0, 4.0, 12.0, 24.0] {
        let flash = FlashHandle::new();
        let mut row = crate::widgets::Row::new()
            .flash(flash)
            .radius(radius)
            .background(Color::rgb(20, 30, 40))
            .width(120.0)
            .height(60.0);
        LayoutEngine::new().compute(&mut row, Size::new(120.0, 60.0));
        flash.trigger(Tone::Danger);
        let mut painted = Scene::new();
        let theme = Theme::default();
        let parent_clip =
            crate::Rectangle::new(crate::Point::new(-10.0, -10.0), Size::new(140.0, 80.0));
        PaintCx::new(&mut painted, &theme)
            .with_clip(parent_clip, |cx| crate::paint_child(&row, cx));
        let rectangles = painted
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Rect(rectangle) => Some(rectangle),
                _ => None,
            })
            .collect::<Vec<_>>();
        let surface = rectangles.first().unwrap();
        let overlay = rectangles.last().unwrap();
        assert_eq!(overlay.rect, surface.rect);
        assert_eq!(overlay.radius, surface.radius);
        assert_eq!(overlay.radius, radius);
        assert!(overlay.border.is_some());
        let clips = painted
            .iter()
            .filter_map(|command| match command {
                DrawCommand::PushClip(rectangle) => Some(*rectangle),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            clips,
            vec![parent_clip],
            "the outer stroke keeps only the inherited clip"
        );
    }
}

#[test]
fn shared_handles_follow_the_current_theme_and_clear_every_target() {
    let handle = FlashHandle::new();
    let first = widget(handle);
    let second = widget(handle);
    handle.trigger(Tone::Danger);
    let mut theme = Theme::default();
    theme.colors.danger = Color::rgb(220, 30, 70);
    for target in [&first, &second] {
        assert_eq!(
            borders(&scene(target, &theme))[0].with_alpha(255),
            theme.colors.danger.with_alpha(255)
        );
    }
    theme.colors.flash.enabled = false;
    assert!(borders(&scene(&first, &theme)).is_empty());
    handle.clear();
    assert!(borders(&scene(&second, &Theme::default())).is_empty());
}

/// A flash bound to a widget under a hidden ancestor: the paint walk skips it, so nothing ever
/// reaches the flash to say it was drawn.
fn under_a_hidden_ancestor(handle: FlashHandle) -> crate::widgets::Flex {
    use crate::builders::{LayoutExt, Parent};
    let mut inner = crate::widgets::Flex::column()
        .width(120.0)
        .height(40.0)
        .child(widget(handle));
    inner.base_mut().set_hidden(true);
    let mut root = crate::widgets::Flex::column()
        .width(120.0)
        .height(40.0)
        .child(inner);
    LayoutEngine::new().compute(&mut root, Size::new(120.0, 40.0));
    root
}

/// **A flash on a widget nothing paints asks the host for nothing.**
///
/// The wake used to be booked when the flash started and cleared only by a paint of a widget
/// bound to it. A pane's row in a collapsed or hidden sidebar is bound and never painted, so the
/// wake stayed "due now" for ever — and the host, woken at once every time it slept, drew a full
/// frame in a loop until the app was closed.
#[test]
fn a_flash_on_a_widget_nothing_paints_books_no_wake() {
    let theme = Theme::default();
    for start in [
        FlashHandle::trigger,
        FlashHandle::pulse,
        FlashHandle::repeat,
    ] {
        let handle = FlashHandle::new();
        let root = under_a_hidden_ancestor(handle);
        start(handle, Tone::Warning);
        scene(&root, &theme);
        assert_eq!(
            root.next_redraw(),
            None,
            "nothing on screen is waiting for a frame"
        );
        handle
            .request
            .update(|request| request.as_mut().unwrap().started -= Duration::from_secs(60));
        scene(&root, &theme);
        assert_eq!(
            root.next_redraw(),
            None,
            "and it is still not, long after the flash is over"
        );
    }
}

/// **A flash that stops being painted stops waking the host** a cycle after the paint that last
/// booked it — and until then an overdue wake still draws, so a slow frame never loses a pulse.
#[test]
fn a_flash_that_stops_being_painted_stops_waking_the_host() {
    crate::clock::hold();
    let handle = FlashHandle::new();
    let widget = widget(handle);
    let theme = Theme::default();
    handle.repeat(Tone::Warning);
    scene(&widget, &theme);
    assert!(
        widget.next_redraw().is_some(),
        "painted, it books its next frame"
    );

    crate::clock::advance(Duration::from_secs(1));
    assert_eq!(widget.next_redraw(), Some(0.0));
    crate::clock::advance(Duration::from_secs(10));
    assert_eq!(widget.next_redraw(), None);
}

/// **Two cards flashing step together**, whenever each is painted: the instant each asks for
/// its next frame is the same, so one frame draws both. Counted from each one's own paint (or the
/// end of its own pause), cards painted in different frames stepped between each other's — four
/// cards at 15 steps a second asked for 60 frames a second and the window never rested.
#[test]
fn flashes_painted_apart_step_on_the_same_beat() {
    crate::clock::hold();
    let theme = Theme::default();
    let (first, second) = (FlashHandle::new(), FlashHandle::new());
    let (a, b) = (widget(first), widget(second));
    first.repeat(Tone::Warning);
    second.repeat(Tone::Warning);
    scene(&a, &theme);
    let a_at = crate::clock::now() + Duration::from_secs_f32(a.next_redraw().unwrap());
    // The other card is painted by a later frame, 23 ms on.
    crate::clock::advance(Duration::from_millis(23));
    scene(&b, &theme);
    let b_at = crate::clock::now() + Duration::from_secs_f32(b.next_redraw().unwrap());
    crate::clock::release();
    // On the same beats: whatever lies between them is a whole number of steps.
    let apart = if a_at > b_at {
        a_at - b_at
    } else {
        b_at - a_at
    };
    let step = 1.0 / f64::from(theme.colors.flash.frames_per_second);
    let off = apart.as_secs_f64() % step;
    assert!(
        off.min(step - off) < 0.001,
        "both step on the same beats: {apart:?} apart, {off:.4}s off the beat"
    );
}

/// **A card flashing out of sight asks for no frames** — scrolled past a dock's edge it draws
/// nothing, so a step there would be a frame for nothing. Back in sight, it books again.
#[test]
fn a_flash_out_of_sight_asks_for_no_frames_until_it_is_back() {
    use heca_core::layout::{Point, Rectangle};
    let theme = Theme::default();
    let handle = FlashHandle::new();
    let card = widget(handle);
    handle.repeat(Tone::Warning);
    let paint_in = |clip: Rectangle| {
        let mut scene = Scene::new();
        let mut cx = PaintCx::new(&mut scene, &theme);
        cx.with_clip(clip, |cx| crate::paint_child(&card, cx));
    };
    // The dock shows only what is below the card: the card is cut away entirely.
    paint_in(Rectangle::new(
        Point::new(0.0, 200.0),
        Size::new(120.0, 100.0),
    ));
    assert_eq!(card.next_redraw(), None, "out of sight: no frame asked");
    // Scrolled back: the dock shows it again.
    paint_in(Rectangle::new(
        Point::new(0.0, 0.0),
        Size::new(120.0, 100.0),
    ));
    assert!(
        card.next_redraw().is_some(),
        "back in sight: it steps again"
    );
    paint_in(Rectangle::new(
        Point::new(0.0, 200.0),
        Size::new(120.0, 100.0),
    ));
    assert!(
        card.next_redraw().is_some(),
        "a clipped second placement cannot cancel the first"
    );
}

fn amount(request: Request, style: heca_theme::FlashStyle, now: Instant) -> Option<f32> {
    sample(request, style, crate::layout::metrics().theme(), now).map(|s| s.strength)
}

#[test]
fn a_closed_select_wakes_only_for_the_option_painted_in_its_trigger() {
    use crate::{Choice, Flex, Label, Parent, Select};
    for nested in [false, true] {
        let selected = FlashHandle::new();
        let other = FlashHandle::new();
        let option = |name: &'static str, handle| {
            let label = Label::new(name).flash(handle);
            if nested {
                Choice::new(name).child(Flex::row().child(label))
            } else {
                Choice::new(name).child(label)
            }
        };
        let mut select = Select::new()
            .child([option("chosen", selected), option("other", other)])
            .value(heca_reactive::signal(String::from("chosen")));
        let theme = Theme::default();
        LayoutEngine::new().compute(&mut select, Size::new(360., 240.));
        select.tick(0.);
        other.repeat(Tone::Warning);
        scene(&select, &theme);
        assert_eq!(select.next_redraw(), None);
        selected.repeat(Tone::Warning);
        scene(&select, &theme);
        assert!(select.next_redraw().is_some());
        selected.clear();
        select.tick(0.);
        scene(&select, &theme);
        assert_eq!(select.next_redraw(), None);
    }
}

#[test]
fn an_invisible_echo_draws_no_attention_border() {
    use crate::builders::PresenceExt;
    let handle = FlashHandle::new();
    let target = widget(handle).visible(false);
    handle.pulse(Tone::Warning);
    let mut scene = Scene::new();
    crate::component::paint_widget(&target, &mut PaintCx::new(&mut scene, &Theme::default()));
    assert!(borders(&scene).is_empty());
}
