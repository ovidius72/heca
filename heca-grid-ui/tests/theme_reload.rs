//! **A reloaded theme re-measures a widget that was built once** — a widget's own measures (its
//! size, padding, font scale) are the theme's, read at every layout, never copied into it when it
//! is made.

use heca_grid_ui::prelude::*;
use heca_grid_ui::style::Space;
use heca_grid_ui::widgets::{Card, Label, Panel, Spinner, StatusDot};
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
        .set_px(step, 2.0 * theme.colors.spacing.px(step, theme.font_size()));
    lay_out(&mut panel, &airier);
    assert!(
        (inset(&panel) - 2.0 * before).abs() <= 1.0,
        "the reloaded rhythm: {before} → {}",
        inset(&panel)
    );
}

/// **A text step by name** (`TextToken::theme`): a card's title is drawn at the reloaded theme's
/// size.
#[test]
fn a_card_title_takes_the_text_size_of_the_reloaded_theme() {
    let title_size = |card: &mut Card, theme: &Theme| {
        lay_out(card, theme);
        let mut scene = heca_grid_ui::Scene::new();
        heca_grid_ui::paint_widget(card, &mut heca_grid_ui::PaintCx::new(&mut scene, theme));
        scene
            .iter()
            .find_map(|cmd| match cmd {
                heca_grid_ui::DrawCommand::Text(t) if t.text == "Title" => Some(t.size),
                _ => None,
            })
            .expect("the title is drawn")
    };
    let mut card = Card::new("Title");
    let before = title_size(&mut card, &Theme::default());

    let mut reloaded = Theme::default();
    reloaded.colors.widgets.card.title_size =
        heca_theme::TextToken::Step(heca_theme::TextSize::Xl2);
    let after = title_size(&mut card, &reloaded);
    assert!(after > before, "{before} → {after}");
}

/// **A measure read while re-measuring**: a status dot's size is the reloaded theme's.
#[test]
fn a_status_dot_takes_the_size_of_the_reloaded_theme() {
    let mut dot = StatusDot::new(DotStatus::Online);
    let theme = Theme::default();
    lay_out(&mut dot, &theme);
    let before = dot.base().bounds.size.w;

    let mut reloaded = Theme::default();
    reloaded.colors.widgets.status_dot.size = match theme.colors.widgets.status_dot.size {
        heca_theme::SizeToken::Em(share) => heca_theme::SizeToken::Em(2.0 * share),
        other => panic!("the dot is sized in em, got {other:?}"),
    };
    lay_out(&mut dot, &reloaded);
    assert!(
        (dot.base().bounds.size.w - 2.0 * before).abs() <= 1.0,
        "{before} → {}",
        dot.base().bounds.size.w
    );
}

/// **A theme measure written in code is checked by the compiler** — a misspelt field, or one that is
/// a time, does not build (the `compile_fail` examples on `measure!`). What arrives as text — a
/// theme file, a description — is checked by the one parser: a time's name is never a measure's,
/// so it cannot be held as one and resolve to nothing.
#[test]
fn a_times_name_is_not_a_measures_name() {
    assert!(
        "widgets.button.hover_duration"
            .parse::<heca_theme::SizeToken>()
            .is_err(),
        "a time read as a measure would resolve to nothing"
    );
    assert!(
        "widgets.toggle.track_width"
            .parse::<heca_theme::SizeToken>()
            .is_ok(),
        "a measure's own name reads"
    );
}
