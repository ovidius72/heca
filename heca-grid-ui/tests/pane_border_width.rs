//! **A pane's border is as thick as it is told** — by `.border_width(w)`, whatever its frame and
//! whatever its state: the active pane is told apart by colour and glow, never by width. Only a pane
//! that names no width follows the theme.

mod common;

use heca_grid_ui::prelude::*;
use heca_grid_ui::{Color, DrawCommand, LayoutEngine, Size, Theme};

/// The widths of every border the pane paints.
fn border_widths(pane: Pane) -> Vec<f32> {
    let mut root = pane;
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 100.0));
    common::paint_via_child(&root, &Theme::default())
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Rect(r) => r.border.map(|b| b.width),
            _ => None,
        })
        .collect()
}

const RED: Color = Color::rgb(200, 0, 0);

#[test]
fn a_bordered_pane_draws_the_width_it_names() {
    assert_eq!(
        border_widths(Pane::new().bordered().border_color(RED).border_width(6.0)),
        vec![6.0]
    );
}

#[test]
fn a_bracketed_pane_draws_its_line_at_the_width_it_names() {
    let widths = border_widths(Pane::new().bracketed().border_color(RED).border_width(6.0));
    // The dim line runs at the width named; the bright corners are drawn thicker than it.
    assert_eq!(widths.first(), Some(&6.0));
    assert!(widths[1..].iter().all(|w| *w > 6.0), "{widths:?}");
}

#[test]
fn a_pane_that_names_no_width_follows_the_theme() {
    let theme = Theme::default().border_width();
    assert_eq!(border_widths(Pane::new().bordered()), vec![theme]);
}

/// **The active pane wears its own colour and glow at the same width, followed in place.** Nothing
/// is rebuilt when the pane becomes active or stops being: the value it follows changes, and its
/// frame's colour with it.
#[test]
fn an_active_pane_draws_its_active_colour_and_glows_at_the_same_width() {
    use heca_reactive::{SignalUpdate, signal};
    const LIT: Color = Color::rgb(0, 200, 0);
    let active = signal(false);
    let mut pane = Pane::new()
        .bordered()
        .border_color(RED)
        .border_width(1.0)
        .active_border_color(LIT)
        .active_glow(10.0, 0.5)
        .current(active)
        // What it holds is tinted with its colour: a frame inside that names none takes it.
        .child(Pane::new().bracketed().width(80.0).height(40.0));
    let tinted = |pane: &mut Pane| {
        LayoutEngine::new().compute(pane, Size::new(200.0, 100.0));
        common::paint_via_child(pane, &Theme::default())
            .iter()
            .filter(
                |c| matches!(c, DrawCommand::Rect(r) if r.border.is_some_and(|b| b.color == LIT)),
            )
            .count()
    };
    let frame = |pane: &mut Pane| {
        LayoutEngine::new().compute(pane, Size::new(200.0, 100.0));
        let scene = common::paint_via_child(pane, &Theme::default());
        scene
            .iter()
            // Its own frame lands over what it holds, so it is the last one drawn.
            .filter_map(|c| match c {
                DrawCommand::Rect(r) => r
                    .border
                    .map(|b| (b.width, b.color, r.glow.is_some_and(|g| g.color == LIT))),
                _ => None,
            })
            .last()
            .unwrap()
    };
    assert_eq!(
        frame(&mut pane),
        (1.0, RED, false),
        "at rest: no lit glow (the theme's rest halo may stay)"
    );
    active.set(true);
    assert_eq!(
        frame(&mut pane),
        (1.0, LIT, true),
        "active: the same width, lit"
    );
    assert!(tinted(&mut pane) > 1, "and what it holds takes its colour");
    active.set(false);
    assert_eq!(frame(&mut pane), (1.0, RED, false), "at rest again");
    assert_eq!(tinted(&mut pane), 0, "and what it holds lets the colour go");
}
