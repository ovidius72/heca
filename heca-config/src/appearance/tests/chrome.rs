use super::super::*;

#[test]
fn floating_terminal_knobs_are_independent_of_tiled() {
    // Tiled translucent while floating defaults to opaque.
    let cfg = AppearanceConfig {
        terminal: TerminalAppearance {
            transparency: 95,
            floating_transparency: 0,
            floating_blur: 0,
            ..Default::default()
        },
        ..Default::default()
    };
    assert!((cfg.terminal_opacity() - 0.05).abs() < 1e-6);
    assert!((cfg.terminal_floating_opacity() - 1.0).abs() < f32::EPSILON);
    assert_eq!(
        cfg.terminal_floating_blur_radius(),
        heca_theme::theme::Space::Px(0.0)
    );

    // Floating knobs can be set independently of the tiled ones.
    let cfg = AppearanceConfig {
        terminal: TerminalAppearance {
            floating_transparency: 50,
            floating_blur: 25,
            ..Default::default()
        },
        ..Default::default()
    };
    assert!((cfg.terminal_floating_opacity() - 0.5).abs() < 1e-6);
    // 25% of 48px.
    assert_eq!(
        cfg.terminal_floating_blur_radius(),
        heca_theme::theme::Space::Px(12.0)
    );
}

/// The overlay-panel frame is a config/theme decision, never hardcoded: an
/// `[appearance] overlay_border_style` override wins, otherwise the theme's
/// `overlay_frame` (themes default `bracketed`).
#[test]
fn overlay_border_style_overrides_the_theme_else_inherits_it() {
    let mut theme = Theme::default();

    let dflt = AppearanceConfig::default();
    assert_eq!(dflt.overlay_border_style, None, "unset by default");
    assert_eq!(
        dflt.effective_overlay_border_style(&theme),
        FrameStyle::Bracketed,
        "inherits the theme (bracket reticle)"
    );

    // The theme, not the config, moves it when the user hasn't overridden.
    theme.overlay_frame = FrameStyle::None;
    assert_eq!(
        dflt.effective_overlay_border_style(&theme),
        FrameStyle::None
    );

    // A config override wins over the theme, and parses snake_case.
    let cfg: AppearanceConfig = toml::from_str("overlay_border_style = \"bordered\"")
        .expect("overlay_border_style should parse snake_case");
    assert_eq!(cfg.overlay_border_style, Some(BorderStyle::Bordered));
    assert_eq!(
        cfg.effective_overlay_border_style(&theme),
        FrameStyle::Bordered,
        "config override beats the theme"
    );
}

#[test]
fn border_style_parses_snake_case_and_resolves_defaults() {
    let cfg: AppearanceConfig =
        toml::from_str("[pane]\nborder_style = \"bracketed\"\n[sidebar]\nborder_style = \"none\"")
            .expect("border styles should parse snake_case");
    assert_eq!(cfg.pane.border_style, Some(BorderStyle::Bracketed));
    assert_eq!(cfg.sidebar.border_style, Some(BorderStyle::None));
    assert_eq!(cfg.effective_pane_border_style(), BorderStyle::Bracketed);
    assert_eq!(cfg.effective_sidebar_border_style(), BorderStyle::None);

    // Defaults match the current app look: panes bordered, sidebar bracketed.
    let dflt = AppearanceConfig::default();
    assert_eq!(dflt.effective_pane_border_style(), BorderStyle::Bordered);
    assert_eq!(
        dflt.effective_sidebar_border_style(),
        BorderStyle::Bracketed
    );
}

/// The UI font the chain is resolved at in these tests.
const FONT: f32 = heca_theme::DEFAULT_UI_FONT;

#[test]
fn sidebar_border_width_resolves_config_then_global_then_theme() {
    let mocha = crate::theme::load("mocha");

    // Unset → falls back to the global border_width (here the theme value).
    let dflt = AppearanceConfig::default();
    assert_eq!(
        dflt.effective_sidebar_border_width(&mocha),
        dflt.effective_border_width(&mocha)
    );

    // Global border_width set, sidebar unset → sidebar inherits the global.
    let cfg = AppearanceConfig {
        border_width: Some(4.0),
        ..Default::default()
    };
    assert_eq!(cfg.effective_sidebar_border_width(&mocha), 4.0);

    // Sidebar-specific override wins over the global, and is clamped to [0, 10].
    let cfg = AppearanceConfig {
        border_width: Some(4.0),
        sidebar: SidebarAppearance {
            border_width: Some(99.0),
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(cfg.effective_sidebar_border_width(&mocha), 10.0);
}

#[test]
fn sidebar_background_and_radius_resolve_config_then_fallback() {
    let mocha = crate::theme::load("mocha");
    let theme_surface = Color::new(9, 9, 9, 255);

    // Unset → the theme-derived surface passed in / the theme radius.
    let dflt = AppearanceConfig::default();
    assert_eq!(
        dflt.effective_sidebar_background_color(theme_surface),
        theme_surface
    );
    assert_eq!(
        dflt.effective_sidebar_border_radius(&mocha),
        mocha.border_radius.resolve_in(FONT, &mocha)
    );

    // Config override wins (radius clamped to [0, 40]).
    let cfg = AppearanceConfig {
        sidebar: SidebarAppearance {
            background_color: Some(Color::new(1, 2, 3, 255)),
            border_radius: Some(99.0),
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        cfg.effective_sidebar_background_color(theme_surface),
        Color::new(1, 2, 3, 255)
    );
    assert_eq!(cfg.effective_sidebar_border_radius(&mocha), 40.0);
}

#[test]
fn global_border_width_drives_chrome_and_pane_fallback() {
    let theme = crate::theme::Theme::default();
    // Unset: global + pane both fall back to the theme width.
    let dflt = AppearanceConfig::default();
    assert_eq!(
        dflt.effective_border_width(&theme),
        theme.border_width.resolve_in(FONT, &theme)
    );
    assert_eq!(
        dflt.effective_pane_border_width(&theme),
        theme.border_width.resolve_in(FONT, &theme)
    );

    // Global override drives both chrome and the pane fallback.
    let g = AppearanceConfig {
        border_width: Some(3.0),
        ..Default::default()
    };
    assert_eq!(g.effective_border_width(&theme), 3.0);
    assert_eq!(g.effective_pane_border_width(&theme), 3.0);

    // pane.border_width overrides the global for panes only.
    let p = AppearanceConfig {
        border_width: Some(3.0),
        pane: PaneAppearance {
            border_width: Some(1.0),
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(p.effective_border_width(&theme), 3.0);
    assert_eq!(p.effective_pane_border_width(&theme), 1.0);
}

#[test]
fn focus_border_width_resolves_and_clamps() {
    let theme = crate::theme::Theme::default();
    // Unset: the theme's step (visible regardless of the decorative border).
    let dflt = AppearanceConfig::default();
    assert_eq!(
        dflt.effective_focus_border_width(&theme),
        1.5,
        "today's ring: thin × its share"
    );

    // Explicit value passes through; out-of-range clamps to [0, 10].
    let cfg = AppearanceConfig {
        focus_border_width: Some(99.0),
        ..Default::default()
    };
    assert_eq!(cfg.effective_focus_border_width(&theme), 10.0);
}

/// **Each level beats the next**: the config's value, else the theme's step at the font — and a
/// theme reload (a different step) is what the unset config then reads.
#[test]
fn the_hint_size_is_the_configs_then_the_themes_step() {
    let mut theme = crate::theme::Theme::default();
    let dflt = AppearanceConfig::default();
    assert_eq!(
        dflt.effective_hint_font_size(&theme),
        theme.hint_font_size.resolve_in(FONT, &theme)
    );
    theme.hint_font_size = heca_theme::TextToken::Step(heca_theme::TextSize::Xl);
    assert_eq!(
        dflt.effective_hint_font_size(&theme),
        (FONT * theme.text.xl).clamp(6.0, 48.0),
        "a reloaded theme's step"
    );
    let set = AppearanceConfig {
        hint_font_size: Some(20.0),
        ..Default::default()
    };
    assert_eq!(
        set.effective_hint_font_size(&theme),
        20.0,
        "the config wins"
    );
}

/// **Radius, edge and focus ring are fixed pixels**: a larger UI font leaves them as they are,
/// while a text step grows with it.
#[test]
fn radius_edge_and_focus_stay_while_text_grows_with_the_font() {
    let theme = crate::theme::Theme::default();
    let dflt = AppearanceConfig::default();
    let fixed = |font| {
        let theme = theme.clone().with_root_font(font);
        (
            dflt.effective_border_radius(&theme),
            dflt.effective_border_width(&theme),
            dflt.effective_focus_border_width(&theme),
        )
    };
    assert_eq!(fixed(FONT), fixed(2.0 * FONT), "fixed pixels");
    assert!(
        dflt.effective_hint_font_size(&theme.clone().with_root_font(2.0 * FONT))
            > dflt.effective_hint_font_size(&theme),
        "text grows with the theme's UI font"
    );
}

/// **Today's values at the default config** (grid_tron): radius 4 (`sm`), edge 2 (`medium`), focus
/// ring 1.5, hint letters 12.
#[test]
fn the_default_config_is_todays() {
    let theme = crate::theme::Theme::default();
    let dflt = AppearanceConfig::default();
    assert_eq!(dflt.effective_border_radius(&theme), 4.0);
    assert_eq!(dflt.effective_border_width(&theme), 2.0);
    assert_eq!(dflt.effective_focus_border_width(&theme), 1.5);
    assert!((dflt.effective_hint_font_size(&theme) - 12.0).abs() < 1e-4);
}

/// **Every fixed step is the user's**: a theme's `[radius]` and `[border_widths]` steps and its
/// focus ring, and the config's own value above them, each change exactly what they name.
#[test]
fn radius_border_and_focus_are_set_by_theme_and_config() {
    let dflt = AppearanceConfig::default();
    let mut theme = crate::theme::Theme::default();
    theme.radius.sm = 9.0;
    assert_eq!(dflt.effective_border_radius(&theme), 9.0, "[radius] sm");
    theme.border_width = heca_theme::BorderToken::Step(heca_theme::BorderWidth::Thin);
    theme.border_widths.thin = 2.0;
    assert_eq!(
        dflt.effective_border_width(&theme),
        2.0,
        "[border_widths] thin"
    );
    assert_eq!(
        dflt.effective_focus_border_width(&theme),
        3.0,
        "the ring follows thin"
    );
    theme.focus_border_share = 1.0;
    assert_eq!(
        dflt.effective_focus_border_width(&theme),
        2.0,
        "the ring's share"
    );
    let set = AppearanceConfig {
        border_radius: Some(3.0),
        border_width: Some(4.0),
        focus_border_width: Some(5.0),
        ..Default::default()
    };
    assert_eq!(set.effective_border_radius(&theme), 3.0);
    assert_eq!(set.effective_border_width(&theme), 4.0);
    assert_eq!(set.effective_focus_border_width(&theme), 5.0);
}

#[test]
fn pane_chrome_values_are_clamped_to_safe_ranges() {
    let theme = crate::theme::Theme::default();

    // Explicit config values above the cap clamp down into range.
    let over = AppearanceConfig {
        pane: PaneAppearance {
            border_width: Some(999.0),
            border_radius: Some(88.0),
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(over.effective_pane_border_width(&theme), 10.0);
    assert_eq!(over.effective_pane_border_radius(&theme), 20.0);

    // Negative values clamp to the lower bound (0).
    let under = AppearanceConfig {
        pane: PaneAppearance {
            border_width: Some(-5.0),
            border_radius: Some(-2.0),
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(under.effective_pane_border_width(&theme), 0.0);
    assert_eq!(under.effective_pane_border_radius(&theme), 0.0);

    // Defaults (None) fall back to the theme's steps then clamp — already in range.
    let dflt = AppearanceConfig::default();
    assert_eq!(
        dflt.effective_pane_border_width(&theme),
        theme.border_width.resolve_in(FONT, &theme)
    );
    assert_eq!(
        dflt.effective_pane_border_radius(&theme),
        theme.border_radius.resolve_in(FONT, &theme)
    );

    // In-range values pass through unchanged.
    let mid = AppearanceConfig {
        pane: PaneAppearance {
            border_width: Some(4.0),
            border_radius: Some(15.0),
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(mid.effective_pane_border_width(&theme), 4.0);
    assert_eq!(mid.effective_pane_border_radius(&theme), 15.0);
}

/// **The gap is the one written** — keeping two framed panes one frame apart is the pane layout's
/// rule (it is given the frame's reach), so the setting is never widened here.
#[test]
fn the_workspace_gap_is_the_one_written() {
    for gap in [0.0, 2.0, 12.0] {
        let config = AppearanceConfig {
            workspace: WorkspaceAppearance {
                gap: Some(gap),
                ..Default::default()
            },
            pane: PaneAppearance {
                border_width: Some(3.0),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(config.effective_workspace_gap(), gap);
    }
}

/// **`[appearance.workspace] padding` follows CSS** — the shorthand for every side, a longhand
/// winning for its own side, a longhand alone leaving the others at none; unset is none.
#[test]
fn workspace_padding_is_a_css_shorthand_with_longhands() {
    let sides = |file: &str| {
        let cfg: AppearanceConfig = toml::from_str(file).expect("workspace toml");
        let s = cfg.workspace.effective_padding();
        [s.left, s.right, s.top, s.bottom]
    };
    assert_eq!(sides(""), [0.0; 4], "unset: none");
    assert_eq!(
        sides("[workspace]\npadding = 6\n"),
        [6.0; 4],
        "shorthand only"
    );
    assert_eq!(
        sides("[workspace]\npadding = 6\npadding_left = 16\n"),
        [16.0, 6.0, 6.0, 6.0],
        "shorthand plus one longhand"
    );
    assert_eq!(
        sides("[workspace]\npadding_right = 9\n"),
        [0.0, 9.0, 0.0, 0.0],
        "longhand only"
    );
}
