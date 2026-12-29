//! [`TaskLine`](super::TaskLine)'s tests: laid out and painted, read from what was drawn.

use super::*;
use crate::components::testing::{assert_live_line, text_runs};
use heca_grid_ui::Theme;
use heca_grid_ui::widgets::Label;

/// **The task is written dimmed and stepped in like the pane's other lines.**
#[test]
fn the_task_is_dimmed_and_stepped_in() {
    let mut row = Flex::column()
        .child(Label::new("pane"))
        .child(TaskLine::new("Review parser"));
    let runs = text_runs(&mut row, 300.0, &Theme::default());
    let name = runs.iter().find(|t| t.text == "pane").expect("the name");
    let task = runs
        .iter()
        .find(|t| t.text == "Review parser")
        .expect("the task");
    // The theme's muted text, as any muted label draws it.
    let mut muted = Flex::column().child(Label::new("muted").muted(true));
    let muted = text_runs(&mut muted, 300.0, &Theme::default())
        .into_iter()
        .find(|t| t.text == "muted")
        .expect("the muted label")
        .color;
    assert_ne!(muted, name.color, "the theme tells muted text apart");
    assert_eq!(task.color, muted, "dimmed");
    assert!(
        task.rect.loc.x > name.rect.loc.x,
        "stepped in: {} vs {}",
        task.rect.loc.x,
        name.rect.loc.x
    );
}

#[test]
fn an_empty_task_hides_the_line_and_its_gap_until_one_arrives() {
    assert_live_line(TaskLine::new);
}
