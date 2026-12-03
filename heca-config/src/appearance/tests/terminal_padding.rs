//! `[appearance.terminal] padding*` — how the terminal's text is held in from its frame.

use super::super::*;
use heca_theme::Padding;

const FONT: f32 = 16.0;

fn padding_of(cfg: &AppearanceConfig) -> Padding {
    cfg.terminal
        .effective_terminal_padding(&crate::theme::Theme::default(), FONT)
}

/// **Unset, the terminal keeps the theme's own measure** (`widgets.terminal.padding`, 4 px) — the
/// air a pane used to give every content, now the terminal's.
#[test]
fn padding_defaults_to_the_theme_measure() {
    let theme = crate::theme::Theme::default();
    let measure = f64::from(theme.widgets.terminal.padding.resolve_in(FONT, &theme));
    assert_eq!(measure, 4.0);
    assert_eq!(
        padding_of(&AppearanceConfig::default()),
        Padding {
            top: measure,
            bottom: measure,
            left: measure,
            right: measure,
        }
    );
}

#[test]
fn a_unified_padding_reaches_every_side() {
    let cfg: AppearanceConfig =
        toml::from_str("[terminal]\npadding = 6.0\n").expect("terminal padding toml should parse");
    let p = padding_of(&cfg);
    assert_eq!(
        (p.top, p.bottom, p.left, p.right),
        (6.0, 6.0, 6.0, 6.0),
        "`padding` holds the grid in from all four sides"
    );
}

#[test]
fn a_side_overrides_the_unified_value() {
    let cfg: AppearanceConfig =
        toml::from_str("[terminal]\npadding = 6.0\npadding_top = 12.0\npadding_left = 0.0\n")
            .expect("terminal side-padding toml should parse");
    let p = padding_of(&cfg);
    assert_eq!(
        (p.top, p.bottom, p.left, p.right),
        (12.0, 6.0, 0.0, 6.0),
        "a written side decides that side alone"
    );
}

#[test]
fn negative_padding_is_refused() {
    let cfg: AppearanceConfig =
        toml::from_str("[terminal]\npadding = -3.0\npadding_right = -1.5\n")
            .expect("negative terminal padding toml should parse");
    assert_eq!(
        padding_of(&cfg),
        Padding {
            top: 0.0,
            bottom: 0.0,
            left: 0.0,
            right: 0.0,
        },
        "clamped at 0 — the grid cannot crop into the frame"
    );
}
