//! The terminal component's tests, by what they test; the fixtures they share are here.

use super::super::input::{Cell as GridCell, Grid, Seams, TerminalCommand};
use super::super::model::TerminalId;
use super::super::testing::{header_above, laid_out_in, recording};
use super::super::viewport::{ScrollTarget, Viewport};
use super::*;
use heca_config::appearance::ScrollbarVisibility;
use heca_grid_ui::component::{Event, Handled};
use heca_grid_ui::event::PointerButton;
use heca_grid_ui::scene::{DrawCommand, HostDraw, Scene};
use heca_grid_ui::theme::Theme;

mod controls;
mod declarations;
mod drawn;
mod grid;
mod handle;
mod layout;
mod links;
mod modal;
mod paging;
mod pointer;
mod typing;
mod zoom;

/// Seams that ignore input, for terminal 7 owned by pane 3 — for tests of the scrollback
/// controls, which name their actions from it.
fn seams() -> Seams {
    Seams {
        scroll: ScrollTarget {
            pane: Some(heca_core::layout::PaneId(3)),
            terminal: super::super::TerminalId(7),
        },
        input: Box::new(|_| {}),
        command: Box::new(|_, _| {}),
    }
}

fn scrolled(offset: usize) -> Viewport {
    Viewport {
        rows: 24,
        scrollback_rows: 124,
        offset,
        scrollbar: ScrollbarVisibility::WhenNeeded,
        badge: true,
        cell: (10.0, 20.0),
        top_stable_row: 0,
        match_alpha: 64,
        current_match_alpha: 150,
        nominal_cell: (10.0, 20.0),
        open_link_modifier: heca_config::theme::ModifierKey::Super,
    }
}

fn painted(root: &dyn heca_grid_ui::Component) -> Scene {
    let theme = Theme::default();
    let mut scene = Scene::new();
    heca_grid_ui::paint_child(root, &mut PaintCx::new(&mut scene, &theme));
    scene
}

fn chip(scene: &Scene) -> Option<Rectangle> {
    scene.iter().find_map(|c| match c {
        DrawCommand::Text(t) if t.text.ends_with("above") => Some(t.rect),
        _ => None,
    })
}

/// A clicked terminal with an owner listening, ready to be typed into.
fn focused_terminal() -> (heca_grid_ui::WidgetModel, Rc<RefCell<Vec<TerminalInput>>>) {
    let (seams, said) = recording();
    let t = Terminal::unbound();
    t.bind(seams);
    t.show(&scrolled(0));
    let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(t.clone()), 300.0, 200.0);
    let _ = painted(root.as_ref());
    let at = heca_grid_ui::Point::new(45.0, 61.0);
    heca_grid_ui::dispatch(
        root.as_mut(),
        &Event::pointer_pressed(at, PointerButton::Left),
    );
    said.borrow_mut().clear();
    (root, said)
}

/// What the pointer said, without the grid the terminal also asks for on its first layout.
fn pointer_input(said: &Rc<RefCell<Vec<TerminalInput>>>) -> Vec<TerminalInput> {
    said.borrow()
        .iter()
        .filter(|i| !matches!(i, TerminalInput::Resize(_)))
        .cloned()
        .collect()
}

fn grids(said: &Rc<RefCell<Vec<TerminalInput>>>) -> Vec<Grid> {
    said.borrow()
        .iter()
        .filter_map(|i| match i {
            TerminalInput::Resize(g) => Some(*g),
            _ => None,
        })
        .collect()
}

/// **The key that opens a link is the one the viewport says** — the user's choice, followed from
/// the one value the terminal is shown, not a copy kept beside it.
#[test]
fn the_key_that_opens_a_link_is_the_one_the_viewport_names() {
    let t = Terminal::unbound();
    t.show(&Viewport {
        open_link_modifier: heca_config::theme::ModifierKey::Alt,
        ..scrolled(0)
    });
    let alt = heca_grid_ui::Modifiers {
        alt: true,
        ..Default::default()
    };
    let meta = heca_grid_ui::Modifiers {
        meta: true,
        ..Default::default()
    };
    assert!(t.shared.reserved(alt), "the key the viewport names");
    assert!(!t.shared.reserved(meta), "not the default one");
}
