//! **A reloaded theme re-measures a widget that was built once** — a widget's own measures (its
//! size, padding, font scale) are the theme's, read at every layout, never copied into it when it
//! is made.

use heca_grid_ui::prelude::*;
use heca_grid_ui::style::Space;
use heca_grid_ui::widgets::{Badge, Label, Panel, Spinner, StatusDot};
use heca_grid_ui::{Component, DotStatus, LayoutEngine, Size, Theme};

const VIEWPORT: Size = Size::new(800.0, 600.0);

fn lay_out(root: &mut dyn Component, theme: &Theme) {
    LayoutEngine::new().theme(theme).compute(root, VIEWPORT);
}

/// **A size by name** (`Length::theme`): a spinner built under one theme takes the size the
/// reloaded theme gives it.
#[test]
fn a_spinner_takes_the_size_of_the_reloaded_theme() {
    let mut spinner = Spinner::new();
    let theme = Theme::default();
    lay_out(&mut spinner, &theme);
    let before = spinner.base().bounds.size.w;

    let mut reloaded = Theme::default();
    reloaded.colors.widgets.spinner.size = Space::Px(2.0 * before as f32);
    lay_out(&mut spinner, &reloaded);
    assert_eq!(spinner.base().bounds.size.w, 2.0 * before);
}

/// **A space by name** (`Space::theme`) that is a step: a panel's padding follows both a reloaded
/// measure and a reloaded rhythm.
#[test]
fn a_panels_padding_follows_the_reloaded_theme() {
    let mut panel = Panel::new().child(Label::new("body").area("body"));
    let inset = |panel: &Panel| {
        let body = heca_grid_ui::area(panel, "body").expect("the panel's body");
        body.base().bounds.loc.x - panel.base().bounds.loc.x
    };
    let theme = Theme::default();
    lay_out(&mut panel, &theme);
    let before = inset(&panel);
    assert!(before > 0.0, "a padding at all: {before}");

    let mut wider = Theme::default();
    wider.colors.widgets.panel.padding = Space::Px(3.0 * before as f32);
    lay_out(&mut panel, &wider);
    assert_eq!(inset(&panel), 3.0 * before, "the reloaded measure");

    // The step the panel's padding is on, whichever the theme gives it.
    let Space::Step(step) = theme.colors.widgets.panel.padding else {
        panic!("the panel's padding is a step");
    };
    let mut airier = Theme::default();
    airier
        .colors
        .spacing
        .set(step, 2.0 * theme.colors.spacing.px(step));
    lay_out(&mut panel, &airier);
    assert!(
        (inset(&panel) - 2.0 * before).abs() <= 1.0,
        "the reloaded rhythm: {before} → {}",
        inset(&panel)
    );
}

/// **A text step by name** (`TextToken::theme`): a badge's text size is the reloaded theme's.
#[test]
fn a_badge_takes_the_text_size_of_the_reloaded_theme() {
    let mut badge = Badge::new("3");
    let theme = Theme::default();
    lay_out(&mut badge, &theme);
    let before = badge.base().font;

    let mut reloaded = Theme::default();
    reloaded.colors.widgets.badge.font_size =
        heca_theme::TextToken::Step(heca_theme::TextSize::Xl2);
    lay_out(&mut badge, &reloaded);
    assert!(
        (badge.base().font - 2.4 * before).abs() < 0.01, // 2xs 10 → 2xl 24
        "{before} → {}",
        badge.base().font
    );
}

/// **A measure read while re-measuring**: a status dot's size is the reloaded theme's.
#[test]
fn a_status_dot_takes_the_size_of_the_reloaded_theme() {
    let mut dot = StatusDot::new(DotStatus::Online);
    let theme = Theme::default();
    lay_out(&mut dot, &theme);
    let before = dot.base().bounds.size.w;

    let mut reloaded = Theme::default();
    reloaded.colors.widgets.status_dot.dot_em = 2.0 * theme.colors.widgets.status_dot.dot_em;
    lay_out(&mut dot, &reloaded);
    assert!(
        (dot.base().bounds.size.w - 2.0 * before).abs() <= 1.0,
        "{before} → {}",
        dot.base().bounds.size.w
    );
}

/// **A misspelt theme name is an error, never a silent nothing** — told in a debug build and in
/// every test, naming it (D12's rule for an action's name).
#[test]
#[should_panic(expected = "widgets.spinner.sise")]
fn a_misspelt_size_name_is_told() {
    use heca_grid_ui::Length;
    let mut flex = heca_grid_ui::widgets::Flex::row().width(Length::theme("widgets.spinner.sise"));
    lay_out(&mut flex, &Theme::default());
}

#[test]
#[should_panic(expected = "widgets.badge.font_sise")]
fn a_misspelt_text_name_is_told() {
    let mut label =
        Label::new("a").font_size(heca_theme::TextToken::theme("widgets.badge.font_sise"));
    lay_out(&mut label, &Theme::default());
}

#[test]
#[should_panic(expected = "widgets.panel.paddin")]
fn a_misspelt_space_name_is_told() {
    let mut flex = heca_grid_ui::widgets::Flex::row().gap(Space::theme("widgets.panel.paddin"));
    lay_out(&mut flex, &Theme::default());
}
