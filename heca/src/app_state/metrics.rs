//! Sizes the window works out for itself: bar heights, sidebar widths, font sizes, opacity.

use super::*;

impl AppState {
    /// **The window's size in logical pixels** — what the window frame is laid out at, and the one
    /// place the window's physical size is turned into it (`inner_size()` ÷ `scale_factor`).
    pub(crate) fn window_size(&self) -> heca_core::layout::types::Size {
        let phys = self.window.inner_size();
        let scale = self.scale_factor;
        heca_core::layout::types::Size::new(
            f64::from(phys.width) / scale,
            f64::from(phys.height) / scale,
        )
    }

    /// **Where the panes are laid out** — the panes cell of the window as last laid out.
    ///
    /// Before the first frame there is no layout yet, and the answer is the whole window: a stand-in
    /// that the first frame replaces before it draws anything, by laying the window's frame out
    /// before the workspace is placed.
    pub(crate) fn pane_area(&self) -> heca_core::layout::types::Rectangle {
        crate::chrome::panes_box_in(self.window_root.tree()).unwrap_or_else(|| {
            heca_core::layout::types::Rectangle::new(
                heca_core::layout::types::Point::default(),
                self.window_size(),
            )
        })
    }

    /// **The least height `bar` takes** — the user's setting, as the measure the bar's own
    /// `min_height` is given; past it the bar is as tall as its content.
    pub fn bar_least_height(&self, bar: crate::chrome::BarId) -> heca_grid_ui::style::Space {
        match bar {
            crate::chrome::BarId::Top => self.appearance.effective_top_bar_height(),
            crate::chrome::BarId::Bottom => self.appearance.effective_bottom_bar_height(),
        }
    }

    /// **Whether `bar` is shown** — a bar that is not is hidden in the window frame, and its row
    /// takes no room.
    pub fn bar_shown(&self, bar: crate::chrome::BarId) -> bool {
        use crate::chrome::{BarId, RegionId};
        let region = match bar {
            BarId::Top => RegionId::TopBar,
            BarId::Bottom => RegionId::BottomBar,
        };
        self.chrome_state.is_visible(region)
    }
}

impl AppState {
    /// The effective **terminal** global font size: the configured terminal size
    /// plus the app zoom offset, clamped. This is the base every pane starts from
    /// before its own per-pane offset is applied.
    pub fn app_font_size(&self) -> f32 {
        (self.font_config.size.terminal + self.app_font_zoom).clamp(
            crate::app::terminal_metrics::TERMINAL_FONT_SIZE_MIN,
            crate::app::terminal_metrics::TERMINAL_FONT_SIZE_MAX,
        )
    }

    /// The effective **chrome/UI** font size: the configured UI size plus the same
    /// app zoom offset, clamped. Scales the sidebar, tabs, and status bar together
    /// with the terminals so the app zoom is truly app-wide.
    pub fn app_ui_font_size(&self) -> f32 {
        (self.font_config.size.ui + self.app_font_zoom).clamp(
            crate::app::terminal_metrics::APP_UI_FONT_SIZE_MIN,
            crate::app::terminal_metrics::APP_UI_FONT_SIZE_MAX,
        )
    }

    /// **The terminal's padding as configured** — `[appearance.terminal] padding*`, or the theme's
    /// `widgets.terminal.padding` where it says nothing, at the UI font.
    pub(crate) fn terminal_padding(&self) -> heca_config::theme::Padding {
        self.appearance
            .terminal
            .effective_terminal_padding(&self.theme, self.app_ui_font_size())
    }

    /// What every terminal's own zoom is added to: the configured terminal size plus the app zoom.
    pub(crate) fn terminal_zoom_base(&self) -> f32 {
        self.font_config.size.terminal + self.app_font_zoom
    }

    /// **The font size `terminal` is drawn at** — the global size plus its own zoom, whoever owns
    /// it. Both the grid its process is fitted to and the glyphs drawn derive from this one value,
    /// so they never disagree.
    pub(crate) fn terminal_font_size(
        &self,
        terminal: crate::chrome::panes::terminal::TerminalId,
    ) -> f32 {
        self.terminal_zoom.size(terminal, self.terminal_zoom_base())
    }

    /// The cell size `terminal`'s grid is fitted from: its own when it is zoomed, else the
    /// global `terminal_cell_size`.
    pub(crate) fn terminal_base_cell_size(
        &self,
        terminal: crate::chrome::panes::terminal::TerminalId,
    ) -> (f32, f32) {
        self.terminal_zoom
            .cell(terminal)
            .unwrap_or(self.terminal_cell_size)
    }

    /// Terminal pane surface opacity, derived from the shared appearance contract.
    ///
    /// Returns `1.0` (opaque) when `terminal_transparency = 0`, and the
    /// terminal-specific `terminal_opacity()` otherwise. This is the alpha used
    /// for the translucent pane surface fill drawn over the frosted backdrop.
    ///
    /// In the z=0 model, the tiled frost is the background layer showing through
    /// the translucent terminal surface, so this is simply the surface alpha
    /// used when compositing the terminal over z=0. See `render_frame`.
    pub fn terminal_surface_opacity(&self) -> f32 {
        if self.appearance.terminal.transparency > 0 {
            self.appearance.terminal_opacity()
        } else {
            1.0
        }
    }

    /// Floating terminal-pane surface opacity, mirroring
    /// [`terminal_surface_opacity`](Self::terminal_surface_opacity) but driven by
    /// `terminal_floating_transparency`. Default `0` -> `1.0` (opaque, readable)
    /// so floating panes stay solid while tiled panes are frosted.
    pub fn terminal_floating_surface_opacity(&self) -> f32 {
        if self.appearance.terminal.floating_transparency > 0 {
            self.appearance.terminal_floating_opacity()
        } else {
            1.0
        }
    }
}
