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

#[test]
fn replacing_a_live_fill_discards_even_its_pending_change() {
    use crate::{
        Size, Theme,
        runtime::{WindowFrame, WindowTree},
    };
    use heca_reactive::{SignalUpdate, signal};
    let first = signal(Some(RED));
    let second = signal(Some(Fill::theme("surface")));
    let pane = Pane::new().background(first);
    first.set(None);
    let mut window = WindowTree::new(pane.background(second), Theme::default());
    let size = Size::new(320.0, 200.0);
    window.frame(size, 0.0);
    assert_eq!(
        window.tree().base().style.visual.fill_theme,
        Some(Fill::theme("surface"))
    );
    second.set(None);
    first.set(Some(RED));
    window.frame(size, 0.0);
    let style = &window.tree().base().style.visual;
    assert_eq!((style.fill, style.fill_theme), (None, None));
}

#[test]
fn withdrawing_a_beside_filter_keeps_an_independent_onto_target() {
    use crate::{
        DragExt, Size, Theme,
        runtime::{WindowFrame, WindowTree},
    };
    use heca_reactive::{SignalUpdate, signal};
    let beside = signal(Some(["column"]));
    let mut window = WindowTree::new(
        Pane::new().accepts(["tab"]).accepts_beside(beside),
        Theme::default(),
    );
    window.frame(Size::new(320.0, 200.0), 0.0);
    assert!(!window.tree().lands_onto(Some("column")));
    beside.set(None);
    window.frame(Size::new(320.0, 200.0), 0.0);
    assert!(window.tree().is_drop_target() && window.tree().accepts_drag(Some("tab")));
    assert!(!window.tree().accepts_drag(Some("column")));
}
