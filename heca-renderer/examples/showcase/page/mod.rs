//! Assemble the catalog and its shared controls. Each demo lives beside this module.
use super::*;
use heca_grid_ui::style::Size as SizeStep;
mod animated_surface;
mod avatar_demo;
mod catalog;
mod metric_card;
mod pane_cards;
mod pane_menu;
mod rail;
use metric_card::MetricCard;
pub(super) use rail::DemoRail;
mod border_controls_demo;
mod button_demo;
mod button_overflow_demo;
mod caption_demo;
mod checkbox_demo;
mod choices_demo;
mod chrome_demo;
mod composed_buttons_demo;
mod connections_and_text;
mod delete_dialog;
mod demo_caption;
mod described_demo;
mod dialog_demo;
mod effect_controls_demo;
mod font_controls_demo;
mod glyph_gallery;
mod grid_areas_demo;
mod grid_demo;
mod icon_buttons_demo;
mod icon_glow_demo;
mod images;
mod items_demo;
mod label_demo;
mod launcher;
mod pane_frames_demo;
mod pane_headers_demo;
mod panel_demo;
mod picker;
use picker::Picker;
mod row_attention;
mod scroll_axes_demo;
mod scroll_region_demo;
mod scrollbars_demo;
mod select_demo;
mod separator_demo;
mod size_controls_demo;
mod status_dot_badge_demo;
mod tabs_demo;
mod tag_demo;
mod toast_demo;
mod toggle_demo;
mod tooltip_options_demo;
mod tooltips_demo;

use demo_caption::DemoCaption;
use launcher::Launcher;

fn report_click(name: &'static str) -> impl Fn(&mut heca_grid_ui::event::EventCx<'_>) {
    move |_| println!("[showcase] {name} clicked")
}

pub(super) fn build_ui(theme: &Theme, ctl: ThemeCtl) -> BuiltUi {
    // Host-owned sidebar display mode (G5): the keymap toggles it (`[`), the
    // region sizes to it, and its rail-aware Docks fold to icons when collapsed.
    let sidebar_mode = signal(RegionMode::Expanded);
    // Workspaces rail (enumerate flavor): one icon cell per pane, with a generic
    // KeyHint keycap that lights up on a move/swap/select pick (`p` in the demo).
    let rail = DemoRail::new();
    // Host-owned "needs attention" flash for a pane (`n` fires it): the row
    // flashes in the theme's warning tone and the host plays its own beep — grid-ui stays
    // audio-free.
    let attention = heca_grid_ui::FlashHandle::new();
    // Command palette (Ctrl+K): a fuzzy launcher. Type to filter (smart-case),
    // ↑/↓ or Ctrl+J/K to move, Enter to run, Esc to close. Commands just print.
    // The command palette's open state is the page's: Ctrl+K sets it, Escape and a run clear it.
    let palette_open = signal(false);

    // The app's: a right-click writes where and opens it; the menu writes `false` as it closes.
    let (menu_open, menu_anchor) = (signal(false), signal(Point::new(0.0, 0.0)));
    let menu = pane_menu::pane_menu().open(menu_open).anchor(menu_anchor);
    // ToastStack (G-overlay): the app owns the render list (`toasts`) and the
    // lifecycle; the stack just corner-anchors + animates them and reports
    // intents. `t` pushes one (see the keymap); clicking × removes it here.
    // Start empty — press `t` to push toasts (keeps them out of the dropdown's
    // corner by default; the overlapping-overlays text-bleed is a separate
    // renderer limitation to fix later).
    let toasts = signal(Vec::<ToastSpec>::new());
    let toast_stack = ToastStack::new(toasts)
        .position(ToastPosition::TopRight)
        .on_dismiss(move |id| toasts.update(|v| v.retain(|s| s.id != id)))
        .on_action(|id, key| println!("[showcase] toast {id} action {key}"));

    // The text demo uses the window width. Oversized catalog recipes have their own
    // horizontal viewport, so they cannot enlarge a wrapping editor or message list.
    // The page IS the window: the whole of it, whatever size it is laid out at.
    // The SIZE dial: one size variant for the whole page, which every widget that does not choose
    // its own inherits — the variant cascades as a CSS font size does.
    let size = ctl.size;
    // Where the reader is on the page, across and down — kept by the host so a rebuilt page can
    // be put back there.
    let scroll = (signal(0.0), signal(0.0));
    let shared_theme = Rc::new(theme.clone());
    let ui = ScrollRegion::new()
        .scroll_offset_x(scroll.0)
        .scroll_offset(scroll.1)
        .width(Length::FULL)
        .height(Length::FULL)
        .size(move || Some(size.get()))
        .child(row_attention::RowAttention::new(attention))
        .child(
            images::Images::new(shared_theme.clone())
                .padding("4")
                .area("images"),
        )
        .child(
            connections_and_text::ConnectionsAndText::new(theme.colors.input.max_lines)
                .padding("4")
                .area("text-demo"),
        )
        .child(
            Flex::column().width(Length::FULL).area("catalog").child(
                ScrollRegion::new()
                    .horizontal()
                    .align("start")
                    .width(Length::FULL)
                    .child(catalog::Catalog::new(
                        shared_theme,
                        ctl,
                        sidebar_mode,
                        rail.clone(),
                        attention,
                    )),
            ),
        )
        // The layers over the page, written in it: each is placed on the window wherever it is
        // declared and takes no room here. The right-click menu opens at the cursor, the toasts
        // stack in a corner (the page owns the list), and the command palette opens on Ctrl+K.
        .child(menu)
        .child(toast_stack)
        .child(Launcher::new(palette_open));
    BuiltUi {
        ui: Page {
            root: WindowTree::new(ui, theme.clone()),
            restore: None,
        },
        scroll,
        sidebar_mode,
        rail,
        attention,
        palette_open,
        menu_open,
        menu_anchor,
        toasts,
    }
}

/// Preserve the reader's scroll on a theme rebuild, once the new limits are measured.
pub(super) struct Page {
    pub(super) root: WindowTree<ScrollRegion>,
    pub(super) restore: Option<(f32, f32)>,
}

impl heca_grid_ui::runtime::WindowHost for Page {
    type Tree = ScrollRegion;
    fn ui_root(&mut self) -> &mut WindowTree<ScrollRegion> {
        &mut self.root
    }
    fn projection(&self) -> Option<fn(&mut Self)> {
        self.restore
            .map(|_| Self::restore_position as fn(&mut Self))
    }
}

impl Page {
    fn restore_position(&mut self) {
        if let Some((x, y)) = self.restore.take() {
            self.root.tree_mut().scroll_to_x(x);
            self.root.tree_mut().scroll_to(y);
        }
    }
}
