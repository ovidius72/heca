#[test]
fn a_fraction_holds_its_share_however_tall_its_content() {
    use heca_grid_ui::builders::{LayoutExt, Parent, PlaceExt};
    use heca_grid_ui::widgets::{Flex, Grid};
    use heca_grid_ui::{LayoutEngine, Size};

    // Two rows, the first holding far more than its share.
    let tall = |n: usize| {
        let mut f = Flex::column();
        for _ in 0..n {
            f = f.child(Flex::column().height(100.0));
        }
        f
    };
    let mut root: heca_grid_ui::WidgetModel = heca_grid_ui::WidgetModel::new(
        Grid::new()
            .template_row("1fr 1fr")
            .height(heca_grid_ui::Length::Percent(1.0))
            .width(heca_grid_ui::Length::Percent(1.0))
            .child([tall(9).row(1), tall(2).row(2)]),
    );
    LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 900.0));

    let rows: Vec<(f64, f64)> = root
        .base()
        .children
        .iter()
        .map(|c| (c.base().bounds.loc.y, c.base().bounds.size.h))
        .collect();
    println!("rows: {rows:?}");
    assert!(
        rows[1].0 + rows[1].1 <= 901.0,
        "the second row stays inside the box: {rows:?}",
    );
    assert!(
        (rows[0].1 - 450.0).abs() < 2.0,
        "a tall first row still takes only its half: {rows:?}",
    );

    // **And the axis nobody templated fills the box too.** Only the rows were written here, so the
    // column is implicit — and an implicit track used to be `auto`, which sizes to its content, so
    // a row-templated grid drew everything at its natural width and left the rest empty.
    let widths: Vec<f64> = root
        .base()
        .children
        .iter()
        .map(|c| c.base().bounds.size.w)
        .collect();
    println!("widths: {widths:?}");
    assert!(
        widths.iter().all(|w| (*w - 300.0).abs() < 1.0),
        "every row is as wide as the box, not as wide as its content: {widths:?}",
    );
}

/// **A grid with no template needs none.** Two children, nothing declared, and
/// each should get an equal half of the box — the implicit tracks do it, so nothing has to count the
/// children to write a template for them. (Each holds less than half: an implicit track is never
/// smaller than its content, so one holding more than half would take what it needs.)
#[test]
fn a_grid_with_no_template_splits_its_children_evenly() {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::widgets::{Flex, Grid};
    use heca_grid_ui::{LayoutEngine, Size};

    let tall = |n: usize| {
        let mut f = Flex::column();
        for _ in 0..n {
            f = f.child(Flex::column().height(100.0));
        }
        f
    };
    let mut root: heca_grid_ui::WidgetModel = heca_grid_ui::WidgetModel::new(
        Grid::new()
            .height(heca_grid_ui::Length::Percent(1.0))
            .width(heca_grid_ui::Length::Percent(1.0))
            .child([tall(4), tall(1)]),
    );
    LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 900.0));

    let boxes: Vec<(f64, f64, f64)> = root
        .base()
        .children
        .iter()
        .map(|c| {
            (
                c.base().bounds.loc.y,
                c.base().bounds.size.h,
                c.base().bounds.size.w,
            )
        })
        .collect();
    println!("no template: {boxes:?}");
    assert_eq!(boxes.len(), 2);
    for (y, h, w) in &boxes {
        assert!(
            (h - 450.0).abs() < 2.0,
            "each child takes half the height: {boxes:?}"
        );
        assert!(
            (w - 300.0).abs() < 1.0,
            "each child fills the width: {boxes:?}"
        );
        assert!(y + h <= 901.0, "nothing spills past the box: {boxes:?}");
    }
}

/// A child that asks for a row the template did not write **still gets one**.
/// Records what that row is sized as, since the template covers only the rows it names.
#[test]
fn a_child_placed_past_the_template_gets_its_own_row() {
    use heca_grid_ui::builders::{LayoutExt, Parent, PlaceExt};
    use heca_grid_ui::widgets::{Flex, Grid};
    use heca_grid_ui::{LayoutEngine, Size};

    let block = || Flex::column().child(Flex::column().height(100.0));
    let mut root: heca_grid_ui::WidgetModel = heca_grid_ui::WidgetModel::new(
        Grid::new()
            .template_row("1fr 1fr")
            .height(heca_grid_ui::Length::Percent(1.0))
            .width(heca_grid_ui::Length::Percent(1.0))
            .child([block().row(1), block().row(2), block().row(3)]),
    );
    LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 900.0));

    let rows: Vec<(f64, f64)> = root
        .base()
        .children
        .iter()
        .map(|c| (c.base().bounds.loc.y, c.base().bounds.size.h))
        .collect();
    println!("row(3) in a two-row template: {rows:?}");
    assert!(
        rows[2].0 >= rows[1].0 + rows[1].1 - 1.0,
        "the third child sits below the second: {rows:?}"
    );
    assert!(rows[2].1 > 0.0, "the third row exists: {rows:?}");
    assert!(
        rows[2].0 + rows[2].1 <= 901.0,
        "the third row stays inside the box: {rows:?}"
    );
}

/// `.flex(n)` splits a **row** by its parts too, however wide each child's content is.
#[test]
fn flex_parts_split_a_row_whatever_each_child_holds() {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::widgets::Flex;
    use heca_grid_ui::{LayoutEngine, Size};

    let wide = |w: f32| Flex::row().child(Flex::row().width(w));
    let mut root: heca_grid_ui::WidgetModel = heca_grid_ui::WidgetModel::new(
        Flex::row()
            .width(heca_grid_ui::Length::Percent(1.0))
            .height(heca_grid_ui::Length::Percent(1.0))
            .child([wide(900.0).flex(1.0), wide(10.0).flex(3.0)]),
    );
    LayoutEngine::new().compute(root.as_mut(), Size::new(400.0, 100.0));
    let cols: Vec<(f64, f64)> = root
        .base()
        .children
        .iter()
        .map(|c| (c.base().bounds.loc.x, c.base().bounds.size.w))
        .collect();
    println!("row 1:3: {cols:?}");
    assert!(
        (cols[0].1 - 100.0).abs() < 1.0,
        "a wide child keeps its one part: {cols:?}"
    );
    assert!(
        (cols[1].1 - 300.0).abs() < 1.0,
        "the other gets three parts: {cols:?}"
    );
}

/// **A child that scrolls still takes its parts, however much it holds** — like CSS, a scrolling
/// box's automatic minimum is zero, so a dock with a long list divides a sidebar 1 : 3 like any
/// other.
#[test]
fn a_scrolling_child_keeps_its_parts_however_much_it_holds() {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::widgets::{Flex, ScrollRegion};
    use heca_grid_ui::{LayoutEngine, Size};

    let list = |rows: usize| {
        let mut f = Flex::column();
        for _ in 0..rows {
            f = f.child(Flex::column().height(100.0));
        }
        ScrollRegion::new().child(f)
    };
    let mut root: heca_grid_ui::WidgetModel = heca_grid_ui::WidgetModel::new(
        Flex::column()
            .width(heca_grid_ui::Length::Percent(1.0))
            .height(heca_grid_ui::Length::Percent(1.0))
            .child([list(30).flex(1.0), list(1).flex(3.0)]),
    );
    LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 400.0));
    let rows: Vec<f64> = root
        .base()
        .children
        .iter()
        .map(|c| c.base().bounds.size.h)
        .collect();
    // About one part each way — never its 3000px of content. (A scroll region keeps its own
    // padding, as CSS keeps a box's padding, so "one part" is a few pixels more than 100.)
    assert!(
        rows[0] < 120.0,
        "the long list keeps about one part: {rows:?}"
    );
    assert!(rows[1] > 280.0, "the short one gets about three: {rows:?}");
}

/// **A child that does not scroll never gets less than its content** — CSS's `min-height: auto`.
/// The reported shape: a name line that takes the column's parts, above a line that reports on
/// it; the report must start below the name, never over it.
#[test]
fn a_child_that_does_not_scroll_never_gets_less_than_its_content() {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::widgets::{Flex, Grid, Label};
    use heca_grid_ui::{LayoutEngine, Size};

    let mut root: heca_grid_ui::WidgetModel = heca_grid_ui::WidgetModel::new(
        Flex::row().child(
            Flex::column()
                .child(
                    Grid::new()
                        .template_column("1fr")
                        .child(Label::new("bob"))
                        .flex(1.0),
                )
                .child(Label::new("Waiting… 32m")),
        ),
    );
    LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 400.0));
    let column = root.base().children[0].base();
    let (name, report) = (
        column.children[0].base().bounds,
        column.children[1].base().bounds,
    );
    assert!(name.size.h > 0.0, "the name has its height: {name:?}");
    assert!(
        report.loc.y >= name.loc.y + name.size.h - 0.5,
        "the report starts below the name: name {name:?}, report {report:?}"
    );
}

/// **An explicit minimum still wins** — a child that says `min_height(0)` can be squeezed, as the
/// author asked.
#[test]
fn an_explicit_zero_minimum_still_lets_a_child_shrink() {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::widgets::Flex;
    use heca_grid_ui::{LayoutEngine, Size};

    let tall = || Flex::column().child(Flex::column().height(500.0));
    let mut root: heca_grid_ui::WidgetModel = heca_grid_ui::WidgetModel::new(
        Flex::column()
            .width(heca_grid_ui::Length::Percent(1.0))
            .height(heca_grid_ui::Length::Percent(1.0))
            .child([
                tall().flex(1.0).min_height(0.0),
                tall().flex(1.0).min_height(0.0),
            ]),
    );
    LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 400.0));
    let rows: Vec<f64> = root
        .base()
        .children
        .iter()
        .map(|c| c.base().bounds.size.h)
        .collect();
    assert!(
        rows.iter().all(|h| (h - 200.0).abs() < 1.0),
        "each takes its half though its content is taller: {rows:?}"
    );
}

/// **Parts are a ratio, so a child alone with a part below one still takes all the room** — and
/// two children whose parts add up to less than one share all of it in their proportion. (CSS hands
/// out only that fraction of the free space: a dock left at 0.6 when its neighbour folded filled
/// 60% of the sidebar.)
#[test]
fn parts_that_add_up_to_less_than_one_still_share_all_the_room() {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::widgets::Flex;
    use heca_grid_ui::{LayoutEngine, Size};

    let heights = |parts: &[f32]| {
        let mut column = Flex::column()
            .width(heca_grid_ui::Length::Percent(1.0))
            .height(heca_grid_ui::Length::Percent(1.0));
        for p in parts {
            column = column.child(Flex::column().flex(*p));
        }
        let mut root = heca_grid_ui::WidgetModel::new(column);
        LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 400.0));
        root.base()
            .children
            .iter()
            .map(|c| c.base().bounds.size.h)
            .collect::<Vec<_>>()
    };
    let alone = heights(&[0.6]);
    assert!(
        (alone[0] - 400.0).abs() < 1.0,
        "alone it fills the column: {alone:?}"
    );
    let pair = heights(&[0.2, 0.6]);
    assert!(
        (pair[0] - 100.0).abs() < 1.0 && (pair[1] - 300.0).abs() < 1.0,
        "1 : 3 of all of it: {pair:?}"
    );
}

/// **A part whose content scrolls keeps its part, however much it holds** — two docks in a column,
/// one holding twice the column in a scrolling list, the other a little: each takes its half, and
/// the long list scrolls inside its own.
#[test]
fn a_part_whose_content_scrolls_keeps_its_part_however_much_it_holds() {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::widgets::{DockFrame, Flex, ScrollRegion};
    use heca_grid_ui::{Component, LayoutEngine, Size};

    let tall = |rows: usize| {
        (0..rows).fold(Flex::column(), |list, _| {
            list.child(Flex::column().height(100.0))
        })
    };
    let dock = |rows: usize| {
        heca_grid_ui::WidgetModel::new(
            Flex::column()
                .child(
                    DockFrame::new("D")
                        .frameless(true)
                        .child(ScrollRegion::new().grow(1.0).child(tall(rows))),
                )
                .flex(1.0),
        )
    };
    let mut column = Flex::column()
        .width(200.0)
        .height(600.0)
        .child([dock(12), dock(3)]);
    LayoutEngine::new().compute(&mut column, Size::new(200.0, 600.0));
    let heights: Vec<f64> = column
        .base()
        .children
        .iter()
        .map(|part| part.base().bounds.size.h)
        .collect();
    assert!(
        heights.iter().all(|h| (h - 300.0).abs() < 2.0),
        "each takes half the column, whatever it holds: {heights:?}"
    );
}

/// **A part in a parent as big as its content starts from its content** — there is no room to
/// divide, so it takes its own size, as CSS `flex: 1` (`1 1 0%`) does; beside a sized sibling in a
/// sized parent the same part takes what is left.
#[test]
fn a_part_in_a_parent_that_hugs_its_content_keeps_its_content() {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::widgets::Flex;
    use heca_grid_ui::{Component, LayoutEngine, Size};

    /// The part's own width, and the fixed sibling's.
    const PART: f64 = 80.0;
    const FIXED: f64 = 20.0;
    let row = || {
        Flex::row()
            .child(Flex::row().width(FIXED as f32).height(10.0))
            .child(
                Flex::row()
                    .child(Flex::row().width(PART as f32).height(10.0))
                    .flex(1.0),
            )
    };
    // Hugging: a row of automatic width, at the start of a wide column.
    let mut hugging = Flex::column().align("start").child(row());
    LayoutEngine::new().compute(&mut hugging, Size::new(400.0, 100.0));
    let part = hugging.base().children[0].base().children[1]
        .base()
        .bounds
        .size
        .w;
    assert_eq!(part, PART, "the part keeps its content's width");
    // Sized: the same row, 300 wide.
    let mut sized = row().width(300.0);
    LayoutEngine::new().compute(&mut sized, Size::new(400.0, 100.0));
    let part = sized.base().children[1].base().bounds.size.w;
    assert_eq!(part, 300.0 - FIXED, "the part takes what is left");
}

/// **A child that grows with `grow` alone is held by its parent too** when what it holds scrolls —
/// the rule reads the grow the child is laid out with, not the builder that said it. A grid that
/// grew this way, holding a sidebar of sixty rows, once took the rows' whole height in a window
/// and pushed the bottom bar out of it.
#[test]
fn a_child_that_grows_alone_and_holds_a_scroll_keeps_to_its_parent() {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::widgets::{Flex, Grid, ScrollRegion};
    use heca_grid_ui::{Component, LayoutEngine, Size};

    /// The column the grid grows in, and the content it holds.
    const COLUMN: f64 = 600.0;
    const ROWS: usize = 30;
    const ROW: f32 = 100.0;
    let tall = (0..ROWS).fold(Flex::column(), |list, _| {
        list.child(Flex::column().height(ROW))
    });
    let mut column = Flex::column().width(200.0).height(COLUMN as f32).child(
        Grid::new()
            .template_row("1fr")
            .grow(1.0)
            .child(ScrollRegion::new().child(tall)),
    );
    LayoutEngine::new().compute(&mut column, Size::new(200.0, COLUMN));
    let grid = column.base().children[0].base().bounds.size.h;
    assert_eq!(grid, COLUMN, "the grid takes the column, not its content");
}
