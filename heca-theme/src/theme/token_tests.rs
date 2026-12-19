use super::*;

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
