//! [`SessionLine`](super::SessionLine)'s tests: laid out and painted, read from what was drawn.

use super::*;
use heca_grid_ui::scene::TextCmd;
use heca_grid_ui::widgets::Label;
use heca_grid_ui::{DrawCommand, FrameWalk as _, LayoutEngine, PaintCx, Scene, Size, Theme};
use heca_reactive::{SignalUpdate as _, signal};

/// Lay `root` out `width` wide, paint it, and return every run of text drawn.
fn painted(root: &mut Flex, width: f64) -> Vec<TextCmd> {
    LayoutEngine::new()
        .base_font(15.0)
        .compute(root, Size::new(width, 200.0));
    let theme = Theme::default();
    let mut scene = Scene::new();
    heca_grid_ui::paint_widget(root, &mut PaintCx::new(&mut scene, &theme));
    scene
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCommand::Text(t) if !t.text.is_empty() => Some(t.clone()),
            _ => None,
        })
        .collect()
}

/// **A clock glyph, then the title — stepped in like the pane's other lines.**
#[test]
fn a_clock_then_the_title_stepped_in() {
    let mut row = Flex::column()
        .child(Label::new("pane"))
        .child(SessionLine::new("Actual session"));
    let runs = painted(&mut row, 300.0);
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
    let mut row = Flex::column().child(SessionLine::new(long));
    let runs = painted(&mut row, 120.0);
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
    let whole = painted(&mut Flex::column().child(SessionLine::new("x")), 300.0)
        .into_iter()
        .find(|t| t.text != "x")
        .expect("the clock at ease");
    assert_eq!(
        clock.rect.size.w, whole.rect.size.w,
        "the clock is not squeezed"
    );
}

/// **Nothing to say, nothing shown — and no gap spent on it**; a title that arrives later shows
/// the line in place, and the line follows it.
#[test]
fn an_empty_title_hides_the_line_and_its_gap_until_one_arrives() {
    let title = signal(String::new());
    let mut alone = Flex::column().gap(Spacing::S2).child(Label::new("pane"));
    let mut row = Flex::column()
        .gap(Spacing::S2)
        .child(Label::new("pane"))
        .child(SessionLine::new(title));
    painted(&mut alone, 300.0);
    assert_eq!(painted(&mut row, 300.0).len(), 1, "only the name");
    assert_eq!(
        row.base().bounds.size.h,
        alone.base().bounds.size.h,
        "no room, no gap"
    );

    title.set("First".into());
    row.tick(0.0);
    assert!(painted(&mut row, 300.0).iter().any(|t| t.text == "First"));
    title.set("Second".into());
    row.tick(0.0);
    assert!(
        painted(&mut row, 300.0).iter().any(|t| t.text == "Second"),
        "follows"
    );
}
