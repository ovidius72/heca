use super::*;
use crate::notification::test_support::*;
use heca_grid_ui::{DrawCommand, PaintCx, Scene, Size, Theme, ToastStack, clock};
use heca_reactive::{SignalUpdate, signal};

/// Read the track and its fill from the actual retained card, not from its input data.
fn drawn(stack: &mut ToastStack) -> (u64, Option<f64>) {
    let theme = Theme::default();
    heca_grid_ui::testing::frame(stack, Size::new(800.0, 600.0));
    let [card] = stack.cards() else {
        panic!("expected one retained toast")
    };
    let mut scene = Scene::new();
    heca_grid_ui::paint_widget(card, &mut PaintCx::new(&mut scene, &theme));
    let rects: Vec<_> = scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Rect(r) => Some(r),
            _ => None,
        })
        .collect();
    let fraction = rects.windows(2).find_map(|pair| {
        let [track, fill] = pair else { unreachable!() };
        (track.fill == theme.colors.muted
            && fill.fill == theme.colors.accent
            && fill.rect.loc == track.rect.loc
            && track.rect.size.h == fill.rect.size.h)
            .then(|| fill.rect.size.w / track.rect.size.w)
    });
    (card.base().focus_id(), fraction)
}

#[test]
fn late_attach_replay_and_identical_tagged_replacement_paint_the_right_remaining_time() {
    clock::hold();
    let mut server = test_runtime(10_000);
    let draft = || NotificationDraft::info("Building").tag("build:editor");
    server.push(draft(), clock::now()).unwrap();
    let items = signal(Vec::new());
    let mut stack = ToastStack::from(items);
    let mut visible = Vec::new();
    let mut receive = |wire: Vec<WireNotification>| {
        let bytes = serde_json::to_vec(&wire).unwrap();
        ReceivedNotification::update(
            &mut visible,
            serde_json::from_slice(&bytes).unwrap(),
            clock::now(),
        );
        items.set(visible.iter().map(ReceivedNotification::toast).collect());
    };
    clock::advance(Duration::from_secs(8));
    let snapshot = server.snapshot_for(1, clock::now());
    receive(snapshot.clone());
    let (id, fraction) = drawn(&mut stack);
    assert!((fraction.unwrap() - 0.2).abs() < 1e-5);
    clock::advance(Duration::from_secs(1));
    receive(snapshot.clone());
    assert!((drawn(&mut stack).1.unwrap() - 0.1).abs() < 1e-5);
    server.push(draft(), clock::now()).unwrap();
    receive(server.snapshot_for(1, clock::now()));
    assert_eq!(drawn(&mut stack), (id, Some(1.0)));
    receive(snapshot);
    assert_eq!(drawn(&mut stack), (id, Some(1.0)));
    server.push(draft().sticky(), clock::now()).unwrap();
    receive(server.snapshot_for(1, clock::now()));
    assert_eq!(drawn(&mut stack), (id, None));
    clock::release();
}

#[test]
fn old_and_new_windows_read_each_others_notification_format() {
    let mut server = test_runtime(10_000);
    let now = Instant::now();
    server.push(NotificationDraft::new("Build"), now).unwrap();
    let wire = server.snapshot_for(1, now).pop().unwrap();
    let old: NotificationView =
        serde_json::from_value(serde_json::to_value(&wire).unwrap()).unwrap();
    assert_eq!(old, wire.view);
    let legacy: WireNotification =
        serde_json::from_value(serde_json::to_value(old).unwrap()).unwrap();
    let mut received = Vec::new();
    ReceivedNotification::update(&mut received, vec![legacy], now);
    let (spec, clock) = received[0].toast();
    assert_eq!(spec.countdown, Some(Duration::from_secs(10)));
    assert_eq!(clock, None, "the stack uses the ordinary local lifetime");
}

#[test]
fn a_replacement_during_hover_gets_only_the_hold_it_actually_experienced() {
    let now = Instant::now();
    let at = |seconds| now + Duration::from_secs(seconds);
    let mut server = test_runtime(10_000);
    let draft = || NotificationDraft::info("Build").tag("build");
    server.push(draft(), at(0)).unwrap();
    server.set_hovered(true, at(2));
    let sample =
        |server: &NotificationRuntime, t| server.snapshot_for(1, at(t))[0].countdown.unwrap();
    assert_eq!(sample(&server, 8).remaining, Duration::from_secs(8));
    server.push(draft(), at(8)).unwrap();
    let held = sample(&server, 10);
    assert!(held.paused);
    assert_eq!(held.remaining, Duration::from_secs(10));
    server.set_hovered(false, at(10));
    let resumed = sample(&server, 11);
    assert!(!resumed.paused);
    assert_eq!(resumed.remaining, Duration::from_secs(9));
}
