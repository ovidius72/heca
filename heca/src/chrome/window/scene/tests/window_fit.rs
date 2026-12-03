//! **The whole window holds to the window** — the real bars, the real sidebar with more rows than
//! fit, the panes cell: laid out as the app lays the window out, nothing runs past the bottom bar,
//! and the bottom bar is inside the window.

use super::*;

/// More panes than any window here is tall enough to show as sidebar rows.
const MANY_PANES: u64 = 60;

/// A workspace tree with `panes` panes in one column.
fn tall_tree(panes: u64) -> crate::providers::workspaces::WorkspaceTree {
    let mut tree = one_pane_tree(1);
    tree.workspaces[0].columns[0].panes = (1..=panes)
        .map(|id| crate::providers::workspaces::PaneEntry {
            pane_id: heca_core::layout::PaneId(id),
            name: format!("pane{id}"),
            custom_name: None,
        })
        .collect();
    tree
}

/// The window as the app seats it, with the real bars and the real left sidebar holding `tree`.
fn window_with(tree: &crate::providers::workspaces::WorkspaceTree, theme: &GuiTheme) -> Flex {
    let mut window = crate::chrome::new_window_root();
    crate::chrome::seat_chrome(&mut window, frame_with(tree, theme));
    window
}

/// The chrome frame the app builds: the real bars and the real left sidebar holding `tree`.
fn frame_with(tree: &crate::providers::workspaces::WorkspaceTree, theme: &GuiTheme) -> Grid {
    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    let body = region_body(
        tree,
        theme,
        &chrome,
        &mut super::ChromeSignals::default(),
        &mut super::DragItemRegistry::default(),
    );
    let look = crate::chrome::window::theme::SidebarLook {
        background: theme.colors.background,
        gap: heca_grid_ui::style::Space::Px(8.0),
        border_style: heca_config::appearance::BorderStyle::Bordered,
        border_width: 1.0,
        border_radius: 12.0,
        border_color: None,
    };
    let sidebar = build_sidebar_shell(
        RegionId::LeftSidebar,
        heca_grid_ui::Length::Px(280.0),
        false,
        &look,
        body,
    )
    .area("left");
    crate::chrome::register_bar_defaults();
    let mut host = BarHost::new();
    host.mount_pending(&[]);
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = crate::providers::ChromeCtx::for_build(&chrome, theme, &emit, &catalog);
    let bar = |bar| {
        BarShell {
            bar,
            host: &host,
            ctx: &ctx,
            fill: theme.colors.background,
            least: heca_config::appearance::AppearanceConfig::default().effective_top_bar_height(),
            shown: true,
        }
        .build()
    };
    chrome_root(
        ChromeFrame {
            top_bar: bar(BarId::Top),
            bottom_bar: bar(BarId::Bottom),
            sidebar_gap: heca_grid_ui::style::Space::Px(8.0),
        },
        sidebar,
        no_sidebar(),
    )
}

/// Where a named part of the laid-out window is.
fn part(window: &Flex, name: &str) -> heca_core::layout::Rectangle {
    heca_grid_ui::component::area(window, name)
        .map(|c| c.base().bounds)
        .unwrap_or_else(|| panic!("the window has a {name} part"))
}

/// **A sidebar taller than the window is held to it**, at every window size: the sidebar and the
/// panes end where the bottom bar begins, and the bottom bar is whole inside the window.
#[test]
fn a_sidebar_with_more_rows_than_fit_keeps_the_window_to_the_window() {
    let theme = GuiTheme::default();
    let tree = tall_tree(MANY_PANES);
    for (w, h) in [(1280.0, 800.0), (800.0, 600.0)] {
        let mut window = window_with(&tree, &theme);
        let size = heca_core::layout::Size::new(w, h);
        crate::chrome::lay_out_window(&mut window, size, &theme);
        let (left, bottom) = (part(&window, "left"), part(&window, BarId::Bottom.as_str()));
        let panes = crate::chrome::panes_box_in(&window).expect("the panes cell");
        let bar_top = bottom.loc.y;
        assert!(bottom.size.h > 0.0, "{w}×{h}: the bottom bar has a height");
        assert!(
            bar_top + bottom.size.h <= h,
            "{w}×{h}: the bottom bar is inside the window: {bottom:?}"
        );
        assert!(
            left.loc.y + left.size.h <= bar_top,
            "{w}×{h}: the sidebar ends at the bottom bar: {left:?} {bottom:?}"
        );
        assert!(
            panes.loc.y + panes.size.h <= bar_top,
            "{w}×{h}: the panes end at the bottom bar: {panes:?} {bottom:?}"
        );
    }
}
