//! **A pane's border is as thick as it is told** — by `.border_width(w)`, whatever its frame, and by
//! `.active_border_width(w)` while it is the active pane. Only a pane that names no width follows
//! the theme.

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
    let theme = Theme::default().colors.border_width;
    assert_eq!(border_widths(Pane::new().bordered()), vec![theme]);
}

/// **The active pane wears its own width and colour, followed in place.** Nothing is rebuilt when
/// the pane becomes active or stops being: the value it follows changes, and its frame with it.
#[test]
fn an_active_pane_draws_its_active_width_and_colour_and_glows() {
    use heca_grid_ui::reactive::{SignalUpdate, signal};
    const LIT: Color = Color::rgb(0, 200, 0);
    let active = signal(false);
    let mut pane = Pane::new()
        .bordered()
        .border_color(RED)
        .border_width(1.0)
        .active_border_color(LIT)
        .active_border_width(4.0)
        .active_glow(10.0, 0.5)
        .active(active);
    let frame = |pane: &mut Pane| {
        heca_grid_ui::Component::tick(pane, 0.0);
        LayoutEngine::new().compute(pane, Size::new(200.0, 100.0));
        let scene = common::paint_via_child(pane, &Theme::default());
        scene
            .iter()
            .find_map(|c| match c {
                DrawCommand::Rect(r) => r
                    .border
                    .map(|b| (b.width, b.color, r.glow.is_some_and(|g| g.color == LIT))),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(
        frame(&mut pane),
        (1.0, RED, false),
        "at rest: no lit glow (the theme's rest halo may stay)"
    );
    active.set(true);
    assert_eq!(frame(&mut pane), (4.0, LIT, true), "active");
    assert_eq!(
        heca_grid_ui::Component::base(&pane).style.visual.accent,
        Some(LIT)
    );
    active.set(false);
    assert_eq!(frame(&mut pane), (1.0, RED, false), "at rest again");
}
