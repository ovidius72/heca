//! **The boxes the layout pass publishes** — relative to the parent, before shifts, written once
//! per pass in one batch and only when they change.

use super::*;
use crate::builders::{IdentityExt, LayoutExt, Parent, PlaceExt};
use crate::widgets::{Flex, ScrollRegion};
use heca_reactive::{SignalGet, SignalUpdate, create_effect};
use std::cell::Cell;
use std::rc::Rc;

/// The room every tree here is laid out in.
const ROOM: Size = Size::new(400.0, 300.0);

/// Counts the runs of an effect that reads `read`, its first run included.
fn runs_following(read: impl Fn() + 'static) -> Rc<Cell<u32>> {
    let runs = Rc::new(Cell::new(0));
    let counted = runs.clone();
    create_effect(move |_| {
        read();
        counted.set(counted.get() + 1);
    });
    runs
}

/// **The box is relative to the parent's box**, and it is right after the first layout — the
/// read before it asked for the pass that publishes it.
#[test]
fn the_box_is_relative_to_the_parent_and_published_by_the_first_layout() {
    let mut root = Flex::column().margin_left(100.0).margin_top(50.0).child(
        Flex::row()
            .width(40.0)
            .height(20.0)
            .margin_left(30.0)
            .margin_top(10.0)
            .area("child"),
    );
    let child = crate::testing::part(root.base(), "child").expect("the child");
    let offset = child.base().offset_box_signal();
    LayoutEngine::new().compute(&mut root, ROOM);
    let child = crate::testing::part(root.base(), "child").expect("the child");
    assert_eq!(child.base().bounds.loc, Point::new(130.0, 60.0), "absolute");
    assert_eq!(
        offset.get(),
        Rectangle::new(Point::new(30.0, 10.0), Size::new(40.0, 20.0)),
        "relative to the parent"
    );
}

/// **A scroll moves what is painted, never the published box** — so scrolling wakes no row.
#[test]
fn a_scroll_wakes_no_box_follower() {
    let rows: Vec<Flex> = ["a", "b", "c", "d"]
        .into_iter()
        .map(|name| Flex::row().height(100.0).area(name))
        .collect();
    let mut region = ScrollRegion::new().height(150.0).child(rows);
    let row = crate::testing::part(region.base(), "c").expect("a row");
    let offset = row.base().offset_box_signal();
    LayoutEngine::new().compute(&mut region, ROOM);
    let runs = runs_following(move || {
        offset.get();
    });
    let before = (offset.get(), runs.get());
    region.scroll_to(120.0);
    LayoutEngine::new().compute(&mut region, ROOM);
    let row = crate::testing::part(region.base(), "c").expect("a row");
    assert_ne!(
        row.base().bounds.loc.y,
        before.0.loc.y,
        "the row was painted elsewhere"
    );
    assert_eq!(
        (offset.get(), runs.get()),
        before,
        "its box and its follower did not move"
    );
}

/// **The content reach is the farthest in-flow child, never less than the box itself** — a
/// placed child is out of the flow, so it is not part of it.
#[test]
fn the_reach_is_the_in_flow_content_and_not_a_placed_child() {
    let mut root = Flex::column()
        .width(100.0)
        .height(50.0)
        // Kept at its height, so it reaches past the column (CSS `flex-shrink: 0`).
        .child(Flex::row().width(80.0).height(120.0).shrink(0.0))
        .child(Flex::row().at_rect(0.0, 0.0, 500.0, 500.0));
    let reach = root.base().scroll_size_signal();
    LayoutEngine::new().compute(&mut root, ROOM);
    assert_eq!(reach.get(), Size::new(100.0, 120.0));
}

/// **The content size is the in-flow content's own reach, not floored at the box**: content
/// smaller than its box shows smaller, where the scroll size reports the box — what centring reads.
#[test]
fn the_content_size_is_not_floored_at_the_box() {
    let mut root = Flex::column()
        .width(100.0)
        .height(50.0)
        .child(Flex::row().width(80.0).height(20.0));
    let (content, scroll) = (
        root.base().content_size_signal(),
        root.base().scroll_size_signal(),
    );
    LayoutEngine::new().compute(&mut root, ROOM);
    assert_eq!(
        content.get(),
        Size::new(80.0, 20.0),
        "the content's own size"
    );
    assert_eq!(scroll.get(), Size::new(100.0, 50.0), "floored at the box");
    assert_eq!(
        root.base().content_size(),
        content.get(),
        "read now, the same"
    );
}

/// **A content size and a box of one pass are written together**: a follower of both runs once.
#[test]
fn a_content_size_is_written_in_the_batch_with_the_boxes() {
    let height = heca_reactive::signal(crate::style::Length::Px(20.0));
    let mut root = Flex::column().width(100.0).height(200.0).child(
        Flex::row()
            .width(80.0)
            .height(move || height.get())
            .area("child"),
    );
    let content = root.base().content_size_signal();
    let child = crate::testing::part(root.base(), "child")
        .expect("child")
        .base()
        .offset_box_signal();
    LayoutEngine::new().compute(&mut root, ROOM);
    let runs = runs_following(move || {
        content.get();
        child.get();
    });
    height.set(crate::style::Length::Px(30.0));
    LayoutEngine::new().compute(&mut root, ROOM);
    assert_eq!(runs.get(), 2, "once at the start, once for the pass");
    assert_eq!(content.get().h, 30.0);
}

/// **Every box of a pass is written together**: a follower of two boxes that both changed runs
/// once, and sees both new.
#[test]
fn the_boxes_of_a_pass_are_written_in_one_batch() {
    let width = heca_reactive::signal(crate::style::Length::Px(40.0));
    let mut root = Flex::row()
        .child(
            Flex::row()
                .width(move || width.get())
                .height(10.0)
                .area("first"),
        )
        .child(Flex::row().width(20.0).height(10.0).area("second"));
    let first = crate::testing::part(root.base(), "first")
        .expect("first")
        .base()
        .offset_box_signal();
    let second = crate::testing::part(root.base(), "second")
        .expect("second")
        .base()
        .offset_box_signal();
    LayoutEngine::new().compute(&mut root, ROOM);
    let seen = Rc::new(Cell::new((0.0, 0.0)));
    let kept = seen.clone();
    let runs = runs_following(move || kept.set((first.get().size.w, second.get().loc.x)));
    width.set(crate::style::Length::Px(60.0));
    LayoutEngine::new().compute(&mut root, ROOM);
    assert_eq!(runs.get(), 2, "once at the start, once for the pass");
    assert_eq!(seen.get(), (60.0, 60.0), "both new together");
}

/// **A pass that changes no box wakes nobody.**
#[test]
fn an_unchanged_box_wakes_nobody() {
    let mut root = Flex::row().child(Flex::row().width(40.0).height(10.0).area("child"));
    let offset = crate::testing::part(root.base(), "child")
        .expect("child")
        .base()
        .offset_box_signal();
    LayoutEngine::new().compute(&mut root, ROOM);
    let runs = runs_following(move || {
        offset.get();
    });
    root.base().mark_needs_layout();
    LayoutEngine::new().compute(&mut root, ROOM);
    assert_eq!(runs.get(), 1, "only its first run");
}

/// **A box first asked for after a layout asks for the next one**, which publishes it — the host
/// lays out again rather than leaving the reader with the placeholder.
#[test]
fn a_box_asked_for_after_a_layout_asks_for_another() {
    let mut root = Flex::row().child(Flex::row().width(40.0).height(10.0).area("child"));
    LayoutEngine::new().compute(&mut root, ROOM);
    assert!(!crate::component::asks_for_layout(&root), "settled");
    let offset = crate::testing::part(root.base(), "child")
        .expect("child")
        .base()
        .offset_box_signal();
    assert!(
        crate::component::asks_for_layout(&root),
        "the read asked for a layout"
    );
    LayoutEngine::new().compute(&mut root, ROOM);
    assert_eq!(offset.get().size, Size::new(40.0, 10.0));
}

/// A widget whose width answers its own published box by changing it while `active` — it can
/// never settle then; inactive, it rests at a third width, neither of the two it loops between.
fn flipper_while(active: heca_reactive::Signal<bool>) -> Flex {
    let flipper = Flex::row().height(10.0).key("flipper");
    let own = flipper.base().offset_box_signal();
    let narrow = crate::style::Length::Px(40.0);
    let wide = crate::style::Length::Px(60.0);
    let rest = crate::style::Length::Px(30.0);
    flipper.width(move || match (active.get(), own.get().size.w < 50.0) {
        (false, _) => rest,
        (true, true) => wide,
        (true, false) => narrow,
    })
}

/// The published box of the flipper in `root`, found by its key.
fn flipper_box(root: &Flex) -> heca_reactive::ReadSignal<Rectangle> {
    let flipper = root
        .base()
        .children
        .iter()
        .find(|c| c.base().key.as_deref() == Some("flipper"));
    flipper.expect("the flipper").base().offset_box_signal()
}

/// A widget that never settles.
fn flipper() -> Flex {
    flipper_while(heca_reactive::signal(true))
}

/// Lay `root` out until the guard has fired, keeping what it says.
fn past_the_limit(root: &mut Flex) -> Vec<String> {
    crate::testing::defects(|| {
        for _ in 0..=BOX_FEEDBACK_LIMIT {
            LayoutEngine::new().compute(root, ROOM);
        }
    })
}

/// Many layouts after the guard fired — far more than the limit, so a loop let go at rest would
/// have come back.
fn many_layouts(root: &mut Flex) -> Vec<String> {
    crate::testing::defects(|| {
        for _ in 0..BOX_FEEDBACK_LIMIT * BOX_FEEDBACK_LIMIT {
            LayoutEngine::new().compute(root, ROOM);
        }
    })
}

/// **A box follower that never settles is reported once, by name, and then asks for no frame** —
/// its box is no longer published, so nothing wakes the host, whether or not it reads the flags.
#[test]
fn a_box_follower_that_never_settles_is_reported_once_and_asks_for_no_frame() {
    let mut root = Flex::row().child(flipper());
    let frames = crate::testing::Frames::count();
    let said = past_the_limit(&mut root);
    assert_eq!(said.len(), 1, "once: {said:?}");
    assert!(said[0].contains("flipper"), "by name: {said:?}");
    frames.served();
    let said = many_layouts(&mut root);
    assert_eq!(frames.served(), 0, "no frame asked for");
    assert!(said.is_empty(), "nothing said twice: {said:?}");
}

/// **A held box stays held while the tree rests** — the loop does not come back in bursts.
#[test]
fn a_held_box_stays_held_while_the_tree_rests() {
    let mut root = Flex::row().child(flipper());
    let own = flipper_box(&root);
    past_the_limit(&mut root);
    let at_hold = own.get();
    let said = crate::testing::defects(|| {
        for layout in 0..BOX_FEEDBACK_LIMIT * BOX_FEEDBACK_LIMIT {
            LayoutEngine::new().compute(&mut root, ROOM);
            assert_eq!(own.get(), at_hold, "published again at layout {layout}");
        }
    });
    assert!(said.is_empty(), "no new hold: {said:?}");
}

/// Whether the guard of `root`'s tree holds any box.
fn holds_any(root: &Flex) -> bool {
    root.base()
        .layout_cache
        .borrow()
        .as_ref()
        .is_some_and(|retained| !retained.feedback.held.is_empty())
}

/// **A held widget that leaves the tree takes its hold with it**, and a fresh one put in its place
/// is reported and held afresh.
#[test]
fn a_held_widget_that_leaves_the_tree_takes_its_hold_with_it() {
    let mut root = Flex::row().child(flipper());
    past_the_limit(&mut root);
    assert!(holds_any(&root), "held");
    root.base_mut()
        .children
        .retain(|c| c.base().key.as_deref() != Some("flipper"));
    root.base().mark_needs_layout();
    LayoutEngine::new().compute(&mut root, ROOM);
    assert!(!holds_any(&root), "its hold left with it");

    root.base_mut()
        .children
        .push(crate::WidgetModel::new(flipper()));
    root.base().mark_needs_layout();
    let frames = crate::testing::Frames::count();
    let said = past_the_limit(&mut root);
    assert_eq!(said.len(), 1, "the fresh one reported: {said:?}");
    frames.served();
    many_layouts(&mut root);
    assert_eq!(frames.served(), 0, "and held");
}

/// **A real change of its own releases a held box**: the layout gives it a value other than the
/// one it was refused, so that value is published, and it settles there.
#[test]
fn a_real_change_releases_a_held_box() {
    let active = heca_reactive::signal(true);
    let mut root = Flex::row().child(flipper_while(active));
    let own = flipper_box(&root);
    past_the_limit(&mut root);
    active.set(false);
    let frames = crate::testing::Frames::count();
    let said = many_layouts(&mut root);
    assert_eq!(own.get().size.w, 30.0, "published again, at its new width");
    frames.served();
    LayoutEngine::new().compute(&mut root, ROOM);
    assert_eq!(frames.served(), 0, "and at rest");
    assert!(said.is_empty(), "{said:?}");
}

/// **A held loop leaves the rest of the tree laid out**: a widget with a change of its own beside
/// it still lays out, and nothing is said again.
#[test]
fn a_held_loop_leaves_the_rest_of_the_tree_laid_out() {
    let other_width = heca_reactive::signal(crate::style::Length::Px(20.0));
    let mut root = Flex::row().child(flipper()).child(
        Flex::row()
            .width(move || other_width.get())
            .height(10.0)
            .area("other"),
    );
    past_the_limit(&mut root);
    other_width.set(crate::style::Length::Px(70.0));
    assert!(
        crate::component::asks_for_layout(&root),
        "a change of its own asks"
    );
    let said = crate::testing::defects(|| LayoutEngine::new().compute(&mut root, ROOM));
    let other = crate::testing::part(root.base(), "other").expect("the other widget");
    assert_eq!(other.base().bounds.size.w, 70.0, "and is laid out");
    assert!(said.is_empty(), "nothing said twice: {said:?}");
}

/// **A box follower that settles is never reported nor held**: it reads a sibling's box and
/// follows it, and the layout comes to rest asking for nothing.
#[test]
fn a_box_follower_that_settles_is_never_reported() {
    let leader_width = heca_reactive::signal(crate::style::Length::Px(45.0));
    let leader = Flex::row().width(move || leader_width.get()).height(10.0);
    let led = leader.base().offset_box_signal();
    let mut root = Flex::row().child(leader).child(
        Flex::row()
            .width(move || crate::style::Length::Px(led.get().size.w as f32))
            .height(10.0)
            .area("follower"),
    );
    let said = many_layouts(&mut root);
    assert!(said.is_empty(), "{said:?}");
    let follower = crate::testing::part(root.base(), "follower").expect("the follower");
    assert_eq!(follower.base().bounds.size.w, 45.0, "following its leader");
    leader_width.set(crate::style::Length::Px(55.0));
    many_layouts(&mut root);
    let follower = crate::testing::part(root.base(), "follower").expect("the follower");
    assert_eq!(
        follower.base().bounds.size.w,
        55.0,
        "still following: never held"
    );
}

/// **Only layouts in a row count**: a layout that comes to rest between two runs of box feedback,
/// each no longer than the limit, starts the count again, so neither run is reported.
#[test]
fn a_layout_at_rest_starts_the_count_again() {
    let active = heca_reactive::signal(true);
    let mut root = Flex::row().child(flipper_while(active));
    let said = crate::testing::defects(|| {
        for _ in 0..BOX_FEEDBACK_LIMIT {
            LayoutEngine::new().compute(&mut root, ROOM);
        }
        active.set(false);
        LayoutEngine::new().compute(&mut root, ROOM);
        LayoutEngine::new().compute(&mut root, ROOM);
        active.set(true);
        for _ in 0..BOX_FEEDBACK_LIMIT {
            LayoutEngine::new().compute(&mut root, ROOM);
        }
    });
    assert!(said.is_empty(), "{said:?}");
}

/// The walks for widgets asking for a layout, counted while `f` runs.
fn asking_walks(f: impl FnOnce()) -> usize {
    let before = ASKING_WALKS.with(std::cell::Cell::get);
    f();
    ASKING_WALKS.with(std::cell::Cell::get) - before
}

/// **A tree where no widget follows a box pays nothing for it**: its layouts publish nothing, so
/// the tree is never walked for who asked because of a box.
#[test]
fn a_tree_without_box_followers_is_not_walked_for_them() {
    let width = heca_reactive::signal(crate::style::Length::Px(40.0));
    let mut root = Flex::row().child(Flex::row().width(move || width.get()).height(10.0));
    let walks = asking_walks(|| {
        LayoutEngine::new().compute(&mut root, ROOM);
        width.set(crate::style::Length::Px(60.0));
        LayoutEngine::new().compute(&mut root, ROOM);
    });
    assert_eq!(walks, 0);
}

/// A tree where a widget follows a box that changed is walked — the guard needs it.
#[test]
fn a_tree_with_a_changed_followed_box_is_walked() {
    let width = heca_reactive::signal(crate::style::Length::Px(40.0));
    let mut root = Flex::row().child(
        Flex::row()
            .width(move || width.get())
            .height(10.0)
            .area("child"),
    );
    let _followed = crate::testing::part(root.base(), "child")
        .expect("child")
        .base()
        .offset_box_signal();
    LayoutEngine::new().compute(&mut root, ROOM);
    width.set(crate::style::Length::Px(60.0));
    let walks = asking_walks(|| LayoutEngine::new().compute(&mut root, ROOM));
    assert!(walks > 0);
}

/// **A parent listing a child the pass removed is said, never walked** — the engine would read a
/// slot that is gone and stop the window. The pass fails instead, and the report names the parent.
#[test]
fn a_parent_listing_a_removed_child_is_said_and_the_pass_fails() {
    let mut engine = LayoutEngine::new();
    let parent = engine
        .tree
        .new_leaf(taffy::Style::default())
        .expect("a node");
    let child = engine
        .tree
        .new_leaf(taffy::Style::default())
        .expect("a node");
    engine.tree.set_children(parent, &[child]).expect("a child");
    engine.live = [parent].into_iter().collect();
    let mut root = crate::widgets::Flex::column().key("the parent");
    root.base_mut().node = Some(parent);
    let mut passed = None;
    let said = crate::testing::defects(|| passed = Some(engine.every_child_is_live(&root, parent)));
    assert!(passed.is_some_and(|r| r.is_err()), "the pass fails");
    assert_eq!(said.len(), 1, "said once: {said:?}");
    assert!(
        said[0].contains("the parent"),
        "naming the parent: {said:?}"
    );
}

/// A block holding a positioned box and a box in the flow, `hidden` said on the block itself or on
/// what holds it.
fn block_with_a_placed_box(hidden: heca_reactive::Signal<bool>, on_the_block: bool) -> Flex {
    use crate::builders::PresenceExt;
    let block = Flex::column()
        .area("block")
        .child(Flex::row().at_rect(0.0, 0.0, 50.0, 50.0))
        .child(Flex::row().height(10.0));
    let (block, holder) = match on_the_block {
        true => (block.hidden(hidden), Flex::column()),
        false => (block, Flex::column().hidden(hidden)),
    };
    Flex::column()
        .width(400.0)
        .height(400.0)
        .child(holder.child(block))
}

/// **A positioned box removed as its block's last child is gone from the layout** — a block left
/// with no children is a leaf to the engine, which then never refreshes the list of positioned
/// boxes it kept there, yet its rounding walk visits it. The removed box was read from a slot that
/// was gone and stopped the window; now the next pass lays out without a word.
#[test]
fn a_positioned_box_removed_as_the_last_child_is_gone_from_the_layout() {
    let mut root = block_with_a_placed_box(heca_reactive::signal(false), true);
    let mut engine = LayoutEngine::new();
    engine.compute(&mut root, Size::new(400.0, 400.0));
    let block = crate::component::area_slot(root.base_mut(), "block").expect("the block");
    block.base_mut().children.clear();
    let said = crate::testing::defects(|| engine.compute(&mut root, Size::new(400.0, 400.0)));
    assert!(said.is_empty(), "nothing removed is walked: {said:?}");
}

/// **A positioned box removed while its block is hidden is gone from the layout** — the engine
/// does not lay out a hidden block, so the list of positioned boxes it keeps there is never
/// refreshed, yet its rounding walk visits it. The removed box was read from a slot that was gone
/// and stopped the window; now the next pass lays out without a word, and the block shown again
/// is laid out as before. The same when what holds the block is hidden.
#[test]
fn a_positioned_box_removed_under_a_hidden_block_is_gone_from_the_layout() {
    for on_the_block in [true, false] {
        let hidden = heca_reactive::signal(false);
        let mut root = block_with_a_placed_box(hidden, on_the_block);
        let mut engine = LayoutEngine::new();
        engine.compute(&mut root, Size::new(400.0, 400.0));
        hidden.set(true);
        let block = crate::component::area_slot(root.base_mut(), "block").expect("the block");
        block
            .base_mut()
            .children
            .retain(|child| !crate::component::is_positioned(child.as_ref()));
        let said = crate::testing::defects(|| engine.compute(&mut root, Size::new(400.0, 400.0)));
        assert!(said.is_empty(), "nothing removed is walked: {said:?}");
        hidden.set(false);
        engine.compute(&mut root, Size::new(400.0, 400.0));
        let block = crate::component::area(&root, "block").expect("the block");
        assert_eq!(
            block.base().bounds.size.w,
            400.0,
            "shown again, it is laid out"
        );
    }
}
