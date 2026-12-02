//! **Resolving the app's theme into the one the widgets read**.
//!
//! `heca-config`'s `Theme` is what a user writes; `heca_grid_ui::Theme` is what a widget paints
//! from. This is the one place the first becomes the second, so a colour a widget shows always came
//! through here — and the `[appearance]` transparency, the font sizes and the per-region surface
//! tints are applied once rather than at each call site.
//!
//! Split out of a 5236-line `chrome/mod.rs` that held every kind of logic at once.

use crate::chrome::*;

/// Projects the loaded app theme into the grid-ui widget theme contract.
///
/// With the compose model, `heca_grid_ui::Theme` embeds `heca_theme::Theme`
/// directly (the `colors` field), and `heca_config::theme::Theme` *is*
/// `heca_theme::Theme` (re-exported), so no field-by-field conversion is
/// needed — we clone the theme straight into `colors` and layer the
/// system-local font tokens on top. Font family/size come from `font_config`
/// (decoupled from the color theme).
/// **The user's widget settings that are not colours**, handed to the widget library — once at
/// start and again on every reload, from the one place both call. Today: how long a tooltip waits
/// (`[appearance] tooltip_delay_ms`), so no widget and no caller passes a delay.
pub(crate) fn apply_widget_settings(appearance: &heca_config::appearance::AppearanceConfig) {
    heca_grid_ui::widgets::tooltip::set_default_delay(appearance.tooltip_delay_ms as f32 / 1000.0);
}

pub(crate) fn app_theme_to_gui_theme(
    theme: &heca_config::theme::Theme,
    font_config: &heca_config::font::FontConfig,
) -> GuiTheme {
    GuiTheme {
        colors: theme.clone(),
        font_family: font_config.family.ui_normal().to_string(),
        font_size: font_config.size.ui,
        // Overwritten at the chokepoint below from `[appearance] hint_color`; this is what a theme
        // built outside it (tests, the showcase) gets.
        hint_color: theme.accent,
    }
}

pub(crate) fn chrome_surface_color(theme: &heca_config::theme::Theme) -> Color {
    theme.surface
}

pub(crate) fn top_bottom_pane_background_color(theme: &heca_config::theme::Theme) -> Color {
    theme.effective_top_bottom_pane_background()
}

pub(crate) fn chrome_bar_color_for(
    theme: &heca_config::theme::Theme,
    appearance: &heca_config::appearance::AppearanceConfig,
) -> Color {
    top_bottom_pane_background_color(theme).with_alpha_f32(appearance.chrome_opacity())
}

pub(crate) fn sidebar_shell_background_color_for(
    sidebar_bg: Color,
    appearance: &heca_config::appearance::AppearanceConfig,
) -> Color {
    sidebar_bg.with_alpha_f32(appearance.opacity())
}

pub(crate) fn chrome_shell_surface_color_for(
    theme: &heca_config::theme::Theme,
    appearance: &heca_config::appearance::AppearanceConfig,
) -> Color {
    chrome_surface_color(theme).with_alpha_f32(appearance.opacity())
}

pub(crate) fn chrome_bar_color(state: &crate::app_state::AppState) -> Color {
    chrome_bar_color_for(&state.theme, &state.appearance)
}

/// **How a sidebar looks**, read from `[appearance.sidebar]` (falling back to the global
/// `[appearance]` border and then the theme) in this one place. The shell is built from it whole,
/// so a setting added here reaches the frame with nothing else to wire.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SidebarLook {
    pub(crate) background: Color,
    pub(crate) gap: f32,
    pub(crate) border_style: heca_config::appearance::BorderStyle,
    pub(crate) border_width: f32,
    pub(crate) border_radius: f32,
    /// The sidebar's own `border_color`. Unset, the frame keeps its default: the global border
    /// color for a border, the accent for brackets.
    pub(crate) border_color: Option<Color>,
}

impl SidebarLook {
    pub(crate) fn left(state: &crate::app_state::AppState) -> Self {
        let background = left_sidebar_shell_background_color(state);
        Self::from_config(
            &state.appearance,
            &state.theme,
            background,
            state.app_ui_font_size(),
        )
    }

    pub(crate) fn right(state: &crate::app_state::AppState) -> Self {
        let background = right_sidebar_shell_background_color(state);
        Self::from_config(
            &state.appearance,
            &state.theme,
            background,
            state.app_ui_font_size(),
        )
    }

    pub(crate) fn from_config(
        appearance: &heca_config::appearance::AppearanceConfig,
        theme: &heca_config::theme::Theme,
        background: Color,
        font_px: f32,
    ) -> Self {
        Self {
            background,
            gap: appearance.effective_sidebar_gap(theme),
            border_style: appearance.effective_sidebar_border_style(),
            border_width: appearance.effective_sidebar_border_width(theme, font_px),
            border_radius: appearance.effective_sidebar_border_radius(theme, font_px),
            border_color: appearance.sidebar.border_color,
        }
    }
}

fn left_sidebar_shell_background_color(state: &crate::app_state::AppState) -> Color {
    let base = state.theme.effective_left_sidebar_background();
    let resolved = state.appearance.effective_sidebar_background_color(base);
    sidebar_shell_background_color_for(resolved, &state.appearance)
}

fn right_sidebar_shell_background_color(state: &crate::app_state::AppState) -> Color {
    let base = state.theme.effective_right_sidebar_background();
    let resolved = state.appearance.effective_sidebar_background_color(base);
    sidebar_shell_background_color_for(resolved, &state.appearance)
}

pub(crate) fn chrome_shell_surface_color(state: &crate::app_state::AppState) -> Color {
    chrome_shell_surface_color_for(&state.theme, &state.appearance)
}

/// Returns the shared chrome bar background, sidebar inner-surface background,
/// and foreground text color for the current app state.
///
/// Sidebar shell backgrounds are driven separately so left/right sidebars can
/// use distinct theme tokens without changing the inner chrome surface color.
pub(crate) fn chrome_colors(state: &crate::app_state::AppState) -> (Color, Color) {
    let bar_bg = chrome_bar_color(state);
    let sidebar_bg = chrome_shell_surface_color(state);
    (bar_bg, sidebar_bg)
}

/// Bridge the loaded app theme into a GuiTheme for chrome widgets.
pub(crate) fn chrome_gui_theme(state: &crate::app_state::AppState) -> GuiTheme {
    let (_, sidebar_bg) = chrome_colors(state);
    let mut theme = app_theme_to_gui_theme(&state.theme, &state.font_config);
    // App-wide font zoom scales the chrome/UI font alongside the terminals, so the
    // sidebar/tabs/status bar grow/shrink together with the panes. Read at paint
    // time so it live-updates; a zoom change also bumps `chrome_signature` to force
    // a tree rebuild at the new size.
    theme.font_size = state.app_ui_font_size();
    theme.colors.background = state.theme.background;
    theme.colors.surface = sidebar_bg;
    // `[appearance]` effect-token overrides take precedence over the theme.
    // `glow_size` owns glow (presence + radius + strength); `intensity` owns
    // scanline/CRT overlay opacity only. Unset → the theme value already set
    // above by `app_theme_to_gui_theme` wins.
    // **The picker's own size and colour — one of each, app-wide.** Set here, at the single theme
    // chokepoint, and carried unchanged into a pane's derived theme (which replaces only its accent,
    // border and background), so a letter looks the same on the active pane, an inactive one, a
    // header button and a sidebar row.
    let font = theme.font_size;
    theme.colors.hint_font_size = state
        .appearance
        .effective_hint_font_size(&state.theme, font)
        .into();
    theme.hint_color = state.appearance.effective_hint_color(&state.theme);
    theme.colors.glow_size = state.appearance.effective_glow_size(&state.theme);
    theme.colors.intensity = state.appearance.effective_intensity(&state.theme);
    // Focus-outline visibility (config `show_focus_border`, theme fallback) — the
    // app-wide focus-ring kill switch; rings additionally show only on keyboard
    // focus (focus-visible), never on click.
    theme.colors.show_focus_border = state.appearance.effective_show_focus_border(&state.theme);
    // Overlay-panel frame style (config `overlay_border_style`, theme fallback) —
    // bracket reticle / plain edge / none for dialogs, dropdowns, context menus and
    // the command palette. Read at paint time, so it live-reloads like the rest.
    theme.colors.overlay_frame = state
        .appearance
        .effective_overlay_border_style(&state.theme);
    // Global decorative border width (config `border_width`, theme fallback) — the
    // app-wide BORDER control. Read at paint time, so it live-reloads. Drives the
    // chrome + sidebar frame width.
    theme.colors.border_width = state
        .appearance
        .effective_border_width(&state.theme, font)
        .into();
    // Affordance outlines (focus ring + selection) get their own configurable
    // width, independent of the decorative border so they stay visible at
    // `border_width = 0`.
    theme.colors.focus_border_width = state
        .appearance
        .effective_focus_border_width(&state.theme, font)
        .into();
    theme
}

/// **What the status line says, one entry per part** — the panes, the focused pane, and the mode
/// with its prompt. The one rule for what the line holds; the line shows each part as a segment and
/// `chrome_status` joins them for anything that wants a sentence.
pub(crate) fn chrome_status_segments(state: &crate::app_state::AppState) -> Vec<String> {
    let pane_count = state
        .layout()
        .active_workspace()
        .map(|ws| {
            ws.scrolling
                .columns
                .iter()
                .map(|c| c.panes.len())
                .sum::<usize>()
        })
        .unwrap_or(0);
    // **Named the way the sidebar names it** — its custom name, else the program running in it, else
    // the pane's own title (its number) — from the one rule every surface shows a pane by.
    let focus_title = state
        .layout()
        .active_workspace()
        .and_then(|ws| ws.active_pane())
        .map(|p| {
            crate::chrome::pane_info_view(
                &state.client.programs,
                &p.title,
                p.custom_name.as_deref(),
                state.chrome_state.panes.presentation(p.id).as_ref(),
                state.settings.pane_renamed_add_process_name,
            )
            .label()
        })
        .unwrap_or_else(|| "—".to_string());
    let (mode_str, rename_hint) = crate::app::render::status_mode_parts(
        &state.input_mode,
        &state.action_catalog,
        &state.action_shortcuts,
    );
    // **A reply to the last key wins the tail of the bar.** It is there because that key could not
    // do what was asked, so showing the mode's ordinary prompt beside it would answer a question
    // nobody asked. The mode word stays: what you are in has not changed.
    let tail = match &state.status_note {
        Some(note) => format!(" — {note}"),
        None => rename_hint,
    };
    vec![
        format!("{pane_count} panes"),
        focus_title,
        format!("{mode_str}{tail}"),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn app_theme_to_gui_theme_preserves_loaded_palette_tokens() {
        let theme = heca_config::theme::load("mocha");
        let font_config = heca_config::font::FontConfig::default();
        let gui = super::app_theme_to_gui_theme(&theme, &font_config);

        assert_eq!(gui.colors.name, theme.name);
        assert_eq!(gui.colors.background, theme.background);
        assert_eq!(gui.colors.surface, theme.surface);
        assert_eq!(gui.colors.muted, theme.muted);
        assert_eq!(gui.colors.border, theme.border);
        assert_eq!(gui.colors.accent, theme.accent);
        assert_eq!(gui.colors.glow, theme.glow);
        assert_eq!(gui.colors.danger, theme.danger);
        assert_eq!(gui.colors.success, theme.success);
        assert_eq!(gui.colors.warning, theme.warning);
        assert_eq!(gui.font_family, font_config.family.ui_normal());
        assert_eq!(gui.font_size, font_config.size.ui);
        assert_eq!(gui.colors.border_radius, theme.border_radius);
        assert_eq!(gui.colors.border_width, theme.border_width);
        assert_eq!(gui.colors.glow_size, heca_grid_ui::theme::GlowLevel::None);
        assert_eq!(gui.colors.intensity, heca_grid_ui::theme::Intensity::Off);
        assert!(gui.colors.show_focus_border);
    }

    #[test]
    fn chrome_background_and_surface_colors_come_from_theme_tokens() {
        let tron = heca_config::theme::load("grid_tron");
        let latte = heca_config::theme::load("latte");

        assert_eq!(
            super::top_bottom_pane_background_color(&tron),
            tron.effective_top_bottom_pane_background()
        );
        assert_eq!(super::chrome_surface_color(&tron), tron.surface);
        assert_eq!(super::chrome_surface_color(&latte), latte.surface);
        assert_ne!(
            latte.effective_left_sidebar_background(),
            super::chrome_surface_color(&latte)
        );
    }

    #[test]
    fn sidebar_shell_background_stays_distinct_from_bar_tint_when_transparent() {
        let theme = heca_config::theme::load("latte");
        let appearance = heca_config::appearance::AppearanceConfig {
            transparency: 10,
            ..Default::default()
        };

        let left_bg = theme.effective_left_sidebar_background();
        assert_ne!(
            super::chrome_bar_color_for(&theme, &appearance),
            super::sidebar_shell_background_color_for(left_bg, &appearance)
        );
        assert_eq!(
            super::sidebar_shell_background_color_for(left_bg, &appearance).r,
            theme.effective_left_sidebar_background().r
        );
    }
}
