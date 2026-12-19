use super::*;
use heca_grid_ui::builders::{PlaceExt as _, PresenceExt as _};

/// A sidebar that is not shown: it takes no room and no gap.
fn no_sidebar() -> Flex {
    Flex::column().hidden(true)
}

/// A bar that is not shown: hidden in the window frame, its row taking no room.
fn no_bar() -> Surface {
    Surface::column().hidden(true)
}

mod division;
mod dock_keys;
mod docks;
mod regions;
mod routes;
mod window_fit;

pub(in crate::chrome) fn dock_window(
    host: &ChromeHost,
    ctx: &crate::ChromeCtx<'_>,
    drag: &mut DragItemRegistry,
) -> Flex {
    let look = SidebarLook {
        background: GuiTheme::default().colors.background,
        gap: Spacing::S2.into(),
        border_style: heca_config::appearance::BorderStyle::Bordered,
        border_width: 1.0,
        border_radius: 0.0,
        border_color: None,
    };
    let mut side = |region| {
        build_sidebar_shell(
            region,
            Length::Px(260.0),
            false,
            &look,
            build_region_content(host, region, ctx, &mut ChromeSignals::default(), drag),
        )
    };
    let mut root = crate::chrome::new_window_root();
    crate::chrome::seat_chrome(
        &mut root,
        ChromeRoot::frame(
            ChromeFrame {
                top_bar: no_bar(),
                bottom_bar: no_bar(),
                sidebar_gap: Spacing::S2.into(),
            },
            side(RegionId::LeftSidebar),
            side(RegionId::RightSidebar),
        ),
    );
    root
}

/// **A bar as the window builds it** — heca's own items, added through the door a plugin uses,
/// built with the one context a dock is built with, laid in a root the size of the bar.
pub(super) fn built_bar(bar: BarId, chrome: &SharedChromeState, theme: &GuiTheme) -> Flex {
    crate::chrome::register_bar_defaults();
    let mut host = BarHost::new();
    host.mount_pending(&[]);
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = crate::providers::ChromeCtx::for_build(chrome, theme, &emit, &catalog);
    let shell = BarShell {
        bar,
        host: &host,
        ctx: &ctx,
        fill: theme.colors.background,
        least: heca_config::appearance::AppearanceConfig::default().effective_top_bar_height(),
        shown: true,
    }
    .build();
    Flex::column().width(800.0).height(32.0).child(shell)
}

/// **The panes cell is what the bars and the sidebars leave** — after a sidebar and its gap on the
/// left, right up to the window's edge where no sidebar is, below the top bar and above the bottom
/// one. The window reads it from the laid-out chrome (`panes_box_in`), the one answer the pointer,
/// the hints and the tiling engine all take.
#[test]
fn the_panes_cell_is_what_the_bars_and_sidebars_leave() {
    use heca_grid_ui::LayoutEngine;
    let theme = GuiTheme::default().with_font_size(20.0);
    let mut window = crate::chrome::new_window_root();
    let left = Flex::column().width(200.0);
    let frame = ChromeRoot::frame(
        ChromeFrame {
            top_bar: no_bar(),
            bottom_bar: no_bar(),
            sidebar_gap: heca_grid_ui::style::Space::Px(12.0),
        },
        left,
        no_sidebar(),
    );
    crate::chrome::seat_chrome(&mut window, frame);
    LayoutEngine::new()
        .theme(&theme)
        .compute(&mut window, heca_core::layout::Size::new(1280.0, 800.0));
    let panes = crate::chrome::panes_box_in(&window).expect("laid out");
    assert_eq!(panes.loc.x, 212.0, "after the sidebar and its gap");
    assert_eq!(panes.size.w, 1068.0, "right up to the window's edge");
    assert_eq!(
        (panes.loc.y, panes.size.h),
        (0.0, 800.0),
        "no bars: all of it"
    );
}

/// **A zoom moves every rem step on the next layout, with nothing rebuilt** — the window's tree is
/// kept, and the theme it is laid out with carries the zoomed UI font: the gap beside the sidebar,
/// a spacing step, follows it.
#[test]
fn a_zoom_moves_a_spacing_step_with_no_rebuild() {
    let mut window = crate::chrome::new_window_root();
    let frame = ChromeRoot::frame(
        ChromeFrame {
            top_bar: no_bar(),
            bottom_bar: no_bar(),
            sidebar_gap: heca_grid_ui::style::Space::Step(heca_grid_ui::style::Spacing::S4),
        },
        Flex::column().width(200.0),
        no_sidebar(),
    );
    crate::chrome::seat_chrome(&mut window, frame);
    let size = heca_core::layout::Size::new(1280.0, 800.0);
    let gap_at = |window: &mut Flex, font: f32| {
        let theme = GuiTheme::default().with_font_size(font);
        heca_grid_ui::testing::scene(window, size, &theme);
        crate::chrome::panes_box_in(window).expect("laid out").loc.x - 200.0
    };
    assert_eq!(gap_at(&mut window, 16.0), 16.0, "a step 4 is the UI font");
    assert_eq!(
        gap_at(&mut window, 20.0),
        20.0,
        "zoomed in, the same tree follows"
    );
    assert_eq!(gap_at(&mut window, 12.0), 12.0, "and zoomed out");
}

/// **A bar that is not shown takes no room** — the bar hides itself, and its `auto` row in the
/// window frame collapses: the panes cell starts at the top of the window. Shown, it takes at least
/// its least height, even one taller than what it holds.
#[test]
fn a_bar_takes_its_least_height_and_no_room_when_hidden() {
    use heca_grid_ui::LayoutEngine;
    let theme = GuiTheme::default();
    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    crate::chrome::register_bar_defaults();
    let mut host = BarHost::new();
    host.mount_pending(&[]);
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = crate::providers::ChromeCtx::for_build(&chrome, &theme, &emit, &catalog);
    // Taller than a bar's content, so only the bar's own least height can make it this tall.
    let least = heca_grid_ui::style::Space::Px(90.0);
    let panes_top = |shown: bool| {
        let top_bar = BarShell {
            bar: BarId::Top,
            host: &host,
            ctx: &ctx,
            fill: theme.colors.background,
            least,
            shown,
        }
        .build();
        let mut window = crate::chrome::new_window_root();
        let frame = ChromeRoot::frame(
            ChromeFrame {
                top_bar,
                bottom_bar: no_bar(),
                sidebar_gap: heca_grid_ui::style::Space::Px(0.0),
            },
            no_sidebar(),
            no_sidebar(),
        );
        crate::chrome::seat_chrome(&mut window, frame);
        LayoutEngine::new()
            .theme(&theme)
            .compute(&mut window, heca_core::layout::Size::new(800.0, 600.0));
        crate::chrome::panes_box_in(&window)
            .expect("laid out")
            .loc
            .y
    };
    assert_eq!(
        panes_top(false),
        0.0,
        "a hidden bar leaves the top to the panes"
    );
    assert_eq!(panes_top(true), 90.0, "a shown bar takes its least height");
}

/// **A sidebar's frame is never cut, against the bars or the panes** — the frame is drawn inside
/// the sidebar panel (a CSS `border`, part of the box), so at a sidebar gap of 0 the whole frame
/// lies between the top and bottom bars, inside the window's edge, and ends where the panes cell
/// begins — where a pane's frame, inside the pane, begins too. Both borders show whole, side by
/// side.
#[test]
fn at_sidebar_gap_zero_the_sidebar_frame_lies_whole_beside_the_panes_cell() {
    use heca_grid_ui::{DrawCommand, LayoutEngine};
    let theme = GuiTheme::default();
    let width = 3.0;
    let look = crate::chrome::window::theme::SidebarLook {
        background: heca_grid_ui::Color::rgb(1, 2, 3),
        gap: heca_grid_ui::style::Space::Px(0.0),
        border_style: heca_config::appearance::BorderStyle::Bordered,
        border_width: width as f32,
        border_radius: 0.0,
        border_color: Some(heca_grid_ui::Color::rgb(9, 8, 7)),
    };
    let bar = || Surface::column().height(30.0);
    let mut window = crate::chrome::new_window_root();
    let frame = ChromeRoot::frame(
        ChromeFrame {
            top_bar: bar(),
            bottom_bar: bar(),
            sidebar_gap: heca_grid_ui::style::Space::Px(0.0),
        },
        build_sidebar_shell(
            RegionId::LeftSidebar,
            heca_grid_ui::Length::Px(200.0),
            false,
            &look,
            None,
        ),
        no_sidebar(),
    );
    crate::chrome::seat_chrome(&mut window, frame);
    LayoutEngine::new()
        .theme(&theme)
        .compute(&mut window, heca_core::layout::Size::new(1280.0, 800.0));
    let panes = crate::chrome::panes_box_in(&window).expect("laid out");
    let mut scene = heca_grid_ui::Scene::new();
    heca_grid_ui::paint_child(&window, &mut heca_grid_ui::PaintCx::new(&mut scene, &theme));
    let sidebar = scene
        .iter()
        .find_map(|cmd| match cmd {
            DrawCommand::Rect(r)
                if r.border
                    .is_some_and(|b| b.color == heca_grid_ui::Color::rgb(9, 8, 7)) =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("the sidebar draws its frame");
    // The frame is drawn inside the panel's box, so its outer edge is the box.
    let outer = (
        sidebar.loc.x,
        sidebar.loc.y,
        sidebar.loc.x + sidebar.size.w,
        sidebar.loc.y + sidebar.size.h,
    );
    assert_eq!(
        outer.0, 0.0,
        "the left frame touches the window's edge: {sidebar:?}"
    );
    assert_eq!(
        outer.1, 30.0,
        "the top frame touches the top bar: {sidebar:?}"
    );
    assert_eq!(
        outer.3, 770.0,
        "the bottom frame touches the bottom bar: {sidebar:?}"
    );
    assert_eq!(
        outer.2, panes.loc.x,
        "the right frame ends where the panes cell begins: {sidebar:?} {panes:?}"
    );
}

/// **A frame lays the window out twice and pays for it once** — its first pass (before the panes
/// are placed) and the paint's pass run on the same tree, so the second answers from what the
/// first kept and changes no node. When the first pass laid out only the chrome part, each pass
/// undid the other's kept layout and every frame paid for two full layouts.
#[test]
fn the_second_layout_of_a_frame_changes_nothing() {
    let theme = GuiTheme::default();
    let mut window = crate::chrome::new_window_root();
    let frame = ChromeRoot::frame(
        ChromeFrame {
            top_bar: no_bar(),
            bottom_bar: no_bar(),
            sidebar_gap: heca_grid_ui::style::Space::Px(12.0),
        },
        Flex::column().width(200.0),
        no_sidebar(),
    );
    crate::chrome::seat_chrome(&mut window, frame);
    let size = heca_core::layout::Size::new(1280.0, 800.0);
    let mut engine = heca_grid_ui::LayoutEngine::new().theme(&theme);
    for frame in 0..3 {
        heca_grid_ui::testing::scene(&mut window, size, &theme);
        engine.compute(&mut window, size);
        assert_eq!(
            engine.updated_nodes(),
            0,
            "frame {frame}: the paint's pass redid nodes the first pass had just laid out"
        );
    }
}

/// **The two sidebar toggles keep their letters when you toggle a sidebar**.
///
/// Both buttons flip their glyph with the sidebar's state — left shows `ArrowLineLeft` while
/// expanded and `ArrowLineRight` while collapsed, right is the mirror. With no `key` their
/// identity is the glyph's name, so collapsing the left sidebar made *both* buttons derive
/// `arrow_line_right`: one wore the bare name and the other `arrow_line_right[1]`, decided by
/// document order. The left button took the name the right one had, and their remembered
/// `prefix+/` letters swapped with it.
///
/// Toggling the left sidebar must not swap the two buttons' letters.
///
/// Keyed by the action they run, both identities are stable through every combination of
/// states — which is the whole point of a key: it comes from the data, not from the picture.
#[test]
fn the_sidebar_toggles_keep_their_identity_when_a_sidebar_is_toggled() {
    use heca_grid_ui::nav::identity_of;

    let theme = GuiTheme::default();
    // **Ask the collector where the targets are** rather than assuming a depth: the picker
    // identifies the node that declared the hint, and that is the node whose key has to be
    // stable. Assuming the button's own path is what made an earlier version of this test pass
    // while the app still swapped the letters.
    let ids = |left_open: bool, right_open: bool| {
        let chrome = SharedChromeState::new(
            heca_grid_ui::Length::Px(280.0),
            heca_grid_ui::Length::Px(260.0),
        );
        chrome.set_visible(RegionId::LeftSidebar, left_open);
        chrome.set_visible(RegionId::RightSidebar, right_open);
        let mut tree = built_bar(BarId::Top, &chrome, &theme);
        heca_grid_ui::LayoutEngine::new()
            .compute(&mut tree, heca_core::layout::Size::new(800.0, 32.0));
        let paths: Vec<Vec<usize>> = heca_grid_ui::collect_hints(&tree)
            .into_iter()
            .map(|(path, _bounds)| path)
            .collect();
        assert_eq!(paths.len(), 2, "one pick target per toggle");
        (identity_of(&tree, &paths[0]), identity_of(&tree, &paths[1]))
    };

    let (l_open, r_open) = ids(true, true);
    assert_eq!(l_open.as_deref(), Some("sidebar_left"));
    assert_eq!(r_open.as_deref(), Some("sidebar_right"));

    // The state that used to collide: left collapsed shows the same arrow the right one does.
    assert_eq!(
        ids(false, true),
        (l_open.clone(), r_open.clone()),
        "collapsing the left sidebar must not rename either button",
    );
    assert_eq!(ids(true, false), (l_open.clone(), r_open.clone()));
    assert_eq!(ids(false, false), (l_open, r_open));
}

/// **The bottom bar says what the status line says**, one part per segment, and follows it when it
/// changes — with nothing rebuilt.
#[test]
fn the_bottom_bar_shows_the_status_segments_and_follows_them() {
    use heca_grid_ui::DrawCommand;
    let theme = GuiTheme::default();
    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    chrome
        .bars
        .set_status(vec!["2 panes".into(), "foo".into(), "NORMAL".into()]);
    let mut bar = built_bar(BarId::Bottom, &chrome, &theme);
    let texts = |bar: &mut Flex| {
        crate::chrome::paint_chrome_root(bar, 800.0, 32.0, &theme)
            .iter()
            .filter_map(|cmd| match cmd {
                DrawCommand::Text(t) => Some(t.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let shown = texts(&mut bar);
    for part in ["2 panes", "foo", "NORMAL"] {
        assert!(shown.iter().any(|t| t == part), "{part} in {shown:?}");
    }
    chrome
        .bars
        .set_status(vec!["3 panes".into(), "bar".into(), "RESIZE".into()]);
    let shown = texts(&mut bar);
    assert!(
        shown.iter().any(|t| t == "RESIZE") && !shown.iter().any(|t| t == "NORMAL"),
        "the same tree, the new words: {shown:?}"
    );
}

/// **A bar holds everything in it, and the chips in it do not overlap.**
///
/// Laid out at several widths and UI fonts, every box a bar holds — its parts, its chips, the strip
/// of dots — is inside the bar, and no two chips on the same bar overlap each other. A bar is at
/// least its configured height and grows past it only when its content needs more (its window-grid
/// row is `minmax(32px, auto)`): at a 15 px UI font it is exactly the default 32. And the panes cell
/// begins where the bar ends, at every font, in the same layout.
#[test]
fn a_bar_holds_its_content_at_every_font_and_its_chips_do_not_overlap() {
    for ui_font in [15.0, 16.0, 20.0] {
        a_bar_fits_at(ui_font);
    }
}

fn a_bar_fits_at(ui_font: f32) {
    use heca_grid_ui::{Component, LayoutEngine};
    let theme = GuiTheme::default().with_font_size(ui_font);
    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    chrome
        .bars
        .set_status(vec!["12 panes".into(), "chat-dev".into(), "NORMAL".into()]);
    chrome
        .bars
        .set_workspace_name(Some("A workspace with a long name".into()));
    crate::chrome::register_bar_defaults();
    let mut host = BarHost::new();
    host.mount_pending(&[]);
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = crate::providers::ChromeCtx::for_build(&chrome, &theme, &emit, &catalog);
    // The bar's default height: what a user who set none gets.
    let least = heca_config::appearance::AppearanceConfig::default()
        .effective_top_bar_height()
        .resolve_in(theme.font_size(), &theme.colors);
    for bar in BarId::ALL {
        for width in [1280.0_f32, 800.0, 640.0] {
            let shell = BarShell {
                bar,
                host: &host,
                ctx: &ctx,
                fill: theme.colors.background,
                least: heca_config::appearance::AppearanceConfig::default()
                    .effective_top_bar_height(),
                shown: true,
            }
            .build();
            // The bar in the window's own frame, as the window builds it.
            let (top_bar, bottom_bar) = match bar {
                BarId::Top => (shell, no_bar()),
                BarId::Bottom => (no_bar(), shell),
            };
            let mut root = ChromeRoot::frame(
                ChromeFrame {
                    top_bar,
                    bottom_bar,
                    sidebar_gap: heca_grid_ui::style::Space::Px(8.0),
                },
                no_sidebar(),
                no_sidebar(),
            );
            LayoutEngine::new().theme(&theme).compute(
                &mut root,
                heca_core::layout::Size::new(f64::from(width), 400.0),
            );
            let panes = heca_grid_ui::component::area(&root, crate::chrome::PANES_AREA)
                .expect("the window has a panes cell")
                .base()
                .bounds;
            // Every node's box, in the bar's own coordinates.
            fn boxes(
                c: &dyn Component,
                out: &mut Vec<(Option<String>, heca_core::layout::Rectangle)>,
            ) {
                out.push((c.base().key.clone(), c.base().bounds));
                for k in &c.base().children {
                    boxes(k.as_ref(), out);
                }
            }
            // What the bar holds, the bar included — not the rest of the window.
            let mut all = Vec::new();
            boxes(
                heca_grid_ui::component::area(&root, bar.as_str()).expect("the bar is named"),
                &mut all,
            );
            let bar_box = heca_grid_ui::component::area(&root, bar.as_str())
                .expect("the bar is named after itself")
                .base()
                .bounds;
            assert!(
                bar_box.size.h >= f64::from(least),
                "{bar} at ui {ui_font}: never shorter than its configured height"
            );
            {
                let bar_box = heca_grid_ui::component::area(&root, bar.as_str())
                    .expect("the bar is named after itself")
                    .base()
                    .bounds;
                let meets = match bar {
                    BarId::Top => panes.loc.y - (bar_box.loc.y + bar_box.size.h),
                    BarId::Bottom => bar_box.loc.y - (panes.loc.y + panes.size.h),
                };
                assert!(
                    meets.abs() < 0.5,
                    "{bar} at ui {ui_font}: the panes begin where the bar ends ({meets} apart)"
                );
                assert!(
                    (panes.size.h + bar_box.size.h - 400.0).abs() < 0.5,
                    "{bar} at ui {ui_font}: bar and panes share the window's height"
                );
            }
            if ui_font == 15.0 {
                // Its air, its chips' frames and the chips themselves fit the default height.
                assert_eq!(
                    bar_box.size.h,
                    f64::from(least),
                    "{bar}: exactly 32 at ui 15"
                );
            } else {
                assert!(
                    bar_box.size.h > f64::from(least),
                    "{bar} at ui {ui_font}: a larger font grows the bar past 32, got {}",
                    bar_box.size.h
                );
            }
            for (key, rect) in &all {
                assert!(
                    rect.loc.x >= bar_box.loc.x - 0.5
                        && rect.loc.x + rect.size.w <= bar_box.loc.x + bar_box.size.w + 0.5
                        && rect.loc.y >= bar_box.loc.y - 0.5
                        && rect.loc.y + rect.size.h <= bar_box.loc.y + bar_box.size.h + 0.5,
                    "{bar} at {width}, ui {ui_font}: {key:?} at {rect:?} is outside the bar {bar_box:?}"
                );
            }
            // The chips (the keyed items) sit side by side.
            let mut chips: Vec<_> = all.iter().filter(|(key, _)| key.is_some()).collect();
            chips.sort_by(|a, b| a.1.loc.x.total_cmp(&b.1.loc.x));
            for pair in chips.windows(2) {
                let (left, right) = (&pair[0], &pair[1]);
                assert!(
                    left.1.loc.x + left.1.size.w <= right.1.loc.x + 0.5,
                    "{bar} at {width}: {:?} {:?} overlaps {:?} {:?}",
                    left.0,
                    left.1,
                    right.0,
                    right.1
                );
            }
        }
    }
}

/// **The bar has its own air, and an item sets none** — the theme's `widgets.bar` above, below and
/// at the sides of a chip, measured on what is painted, at the font the bar is laid out with.
#[test]
fn a_chip_sits_the_bars_own_air_from_its_edges() {
    use heca_grid_ui::DrawCommand;
    use heca_grid_ui::style::{Space, SpaceExt as _};
    let theme = GuiTheme::default();
    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    let mut bar = built_bar(BarId::Bottom, &chrome, &theme);
    // The bar's height; a chip's frame is inside the chip.
    let height = f64::from(
        heca_config::appearance::AppearanceConfig::default()
            .effective_bottom_bar_height()
            .resolve_in(theme.font_size(), &heca_config::theme::Theme::default()),
    );
    let scene = crate::chrome::paint_chrome_root(&mut bar, 800.0, height as f32, &theme);
    // The leftmost bordered box is the status chip.
    let chip = scene
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCommand::Rect(r) if r.border.is_some() => Some(r.rect),
            _ => None,
        })
        .min_by(|a, b| a.loc.x.total_cmp(&b.loc.x))
        .expect("the status chip");
    let air = |name| f64::from(Space::theme(name).resolve(theme.font_size()));
    let (vertical, sides) = (
        air(heca_grid_ui::measure!(widgets.bar.padding_y)),
        air(heca_grid_ui::measure!(widgets.bar.padding_x)),
    );
    // A chip is centred in the bar: at least the bar's air above and below, and its own at the
    // sides.
    let (above, below) = (chip.loc.y, height - (chip.loc.y + chip.size.h));
    assert!(
        above >= vertical - 1.0 && below >= vertical - 1.0,
        "above {above}, below {below}, against the bar's {vertical}"
    );
    assert!(
        (above - below).abs() <= 1.0,
        "centred: {above} above, {below} below"
    );
    assert!(
        (chip.loc.x - sides).abs() <= 1.0,
        "at the left: {} against the bar's {sides}",
        chip.loc.x
    );
}

/// **The frame round the columns on screen stays where it is; the dots move through it.**
///
/// Whatever stretch is in view and however many columns there are, the frame is in the middle of the
/// bar — the same place with the window at the start of the strip as at the end of it.
#[test]
fn the_frame_round_the_columns_in_view_does_not_move_when_the_dots_do() {
    use heca_grid_ui::{DotStripState, DrawCommand};
    let theme = GuiTheme::default();
    let centre_of_frame = |columns: usize, window: (f32, f32)| {
        let chrome = SharedChromeState::new(
            heca_grid_ui::Length::Px(280.0),
            heca_grid_ui::Length::Px(260.0),
        );
        chrome.bars.set_dots(DotStripState {
            lit: vec![false; columns],
            window,
        });
        let mut bar = built_bar(BarId::Bottom, &chrome, &theme);
        let scene = crate::chrome::paint_chrome_root(&mut bar, 800.0, 32.0, &theme);
        // The bordered boxes are the chips at either end and the frame; the frame is the one the
        // middle of the bar goes through.
        scene
            .iter()
            .filter_map(|cmd| match cmd {
                DrawCommand::Rect(r) if r.border.is_some() => {
                    Some(r.rect.loc.x + r.rect.size.w / 2.0)
                }
                _ => None,
            })
            .min_by(|a, b| (a - 400.0).abs().total_cmp(&(b - 400.0).abs()))
            .expect("a frame")
    };
    let still = centre_of_frame(6, (0.0, 2.0));
    // The layout rounds to whole pixels, so one is the most a frame may differ by.
    assert!((still - 400.0).abs() <= 1.0, "centred: {still}");
    for (columns, window) in [
        (6, (3.5, 5.5)),
        (6, (1.2, 3.9)),
        (4, (0.0, 4.0)),
        (9, (6.0, 8.5)),
    ] {
        let moved = centre_of_frame(columns, window);
        assert!(
            (moved - still).abs() <= 1.0,
            "{columns} columns, window {window:?}: the frame is at {moved}, not {still}"
        );
    }
}

/// **The bar's words and the sidebar toggles take their colours from the theme they are painted
/// with**, by meaning: the pane's name in the text colour, the mode in the accent, a toggle's arrow
/// in the quiet `muted` tone. Nothing is copied in when the chrome is built.
#[test]
fn the_status_text_and_the_toggles_take_the_painting_themes_colours() {
    use heca_grid_ui::DrawCommand;
    let mut theme = GuiTheme::default();
    theme.colors.foreground = heca_grid_ui::Color::rgb(0x12, 0x34, 0x56);
    theme.colors.muted = heca_grid_ui::Color::rgb(0x65, 0x43, 0x21);
    theme.colors.accent = heca_grid_ui::Color::rgb(0xab, 0xcd, 0xef);
    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    chrome
        .bars
        .set_status(vec!["2 panes".into(), "foo".into(), "NORMAL".into()]);
    let mut bottom = built_bar(BarId::Bottom, &chrome, &theme);
    let scene = crate::chrome::paint_chrome_root(&mut bottom, 800.0, 32.0, &theme);
    let colour_of = |word: &str| {
        scene.iter().find_map(|cmd| match cmd {
            DrawCommand::Text(t) if t.text == word => Some(t.color),
            _ => None,
        })
    };
    assert_eq!(
        colour_of("foo"),
        Some(theme.colors.foreground),
        "the focused pane's name, in the text colour"
    );
    assert_eq!(
        colour_of("NORMAL"),
        Some(theme.colors.accent),
        "the mode, in the accent"
    );

    let mut top = built_bar(BarId::Top, &chrome, &theme);
    let scene = crate::chrome::paint_chrome_root(&mut top, 800.0, 32.0, &theme);
    assert!(
        scene
            .iter()
            .any(|cmd| matches!(cmd, DrawCommand::Text(t) if t.color == theme.colors.muted)),
        "the toggle's arrow is drawn in the theme's muted tone"
    );
}

/// A one-workspace / one-column / one-pane tree — the smallest projection that still
/// has every level.
pub(super) fn one_pane_tree(pane_id: u64) -> crate::providers::workspaces::WorkspaceTree {
    use crate::providers::workspaces::{ColumnEntry, PaneEntry, WorkspaceEntry, WorkspaceTree};

    let mut tree = WorkspaceTree::new();
    tree.workspaces.push(WorkspaceEntry {
        ws_idx: 0,
        ws_id: heca_core::layout::WorkspaceId(0),
        name: "ws1".into(),
        custom_name: None,
        collapsed: false,
        columns: vec![ColumnEntry {
            col_idx: 0,
            col_id: heca_core::layout::ColumnId(0),
            collapsed: false,
            panes: vec![PaneEntry {
                pane_id: heca_core::layout::PaneId(pane_id),
                name: "pane1".into(),
                custom_name: None,
            }],
        }],
        floating_panes: Vec::new(),
    });
    tree
}

/// Build a region's body the way the app does since the provider cutover: through the
/// `ChromeHost`, by asking the mounted provider for its contribution and calling its
/// `build` seam. These tests deliberately do **not** reach into the container's own
/// builder — that would test a path the app no longer takes.
pub(super) fn region_body(
    tree: &crate::providers::workspaces::WorkspaceTree,
    theme: &GuiTheme,
    chrome: &SharedChromeState,
    signals: &mut super::ChromeSignals,
    drag: &mut super::DragItemRegistry,
) -> Option<super::WidgetModel> {
    let mut host = super::ChromeHost::new(chrome.events());
    host.register(
        super::RegionId::LeftSidebar,
        Box::new(crate::providers::WorkspacesContainerProvider::new(
            "workspaces",
        )),
    );
    let emit: super::ChromeIntentEmitter = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    // The component reads its model from its own state, so the fixture puts it there rather
    // than handing it to the context.
    *chrome.workspaces.tree_mut() = tree.clone();
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = crate::providers::ChromeCtx::for_build(chrome, theme, &emit, &catalog);
    super::build_region_content(&host, super::RegionId::LeftSidebar, &ctx, signals, drag)
}
