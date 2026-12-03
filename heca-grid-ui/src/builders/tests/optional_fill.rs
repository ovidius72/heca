//! **A fill that is only sometimes there is written with no branch round it** — `.background(..)`
//! takes an `Option`, and `None` leaves the widget as it was.

use crate::Color;
use crate::builders::StyleExt;
use crate::component::Component;
use crate::style::Fill;
use crate::widgets::Pane;

const RED: Color = Color::rgb(255, 0, 0);

#[test]
fn some_fill_paints_with_it() {
    let pane = Pane::new().background(Some(RED));
    assert_eq!(pane.base().style.visual.fill, Some(RED));
}

#[test]
fn no_fill_leaves_the_background_as_it_was() {
    let pane = Pane::new().background(RED).background(None::<Color>);
    assert_eq!(pane.base().style.visual.fill, Some(RED));
}

#[test]
fn a_theme_fill_in_an_option_follows_the_theme() {
    let pane = Pane::new().background(Some(Fill::theme("surface")));
    assert_eq!(
        pane.base().style.visual.fill_theme,
        Some(Fill::theme("surface"))
    );
}
