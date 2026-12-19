use super::*;
use crate::builders::{LayoutExt, Parent};
use crate::style::Length;
use crate::widgets::Flex;

/// **Regression guard.** Taffy leaves the root at the origin of the space it is
/// given, so a margin on the root used to be silently dropped — it worked on every
/// child, and nothing distinguished the root. A caller positioning a box by margin
/// got no error and no warning; the box simply drew at the window's corner instead
/// of where it was put. That cost a mis-placed overlay a whole pane away from its
/// target before the engine applied it here.
#[test]
fn the_root_is_offset_by_its_own_margin() {
    let mut root = Flex::row()
        .width(100.0)
        .height(50.0)
        .margin_left(600.0)
        .margin_top(100.0);
    LayoutEngine::new().compute(&mut root, Size::new(1000.0, 800.0));
    assert_eq!(root.base().bounds.loc, Point::new(600.0, 100.0));
}

/// The offset carries into descendants — a child of an offset root must move with
/// it, not stay behind at the window's corner.
#[test]
fn a_root_margin_moves_the_whole_subtree() {
    let mut root = Flex::row()
        .width(100.0)
        .height(50.0)
        .margin_left(600.0)
        .margin_top(100.0)
        .child(Flex::row().width(20.0).height(20.0));
    LayoutEngine::new().compute(&mut root, Size::new(1000.0, 800.0));
    let child = root.base().children[0].base().bounds.loc;
    assert_eq!(child, Point::new(600.0, 100.0));
}

/// A root without a margin still starts at the origin — the common case must not
/// shift.
#[test]
fn a_root_without_a_margin_starts_at_the_origin() {
    let mut root = Flex::row().width(100.0).height(50.0);
    LayoutEngine::new().compute(&mut root, Size::new(1000.0, 800.0));
    assert_eq!(root.base().bounds.loc, Point::new(0.0, 0.0));
}

/// ⚠️ **A percentage margin resolves against the parent's WIDTH — on both axes.**
///
/// This is CSS's rule and taffy implements it faithfully, but it is the opposite of
/// what "a fraction of the parent" reads as on the vertical, and it is silent: a
/// `margin_top(Percent(0.25))` produces a number, just the wrong one, on any parent that
/// is not square. So a caller placing a box at a **fractional rect** can express its
/// `x` this way and **not** its `y` — the vertical fraction has to be a share
/// (`grow` weights) or a wrapper the engine can measure against the right axis.
///
/// Written down here because the exposé's float placement was designed around
/// percentage margins on both axes, and nothing in the API says which axis it means.
#[test]
fn a_percentage_margin_resolves_against_the_parents_width_on_both_axes() {
    let mut root = Flex::row().width(800.0).height(400.0).child(
        Flex::row()
            .width(10.0)
            .height(10.0)
            .margin_left(Length::Percent(0.25))
            .margin_top(Length::Percent(0.25)),
    );
    LayoutEngine::new().compute(&mut root, Size::new(800.0, 400.0));
    // A quarter of the width on **both** — not (200, 100), which is what a
    // per-axis reading would give.
    assert_eq!(
        root.base().children[0].base().bounds.loc,
        Point::new(200.0, 200.0)
    );
}

/// **`at_rect` is the answer the margin could not give**: a fractional rect where each
/// percentage resolves against its own axis, so a box lands where the caller said on a parent
/// of any shape. This is what places a floating pane over the workspace it belongs to.
#[test]
fn a_fractional_rect_resolves_each_percentage_against_its_own_axis() {
    let mut root = Flex::row()
        .width(800.0)
        .height(400.0)
        .child(Flex::row().at_rect(
            Length::Percent(0.25),
            Length::Percent(0.25),
            Length::Percent(0.5),
            Length::Percent(0.5),
        ));
    LayoutEngine::new().compute(&mut root, Size::new(800.0, 400.0));
    let placed = root.base().children[0].base().bounds;
    assert_eq!(placed.loc, Point::new(200.0, 100.0));
    assert_eq!(placed.size, Size::new(400.0, 200.0));
}

#[test]
fn a_placed_child_follows_its_rect_without_being_rebuilt_and_fill_replaces_the_binding() {
    use heca_reactive::{SignalGet, SignalUpdate, signal};
    struct Legacy(f32);
    impl From<Legacy> for Length {
        fn from(v: Legacy) -> Self {
            Length::Px(v.0)
        }
    }
    let left = signal(Length::Px(10.0));
    let width = signal(Length::Percent(0.5));
    let size = Size::new(200.0, 100.0);
    let tile = Flex::column().at_rect(left, Legacy(4.0), move || width.get(), "100%");
    let id = tile.base().focus_id();
    let mut row = Flex::row().width(size.w).height(size.h).child(tile);
    let measure = |row: &mut Flex| {
        LayoutEngine::new().compute(row, size);
        let tile = row.base().children[0].base();
        assert_eq!(tile.focus_id(), id);
        tile.bounds
    };
    assert_eq!(
        measure(&mut row),
        Rectangle::new(Point::new(10.0, 4.0), Size::new(100.0, 100.0))
    );
    left.set(Length::Px(25.0));
    width.set(Length::Percent(0.25));
    assert_eq!(
        measure(&mut row),
        Rectangle::new(Point::new(25.0, 4.0), Size::new(50.0, 100.0))
    );
    let tile = row.base_mut().children.pop().unwrap();
    row = row.child(tile.fill_parent());
    left.set(Length::Px(90.0));
    assert_eq!(measure(&mut row), Rectangle::new(Point::default(), size));
}
/// **Placing something is not resizing it.** An axis left `Auto` in a placement is a question
/// the caller did not answer, so the widget's own size stands there — which is what lets a
/// host seat a surface at the window origin without also deciding how big it is.
///
/// Reading `Auto` as "shrink to content" instead is how a menu seated as a surface ended up
/// stretched down the whole window: the seat handed it the viewport, and a menu is not a layer
/// — it *is* its panel. Both halves are here, because the trap is that one of them is silent:
/// a layer that declares its own `Percent(1.0)` must keep filling the window.
#[test]
fn a_placement_that_leaves_an_axis_auto_keeps_the_widgets_own_size() {
    let mut root = Flex::row()
        .width(800.0)
        .height(400.0)
        // Sizes itself, like a menu panel: the seat must not touch it.
        .child(Flex::row().width(220.0).height(90.0).at_rect(
            Length::Percent(0.0),
            Length::Percent(0.0),
            Length::Auto,
            Length::Auto,
        ))
        // Declares itself the whole window, like every layer-shaped surface.
        .child(
            Flex::row()
                .width(Length::FULL)
                .height(Length::FULL)
                .at_rect(
                    Length::Percent(0.0),
                    Length::Percent(0.0),
                    Length::Auto,
                    Length::Auto,
                ),
        );
    LayoutEngine::new().compute(&mut root, Size::new(800.0, 400.0));

    assert_eq!(
        root.base().children[0].base().bounds.size,
        Size::new(220.0, 90.0),
        "the panel kept the size it set on itself",
    );
    assert_eq!(
        root.base().children[1].base().bounds.size,
        Size::new(800.0, 400.0),
        "and the layer still fills the window",
    );
}

/// **A leading icon never pushes the text out of the row**.
///
/// The row is willing to shrink and the label is willing to be cut, and it still overflowed:
/// flexbox floors every item at its own content width, so the icon kept its 40px, the label
/// kept its text width, and the sum was laid out past the row's right edge. Four widgets — a
/// dock header, a group header, a toast, a list row — showed it as text drawn across whatever
/// sat beside them.
#[test]
fn a_leading_slot_never_pushes_the_text_past_the_rows_edge() {
    use crate::widgets::{Ellipsis, Label};

    let mut row = Flex::row()
        .width(60.0)
        .height(30.0)
        .child(Flex::row().width(40.0).height(20.0))
        .child(Label::new("a title far too long for this").truncate(Ellipsis::End));
    LayoutEngine::new().compute(&mut row, Size::new(200.0, 100.0));

    for child in &row.base().children {
        let b = child.base().bounds;
        assert!(
            b.loc.x >= -0.5 && b.loc.x + b.size.w <= 60.5,
            "content laid out at {}..{} in a 60px row",
            b.loc.x,
            b.loc.x + b.size.w,
        );
    }
}

/// **A widget that must keep its size still keeps it.** The floor is removed by default, not
/// forbidden: `flex_shrink(0.0)` is how a control opts out, and it must survive the rule above
/// — otherwise every icon in a tight row would be squeezed to a smear instead of the text
/// giving way.
#[test]
fn a_widget_that_refuses_to_shrink_is_left_alone() {
    let mut row = Flex::row()
        .width(60.0)
        .height(30.0)
        .child(Flex::row().width(40.0).height(20.0).shrink(0.0))
        .child(Flex::row().width(40.0).height(20.0));
    LayoutEngine::new().compute(&mut row, Size::new(200.0, 100.0));
    assert_eq!(row.base().children[0].base().bounds.size.w, 40.0);
}

/// **A placed box is out of the flow** — it takes no space from its siblings and does not move
/// them, which is what makes it draw *over* the row rather than beside it. Without this a
/// floating pane would push the columns it floats above along the strip.
#[test]
fn a_placed_box_takes_no_space_from_its_siblings() {
    let mut root = Flex::row()
        .width(800.0)
        .height(400.0)
        .child(Flex::row().width(Length::FULL).height(Length::FULL))
        .child(Flex::row().at_rect(
            Length::Percent(0.5),
            Length::Percent(0.5),
            Length::Px(100.0),
            Length::Px(100.0),
        ));
    LayoutEngine::new().compute(&mut root, Size::new(800.0, 400.0));
    // The in-flow sibling still has the whole row…
    assert_eq!(
        root.base().children[0].base().bounds.size,
        Size::new(800.0, 400.0)
    );
    // …and the placed box sits on top of it at its own rect.
    assert_eq!(
        root.base().children[1].base().bounds.loc,
        Point::new(400.0, 200.0)
    );
}

// ── A tree is solved again only where it changed ─────────────────────────────────────────

/// A small tree to lay out: a column of three labelled rows.
fn tree() -> Flex {
    use crate::widgets::Label;
    Flex::column()
        .width(300.0)
        .height(200.0)
        .child(Flex::row().child(Label::new("one")))
        .child(Flex::row().child(Label::new("two")))
        .child(Flex::row().child(Label::new("three")))
}

fn compute(root: &mut Flex) -> usize {
    let mut engine = LayoutEngine::new();
    engine.compute(root, Size::new(400.0, 300.0));
    engine.updated_nodes()
}

/// **The same tree is the same layout.** A second pass changes no node, so taffy answers from its
/// own cache. This is what a frame caused only by a terminal printing needs: nothing in the chrome
/// changed, so nothing is solved.
#[test]
fn laying_out_an_unchanged_tree_again_changes_no_node() {
    let mut root = tree();
    let first = compute(&mut root);
    let before = root.base().bounds;
    let second = compute(&mut root);
    assert!(first > 0, "the first pass makes every node: {first}");
    assert_eq!(second, 0, "nothing changed, so nothing was updated");
    assert_eq!(root.base().bounds, before);
}

/// Only the widget that changed is touched: a label's text changing is that label's node, not its
/// row's, its column's or its siblings'.
#[test]
fn changing_one_text_updates_only_that_node() {
    use crate::widgets::Label;
    use heca_reactive::SignalUpdate;
    let text = heca_reactive::signal("one".to_string());
    let label = Label::new(text);
    let mut root = Flex::column()
        .width(300.0)
        .height(200.0)
        .child(Flex::row().child(label))
        .child(Flex::row().child(Label::new("two")));
    compute(&mut root);

    text.set("a much longer line".to_string());
    let updated = compute(&mut root);

    assert_eq!(updated, 1, "the one label");
}

/// **What the pass lays out is still right**, not merely cheap: a changed text moves what follows
/// it, because taffy dirtied the path and re-solved it.
#[test]
fn a_changed_node_is_solved_again_and_what_follows_it_moves() {
    use crate::widgets::Label;
    use heca_reactive::SignalUpdate;
    let text = heca_reactive::signal("one".to_string());
    let first = Label::new(text);
    let mut root = Flex::row()
        .width(400.0)
        .height(50.0)
        .child(first)
        .child(Label::new("two"));
    compute(&mut root);
    let second_x = root.base().children[1].base().bounds.loc.x;

    text.set("one two three four".to_string());
    compute(&mut root);

    assert!(
        root.base().children[1].base().bounds.loc.x > second_x,
        "the neighbour moved right with the longer text"
    );
}

/// A different room is a different layout even though no node changed.
#[test]
fn a_new_size_is_laid_out_again_with_nothing_updated() {
    let mut root = Flex::row().width(Length::Percent(1.0)).height(40.0);
    let mut engine = LayoutEngine::new();
    engine.compute(&mut root, Size::new(400.0, 300.0));
    assert_eq!(root.base().bounds.size.w, 400.0);

    engine.compute(&mut root, Size::new(250.0, 300.0));

    assert_eq!(engine.updated_nodes(), 0, "no node changed");
    assert_eq!(root.base().bounds.size.w, 250.0, "but the room did");
}

/// **Bounds are written every pass.** A host shifts a laid-out subtree to where it goes; the next
/// pass starts from the origin again, or the shift would pile up frame after frame.
#[test]
fn bounds_come_from_the_layout_each_pass_even_when_nothing_changed() {
    let mut root = tree();
    compute(&mut root);
    let at_origin = root.base().bounds.loc;
    crate::component::shift_subtree(&mut root, 50.0, 60.0);
    assert_ne!(root.base().bounds.loc, at_origin);

    compute(&mut root);

    assert_eq!(root.base().bounds.loc, at_origin);
}

/// A child that leaves the tree takes its node with it, and one that joins gets its own — no
/// node outlives its component.
#[test]
fn nodes_follow_the_components_that_come_and_go() {
    use crate::widgets::Label;
    let live = |root: &Flex| {
        root.base()
            .layout_cache
            .borrow()
            .as_ref()
            .map_or(0, |r| r.live.len())
    };
    let mut root = tree();
    compute(&mut root);
    let all = live(&root);

    root.base_mut().children.pop();
    compute(&mut root);
    assert!(live(&root) < all, "a row left with its label");

    root.base_mut().children.push(crate::WidgetModel::new(
        Flex::row().child(Label::new("again")),
    ));
    let updated = compute(&mut root);
    assert_eq!(live(&root), all, "and a new one joined");
    assert!(updated > 0);
}

/// A component that was laid out as the root of its own tree and is then put inside another is a
/// new node there: the id it carries belongs to the tree it left.
#[test]
fn a_component_moved_in_from_another_tree_is_laid_out_in_its_new_one() {
    let mut inner = Flex::row().width(80.0).height(30.0);
    compute(&mut inner);
    let mut outer = Flex::column().width(300.0).height(200.0).child(inner);

    compute(&mut outer);

    let b = outer.base().children[0].base().bounds;
    assert_eq!((b.size.w, b.size.h), (80.0, 30.0));
}

/// A component that moves into a new parent while its old parent goes must not leave the old
/// parent listing it: dropping it later used to leave a dead node in the new parent's list and
/// the next pass panicked inside taffy. Passes: built, moved under a new parent, dropped, laid
/// out again. Run repeatedly because the order nodes are taken out in is not fixed.
#[test]
fn a_component_moved_under_a_new_parent_can_be_dropped_later() {
    use crate::widgets::Label;
    let live = |root: &Flex| {
        root.base()
            .layout_cache
            .borrow()
            .as_ref()
            .map_or(0, |r| r.live.len())
    };
    let size = Size::new(400.0, 300.0);
    for _ in 0..50 {
        let mut engine = LayoutEngine::new();
        let mut root = Flex::column()
            .width(300.0)
            .height(200.0)
            .child(Flex::row().child(Flex::row().child(Label::new("moved"))));
        engine.compute(&mut root, size);

        let moved = root.base_mut().children[0]
            .base_mut()
            .children
            .remove(0)
            .base_mut()
            .children
            .remove(0);
        root.base_mut().children.clear();
        root.base_mut()
            .children
            .push(crate::WidgetModel::new(Flex::row().child(moved)));
        engine.compute(&mut root, size);
        assert_eq!(live(&root), 3, "root, the new row and the moved label");

        root.base_mut().children.clear();
        engine.compute(&mut root, size);
        engine.compute(&mut root, size);
        assert_eq!(live(&root), 1, "only the root is left");
    }
}

/// **A hidden grid leaves the layout like any hidden widget** — CSS `display: none`.
///
/// `to_taffy_grid` built on `to_taffy` and then wrote `display: Grid` over the `None` a hidden
/// widget had just been given, so every grid-based widget (`Grid`, `DockFrame`) stayed in its
/// parent's flow while hidden: a column of rooms kept a gap — or the frame's own box — where a
/// hidden one sat, and the rows under it did not close up.
#[test]
fn a_hidden_grid_takes_no_room_and_its_neighbours_close_up() {
    use crate::builders::{IntoComponent, PresenceExt};
    use crate::widgets::{DockFrame, Grid};
    let column = |middle: crate::WidgetModel| {
        let mut root = Flex::column()
            .width(200.0)
            .gap(10.0)
            .child(Flex::row().height(20.0))
            .child(middle)
            .child(Flex::row().height(20.0));
        LayoutEngine::new().compute(&mut root, Size::new(200.0, 400.0));
        root.base().children[2].base().bounds.loc.y
    };
    let without = {
        let mut root = Flex::column()
            .width(200.0)
            .gap(10.0)
            .child(Flex::row().height(20.0))
            .child(Flex::row().height(20.0));
        LayoutEngine::new().compute(&mut root, Size::new(200.0, 400.0));
        root.base().children[1].base().bounds.loc.y
    };
    let grid = Grid::new().height(50.0).hidden(true);
    let frame = DockFrame::new("room")
        .child(Flex::row().height(50.0))
        .hidden(true);
    assert_eq!(column(grid.into_component()), without, "Grid");
    assert_eq!(column(frame.into_component()), without, "DockFrame");
}

/// **A wrapper is exactly as big as what it wraps, at the size it really has.**
///
/// A caption label's size variant is resolved in the layout pass, after the wrapper was built
/// around it; a wrapper that copied the child's size at build time kept its first, default-font
/// measure and stood a whole normal line tall around a caption — the row under it moved down.
#[test]
fn a_wrapper_takes_the_size_its_child_measures_in_the_layout_pass() {
    use crate::builders::{LayoutExt, Parent};
    use crate::style::WidgetSize;
    use crate::widgets::{Label, Visibility};
    let mut root = Flex::column()
        .child(Label::new("2m").size(WidgetSize::Caption))
        .child(Visibility::new().child(Label::new("2m").size(WidgetSize::Caption)));
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 200.0));
    let bare = root.base().children[0].base().bounds.size;
    let wrapped = root.base().children[1].base().bounds.size;
    assert_eq!(wrapped, bare);
}

/// **A child that fills its parent with a margin says stretch, as CSS does, and ends inside** —
/// the layout never rewrites what an author wrote: across a column and in a grid cell a child with
/// no width stretches to what the margins leave, along a row it grows into the free room. A width
/// of 100% with a margin is CSS's 100% plus the margin, written by the author and kept.
#[test]
fn a_stretching_child_with_side_margins_ends_inside_its_parent() {
    use crate::builders::PlaceExt;
    use crate::widgets::Grid;
    let child = || {
        Flex::row()
            .height(20.0)
            .margin_left(6.0)
            .margin_right(6.0)
            .area("cell")
    };
    let edges = |mut root: crate::WidgetModel| {
        LayoutEngine::new().compute(root.as_mut(), Size::new(200.0, 100.0));
        let b = crate::area(root.as_ref(), "cell").unwrap().base().bounds;
        (b.loc.x, b.loc.x + b.size.w)
    };
    let grid = Grid::new()
        .width(200.0)
        .template_area(["cell"])
        .child(child());
    let column = Flex::column().width(200.0).child(child());
    let row = Flex::row().width(200.0).child(child().grow(1.0));
    for (name, root) in [
        ("grid", crate::WidgetModel::new(grid)),
        ("column", crate::WidgetModel::new(column)),
        ("row", crate::WidgetModel::new(row)),
    ] {
        assert_eq!(edges(root), (6.0, 194.0), "{name}");
    }
    let full = Flex::column()
        .width(200.0)
        .child(child().width(crate::Length::FULL));
    assert_eq!(
        edges(crate::WidgetModel::new(full)),
        (6.0, 206.0),
        "the author's 100% is kept"
    );
}

/// **A button's border is inside its box and its outline takes no layout space** — CSS
/// `box-sizing: border-box` and `outline`: at gap 0 two buttons' boxes touch, the last box ends at
/// the row's end and starts at its top. Space round a box is the author's `gap` and `padding`.
#[test]
fn a_frame_takes_no_layout_space() {
    use crate::builders::PlaceExt;
    use crate::widgets::{Button, Label};
    let theme = heca_theme::Theme::default();
    let mut row = Flex::row()
        .width(300.0)
        .child(Label::new("title").area("title"))
        .child(Flex::row().flex(1.0))
        .child(Button::from("Split").area("split"))
        .child(Button::from("Close").area("close"));
    LayoutEngine::new().compute(&mut row, Size::new(300.0, 60.0));
    let title = crate::area(&row, "title").unwrap().base().bounds;
    let split = crate::area(&row, "split").unwrap();
    let close = crate::area(&row, "close").unwrap();
    assert!(
        split.base().border_width(&theme) > 0.0 && close.base().outline_reach(&theme) > 0.0,
        "a button wears a border and an outline"
    );
    assert_eq!(title.loc.x, 0.0, "the title is at the row's start");
    let (s, c) = (split.base().bounds, close.base().bounds);
    assert_eq!(c.loc.x, s.loc.x + s.size.w, "the two boxes touch");
    assert_eq!(
        c.loc.x + c.size.w,
        300.0,
        "the last box ends at the row's end"
    );
    assert_eq!(c.loc.y, 0.0, "and starts at its top");
}

/// **A cell's margin counts in a fraction track sized to its content** — in a grid that hugs its
/// content, a `1fr` column is as wide as its cell plus the cell's margin, so the label inside keeps
/// its whole width instead of losing the margin from it.
#[test]
fn a_margin_on_a_cell_in_a_fraction_track_sized_to_its_content_keeps_the_label_whole() {
    use crate::builders::PlaceExt;
    use crate::widgets::{Grid, Label};
    let measure = |margin: f32| {
        let mut root = Flex::row().child(
            Grid::new()
                .template_column("1fr")
                .child(Label::new("Team").margin(margin).area("label")),
        );
        LayoutEngine::new().compute(&mut root, Size::new(400.0, 100.0));
        crate::area(&root, "label").unwrap().base().bounds.size.w
    };
    assert_eq!(
        measure(5.0),
        measure(0.0),
        "the label keeps its width beside its margin"
    );
}

/// **A widget centred with `margin: auto` keeps its outline inside its parent while there is
/// room** — an `auto` margin is left as the author wrote it, and it already holds the free space
/// round the widget, outline included.
#[test]
fn an_auto_centred_framed_child_keeps_its_frame_inside_while_there_is_room() {
    use crate::builders::PlaceExt;
    use crate::widgets::Button;
    let theme = heca_theme::Theme::default();
    let mut row = Flex::row().width(200.0).child(
        Button::from("Go")
            .margin_left(crate::Length::Auto)
            .margin_right(crate::Length::Auto)
            .area("button"),
    );
    LayoutEngine::new().compute(&mut row, Size::new(200.0, 60.0));
    let button = crate::area(&row, "button").unwrap();
    let (b, reach) = (
        button.base().bounds,
        f64::from(button.base().outline_reach(&theme)),
    );
    assert!(reach > 0.0, "a button wears an outline");
    assert!(
        b.loc.x - reach >= 0.0 && b.loc.x + b.size.w + reach <= 200.0,
        "centred, its outline inside the row: {b:?}, reach {reach}"
    );
    assert!(
        ((b.loc.x) - (200.0 - b.loc.x - b.size.w)).abs() < 1.0,
        "and centred: {b:?}"
    );
}
