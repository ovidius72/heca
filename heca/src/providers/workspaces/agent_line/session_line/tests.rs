//! [`SessionLine`](super::SessionLine)'s tests: laid out and painted, read from what was drawn.

use super::*;
use crate::components::testing::{assert_live_line, text_runs};
use heca_grid_ui::Theme;
use heca_grid_ui::widgets::Label;

/// **A clock glyph, then the title — stepped in like the pane's other lines.**
#[test]
fn a_clock_then_the_title_stepped_in() {
    let mut row = Flex::column()
        .child(Label::new("pane"))
        .child(SessionLine::new("Actual session"));
    let runs = text_runs(&mut row, 300.0, &Theme::default());
    let find = |text: &str| runs.iter().find(|t| t.text == text).expect(text);
    let (name, title) = (find("pane"), find("Actual session"));
    let clock = runs
        .iter()
        .find(|t| t.text != "pane" && t.text != "Actual session")
        .expect("the clock glyph");
    assert!(
        clock.rect.loc.x > name.rect.loc.x,
        "stepped in: {:?}",
        clock.rect
    );
    assert!(
        title.rect.loc.x >= clock.rect.loc.x + clock.rect.size.w,
        "the title after the clock"
    );
}

/// **A narrow sidebar cuts the title and keeps the clock whole.**
#[test]
fn a_narrow_line_cuts_the_title_and_keeps_the_clock() {
    let long = "a session title far too long for a narrow sidebar";
    let mut row = Flex::column().width(120).child(SessionLine::new(long));
    let runs = text_runs(&mut row, 120.0, &Theme::default());
    let title = runs
        .iter()
        .find(|t| t.text.starts_with('a'))
        .expect("the title");
    assert_ne!(title.text, long, "cut");
    assert!(
        title.rect.loc.x + title.rect.size.w <= 120.5,
        "inside: {:?}",
        title.rect
    );
    let clock = runs
        .iter()
        .find(|t| !t.text.starts_with('a'))
        .expect("the clock");
    let whole = text_runs(
        &mut Flex::column().child(SessionLine::new("x")),
        300.0,
        &Theme::default(),
    )
    .into_iter()
    .find(|t| t.text != "x")
    .expect("the clock at ease");
    assert_eq!(
        clock.rect.size.w, whole.rect.size.w,
        "the clock is not squeezed"
    );
}

#[test]
fn an_empty_title_hides_the_line_and_its_gap_until_one_arrives() {
    assert_live_line(SessionLine::new);
}
