use super::Pane;
use crate::builders::{LayoutExt, Parent, PlaceExt, StyleExt};
use crate::component::{PaintCx, paint_child};
use crate::scene::{DrawCommand, HostDraw, Scene};
use crate::theme::Theme;
use crate::widgets::Flex;
use crate::{LayoutEngine, Size};

/// **A frosted pane asks for its blur before anything it draws**, over exactly its own box and with
/// its own corner radius — so the host blurs what lies under it, rounded like the frame, and not the
/// pane's own content.
#[test]
fn a_frosted_pane_records_its_blur_before_its_own_drawing() {
    let mut pane = Pane::new()
        .width(200.0)
        .height(100.0)
        .blur(crate::style::Space::Px(12.0))
        .radius(6.0)
        .child(Flex::row().width(50.0).height(50.0));
    LayoutEngine::new().compute(&mut pane, Size::new(300.0, 300.0));
    let theme = Theme::default();
    let mut scene = Scene::new();
    paint_child(&pane, &mut PaintCx::new(&mut scene, &theme));

    let first_host = scene
        .iter()
        .position(|c| {
            matches!(c, DrawCommand::Host(h) if matches!(
                h.draw,
                HostDraw::Backdrop { radius, corner } if radius == 12.0 && corner == 6.0
            ))
        })
        .expect("the blur is recorded, rounded to the pane's own corner");
    let first_rect = scene.iter().position(|c| matches!(c, DrawCommand::Rect(_)));
    assert!(
        first_rect.is_none_or(|r| first_host < r),
        "before anything the pane draws"
    );

    let plain = Pane::new().width(200.0).height(100.0);
    let mut plain = plain;
    LayoutEngine::new().compute(&mut plain, Size::new(300.0, 300.0));
    let mut scene = Scene::new();
    paint_child(&plain, &mut PaintCx::new(&mut scene, &theme));
    assert!(
        !scene.iter().any(|c| matches!(c, DrawCommand::Host(_))),
        "no frost, no request"
    );
}

/// **A pane's frame is drawn over its own children and under whatever comes after the pane.**
///
/// The frame is asked for in the pane's own paint but drawn after its children, so a terminal does
/// not cover it. It used to be deferred to the end of the whole scene, which put every pane's border
/// over the sidebar beside it and over a float laid on top; it lands where the pane's subtree ends.
#[test]
fn a_panes_frame_is_over_its_children_and_under_the_next_widget() {
    use crate::builders::StyleExt;
    use crate::color::Color;
    let child_fill = Color::new(1, 2, 3, 255);
    let next_fill = Color::new(9, 8, 7, 255);
    let mut root = Flex::column()
        .width(300.0)
        .height(300.0)
        .child(
            Pane::new().width(100.0).height(100.0).child(
                Pane::new()
                    .frameless()
                    .width(50.0)
                    .height(50.0)
                    .background(child_fill),
            ),
        )
        .child(
            Pane::new()
                .frameless()
                .width(100.0)
                .height(100.0)
                .background(next_fill),
        );
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 300.0));
    let theme = Theme::default();
    let mut scene = Scene::new();
    paint_child(&root, &mut PaintCx::new(&mut scene, &theme));

    let position = |want: &dyn Fn(&DrawCommand) -> bool| scene.iter().position(want);
    let child = position(&|c| matches!(c, DrawCommand::Rect(r) if r.fill == child_fill));
    let next = position(&|c| matches!(c, DrawCommand::Rect(r) if r.fill == next_fill));
    let frame = position(&|c| matches!(c, DrawCommand::Rect(r) if r.border.is_some()));
    let (child, next, frame) = (child.unwrap(), next.unwrap(), frame.unwrap());
    assert!(child < frame, "the frame is over the pane's own child");
    assert!(frame < next, "and under the widget painted after the pane");
}

/// **A pane's frame colour colours its frame in every style** — the line of a bordered pane and
/// the brackets of a bracketed one. Unset, brackets keep the theme accent.
#[test]
fn a_panes_frame_colour_reaches_borders_and_brackets() {
    use crate::color::Color;
    let red = Color::new(255, 0, 0, 255);
    let theme = Theme::default();
    let frame_colours = |pane: Pane| {
        let mut pane = pane.width(100.0).height(100.0).border_width(2.0);
        LayoutEngine::new().compute(&mut pane, Size::new(300.0, 300.0));
        let mut scene = Scene::new();
        paint_child(&pane, &mut PaintCx::new(&mut scene, &theme));
        scene
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Rect(r) => r.border.map(|b| b.color.with_alpha(255)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let bordered = frame_colours(Pane::new().bordered().border_color(red));
    assert!(
        !bordered.is_empty() && bordered.iter().all(|c| *c == red),
        "the line is red"
    );

    let bracketed = frame_colours(Pane::new().bracketed().border_color(red));
    assert!(
        !bracketed.is_empty() && bracketed.iter().all(|c| *c == red),
        "the brackets are red"
    );

    let kept = frame_colours(
        Pane::new()
            .bordered()
            .border_color(red)
            .border_color(None::<Color>),
    );
    assert!(
        !kept.is_empty() && kept.iter().all(|c| *c == red),
        "None leaves the colour as it was"
    );

    let accent = theme.colors.accent.with_alpha(255);
    let unset = frame_colours(Pane::new().bracketed());
    assert!(
        unset.iter().all(|c| *c == accent),
        "unset, brackets keep the accent"
    );
}

/// **What a pane holds keeps moving.** The frame each widget is given reaches the widgets inside a
/// pane: a spinner in it turns, a row in it fades its click away. A pane that kept the frame to
/// itself froze everything it held — the sidebar's rows stayed lit after a click.
#[test]
fn what_a_pane_holds_keeps_moving() {
    use crate::FrameWalk as _;
    use heca_reactive::{SignalGet as _, SignalUpdate as _};

    let focused = heca_reactive::signal(false);
    let mut pane = Pane::new()
        .current(move || focused.get())
        .child(crate::widgets::Spinner::new());
    // Nothing moves before it is laid out: a pane on screen has been.
    LayoutEngine::new().compute(&mut pane, Size::new(200.0, 100.0));
    pane.tick(0.0);
    assert!(
        pane.tick(crate::testing::FRAME_SECONDS),
        "the spinner inside turns"
    );
    focused.set(true);
    assert!(
        pane.tick(crate::testing::FRAME_SECONDS),
        "and still turns once the pane is active"
    );
}

/// The clip in force where the pane's border is drawn, as the renderer will apply it: every clip
/// open at that point, intersected.
fn clip_at_the_border(scene: &Scene) -> heca_core::layout::Rectangle {
    let mut open: Vec<heca_core::layout::Rectangle> = Vec::new();
    for cmd in scene.iter() {
        match cmd {
            DrawCommand::PushClip(r) => open.push(*r),
            DrawCommand::PopClip => {
                open.pop();
            }
            DrawCommand::Rect(r) if r.border.is_some() => {
                return open
                    .iter()
                    .copied()
                    .reduce(|a, b| a.intersection(b).expect("the clips overlap"))
                    .expect("a container clips the pane");
            }
            _ => {}
        }
    }
    panic!("the pane drew no border")
}

/// **A pane's frame is whole where its container gives it room, the CSS way** — a frame is drawn
/// just outside a pane's box (like a CSS `outline`) and takes no layout space, so a clipping
/// container that holds framed panes says so with its own `padding` (one frame) and `gap` (two):
/// both panes' whole frames lie inside it, and the two outlines touch without overlapping.
#[test]
fn a_container_with_room_for_its_panes_frames_holds_them_whole() {
    let theme = Theme::default();
    let bar = || Flex::row().height(20.0).width(crate::Length::FULL);
    let pane = |key: &str| {
        Pane::new()
            .border_width(3.0)
            .flex(1.0)
            .height(crate::Length::FULL)
            .area(key)
    };
    let mut root = Flex::column().width(200.0).height(140.0).child([
        bar(),
        Flex::row()
            .flex(1.0)
            .width(crate::Length::FULL)
            .overflow(crate::Overflow::Clip)
            .padding(3.0)
            .gap(6.0)
            .area("row")
            .child([pane("left"), pane("right")]),
        bar(),
    ]);
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 140.0));
    let row = crate::area(&root, "row").unwrap().base().bounds;
    let left = crate::area(&root, "left").unwrap().base().bounds;
    let right = crate::area(&root, "right").unwrap().base().bounds;
    let reach = 3.0;
    assert_eq!(row.loc.y, 20.0, "the row sits between the bars: {row:?}");
    for pane in [left, right] {
        assert_eq!(
            pane.loc.y - reach,
            row.loc.y,
            "top frame touches the row's edge: {pane:?}"
        );
        assert_eq!(
            pane.loc.y + pane.size.h + reach,
            row.loc.y + row.size.h,
            "bottom frame touches the row's edge: {pane:?}"
        );
    }
    assert_eq!(
        left.loc.x - reach,
        row.loc.x,
        "left frame at the edge: {left:?}"
    );
    assert_eq!(
        right.loc.x + right.size.w + reach,
        row.loc.x + row.size.w,
        "right frame at the edge: {right:?}"
    );
    assert_eq!(
        right.loc.x - (left.loc.x + left.size.w),
        2.0 * reach,
        "the gap holds both frames, so their outlines touch and never overlap"
    );
    // And painted, no frame is cut by the row's clip: the clip around each border holds it whole.
    let mut scene = Scene::new();
    paint_child(&root, &mut PaintCx::new(&mut scene, &theme));
    let clip = clip_at_the_border(&scene);
    assert!(
        clip.loc.x <= left.loc.x - reach && clip.loc.y <= left.loc.y - reach,
        "{clip:?}"
    );
}

/// **A change of focus moves nothing** — a pane's frame takes no layout space, active or not, so
/// where the pane stands is the same in both states.
#[test]
fn a_change_of_focus_moves_nothing() {
    let x = |active: bool| {
        let mut root = Flex::row().width(100.0).height(100.0).child(
            Pane::new()
                .border_width(3.0)
                .current(heca_reactive::signal(active))
                .flex(1.0)
                .area("pane"),
        );
        LayoutEngine::new().compute(&mut root, Size::new(100.0, 100.0));
        crate::area(&root, "pane").unwrap().base().bounds
    };
    assert_eq!(x(false), x(true));
    assert_eq!(
        x(true).loc.x,
        0.0,
        "at the container's edge: the frame takes no room"
    );
}

/// **What holds a pane never cuts the pane's glow** — the glow is not given room (it may overflow),
/// so a clipping container lets it through on every side where the pane lies inside it. A side
/// where the pane already crosses the container's edge (scrolled half out of view) stays cut there,
/// as its content is.
#[test]
fn a_clipping_container_never_cuts_the_glow_of_a_pane_inside_it() {
    let theme = Theme::default();
    let clip_for = |pane_w: f32| {
        let mut root = Flex::row()
            .width(200.0)
            .height(100.0)
            .overflow(crate::Overflow::Clip)
            // One frame of room at each side, said by the container.
            .padding(2.0)
            .child(
                Pane::new()
                    .border_width(2.0)
                    .glow_with(crate::Color::rgb(1, 2, 3), 6.0, 1.0)
                    .width(pane_w)
                    // Its own width, whatever the container's: one wider runs out of view.
                    .max_width(pane_w)
                    .height(96.0)
                    .shrink(0.0),
            );
        LayoutEngine::new().compute(&mut root, Size::new(200.0, 100.0));
        let mut scene = Scene::new();
        paint_child(&root, &mut PaintCx::new(&mut scene, &theme));
        clip_at_the_border(&scene)
    };
    // 196 wide: the container's padding leaves one frame (2 px) at each side of its 200 px.
    let resting = clip_for(196.0);
    assert!(
        resting.loc.x <= 2.0 - 6.0 && resting.loc.y <= 2.0 - 6.0,
        "left and top glow kept: {resting:?}"
    );
    assert!(
        resting.loc.x + resting.size.w >= 198.0 + 6.0
            && resting.loc.y + resting.size.h >= 98.0 + 6.0,
        "right and bottom glow kept: {resting:?}"
    );
    let crossing = clip_for(300.0);
    assert!(
        crossing.loc.x <= 2.0 - 6.0,
        "the side inside keeps it: {crossing:?}"
    );
    assert_eq!(
        crossing.loc.x + crossing.size.w,
        200.0,
        "the side that runs out of view is cut at the container's edge"
    );
}

/// **Past the frame, the container's cut is back** — the next thing drawn in the container (the
/// second pane's fill) is cut at the container's edge exactly as before the first pane's frame.
#[test]
fn what_is_drawn_after_a_frame_is_cut_by_the_container_again() {
    let theme = Theme::default();
    let mut root = Flex::row()
        .width(200.0)
        .height(100.0)
        .overflow(crate::Overflow::Clip)
        .child([
            Pane::new().border_width(2.0).width(100.0).height(100.0),
            Pane::new()
                .border_width(2.0)
                .width(100.0)
                .height(100.0)
                .background(crate::Color::rgb(1, 2, 3)),
        ]);
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 100.0));
    let mut scene = Scene::new();
    paint_child(&root, &mut PaintCx::new(&mut scene, &theme));
    let mut open: Vec<heca_core::layout::Rectangle> = Vec::new();
    let mut fill_clip = None;
    for cmd in scene.iter() {
        match cmd {
            DrawCommand::PushClip(r) => open.push(*r),
            DrawCommand::PopClip => {
                open.pop();
            }
            DrawCommand::Rect(r) if r.border.is_none() && r.fill == crate::Color::rgb(1, 2, 3) => {
                fill_clip = open.last().copied();
            }
            _ => {}
        }
    }
    let fill_clip = fill_clip.expect("the second pane's fill is drawn inside the container's cut");
    assert_eq!(
        (fill_clip.loc.x, fill_clip.size.w, fill_clip.size.h),
        (0.0, 200.0, 100.0),
        "{fill_clip:?}"
    );
    assert!(open.is_empty(), "every clip opened is closed");
}

/// **An absent blur leaves the pane as it was** — a pane that is only sometimes frosted writes
/// `.blur(radius)` with an `Option`, and `None` neither adds a blur nor takes one away.
#[test]
fn an_absent_blur_leaves_the_pane_as_it_was() {
    use crate::style::{Space, Spacing};
    let twelve = Space::Px(12.0);
    assert_eq!(
        Pane::new().blur(twelve).blur(None::<Space>).frost,
        Some(twelve)
    );
    assert_eq!(Pane::new().blur(None::<Space>).frost, None);
    assert_eq!(Pane::new().blur(Some(twelve)).frost, Some(twelve));
    assert_eq!(
        Pane::new().blur(Spacing::S3).frost,
        Some(Space::Step(Spacing::S3))
    );
}
