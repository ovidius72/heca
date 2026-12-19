//! [`TaskLine`](super::TaskLine)'s tests: laid out and painted, read from what was drawn.

use super::*;
use heca_grid_ui::scene::TextCmd;
use heca_grid_ui::style::Spacing;
use heca_grid_ui::widgets::Label;
use heca_grid_ui::{DrawCommand, FrameWalk as _, LayoutEngine, PaintCx, Scene, Size, Theme};
use heca_reactive::{SignalUpdate as _, signal};

/// Lay `root` out 300px wide, paint it, and return every run of text drawn.
fn painted(root: &mut Flex) -> Vec<TextCmd> {
    LayoutEngine::new()
        .base_font(15.0)
        .compute(root, Size::new(300.0, 200.0));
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

/// **The task is written dimmed and stepped in like the pane's other lines.**
#[test]
fn the_task_is_dimmed_and_stepped_in() {
    let mut row = Flex::column()
        .child(Label::new("pane"))
        .child(TaskLine::new("Review parser"));
    let runs = painted(&mut row);
    let name = runs.iter().find(|t| t.text == "pane").expect("the name");
    let task = runs
        .iter()
        .find(|t| t.text == "Review parser")
        .expect("the task");
    // The theme's muted text, as any muted label draws it.
    let mut muted = Flex::column().child(Label::new("muted").muted(true));
    let muted = painted(&mut muted)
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

/// **Nothing reported, nothing shown — and no gap spent on it**; a task that arrives later shows
/// the line in place, and the line follows it.
#[test]
fn an_empty_task_hides_the_line_and_its_gap_until_one_arrives() {
    let task = signal(String::new());
    let mut alone = Flex::column().gap(Spacing::S2).child(Label::new("pane"));
    let mut row = Flex::column()
        .gap(Spacing::S2)
        .child(Label::new("pane"))
        .child(TaskLine::new(task));
    painted(&mut alone);
    assert_eq!(painted(&mut row).len(), 1, "only the name");
    assert_eq!(
        row.base().bounds.size.h,
        alone.base().bounds.size.h,
        "no room, no gap"
    );

    task.set("Review parser".into());
    row.tick(0.0);
    assert!(painted(&mut row).iter().any(|t| t.text == "Review parser"));
    task.set("Write tests".into());
    row.tick(0.0);
    assert!(
        painted(&mut row).iter().any(|t| t.text == "Write tests"),
        "follows the report"
    );
}
