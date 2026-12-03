use super::*;

/// The active pane's halo is a theme token, with the values the app used to hard-code.
#[test]
fn the_active_glow_is_a_theme_token_with_todays_defaults() {
    let theme = Theme::default();
    assert_eq!(theme.active_glow_radius, 10.0);
    assert_eq!(theme.drag_image_alpha, 0.6);
    assert_eq!(theme.drag_edge_width, 3.0);
    assert_eq!(theme.drag_edge_color, None);
    assert_eq!(theme.drag_image_scale, 0.5);
    assert_eq!(theme.active_glow_strength, 0.55);
}

#[test]
fn default_theme_is_grid_tron() {
    let theme = Theme::default();
    assert_eq!(theme.name, "Grid Tron");
}

#[test]
fn workspace_washes_are_optional_in_bundled_and_custom_themes() {
    for source in [
        include_str!("../themes/grid_tron.toml"),
        include_str!("../themes/mocha.toml"),
        include_str!("../themes/latte.toml"),
    ] {
        let theme: Theme = toml::from_str(source).unwrap();
        assert_eq!(theme.active_wash_alpha, 0.0);
        let custom = source
            .lines()
            .filter(|line| !line.starts_with("active_wash_alpha"))
            .collect::<Vec<_>>()
            .join("\n");
        let theme: Theme = toml::from_str(&custom).unwrap();
        assert_eq!(theme.active_wash_alpha, 0.0, "omitted token must stay off");
    }
}

#[test]
fn control_radius_is_half_of_radius() {
    let theme = Theme::grid_tron();
    let font = 15.0;
    let radius = theme.border_radius.resolve_in(font, &theme);
    assert!((theme.control_radius_at(font) - radius / 2.0).abs() < f32::EPSILON);
}

/// **A number in a theme is still read as pixels** — the old form of a measure — and a name
/// as the step it names.
#[test]
fn a_measure_reads_pixels_or_a_step() {
    let base = toml::to_string(&Theme::grid_tron()).expect("a theme serializes");
    let with = |line: &str| -> Theme {
        let text = base
            .lines()
            .filter(|l| !l.starts_with("border_radius"))
            .collect::<Vec<_>>()
            .join("\n");
        toml::from_str(&format!("{line}\n{text}")).expect("the theme parses")
    };
    assert_eq!(
        with("border_radius = 7.0").border_radius,
        RadiusToken::Px(7.0)
    );
    assert_eq!(
        with("border_radius = \"lg\"").border_radius,
        RadiusToken::Step(Radius::Lg)
    );
}

/// **The picker's letters follow the theme, and a theme may pin them**.
///
/// Unset, they wear the accent — which is the colour they always had, so a theme that says
/// nothing looks exactly as before. A theme that names one wins, and because it is a theme token
/// rather than a user setting it travels with the theme and moves on a reload.
#[test]
fn the_picker_letters_follow_the_accent_until_a_theme_names_a_colour() {
    let mut theme = Theme::grid_tron();
    theme.hint_color = None;
    assert_eq!(
        theme.effective_hint_color(),
        theme.accent,
        "saying nothing keeps the colour the letters always had",
    );

    let named = Color::new(0xff, 0xb8, 0x6c, 0xff);
    theme.hint_color = Some(named);
    assert_eq!(theme.effective_hint_color(), named);
    assert_ne!(
        named, theme.accent,
        "…and it is not merely the accent again"
    );
}

/// A theme file may carry the token, and one that omits it still parses — every bundled theme
/// does.
#[test]
fn a_theme_file_may_name_the_picker_colour_and_may_omit_it() {
    let bundled: Theme = toml::from_str(include_str!("../themes/latte.toml"))
        .expect("bundled latte.toml must parse into Theme");
    assert_eq!(
        bundled.effective_hint_color(),
        bundled.accent,
        "a theme that names none falls back to its own accent",
    );

    let named: Theme = toml::from_str(&format!(
        "{}\nhint_color = \"#ffb86c\"\n",
        include_str!("../themes/latte.toml")
    ))
    .expect("a theme naming hint_color must parse");
    assert_eq!(named.hint_color, Some(Color::new(0xff, 0xb8, 0x6c, 0xff)));
}

#[test]
fn focus_ring_is_theme_aware_and_respects_override() {
    // Dark theme (grid_tron): the derived ring is *lighter* than the accent (shifted toward the
    // light foreground) so it separates from the accent border.
    let mut dark = Theme::grid_tron();
    dark.focus_ring = None;
    let d = dark.effective_focus_ring();
    assert_ne!(d, dark.accent);
    assert!(
        d.luminance() > dark.accent.luminance(),
        "dark theme: ring brighter than accent"
    );

    // Light theme (latte): the SAME logic derives a *darker* ring (shifted toward the dark
    // foreground) — the direction flips automatically, no hardcoded light/dark.
    let light: Theme = toml::from_str(include_str!("../themes/latte.toml"))
        .expect("bundled latte.toml must parse into Theme");
    let l = light.effective_focus_ring();
    assert!(
        l.luminance() < light.accent.luminance(),
        "light theme: ring darker than accent"
    );

    // Any tone derives via the same helper (this is how the destructive/danger ring is built).
    assert_eq!(
        dark.focus_ring_tone(dark.danger),
        dark.danger
            .lerp(dark.foreground, FOCUS_RING_CONTRAST_FACTOR)
    );

    // The `focus_ring` token overrides only the default/accent case, verbatim.
    dark.focus_ring = Some(Color::rgb(10, 20, 30));
    assert_eq!(dark.effective_focus_ring(), Color::rgb(10, 20, 30));
}

#[test]
fn chrome_background_tokens_derive_from_background_when_unset() {
    let mut theme = Theme::grid_tron();
    theme.left_sidebar_background = None;
    theme.right_sidebar_background = None;
    theme.top_bottom_pane_background = None;

    assert_ne!(theme.effective_left_sidebar_background(), theme.background);
    assert_ne!(theme.effective_right_sidebar_background(), theme.background);
    assert_ne!(
        theme.effective_top_bottom_pane_background(),
        theme.background
    );
}

#[test]
fn glow_level_radius_scales() {
    assert!((GlowLevel::None.radius_scale()).abs() < f32::EPSILON);
    assert!((GlowLevel::Thin.radius_scale() - 0.5).abs() < f32::EPSILON);
    assert!((GlowLevel::Medium.radius_scale() - 1.0).abs() < f32::EPSILON);
    assert!((GlowLevel::Large.radius_scale() - 2.0).abs() < f32::EPSILON);
}

#[test]
fn glow_level_strength_scales() {
    // GlowLevel is the sole owner of glow strength. The curve started as the
    // former Intensity::glow_scale() values; `Thin` was since raised 0.5 → 0.75
    // because at 0.5× strength on a 0.5× radius the faint rest glows read
    // as None. `Thin` stays "thin" via its 0.5× *radius*, not a faded alpha.
    assert!((GlowLevel::None.strength_scale()).abs() < f32::EPSILON);
    assert!((GlowLevel::Thin.strength_scale() - 0.75).abs() < f32::EPSILON);
    assert!((GlowLevel::Medium.strength_scale() - 1.0).abs() < f32::EPSILON);
    assert!((GlowLevel::Large.strength_scale() - 1.6).abs() < f32::EPSILON);
}

#[test]
fn intensity_scanline_opacity_is_separate_from_glow() {
    // Intensity owns scanlines only; it no longer exposes glow_scale().
    // Pin exact values (not just ordering) so an accidental curve change is caught.
    assert!((Intensity::Off.scanline_opacity()).abs() < f32::EPSILON);
    assert!((Intensity::Low.scanline_opacity() - 0.05).abs() < 1e-6);
    assert!((Intensity::Medium.scanline_opacity() - 0.11).abs() < 1e-6);
    assert!((Intensity::Heavy.scanline_opacity() - 0.20).abs() < 1e-6);
    // Ordering still holds as a sanity check.
    assert!(Intensity::Medium.scanline_opacity() > Intensity::Low.scanline_opacity());
    assert!(Intensity::Heavy.scanline_opacity() > Intensity::Medium.scanline_opacity());
}

#[test]
fn glow_level_parse_case_insensitive() {
    assert_eq!(GlowLevel::parse("NONE"), GlowLevel::None);
    assert_eq!(GlowLevel::parse("thin"), GlowLevel::Thin);
    assert_eq!(GlowLevel::parse("LARGE"), GlowLevel::Large);
    assert_eq!(GlowLevel::parse("unknown"), GlowLevel::Medium);
}

#[test]
fn intensity_next_cycles() {
    assert_eq!(Intensity::Off.next(), Intensity::Low);
    assert_eq!(Intensity::Low.next(), Intensity::Medium);
    assert_eq!(Intensity::Medium.next(), Intensity::Heavy);
    assert_eq!(Intensity::Heavy.next(), Intensity::Off);
}

#[test]
fn gradient_colors_derive_from_background_when_unset() {
    let mut theme = Theme::grid_tron();
    theme.background_gradient_top = None;
    theme.background_gradient_bottom = None;
    // Top falls back to the theme background.
    assert_eq!(theme.effective_background_gradient_top(), theme.background);
    // Bottom falls back to a slightly darkened background (not the raw
    // background — subtle vertical depth).
    assert_ne!(
        theme.effective_background_gradient_bottom(),
        theme.background
    );
}

/// Bundled themes ship explicit z=0 gradient colors in their TOMLs. This pins
/// that contract so a dropped key is caught (the resolver would silently fall
/// back to the derived single-color gradient otherwise). Iterates the loader's
/// bundled-theme map so a newly added bundled theme is covered automatically.
#[test]
fn bundled_themes_ship_explicit_gradient_colors() {
    for name in crate::loader::bundled_themes().keys() {
        let theme = crate::load_theme(name);
        assert!(
            theme.background_gradient_top.is_some(),
            "{name} should set background_gradient_top in its TOML"
        );
        assert!(
            theme.background_gradient_bottom.is_some(),
            "{name} should set background_gradient_bottom in its TOML"
        );
        // Top and bottom differ so the gradient is actually a gradient
        // (not a flat fill that hides the blur).
        assert_ne!(
            theme.effective_background_gradient_top(),
            theme.effective_background_gradient_bottom(),
            "{name} gradient top and bottom should differ"
        );
    }
}

/// `Shadow.color` is a `Color` (not a `String`) - pinned so a regression to
/// `String` is caught. The bundled grid_tron TOML writes
/// `shadow = { color = "#000000", alpha = 0.3, blur = 8.0 }`; serde must parse
/// the hex string into a `Color` via `Color`'s `try_from<String>`.
#[test]
fn shadow_color_is_color_from_toml_hex() {
    let theme = crate::load_theme("grid_tron");
    assert_eq!(theme.shadow.color, Color::rgb(0, 0, 0));
    assert!((theme.shadow.alpha - 0.3).abs() < f32::EPSILON);
    assert!((theme.shadow.blur - 8.0).abs() < f32::EPSILON);
}

/// Serde round-trip: a `Shadow` with a hex `color` deserializes to a `Color`
/// and serializes back, so the TOML config representation stays stable.
#[test]
fn shadow_serde_roundtrips_color() {
    let toml = "color = \"#89b4fa\"\nalpha = 0.25\nblur = 12.0\n";
    let s: Shadow = toml::from_str(toml).unwrap();
    assert_eq!(s.color, Color::rgb(0x89, 0xb4, 0xfa));
    assert!((s.alpha - 0.25).abs() < f32::EPSILON);
    assert!((s.blur - 12.0).abs() < f32::EPSILON);
    let reserialized: String = toml::to_string(&s).unwrap();
    let s2: Shadow = toml::from_str(&reserialized).unwrap();
    assert_eq!(s, s2);
}

/// **The exposé's "last visited" card never shares the current card's accent**: derived, it is a
/// neutral lift towards the text colour, so it differs from the accent frame by hue, not by
/// strength.
#[test]
fn the_card_previous_mark_is_neutral_not_the_accent() {
    let theme = Theme {
        surface: Color::rgb(0x10, 0x10, 0x10),
        foreground: Color::rgb(0xf0, 0xf0, 0xf0),
        accent: Color::rgb(0x00, 0x80, 0xff),
        card_previous_background: None,
        ..Theme::default()
    };
    let mark = theme.effective_card_previous_background();
    assert_eq!(mark.r, mark.g, "a grey: {mark:?}");
    assert_eq!(mark.g, mark.b, "a grey: {mark:?}");
    assert!(mark.r > theme.surface.r, "lifted off the surface: {mark:?}");
}

/// **A pane's frames are their own colours**: unset, the resting frame is the theme's `muted` grey
/// and the active one its `accent` — and set, they change the panes alone, leaving `border` and
/// `accent` to everything else.
#[test]
fn pane_frames_fall_back_to_muted_and_accent_and_change_alone() {
    let mocha = crate::load_theme("mocha");
    assert_eq!(mocha.effective_pane_border(), mocha.muted);
    assert_eq!(mocha.effective_pane_active_border(), mocha.accent);

    let mut own = mocha.clone();
    own.pane_border = Some(Color::rgb(255, 126, 219));
    own.pane_active_border = Some(Color::rgb(54, 249, 246));
    assert_eq!(own.effective_pane_border(), Color::rgb(255, 126, 219));
    assert_eq!(own.effective_pane_active_border(), Color::rgb(54, 249, 246));
    assert_eq!(
        (own.border, own.accent),
        (mocha.border, mocha.accent),
        "the rest keeps its colours"
    );
}

/// **The resting pane frame stands out from the background on every bundled theme.** The fallback
/// used to be `border` at half strength, which on all three read as the background itself (a
/// contrast of 1.1–1.3): the frames of the panes without the keyboard could not be seen.
#[test]
fn the_resting_pane_frame_stands_out_on_every_bundled_theme() {
    fn luminance(c: Color) -> f64 {
        let lin = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }
    for name in ["mocha", "latte", "grid_tron"] {
        let theme = crate::load_theme(name);
        let (a, b) = (
            luminance(theme.effective_pane_border()),
            luminance(theme.background),
        );
        let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        assert!(
            contrast >= 2.0,
            "{name}: the resting frame is {contrast:.2}:1 on the background"
        );
    }
}

/// **A theme key heca no longer reads is said at load, with what to write instead** — an old name
/// at the top (`float_accent`, `[line]`) and inside a widget's table (`glow_scale`) alike; the theme
/// still loads, and a misspelt key is said as unknown.
#[test]
fn an_old_theme_key_is_said_with_its_replacement() {
    let dir = tempfile::tempdir().expect("a folder");
    std::fs::write(
        dir.path().join("old.toml"),
        "inherit = \"mocha\"\nfloat_accent = \"#fede5d\"\n[line]\nthin = \"1px\"\n[widgets.dock_frame]\nglow_scale = 2.5\n[widgets.row]\nglwo = 1.0\n[widgets.button]\ndisabled_content_alpha = 0.5\n",
    )
    .expect("written");
    let (theme, problems) =
        crate::loader::load_theme_checked_in(&[dir.path().to_path_buf()], "old");
    assert_eq!(
        theme.float_pane_border,
        crate::load_theme("mocha").float_pane_border
    );
    for (old, now) in [
        ("float_accent", "write `float_pane_border` instead"),
        ("line", "write `border_widths` instead"),
        (
            "widgets.dock_frame.glow_scale",
            "write `widgets.dock_frame.glow` instead",
        ),
        ("widgets.row.glwo", "not a setting heca knows"),
        (
            "widgets.button.disabled_content_alpha",
            "write `widgets.control.disabled_content_alpha` instead",
        ),
    ] {
        assert!(
            problems
                .iter()
                .any(|p| p.contains(&format!("`{old}`")) && p.contains(now)),
            "{old}: {problems:?}"
        );
    }
}

/// **Each per-widget corner multiplier a theme may still set is said with the one corner that
/// replaced it** — a round widget's share for the whole theme, and the surfaces' corner for a tag.
#[test]
fn a_retired_corner_multiplier_names_its_replacement() {
    let dir = tempfile::tempdir().expect("a folder");
    std::fs::write(
        dir.path().join("old.toml"),
        "inherit = \"mocha\"\n[widgets.toggle]\npill_radius_mul = 3.0\n[widgets.badge]\npill_radius_mul = 3.0\n[widgets.tag]\nradius_mul = 0.5\n",
    )
    .expect("written");
    let (_, problems) = crate::loader::load_theme_checked_in(&[dir.path().to_path_buf()], "old");
    for (old, now) in [
        (
            "widgets.toggle.pill_radius_mul",
            "write `round_radius_share` instead",
        ),
        (
            "widgets.badge.pill_radius_mul",
            "write `round_radius_share` instead",
        ),
        ("widgets.tag.radius_mul", "use border_radius"),
    ] {
        assert!(
            problems
                .iter()
                .any(|p| p.contains(&format!("`{old}`")) && p.contains(now)),
            "{old}: {problems:?}"
        );
    }
}

/// **A control's old gap ratio and a badge's old text step are said with what replaced them** —
/// the gap is a length in `em`, and a badge's text takes the font of what holds it.
#[test]
fn a_retired_gap_ratio_or_badge_font_names_its_replacement() {
    let dir = tempfile::tempdir().expect("a folder");
    std::fs::write(
        dir.path().join("old.toml"),
        "inherit = \"mocha\"\n[widgets.button]\ngap_ratio = 0.5\n[widgets.choice]\ngap_ratio = 0.5\n\
         [widgets.badge]\nfont_size = \"xs\"\n[widgets.badge_button]\nfont_size = \"xs\"\n",
    )
    .expect("written");
    let (_, problems) = crate::loader::load_theme_checked_in(&[dir.path().to_path_buf()], "old");
    for (old, now) in [
        (
            "widgets.button.gap_ratio",
            "use widgets.button.gap, a length",
        ),
        (
            "widgets.choice.gap_ratio",
            "use widgets.choice.gap, a length",
        ),
        ("widgets.badge.font_size", "the font of what holds it"),
        (
            "widgets.badge_button.font_size",
            "the font of what holds it",
        ),
    ] {
        assert!(
            problems
                .iter()
                .any(|p| p.contains(&format!("`{old}`")) && p.contains(now)),
            "{old}: {problems:?}"
        );
    }
}

/// **Every bundled theme sets only keys heca reads.**
#[test]
fn every_bundled_theme_key_is_read() {
    for name in crate::loader::bundled_themes().into_keys() {
        let (_, problems) = crate::loader::load_theme_checked_in(&[], name);
        assert!(problems.is_empty(), "{name}: {problems:?}");
    }
}

/// **Every paint share a widget used to write by hand keeps its value in the default theme** —
/// the mixes, opacities, strengths and flashes that moved from the paint code into `widgets.*`.
#[test]
fn every_paint_share_is_todays() {
    let w = Theme::default().widgets;
    let table = [
        ("alert.text_mix", w.alert.text_mix, 0.2),
        ("badge.text_mix", w.badge.text_mix, 0.25),
        ("badge_button.text_mix", w.badge_button.text_mix, 0.25),
        (
            "badge_button.hover_text_mix",
            w.badge_button.hover_text_mix,
            0.15,
        ),
        (
            "badge_button.pulse_border_mix",
            w.badge_button.pulse_border_mix,
            0.15,
        ),
        (
            "badge_button.pulse_fill_mix",
            w.badge_button.pulse_fill_mix,
            0.08,
        ),
        (
            "badge_button.pulse_text_mix",
            w.badge_button.pulse_text_mix,
            0.10,
        ),
        (
            "button.secondary_border_mix",
            w.button.secondary_border_mix,
            0.4,
        ),
        (
            "button.outline_fill_alpha",
            w.button.outline_fill_alpha,
            0.1,
        ),
        ("button.outline_glow", w.button.outline_glow, 0.8),
        (
            "button.outline_glow_intensity",
            w.button.outline_glow_intensity,
            0.6,
        ),
        ("button.link_flash_mix", w.button.link_flash_mix, 0.7),
        ("button.filled_flash", w.button.filled_flash, 0.95),
        ("button.flash", w.button.flash, 0.6),
        ("checkbox.flash", w.checkbox.flash, 0.6),
        ("toggle.flash", w.toggle.flash, 0.6),
        ("toggle.knob_glow", w.toggle.knob_glow, 0.6),
        (
            "toggle.knob_glow_intensity",
            w.toggle.knob_glow_intensity,
            1.5,
        ),
        ("toast.flash", w.toast.flash, 0.4),
        (
            "dock_frame.nav_glow_intensity",
            w.dock_frame.nav_glow_intensity,
            0.25,
        ),
        (
            "row.selection_glow_intensity",
            w.row.selection_glow_intensity,
            0.28,
        ),
        ("row.bar_glow_intensity", w.row.bar_glow_intensity, 0.16),
        ("row.attention_fill_alpha", w.row.attention_fill_alpha, 40.0),
        (
            "row.attention_border_alpha",
            w.row.attention_border_alpha,
            235.0,
        ),
        ("gauge.warning_from", w.gauge.warning_from, 0.6),
        ("gauge.danger_from", w.gauge.danger_from, 0.85),
        ("gauge.glow_intensity", w.gauge.glow_intensity, 0.12),
        ("spinner.glow_intensity", w.spinner.glow_intensity, 0.12),
        ("context_menu.glow", w.context_menu.glow, 1.2),
        (
            "context_menu.glow_strength",
            w.context_menu.glow_strength,
            0.3 / 0.55,
        ),
        ("select.list_glow", w.select.list_glow, 1.6),
        (
            "select.list_glow_strength",
            w.select.list_glow_strength,
            0.1 / 0.55,
        ),
        (
            "landing_slot.letter_box_em",
            w.landing_slot.letter_box_em,
            1.6,
        ),
        (
            "landing_slot.letter_line_em",
            w.landing_slot.letter_line_em,
            1.4,
        ),
        (
            "scroll_region.keep_in_view",
            w.scroll_region.keep_in_view,
            0.25,
        ),
    ];
    let wrong: Vec<_> = table
        .iter()
        .filter(|(_, now, today)| now != today)
        .map(|(name, now, today)| format!("{name}: {today} → {now}"))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// **Every measure of the theme has its entry in `docs/design-system.md`** — each scale's steps
/// under that scale's table, each widget's measures under `widgets.<widget>`, and the measures the
/// whole window shares. A key added to the theme and not to the page fails here; the widget tables
/// are written by `scripts/design-system.py`.
#[test]
fn every_theme_measure_is_in_the_design_system_page() {
    let page = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/design-system.md"
    ));
    // The text of the section under the heading that contains `marker`, up to the next heading of
    // that level or above.
    let section = |marker: &str| -> &str {
        let start = page
            .lines()
            .position(|line| line.starts_with('#') && line.contains(marker))
            .unwrap_or_else(|| panic!("no section for {marker} in docs/design-system.md"));
        let level = page
            .lines()
            .nth(start)
            .map_or(0, |l| l.chars().take_while(|c| *c == '#').count());
        let mut out_start = 0;
        let mut out_end = page.len();
        let mut offset = 0;
        for (n, line) in page.lines().enumerate() {
            if n == start {
                out_start = offset;
            } else if n > start
                && line.starts_with('#')
                && line.chars().take_while(|c| *c == '#').count() <= level
            {
                out_end = offset;
                break;
            }
            offset += line.len() + 1;
        }
        &page[out_start..out_end]
    };
    let mut missing = Vec::new();
    let toml::Value::Table(theme) = toml::Value::try_from(Theme::default()).expect("serializes")
    else {
        panic!("a theme is a table");
    };
    for table in ["spacing", "container", "radius", "border_widths", "text"] {
        let text = section(&format!("`[{table}]`"));
        for step in theme[table].as_table().expect("a scale is a table").keys() {
            if !text.contains(&format!("| `{step}` |")) {
                missing.push(format!("[{table}] {step}"));
            }
        }
    }
    for (group, fields) in theme["widgets"].as_table().expect("widgets is a table") {
        let text = section(&format!("`widgets.{group}`"));
        for field in fields.as_table().expect("a widget group is a table").keys() {
            if !text.contains(&format!("| `{field}` |")) {
                missing.push(format!("widgets.{group}.{field}"));
            }
        }
    }
    let shared = section("Measures the whole window shares");
    for key in [
        "border_radius",
        "border_width",
        "focus_border_width",
        "focus_border_share",
        "round_radius_share",
        "hint_font_size",
        "sidebar_label_font_size",
        "sidebar_button_font_size",
    ] {
        assert!(theme.contains_key(key), "{key} is a theme key");
        if !shared.contains(&format!("| `{key}` |")) {
            missing.push(key.to_owned());
        }
    }
    assert!(
        missing.is_empty(),
        "no entry in docs/design-system.md: {missing:#?}"
    );
}

/// **A corner written by name travels and comes back as itself** — the pill, a step, the controls'
/// corner and the surfaces' corner, as a description writes them.
#[test]
fn a_corner_by_name_parses_and_returns_as_itself() {
    for (text, want) in [
        ("full", RadiusToken::Step(Radius::Full)),
        ("md", RadiusToken::Step(Radius::Md)),
        (
            "control_radius",
            RadiusToken::theme(MeasureName::CONTROL_RADIUS),
        ),
        (
            "round_radius",
            RadiusToken::theme(MeasureName::ROUND_RADIUS),
        ),
        (
            "border_radius",
            RadiusToken::theme(crate::measure!(border_radius)),
        ),
    ] {
        let token: RadiusToken = text.parse().expect("a corner by name");
        assert_eq!(token, want, "{text}");
        let back: RadiusToken = toml::Value::try_from(token)
            .expect("written")
            .try_into()
            .expect("read back");
        assert_eq!(back, token, "{text} returns as itself");
    }
}

/// **The controls' corner follows the surfaces' corner** — a share of it, read at every layout.
#[test]
fn the_controls_corner_follows_the_theme() {
    let mut theme = Theme::default();
    let before = theme.px_named("control_radius", DEFAULT_UI_FONT);
    theme.border_radius = RadiusToken::Px(20.0);
    let after = theme.px_named("control_radius", DEFAULT_UI_FONT);
    assert_ne!(before, after);
    assert_eq!(after, Some(20.0 * CONTROL_RADIUS_FRAC));
}

/// **The round corner follows the surfaces' corner and the theme's share**, read when it is drawn.
#[test]
fn the_round_corner_follows_the_theme() {
    let mut theme = Theme {
        border_radius: RadiusToken::Px(4.0),
        ..Theme::default()
    };
    let at_share = |theme: &Theme| theme.px_named("round_radius", DEFAULT_UI_FONT);
    assert_eq!(at_share(&theme), Some(4.0 * theme.round_radius_share));
    theme.round_radius_share /= 2.0;
    assert_eq!(
        at_share(&theme),
        Some(4.0 * theme.round_radius_share),
        "a new share"
    );
    theme.border_radius = RadiusToken::Px(0.0);
    assert_eq!(
        at_share(&theme),
        Some(0.0),
        "a square theme keeps it square"
    );
}

/// **The focus ring's width is read one way**: a step is scaled by its share, a width in pixels is
/// the ring itself — so a width already resolved (a config value written back) is never scaled
/// twice.
#[test]
fn a_focus_width_in_pixels_is_the_ring_and_a_step_takes_its_share() {
    let mut theme = Theme::default();
    let font = DEFAULT_UI_FONT;
    let step = theme.focus_border_width.resolve_in(font, &theme);
    assert_eq!(
        theme.focus_ring_width(font),
        step * theme.focus_border_share
    );
    let resolved = theme.focus_ring_width(font);
    theme.focus_border_width = BorderToken::Px(resolved);
    assert_eq!(
        theme.focus_ring_width(font),
        resolved,
        "a resolved width is not scaled again"
    );
}

/// **`1ch` is one character's width at the widget's own font** — the monospace advance, so a
/// padding of `1ch` leaves room for exactly one more character; written back as it was read.
#[test]
fn a_ch_length_is_one_character_at_the_widgets_font() {
    let theme = Theme::default();
    let one: crate::Space = "1ch".parse().expect("a length");
    assert_eq!(one, crate::Space::Ch(1.0));
    for font in [10.0_f32, 14.0, 20.0] {
        let want = font * crate::font::MONO_ADVANCE_RATIO;
        assert!(
            (one.resolve_in(font, &theme) - want).abs() < 1e-4,
            "at {font}"
        );
    }
    let written = toml::Value::try_from(one).expect("written");
    assert_eq!(written.as_str(), Some("1ch"));
}

/// **`calc(a + b)` and `calc(a - b)` are the sum and difference of two lengths**, each read in its
/// own unit at the widget's own font — CSS `calc()` of two terms, written back as it was read.
#[test]
fn a_calc_is_the_sum_or_difference_of_its_two_lengths() {
    let theme = Theme::default();
    let font = 14.0_f32;
    let step: crate::Space = "2".parse().expect("a step");
    let ch: crate::Space = "1ch".parse().expect("a length");
    for (written, want) in [
        (
            "calc(2 + 1ch)",
            step.resolve_in(font, &theme) + ch.resolve_in(font, &theme),
        ),
        (
            "calc(2 - 1ch)",
            step.resolve_in(font, &theme) - ch.resolve_in(font, &theme),
        ),
        ("calc(4px + 0.5em)", 4.0 + 0.5 * font),
    ] {
        let calc: crate::Space = written.parse().expect(written);
        assert!(
            (calc.resolve_in(font, &theme) - want).abs() < 1e-4,
            "{written}: {} vs {want}",
            calc.resolve_in(font, &theme)
        );
        let back = toml::Value::try_from(calc).expect("written");
        assert_eq!(back.as_str(), Some(written), "read back as written");
    }
}

/// **A calc says its sign with a space each side and keeps to its three shapes** — what CSS
/// requires, so `calc(2+1ch)` (no spaces), a third term, a number after its length and a
/// multiplication inside the parentheses are errors, not a silent guess.
#[test]
fn a_calc_without_spaces_or_with_three_terms_is_an_error() {
    for bad in [
        "calc(2+1ch)",
        "calc(2 + 1ch + 1)",
        "calc(2)",
        "calc(calc(2 + 1) + 1)",
        "calc(9*1em)",
        "calc(1em * 9)",
        "calc(9 * (1em + 2 + 1))",
        "calc(9 * (3 * 1em))",
        "calc(2 * 9 * 1em)",
    ] {
        assert!(bad.parse::<crate::Space>().is_err(), "{bad} is not a calc");
    }
}

/// **A measure written once per size is read at each size** — a button's text padding is its
/// step for that size plus one character, so the variants differ by their steps only.
#[test]
fn a_measure_per_size_is_read_at_each_size() {
    let theme = Theme::default();
    let font = 14.0_f32;
    let by = crate::Space::Theme(crate::measure!(widgets.button.text_padding_x))
        .resolve_by_size(font, &theme);
    let ch = font * crate::font::MONO_ADVANCE_RATIO;
    let step = |s: &str| s.parse::<crate::Space>().expect(s).resolve_in(font, &theme);
    assert!(
        (by.normal - (step("2") + ch)).abs() < 1e-4,
        "normal: {by:?}"
    );
    assert!(
        (by.large - (step("2.5") + ch)).abs() < 1e-4,
        "large: {by:?}"
    );
    assert!((by.small - (step("1") + ch)).abs() < 1e-4, "small: {by:?}");
}

/// **A container step is in rem** — a share of the UI font, so the command palette's three widths
/// follow the font as its text does: at 14 they are 504, 588 and 896 px, at 16 Tailwind's own.
#[test]
fn a_container_step_is_a_share_of_the_ui_font() {
    use crate::{Container, Size, SizeToken};
    let width = |step, font: f32| {
        SizeToken::Step(Size::Container(step))
            .resolve_in(font, &Theme::default().with_root_font(font))
    };
    for (step, at_14, at_16) in [
        (Container::Xl, 504.0, 576.0),
        (Container::Xl2, 588.0, 672.0),
        (Container::Xl5, 896.0, 1024.0),
    ] {
        assert_eq!(width(step, 14.0), at_14, "{step:?} at 14");
        assert_eq!(width(step, 16.0), at_16, "{step:?} at 16");
    }
}

/// **`1lh` is one line of text at the widget's own font** — what a control one line tall says as
/// its least height (CSS `lh`); written back as it was read.
#[test]
fn an_lh_length_is_one_line_at_the_widgets_font() {
    let theme = Theme::default();
    let one: crate::Space = "1lh".parse().expect("a length");
    assert_eq!(one, crate::Space::Lh(1.0));
    for font in [10.0_f32, 14.0, 20.0] {
        let want = font * crate::font::MONO_LINE_RATIO;
        assert!(
            (one.resolve_in(font, &theme) - want).abs() < 1e-4,
            "at {font}"
        );
    }
    let written = toml::Value::try_from(one).expect("written");
    assert_eq!(written.as_str(), Some("1lh"));
}

/// **A calc takes a length a number of times** — `calc(n * a)` and `calc(n * (a ± b))`, the
/// number first: nine dots and the gaps between them. Each shape resolves, at each size, and is
/// written back as it was read.
#[test]
fn a_calc_takes_a_length_or_a_sum_a_number_of_times() {
    let theme = Theme::default();
    let font = 14.0_f32;
    let step: crate::Space = "2".parse().expect("a step");
    let pitch = 0.8 * font + step.resolve_in(font, &theme);
    for (written, want) in [
        ("calc(9 * 1em)", 9.0 * font),
        ("calc(9 * (0.8em + 2))", 9.0 * pitch),
        (
            "calc(0.5 * (0.8em - 2))",
            0.5 * (0.8 * font - step.resolve_in(font, &theme)),
        ),
    ] {
        let calc: crate::Space = written.parse().expect(written);
        assert!(
            (calc.resolve_in(font, &theme) - want).abs() < 1e-4,
            "{written}: {} vs {want}",
            calc.resolve_in(font, &theme)
        );
        assert!(
            (calc.resolve_by_size(font, &theme).normal - want).abs() < 1e-4,
            "{written} at a size"
        );
        let back = toml::Value::try_from(calc).expect("written");
        assert_eq!(back.as_str(), Some(written), "read back as written");
    }
    let built = crate::Space::Calc(
        crate::Calc::add(crate::Term::Em(0.8), crate::Term::Step(crate::Spacing::S2)).times(9.0),
    );
    assert_eq!(
        built,
        "calc(9 * (0.8em + 2))".parse().expect("the same calc")
    );
}
