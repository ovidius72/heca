//! **How the window frame divides the width** between the sidebars and the panes — the CSS flex
//! rule said in the frame's middle row, laid out for real: the sidebars ask for their width, the
//! panes cell keeps its least width, and in a window too narrow for everyone the sidebars give it
//! up in proportion to what each asked for.

use super::*;
use heca_grid_ui::LayoutEngine;
use heca_grid_ui::Length;
use heca_grid_ui::style::Space;
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

/// The panes' least width, in pixels.
fn floor() -> f64 {
    heca_core::layout::scrolling::MIN_COLUMN_WIDTH
}

fn look() -> SidebarLook {
    SidebarLook {
        background: heca_grid_ui::Color::TRANSPARENT,
        gap: Space::Px(0.0),
        border_style: heca_config::appearance::BorderStyle::Bordered,
        border_width: 1.0,
        border_radius: 0.0,
        border_color: None,
    }
}

/// One sidebar's values, as the store holds them.
#[derive(Clone, Copy)]
struct Side {
    width: Signal<Length>,
    shown: Signal<bool>,
}

impl Side {
    /// A sidebar asking for `width` pixels, shown when it asks for any.
    fn asking(width: f64) -> Self {
        Self {
            width: signal(Length::Px(width as f32)),
            shown: signal(width > 0.0),
        }
    }
}

/// A window frame with no bars, two empty sidebars and `gap` between each part, seated in a window
/// root.
fn window(left: Side, right: Side, gap: f32) -> Flex {
    window_holding(left, right, gap, || None)
}

/// The same frame, each sidebar holding what `content` makes.
fn window_holding(
    left: Side,
    right: Side,
    gap: f32,
    content: impl Fn() -> Option<WidgetModel>,
) -> Flex {
    let frame = ChromeRoot::frame(
        ChromeFrame {
            top_bar: no_bar(),
            bottom_bar: no_bar(),
            sidebar_gap: Space::Px(gap),
        },
        build_sidebar_shell(
            RegionId::LeftSidebar,
            left.width,
            move || !left.shown.get(),
            &look(),
            content(),
        ),
        build_sidebar_shell(
            RegionId::RightSidebar,
            right.width,
            move || !right.shown.get(),
            &look(),
            content(),
        ),
    );
    let mut root = crate::chrome::new_window_root();
    crate::chrome::seat_chrome(&mut root, frame);
    root
}

/// **What each part got** in a window `w` wide: the left sidebar, the right one and the panes cell
/// — the sidebars read off the panes cell and the gap each shown sidebar keeps beside it.
fn widths(root: &mut Flex, w: f64, (left, right): (Side, Side), gap: f32) -> (f64, f64, f64) {
    LayoutEngine::new()
        .theme(&GuiTheme::default())
        .compute(root, heca_core::layout::Size::new(w, 600.0));
    let panes = crate::chrome::panes_box_in(root).expect("laid out");
    let gap_beside = |side: Side| {
        if side.shown.get_untracked() {
            f64::from(gap)
        } else {
            0.0
        }
    };
    (
        panes.loc.x - gap_beside(left),
        w - (panes.loc.x + panes.size.w) - gap_beside(right),
        panes.size.w,
    )
}

/// Lay out a fresh frame whose sidebars ask for `left` / `right`.
fn divided(w: f64, left: f64, right: f64, gap: f32) -> (f64, f64, f64) {
    let sides = (Side::asking(left), Side::asking(right));
    widths(&mut window(sides.0, sides.1, gap), w, sides, gap)
}

/// **The panes keep a column's width; the sidebars give it up.** Two 300px sidebars in a 500px
/// window must not leave the scrolling area zero wide: it is owed its least width and takes it
/// first.
#[test]
fn the_sidebars_yield_before_the_scrolling_area_is_squeezed_away() {
    let (_, _, panes) = divided(500.0, 300.0, 300.0, 0.0);
    assert_eq!(
        panes,
        floor(),
        "the panes keep exactly the floor they are owed"
    );
}

/// Both give up the same *proportion*, not the same number of pixels — so a wide sidebar pays
/// more than a narrow one and neither is starved for the other's benefit.
#[test]
fn a_wide_sidebar_gives_up_more_than_a_narrow_one() {
    let (left, right, panes) = divided(500.0, 300.0, 100.0, 0.0);
    assert!(
        left > right * 2.9,
        "left asked for 3x as much, so it keeps ~3x as much (to the pixel): {left} vs {right}",
    );
    assert_eq!(panes, floor());
}

/// **Widening gives it all back.** The yield is the layout's, per window, and never written to the
/// sidebar's width, which is the user's own choice.
#[test]
fn widening_the_window_restores_the_width_the_user_chose() {
    let sides = (Side::asking(300.0), Side::asking(300.0));
    let mut root = window(sides.0, sides.1, 0.0);
    assert!(widths(&mut root, 500.0, sides, 0.0).0 < 300.0);
    assert_eq!(widths(&mut root, 1600.0, sides, 0.0).0, 300.0);
}

/// The gaps are kept too: what the sidebars give up is what is left after the panes' floor and
/// the gap beside each shown sidebar.
#[test]
fn the_gaps_are_kept_when_the_sidebars_yield() {
    let (left, right, panes) = divided(500.0, 300.0, 300.0, 8.0);
    assert_eq!(panes, floor());
    assert!(
        (left + right - (500.0 - floor() - 16.0)).abs() < 1.0,
        "{left} + {right}"
    );
}

/// A window with no room for either sidebar keeps no sidebar at all: both are squeezed to
/// nothing and the panes cell keeps its least width.
#[test]
fn a_window_narrower_than_the_floor_keeps_no_sidebar_at_all() {
    let (left, right, panes) = divided(120.0, 300.0, 300.0, 8.0);
    assert_eq!((left.max(0.0), right.max(0.0)), (0.0, 0.0));
    assert_eq!(panes, floor());
}

/// **A new width re-lays the kept frame out** — the sidebar follows its width; nothing is built
/// again.
#[test]
fn a_new_width_reaches_the_kept_frame() {
    let sides = (Side::asking(300.0), Side::asking(0.0));
    let mut root = window(sides.0, sides.1, 0.0);
    assert_eq!(widths(&mut root, 1200.0, sides, 0.0).0, 300.0);
    sides.0.width.set(Length::Px(200.0));
    assert_eq!(widths(&mut root, 1200.0, sides, 0.0).0, 200.0);
}

/// **A hidden sidebar takes no room and no gap**, and showing it again brings both back — the
/// sidebar follows whether it is shown; nothing is built again.
#[test]
fn a_hidden_sidebar_takes_no_room_and_no_gap() {
    let sides = (Side::asking(300.0), Side::asking(0.0));
    let mut root = window(sides.0, sides.1, 8.0);
    sides.0.shown.set(false);
    let (_, _, panes) = widths(&mut root, 1200.0, sides, 8.0);
    assert_eq!(panes, 1200.0, "the panes take the whole window");
    sides.0.shown.set(true);
    assert_eq!(
        widths(&mut root, 1200.0, sides, 8.0).2,
        1200.0 - 300.0 - 8.0
    );
}

/// What a sidebar holds in the next two tests: wider than the room it will get.
const WIDE: f32 = 280.0;
/// Its colour, to find what it paints.
const INK: heca_grid_ui::Color = heca_grid_ui::Color::new(1, 2, 3, 255);

fn wide_content() -> Option<WidgetModel> {
    Some(WidgetModel::new(
        Surface::column().background(INK).width(Length::Px(WIDE)),
    ))
}

/// **A sidebar holding something wide still gives up its width** — what it holds does not hold it
/// open (a child of a row has no content minimum across it): the panes keep their floor.
#[test]
fn a_sidebar_holding_something_wide_still_yields() {
    let sides = (Side::asking(300.0), Side::asking(300.0));
    let mut root = window_holding(sides.0, sides.1, 0.0, wide_content);
    assert_eq!(widths(&mut root, 500.0, sides, 0.0).2, floor());
}

/// **A squeezed sidebar shows what fits** and draws nothing over the panes: what it holds is cut
/// at its edge.
#[test]
fn a_squeezed_sidebar_draws_nothing_over_the_panes() {
    use heca_grid_ui::scene::DrawCommand;
    let sides = (Side::asking(300.0), Side::asking(0.0));
    let mut root = window_holding(sides.0, sides.1, 0.0, wide_content);
    let (w, h) = (300.0, 600.0);
    let scene = crate::chrome::paint_chrome_root(&mut root, w, h, &GuiTheme::default());
    let edge = crate::chrome::panes_box_in(&root).expect("laid out").loc.x;
    assert!(
        edge < f64::from(WIDE),
        "the sidebar is squeezed: its edge is at {edge}"
    );
    let mut clips: Vec<heca_core::layout::Rectangle> = Vec::new();
    let mut inked = 0;
    for command in scene.iter() {
        match command {
            DrawCommand::PushClip(r) => clips.push(*r),
            DrawCommand::PopClip => {
                clips.pop();
            }
            DrawCommand::Rect(r) if r.fill == INK => {
                inked += 1;
                let reach = clips
                    .iter()
                    .map(|c| c.loc.x + c.size.w)
                    .fold(r.rect.loc.x + r.rect.size.w, f64::min);
                assert!(
                    reach <= edge,
                    "drawn up to {reach}, past the sidebar's edge {edge}"
                );
            }
            _ => {}
        }
    }
    assert!(inked > 0, "what the sidebar holds is drawn");
}

/// The app's settings with `text` over the defaults.
fn config(text: &str) -> heca_config::loader::AppConfig {
    heca_config::loader::AppConfig {
        config: heca_config::loader::config_from_layers(text).expect("the config parses"),
        theme: Default::default(),
        theme_problems: Vec::new(),
    }
}

/// **The window cannot be made narrower than its frame needs** — however small the user's own
/// minimum: at the least width, two sidebars that both ask for room are squeezed to nothing and the
/// panes keep their floor inside the window.
#[test]
fn the_window_is_never_narrower_than_the_panes_need() {
    let app = config("[settings]\nwindow_min_width = 0\nwindow_min_height = 0");
    let least = crate::app::startup::window_min_size(&app).width;
    let gap = app
        .config
        .appearance
        .effective_sidebar_gap()
        .resolve_in(app.config.font.size.ui, &app.theme);
    let sides = (Side::asking(300.0), Side::asking(300.0));
    let mut root = window(sides.0, sides.1, gap);
    let (_, _, panes) = widths(&mut root, least, sides, gap);
    let cell = crate::chrome::panes_box_in(&root).expect("laid out");
    assert_eq!(panes, floor(), "the panes keep their floor");
    assert!(
        cell.loc.x + cell.size.w <= least,
        "inside the window: {cell:?} in {least}"
    );
}

/// The user's own minimum still holds when it is the larger.
#[test]
fn the_users_minimum_holds_when_it_is_larger() {
    let app = config("[settings]\nwindow_min_width = 640");
    assert_eq!(crate::app::startup::window_min_size(&app).width, 640.0);
}

/// **A sidebar squeezed to nothing is not on screen**, nor is a hidden one — nothing is offered in
/// a sidebar nobody can see. The answer is read from the laid-out window.
#[test]
fn a_sidebar_on_screen_is_one_shown_with_some_width() {
    use crate::chrome::window::pane_area::sidebar_on_screen_in;
    let gap = 8.0;
    let sides = (Side::asking(300.0), Side::asking(300.0));
    let mut root = window(sides.0, sides.1, gap);
    widths(&mut root, 1200.0, sides, gap);
    assert!(
        sidebar_on_screen_in(&root, RegionId::LeftSidebar),
        "shown and wide"
    );
    // Exactly the panes' floor and the two gaps: nothing is left for the sidebars.
    widths(&mut root, floor() + 2.0 * f64::from(gap), sides, gap);
    assert!(
        !sidebar_on_screen_in(&root, RegionId::LeftSidebar),
        "squeezed to nothing"
    );
    sides.1.shown.set(false);
    widths(&mut root, 1200.0, sides, gap);
    assert!(
        !sidebar_on_screen_in(&root, RegionId::RightSidebar),
        "hidden"
    );
}
