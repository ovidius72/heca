//! However many widgets ask for a frame, the host is asked once.

use heca_grid_ui::testing::Frames;

/// **The whole point: a busy tree costs one wake-up, not one per widget.**
///
/// Every widget that changes anything calls `request_frame` (through `mark_needs_paint` /
/// `mark_needs_layout`), so hundreds of calls between two frames is the normal case, not a misuse.
/// A host whose hook posts to an event queue was woken once per call — measured at 101, 133, 176
/// and 185 wake-ups in a single second on an idle window, against 3 to 15 frames drawn.
#[test]
fn a_hundred_widgets_asking_wake_the_host_once() {
    let asks = Frames::count();
    heca_grid_ui::frame_served();
    for _ in 0..100 {
        heca_grid_ui::request_frame();
    }
    let asked = asks.asked();
    assert_eq!(asked, 1, "the host was asked {asked} times for one frame");
}

/// **And the next frame is still reachable.** Coalescing that never re-arms is worse than none:
/// a widget that marks itself after the request was taken would never be drawn at all.
#[test]
fn the_next_frame_can_still_be_asked_for() {
    let asks = Frames::count();
    heca_grid_ui::frame_served();
    heca_grid_ui::request_frame();
    heca_grid_ui::request_frame();
    assert_eq!(asks.asked(), 1, "two asks, one wake");

    heca_grid_ui::frame_served();
    heca_grid_ui::request_frame();
    assert_eq!(
        asks.asked(),
        1,
        "after the host took the request, a fresh ask must reach it",
    );
}

/// A widget marking itself is a request — the coalescing has to sit under the real door, not
/// beside it, or the call sites that matter bypass it.
#[test]
fn marking_a_widget_goes_through_the_same_door() {
    use heca_grid_ui::component::Base;
    let asks = Frames::count();
    heca_grid_ui::frame_served();

    let a = Base::new();
    let b = Base::new();
    a.mark_needs_paint();
    b.mark_needs_paint();
    a.mark_needs_layout();
    assert_eq!(asks.asked(), 1, "three marks, one wake");
    assert!(a.needs_paint(), "the widget still knows it must repaint");
    assert!(a.needs_layout(), "and that it must lay out again");
    assert!(b.needs_paint());
}

/// Background asset completion uses the same coalescing and wakes the correct captured window.
#[test]
fn a_background_job_can_request_the_next_frame() {
    let asks = Frames::count();
    let wake = heca_grid_ui::frame_waker();
    std::thread::spawn(move || {
        for _ in 0..100 {
            wake.request();
        }
    })
    .join()
    .unwrap();
    assert_eq!(asks.asked(), 1);
    heca_grid_ui::frame_served();
    let wake = heca_grid_ui::frame_waker();
    std::thread::spawn(move || wake.request()).join().unwrap();
    assert_eq!(
        asks.asked(),
        1,
        "a fresh ask after the host took the request"
    );
}

#[test]
fn an_idle_window_paints_the_latest_title_in_one_requested_frame() {
    use heca_grid_ui::{DrawCommand, Label, LayoutEngine, PaintCx, Scene, Size, Theme};
    use heca_reactive::{SignalUpdate as _, signal};

    let frames = Frames::count();
    let title = signal(String::from("before"));
    let mut label = Label::new(title);
    let size = Size::new(320.0, 100.0);
    LayoutEngine::new().compute(&mut label, size);
    frames.served();

    title.set("intermediate".into());
    title.set("after".into());
    assert_eq!(frames.asked(), 1, "two updates wake the idle host once");

    LayoutEngine::new().compute(&mut label, size);
    let mut scene = Scene::new();
    heca_grid_ui::paint_child(&label, &mut PaintCx::new(&mut scene, &Theme::default()));
    let words: Vec<_> = scene
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCommand::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(words, ["after"]);
    assert_eq!(
        frames.asked(),
        0,
        "painting the title does not wake the host again"
    );
}

#[test]
fn a_live_title_wakes_its_own_window_even_during_another_windows_turn() {
    use heca_grid_ui::{Label, LayoutEngine, Size};
    use heca_reactive::{SignalUpdate as _, signal};

    let first = Frames::count();
    let title = signal(String::from("before"));
    let mut label = Label::new(title);
    LayoutEngine::new().compute(&mut label, Size::new(320.0, 100.0));
    let _first_window = heca_grid_ui::WindowContext::capture();
    first.served();

    let second = Frames::count();
    title.set("after".into());
    assert_eq!(
        (first.asked(), second.asked()),
        (1, 0),
        "only the window displaying the changed value needs a frame"
    );
}

#[test]
fn a_shared_title_wakes_each_window_until_its_label_is_removed() {
    use heca_grid_ui::{Label, LayoutEngine, Size, WindowContext};
    use heca_reactive::{SignalUpdate as _, signal};

    let title = signal(String::from("before"));
    let show = || {
        let frames = Frames::count();
        let mut label = Label::new(title);
        LayoutEngine::new().compute(&mut label, Size::new(320.0, 100.0));
        frames.served();
        (WindowContext::capture(), frames, label)
    };
    let (a, first, left) = show();
    let (b, second, _right) = show();
    title.set("shared".into());
    assert_eq!((first.asked(), second.asked()), (1, 1));

    a.enter();
    first.served();
    drop(left);
    b.enter();
    second.served();
    a.enter();
    title.set("only on the right".into());
    assert_eq!((first.asked(), second.asked()), (0, 1));
}
