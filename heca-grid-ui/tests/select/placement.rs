//! **Where the open list goes** — hung from the trigger by its layer once layout is final: below
//! with room, flipped above near the window's bottom, and from where the trigger is on screen even
//! inside a page scrolled under it.

use super::*;
use heca_reactive::SignalUpdate as _;

const WINDOW: Size = Size::new(800.0, 600.0);

/// A page holding `select` `top` px down, laid out in the window, then opened with a click and laid
/// out again (opening decides how many rows show). Returns the trigger and the list's rects.
fn open_at(top: f32) -> (Rectangle, Rectangle) {
    let mut page = Flex::column()
        .width(Length::Px(WINDOW.w as f32))
        .height(Length::Px(WINDOW.h as f32))
        .padding_top(top)
        .padding_left(40.0)
        .child(Select::from(["low", "medium", "high", "urgent"]));
    LayoutEngine::new().compute(&mut page, WINDOW);
    let trigger = page.base().children[0].base().bounds;
    let centre = Point::new(trigger.loc.x + 10.0, trigger.loc.y + trigger.size.h / 2.0);
    click_at(&mut page, centre, heca_grid_ui::PointerButton::Left);
    LayoutEngine::new().compute(&mut page, WINDOW);
    let trigger = page.base().children[0].base().bounds;
    // The list's panel — the framed box the layer places, its edge inside it.
    let list = heca_grid_ui::area(&page, heca_grid_ui::widgets::Overlay::PANEL)
        .expect("the select's list")
        .base()
        .bounds;
    (trigger, list)
}

use heca_grid_ui::Rectangle;

/// With room below, the list hangs under the trigger: left-aligned to it, a gap down.
#[test]
fn the_open_list_sits_below_the_trigger_when_there_is_room() {
    let (trigger, list) = open_at(100.0);
    assert_eq!(list.loc.x, trigger.loc.x, "left-aligned to the trigger");
    let gap = list.loc.y - (trigger.loc.y + trigger.size.h);
    assert!(
        gap > 0.0 && gap < 10.0,
        "a small gap below the trigger: {gap}"
    );
}

/// Near the window's bottom the list flips **above** the trigger, still inside the window.
#[test]
fn the_open_list_flips_above_near_the_bottom_of_the_window() {
    let (trigger, list) = open_at(560.0);
    let gap = trigger.loc.y - (list.loc.y + list.size.h);
    assert!(
        gap > 0.0 && gap < 10.0,
        "its bottom a small gap above the trigger: {gap}"
    );
    assert!(list.loc.y >= 0.0, "still inside the window: {list:?}");
}

/// **Inside a page scrolled under it, the list hangs from where the trigger is on screen** — not
/// where it would be unscrolled, and not shifted twice. It was placed before the page moved its
/// content, so a scrolled page opened the list away from its control.
#[test]
fn inside_a_scrolled_page_the_list_hangs_from_the_trigger_on_screen() {
    let offset = heca_reactive::signal(0.0_f32);
    let region = ScrollRegion::new()
        .scroll_offset(offset)
        .grow(1.0)
        .child(Flex::column().height(Length::Px(300.0)))
        .child(Select::from(["low", "medium", "high"]))
        .child(Flex::column().height(Length::Px(900.0)));
    let mut page = Flex::column()
        .width(Length::Px(WINDOW.w as f32))
        .height(Length::Px(WINDOW.h as f32))
        .child(region);
    LayoutEngine::new().compute(&mut page, WINDOW);
    offset.set(120.0);
    LayoutEngine::new().compute(&mut page, WINDOW);
    let trigger = page.base().children[0].base().children[1].base().bounds;
    let centre = Point::new(trigger.loc.x + 10.0, trigger.loc.y + trigger.size.h / 2.0);
    click_at(&mut page, centre, heca_grid_ui::PointerButton::Left);
    LayoutEngine::new().compute(&mut page, WINDOW);
    let trigger = page.base().children[0].base().children[1].base().bounds;
    let list = heca_grid_ui::area(&page, heca_grid_ui::widgets::Overlay::PANEL)
        .unwrap()
        .base()
        .bounds;
    assert!(
        trigger.loc.y < 300.0,
        "the page has moved the trigger up by its scroll: {trigger:?}"
    );
    let gap = list.loc.y - (trigger.loc.y + trigger.size.h);
    assert!(
        gap > 0.0 && gap < 10.0,
        "the list hangs just under the trigger where it is drawn: trigger {trigger:?}, list {list:?}"
    );
}

/// **The open list keeps its frame** — the accent edge and its 16 px, 0.1 halo, drawn over the
/// page by its layer.
#[test]
fn the_open_list_wears_the_accent_edge_and_its_halo() {
    let mut sel = Select::from(["low", "medium", "high"]);
    LayoutEngine::new().compute(&mut sel, WINDOW);
    let b = sel.base().bounds;
    click_at(
        &mut sel,
        Point::new(b.loc.x + 5.0, b.loc.y + 5.0),
        heca_grid_ui::PointerButton::Left,
    );
    LayoutEngine::new().compute(&mut sel, WINDOW);
    let theme = Theme::default();
    let accent = theme.colors.accent;
    let drawn = common::paint(&sel, &theme);
    assert!(
        drawn
            .overlay_layer()
            .iter()
            .any(|c| matches!(c, DrawCommand::Rect(r)
            if r.border.is_some_and(|e| e.color == accent)
                && r.glow.is_some_and(|g| (g.radius - 16.0).abs() < 0.01
                    && (g.intensity - 0.1).abs() < 0.01))),
        "the list's panel wears the accent edge and its halo"
    );
}

/// **An open list hanging outside a clipping holder still takes the press.** A select at the bottom
/// of a scrolling dock opens its list below the dock's edge — drawn over the page, unclipped — and
/// choosing an option there must choose it, though the dock cuts its own children at its edge.
#[test]
fn an_open_list_outside_a_clipping_holder_still_takes_the_press() {
    let region = ScrollRegion::new()
        .height(Length::Px(120.0))
        .child(Flex::column().height(Length::Px(70.0)))
        .child(Select::from(["low", "medium", "high"]));
    let mut page = Flex::column()
        .width(Length::Px(WINDOW.w as f32))
        .height(Length::Px(WINDOW.h as f32))
        .child(region);
    LayoutEngine::new().compute(&mut page, WINDOW);
    let trigger = page.base().children[0].base().children[1].base().bounds;
    let centre = Point::new(trigger.loc.x + 10.0, trigger.loc.y + trigger.size.h / 2.0);
    click_at(&mut page, centre, heca_grid_ui::PointerButton::Left);
    LayoutEngine::new().compute(&mut page, WINDOW);
    let rows = common::select_rows(&page);
    let last = rows[2].base().bounds;
    assert!(
        last.loc.y > 120.0,
        "the last option hangs below the dock's edge: {last:?}"
    );
    click_at(
        &mut page,
        Point::new(last.loc.x + 10.0, last.loc.y + last.size.h / 2.0),
        heca_grid_ui::PointerButton::Left,
    );
    let drawn = common::paint(&page, &Theme::default());
    let words: Vec<String> = drawn
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        words.iter().any(|w| w == "high"),
        "choosing the option below the dock's edge chose it: {words:?}"
    );
}

#[test]
fn a_scrolled_trigger_has_the_same_row_cap_as_its_unscrolled_peer() {
    let height = |top: f32, scroll: f32| {
        let offset = heca_reactive::signal(0.0_f32);
        let room = Size::new(500., 300.);
        let mut page = ScrollRegion::new()
            .scroll_offset(offset)
            .height(300.)
            .width(500.)
            .child(Flex::column().height(top))
            .child(Select::from(["a", "b", "c", "d", "e", "f", "g"]).area("trigger"))
            .child(Flex::column().height(900.));
        let mut layout = LayoutEngine::new();
        layout.compute(&mut page, room);
        offset.set(scroll);
        layout.compute(&mut page, room);
        let trigger = heca_grid_ui::area(&page, "trigger").unwrap().base().bounds;
        assert!((trigger.loc.y - 30.).abs() < 1., "{trigger:?}");
        click_at(
            &mut page,
            Point::new(trigger.loc.x + 5., trigger.loc.y + 5.),
            heca_grid_ui::PointerButton::Left,
        );
        layout.compute(&mut page, room);
        heca_grid_ui::area(&page, "list")
            .unwrap()
            .base()
            .bounds
            .size
            .h
    };
    assert_eq!(height(150., 140.), height(10., 0.));
}

#[test]
fn visual_order_preserves_the_number_of_whole_rows_that_fit() {
    let height = |order: i32, window: Size, hidden_separator: bool, grouped: bool| {
        let rows = [
            Choice::labeled("A", "A"),
            Choice::labeled("B", "B").order(order),
            Choice::labeled("C", "C"),
        ];
        let select =
            Select::new().child(hidden_separator.then(|| Separator::horizontal().hidden(true)));
        let mut select = if grouped {
            select.child(heca_grid_ui::FocusScope::new().child(rows))
        } else {
            select.child(rows)
        };
        LayoutEngine::new().compute(&mut select, window);
        let b = select.base().bounds;
        let point = Point::new(b.loc.x + b.size.w / 2., b.loc.y + b.size.h / 2.);
        click_at(&mut select, point, heca_grid_ui::PointerButton::Left);
        LayoutEngine::new().compute(&mut select, window);
        heca_grid_ui::area(&select, heca_grid_ui::widgets::Overlay::PANEL)
            .unwrap()
            .base()
            .bounds
            .size
            .h
    };
    let full = height(0, WINDOW, false, false);
    assert_eq!(full, height(1, WINDOW, false, false));
    let mut partial = false;
    for h in (60..200).step_by(5) {
        let window = Size::new(WINDOW.w, f64::from(h));
        let visible = height(0, window, false, false);
        assert_eq!(
            visible,
            height(0, window, true, false),
            "hidden separator at {h}"
        );
        partial |= visible > full / 2. && visible < full;
        assert_eq!(
            visible,
            height(1, window, false, false),
            "window height {h}"
        );
        assert_eq!(
            visible,
            height(1, window, false, true),
            "grouped choices at height {h}"
        );
    }
    assert!(partial, "exercise a panel that fits only some rows");
}

/// **Opening a list leaves the control as wide as it was** — a long list, and a short one in a
/// window too low to show it whole. The list gives the control its width, and a list that scrolls
/// is its scrollbar wider: the room for the bar is kept whether it scrolls or not, so the control
/// never grows by the bar as it opens and pushes aside what stands next to it.
#[test]
fn opening_a_list_keeps_the_controls_width() {
    for (count, window) in [(20, WINDOW), (3, Size::new(WINDOW.w, 60.0))] {
        let open = heca_reactive::signal(false);
        let options = (1..=count).map(|n| format!("WORKSPACE {n:02}"));
        let mut row = Flex::row()
            .gap(Spacing::S4)
            .child(Select::from(options).open(open).key("select"))
            .child(Label::new("next").key("next"));
        // A scrollbar takes its room on the pass after the one that finds the list overflowing, so
        // each state is given the frames a running window would give it, until it asks for none.
        let placed = |row: &mut Flex| {
            heca_grid_ui::testing::settle(|| {
                heca_grid_ui::testing::frame(row, window);
                heca_grid_ui::take_needs_layout(row)
            });
            node_bounds(row)
        };
        let closed = placed(&mut row);
        open.set(true);
        let opened = placed(&mut row);
        let panel = heca_grid_ui::area(&row, heca_grid_ui::widgets::Overlay::PANEL)
            .expect("the open list")
            .base()
            .bounds;
        assert!(
            panel.size.h < window.h,
            "{count} options: the list is capped"
        );
        assert_eq!(
            opened, closed,
            "{count} options: the control and its neighbour stay put"
        );
    }
}

fn node_bounds(row: &Flex) -> (Rectangle, Rectangle) {
    let at = |key| node_with_key(row, key).unwrap().base().bounds;
    (at("select"), at("next"))
}
