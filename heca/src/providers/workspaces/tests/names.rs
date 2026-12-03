//! Display-name filtering on the retained sidebar tree.

use super::*;
use heca_core::runtime::{PaneRuntime, ProcessStatus};
use heca_grid_ui::builders::Parent;
use heca_grid_ui::{DrawCommand, Flex};

#[test]
fn a_retained_sidebar_filters_short_names_and_publishes_a_quiet_program_without_rebuilding() {
    let tree = testing::tree();
    let mut fx = testing::Fixture::default();
    let pane = PaneId(1);
    let mut runtime = PaneRuntime {
        program: Some("zsh".into()),
        ..Default::default()
    };
    fx.store.panes.set_runtime(pane, &runtime, None);
    let root = {
        let (seams, mut reg) = fx.split("left");
        DockView {
            tree: &tree,
            scroll: heca_reactive::signal(0.0),
        }
        .build(&seams, &mut reg)
    };
    let mut root = Flex::column().child(root);
    let words = |root: &mut Flex| {
        crate::chrome::paint_chrome_root(root, 340.0, 800.0, &fx.theme)
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Text(text) => Some(text.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(words(&mut root).iter().any(|text| text == "zsh"));
    for command in ["ls", "cd"] {
        runtime.program = Some(command.into());
        runtime.status = ProcessStatus::Running;
        fx.store.panes.set_runtime(pane, &runtime, None);
        let text = words(&mut root);
        assert!(text.iter().any(|text| text == "zsh"));
        assert!(!text.iter().any(|text| text == command));
        runtime.status = ProcessStatus::Success;
        fx.store.panes.set_runtime(pane, &runtime, None);
        runtime.program = Some("zsh".into());
        fx.store.panes.set_runtime(pane, &runtime, None);
        assert_eq!(fx.store.panes.next_name_update(), None);
    }
    runtime.program = Some("nvim".into());
    runtime.status = ProcessStatus::Running;
    fx.store.panes.set_runtime(pane, &runtime, None);
    let due = fx.store.panes.next_name_update().unwrap();
    fx.store.panes.advance_names(due);
    assert!(words(&mut root).iter().any(|text| text == "Neovim"));
    runtime.program = Some("zsh".into());
    runtime.status = ProcessStatus::Success;
    fx.store.panes.set_runtime(pane, &runtime, None);
    assert!(words(&mut root).iter().any(|text| text == "zsh"));
}

/// **The card's pip follows the pane's process** — a command that fails turns it to the theme's
/// danger colour, and the next one that succeeds turns it back, with the tree never rebuilt.
#[test]
fn a_cards_pip_follows_the_panes_process_without_rebuilding() {
    let tree = testing::tree();
    let mut fx = testing::Fixture::default();
    let pane = PaneId(1);
    let mut runtime = PaneRuntime {
        program: Some("zsh".into()),
        ..Default::default()
    };
    fx.store.panes.set_runtime(pane, &runtime, None);
    let root = {
        let (seams, mut reg) = fx.split("left");
        DockView {
            tree: &tree,
            scroll: heca_reactive::signal(0.0),
        }
        .build(&seams, &mut reg)
    };
    let mut root = Flex::column().child(root);
    let danger = fx.theme.colors.danger;
    let lit = |root: &mut Flex| {
        crate::chrome::paint_chrome_root(root, 340.0, 800.0, &fx.theme)
            .iter()
            .any(|command| matches!(command, DrawCommand::Rect(r) if r.fill == danger))
    };
    assert!(!lit(&mut root), "a quiet pane has no danger pip");
    runtime.status = ProcessStatus::Error;
    fx.store.panes.set_runtime(pane, &runtime, None);
    assert!(lit(&mut root), "a failed command turns the pip to danger");
    runtime.status = ProcessStatus::Success;
    fx.store.panes.set_runtime(pane, &runtime, None);
    assert!(!lit(&mut root), "the next success turns it back");
}

/// **A card's lines read the pane themselves** — the line for the folder is kept while the pane
/// moves to another folder, and shows the new one: what a line says comes from the pane, never
/// from a copy taken when the line was made.
#[test]
fn a_kept_card_line_shows_the_panes_new_folder() {
    let tree = testing::tree();
    let mut fx = testing::Fixture::default();
    let pane = PaneId(1);
    let mut runtime = PaneRuntime {
        program: Some("zsh".into()),
        cwd: Some("/work/first-folder".into()),
        ..Default::default()
    };
    fx.store.panes.set_runtime(pane, &runtime, None);
    let root = {
        let (seams, mut reg) = fx.split("left");
        DockView {
            tree: &tree,
            scroll: heca_reactive::signal(0.0),
        }
        .build(&seams, &mut reg)
    };
    let mut root = Flex::column().child(root);
    let says = |root: &mut Flex, folder: &str| {
        crate::chrome::paint_chrome_root(root, 340.0, 800.0, &fx.theme)
            .iter()
            .any(|command| matches!(command, DrawCommand::Text(text) if text.text.contains(folder)))
    };
    assert!(says(&mut root, "first-folder"), "the folder it starts in");
    runtime.cwd = Some("/work/second-folder".into());
    fx.store.panes.set_runtime(pane, &runtime, None);
    assert_eq!(
        (
            says(&mut root, "second-folder"),
            says(&mut root, "first-folder")
        ),
        (true, false),
        "the same card, the new folder"
    );
}
