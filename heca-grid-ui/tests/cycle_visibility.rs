use heca_grid_ui::{
    Size,
    prelude::*,
    runtime::{WindowFrame, WindowTree},
    testing::{FRAME_SECONDS, Frames},
};
use heca_reactive::{SignalUpdate as _, signal};
use std::time::Duration;

const VIEWPORT: Size = Size::new(300., 200.);

fn clipped(child: impl Component) -> WindowTree<ScrollRegion> {
    let region = ScrollRegion::new()
        .smooth_scroll(false)
        .width(160.)
        .height(60.)
        .child(Flex::column().height(80.))
        .child(child)
        .child(Flex::column().height(80.));
    WindowTree::new(region, Theme::default())
}

#[test]
fn a_clipped_spinner_sleeps_and_resumes_on_partial_reveal() {
    let frames = Frames::count();
    let mut window = clipped(Spinner::new().key("indicator"));
    for _ in 0..8 {
        window.frame(VIEWPORT, FRAME_SECONDS);
    }
    let idle = window.frame(VIEWPORT, FRAME_SECONDS);
    frames.served();
    let mut immediate = 0;
    for _ in 0..20 {
        let scene = window.frame(VIEWPORT, FRAME_SECONDS);
        assert!(scene.iter().eq(idle.iter()));
        immediate += usize::from(window.next_redraw() == Some(0.));
    }
    assert_eq!((immediate, frames.served()), (0, 0));
    assert!(!window.advance(FRAME_SECONDS));
    assert_eq!(window.next_redraw(), None);

    let bounds = |window: &WindowTree<ScrollRegion>| {
        node_with_key(window.tree(), "indicator")
            .expect("mounted spinner")
            .base()
            .bounds
    };
    let spinner = bounds(&window);
    let viewport = window.tree().base().bounds;
    let center = spinner.loc.y + spinner.size.h / 2. - viewport.loc.y;
    for (offset, partial) in [
        (center - viewport.size.h, true),
        (center - viewport.size.h / 2., false),
    ] {
        window.tree_mut().scroll_to(offset as f32);
        let first = window.frame(VIEWPORT, FRAME_SECONDS);
        let overlap = viewport
            .intersection(bounds(&window))
            .expect("revealed spinner");
        assert_eq!(overlap.size.h < spinner.size.h, partial);
        assert_eq!(window.next_redraw(), Some(0.));
        let next = window.frame(VIEWPORT, FRAME_SECONDS);
        assert!(first.iter().ne(next.iter()));
        window.tree_mut().scroll_to(0.);
        window.frame(VIEWPORT, FRAME_SECONDS);
        // Scrolling can arm the scrollbar's own delayed fade.
        assert_ne!(window.next_redraw(), Some(0.));
    }
}

#[test]
fn resize_reveals_a_continuous_cycle_without_an_extra_input() {
    let mut owner = Flex::row().width(30.).height(30.);
    let phase = owner
        .base_mut()
        .cycle(0_f32, 1., Cycle::new(Speed::Normal).repeat_forever());
    let root = Flex::column()
        .child(Flex::row().height(80.).shrink(0.))
        .child(owner.shrink(0.));
    let mut window = WindowTree::new(root, Theme::default());
    let short = Size::new(300., 60.);
    for _ in 0..2 {
        window.frame(short, FRAME_SECONDS);
        assert_eq!(window.next_redraw(), None);
        window.frame(VIEWPORT, FRAME_SECONDS);
        assert_eq!(window.next_redraw(), Some(0.));
        let start = phase.get();
        window.frame(VIEWPORT, FRAME_SECONDS);
        assert_ne!(phase.get(), start);
    }
}

#[test]
fn an_initially_hidden_loop_starts_when_shown_and_restarts_after_hiding() {
    let shown = signal(false);
    let mut window = WindowTree::new(Spinner::new().visible(shown), Theme::default());
    for _ in 0..2 {
        window.frame(VIEWPORT, FRAME_SECONDS);
        assert_eq!(window.next_redraw(), None);
        shown.set(true);
        window.frame(VIEWPORT, FRAME_SECONDS);
        assert_eq!(window.next_redraw(), Some(0.));
        assert!(window.advance(FRAME_SECONDS));
        shown.set(false);
    }
}

#[test]
fn clipping_a_continuous_cycle_preserves_other_deadlines_on_its_owner() {
    heca_grid_ui::clock::hold();
    for stepped in [false, true] {
        let mut owner = Spinner::new();
        let period = Duration::from_secs(10);
        if stepped {
            owner.base_mut().cycle(
                1_f32,
                0.,
                Cycle::new(Motion::Time(period))
                    .easing(Easing::Steps(Steps::None(2)))
                    .repeat_forever(),
            );
        } else {
            owner.base_mut().timer(move || (true, Some(period)));
        }
        let mut window = clipped(owner);
        for _ in 0..3 {
            window.frame(VIEWPORT, FRAME_SECONDS);
        }
        let expected = if stepped { period / 2 } else { period };
        assert_eq!(window.next_redraw(), Some(expected.as_secs_f32()));
    }
    heca_grid_ui::clock::release();
}
