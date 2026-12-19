//! Where the links are, and what a click and a hover on one mean — all through the tree.

use super::*;
use heca_core::backend::HyperlinkSpan;
use heca_grid_ui::Modifiers;

/// A link on row 3, cells 4 up to (not including) 9 — under the point (45, 61) of the 10 × 20 grid.
fn span(row: usize, start_col: usize, end_col: usize, uri: &str) -> HyperlinkSpan {
    HyperlinkSpan {
        row,
        start_col,
        end_col,
        uri: uri.to_string(),
    }
}

fn on_link() -> heca_grid_ui::Point {
    heca_grid_ui::Point::new(45.0, 61.0)
}

fn off_link() -> heca_grid_ui::Point {
    heca_grid_ui::Point::new(245.0, 161.0)
}

type Said = Rc<RefCell<Vec<TerminalInput>>>;
type Opened = Rc<RefCell<Vec<String>>>;

/// A terminal with one link, an owner listening, and the intents the tree posts.
fn with_a_link() -> (Terminal, heca_grid_ui::WidgetModel, Said, Opened) {
    let (seams, said) = recording();
    let t = Terminal::unbound();
    t.bind(seams);
    t.show_screen(
        &scrolled(0),
        &[span(3, 4, 9, "https://example.com")],
        &heca_core::backend::TerminalDamage::None,
    );
    let mut root = laid_out_in(heca_grid_ui::WidgetModel::new(t.clone()), 300.0, 200.0);
    let _ = painted(root.as_ref());
    t.place(Some(Rectangle::new(
        heca_grid_ui::Point::new(0.0, 0.0),
        heca_grid_ui::Size::new(300.0, 200.0),
    )));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sink = opened.clone();
    heca_grid_ui::intent::install_intent_sink(move |intent| {
        sink.borrow_mut()
            .push(format!("{} {:?}", intent.action, intent.args.get("url")));
    });
    said.borrow_mut().clear();
    // Nothing is held until a test says so.
    hold(root.as_mut(), Modifiers::default());
    (t, root, said, opened)
}

fn hold(root: &mut dyn heca_grid_ui::Component, m: Modifiers) {
    heca_grid_ui::dispatch(root, &Event::ModifiersChanged(m));
}

fn cmd() -> Modifiers {
    Modifiers {
        meta: true,
        ..Modifiers::default()
    }
}

fn click(root: &mut dyn heca_grid_ui::Component, at: heca_grid_ui::Point) {
    heca_grid_ui::dispatch(root, &Event::pointer_pressed(at, PointerButton::Left));
    heca_grid_ui::dispatch(root, &Event::pointer_released(at, PointerButton::Left));
}

/// A span covers its first cell and not the one at its end; the row matters.
#[test]
fn a_link_covers_its_cells_from_the_start_up_to_the_end() {
    let (t, ..) = with_a_link();
    let at = |col: f32, row: f32| (col * 10.0 + 5.0, row * 20.0 + 1.0);
    assert_eq!(
        t.link_at(at(4.0, 3.0)).as_deref(),
        Some("https://example.com")
    );
    assert_eq!(
        t.link_at(at(8.0, 3.0)).as_deref(),
        Some("https://example.com")
    );
    assert_eq!(t.link_at(at(9.0, 3.0)), None, "the end is outside");
    assert_eq!(t.link_at(at(3.0, 3.0)), None, "before the start");
    assert_eq!(t.link_at(at(5.0, 2.0)), None, "another row");
}

#[test]
fn cells_and_link_queries_follow_the_rendered_terminal_after_a_shift() {
    let (t, mut root, ..) = with_a_link();
    heca_grid_ui::component::shift_subtree(root.as_mut(), 50.0, 60.0);
    let _ = painted(root.as_ref());

    let cell = t.cell_at((95.0, 121.0)).expect("on the rendered link");
    assert_eq!((cell.row, cell.col), (3, 4));
    assert_eq!(
        t.link_at((95.0, 121.0)).as_deref(),
        Some("https://example.com")
    );
    assert_eq!(t.link_at((45.0, 61.0)), None, "the link moved away");
}

/// A link on a row the selection keeps is found by its stable row, and only while on screen.
#[test]
fn a_link_is_found_by_the_stable_row_a_selection_keeps() {
    let (t, ..) = with_a_link();
    assert_eq!(
        t.link_at_stable(3, 5).as_deref(),
        Some("https://example.com")
    );
    assert_eq!(t.link_at_stable(-1, 5), None, "scrolled off above");
    assert_eq!(t.link_at_stable(24, 5), None, "below the screen");
}

/// **Clicking a link with the window's key held opens it, and the program is told nothing.**
#[test]
fn a_click_on_a_link_with_the_window_key_held_opens_it() {
    let (_t, mut root, said, opened) = with_a_link();
    hold(root.as_mut(), cmd());
    click(root.as_mut(), on_link());
    assert_eq!(
        *opened.borrow(),
        ["open_link Some(Text(\"https://example.com\"))"]
    );
    assert!(pointer_input(&said).is_empty(), "{:?}", said.borrow());
}

/// Without the key a click is the program's, and nothing opens.
#[test]
fn a_plain_click_on_a_link_is_the_programs() {
    let (_t, mut root, said, opened) = with_a_link();
    click(root.as_mut(), on_link());
    assert!(opened.borrow().is_empty());
    assert_eq!(pointer_input(&said).len(), 2, "a press and a release");
}

/// With the key held but off any link, nothing opens, and the press is still not the program's.
#[test]
fn a_click_off_a_link_with_the_window_key_held_opens_nothing() {
    let (_t, mut root, said, opened) = with_a_link();
    hold(root.as_mut(), cmd());
    click(root.as_mut(), off_link());
    assert!(opened.borrow().is_empty());
    assert!(pointer_input(&said).is_empty());
}

/// The other buttons never open a link.
#[test]
fn a_right_click_on_a_link_opens_nothing() {
    let (_t, mut root, _said, opened) = with_a_link();
    hold(root.as_mut(), cmd());
    for ev in [
        Event::pointer_pressed(on_link(), PointerButton::Right),
        Event::pointer_released(on_link(), PointerButton::Right),
    ] {
        heca_grid_ui::dispatch(root.as_mut(), &ev);
    }
    assert!(opened.borrow().is_empty());
}

/// **The hand shows over a link exactly when a click would open it.**
#[test]
fn the_cursor_is_a_hand_over_a_link_only_while_the_window_key_is_held() {
    use heca_grid_ui::Cursor;
    let (_t, mut root, ..) = with_a_link();
    let over = |root: &dyn heca_grid_ui::Component, p| heca_grid_ui::cursor_at(root, p);
    assert_ne!(over(root.as_ref(), on_link()), Cursor::Pointer, "key up");
    hold(root.as_mut(), cmd());
    assert_eq!(over(root.as_ref(), on_link()), Cursor::Pointer);
    assert_ne!(
        over(root.as_ref(), off_link()),
        Cursor::Pointer,
        "off a link"
    );
}

/// **A link is a pick target over its own cells, in the links' set only** — what
/// `prefix+Shift+o` letters. Picking it sends the same `open_link` a click with the window's key
/// held sends; `prefix+/`'s ordinary set does not see it; and the layer the regions live in lets
/// the pointer through, so a click on the link is still the terminal's.
#[test]
fn a_link_is_a_pick_target_over_its_cells_in_the_links_set_only() {
    let (_t, mut root, said, opened) = with_a_link();

    let links =
        heca_grid_ui::collect_hints_scoped(root.as_ref(), Some(super::super::super::LINK_SCOPE));
    assert_eq!(links.len(), 1, "{links:?}");
    let (path, bounds) = links[0].clone();
    // Row 3, cells 4 up to 9, of a 10 × 20 cell grid.
    assert_eq!(
        bounds,
        Rectangle::new(
            heca_grid_ui::Point::new(40.0, 60.0),
            heca_grid_ui::Size::new(50.0, 20.0)
        )
    );
    assert!(
        heca_grid_ui::collect_hints(root.as_ref())
            .iter()
            .all(|(p, _)| *p != path),
        "not one of prefix+/'s targets"
    );

    assert!(heca_grid_ui::fire_hint(root.as_mut(), &path));
    assert_eq!(
        *opened.borrow(),
        ["open_link Some(Text(\"https://example.com\"))"]
    );

    opened.borrow_mut().clear();
    hold(root.as_mut(), cmd());
    click(root.as_mut(), on_link());
    assert_eq!(
        opened.borrow().len(),
        1,
        "the click went through the layer to the terminal"
    );
    assert!(pointer_input(&said).is_empty(), "{:?}", said.borrow());
}

#[test]
fn target_identity_and_cell_geometry_follow_the_terminal_without_a_tick() {
    let (terminal, mut root, _, opened) = with_a_link();
    let targets = |root: &dyn heca_grid_ui::Component| {
        heca_grid_ui::collect_hints_scoped(root, Some(super::super::super::LINK_SCOPE))
            .into_iter()
            .map(|(path, bounds)| {
                let id = heca_grid_ui::node_at(root, &path)
                    .expect("live link target")
                    .base()
                    .focus_id();
                (id, bounds, path)
            })
            .collect::<Vec<_>>()
    };
    let layout = |root: &mut heca_grid_ui::WidgetModel| {
        heca_grid_ui::LayoutEngine::new().compute(root.as_mut(), Size::new(300.0, 200.0));
    };
    let before = targets(root.as_ref())
        .pop()
        .expect("link present on the first layout")
        .0;
    let mut zoom = scrolled(0);
    zoom.cell = (12.0, 22.0);
    terminal.show(&zoom);
    terminal.set_content_padding(7.0, 13.0, 11.0, 17.0);
    terminal.show_links(&[
        span(0, 0, 1, "https://other.example"),
        span(3, 4, 9, "https://example.com"),
    ]);
    layout(&mut root);
    let links = targets(root.as_ref());
    assert_eq!(links.len(), 2);
    assert!(
        links.iter().any(|(_, rect, _)| *rect
            == Rectangle::new(heca_grid_ui::Point::new(11.0, 7.0), Size::new(12.0, 22.0))),
        "the first cell starts at the text inset"
    );
    let (_, bounds, path) = links
        .iter()
        .find(|(id, _, _)| *id == before)
        .expect("an existing link survives a new neighbour, padding and zoom");
    assert_eq!(
        *bounds,
        Rectangle::new(heca_grid_ui::Point::new(59.0, 73.0), Size::new(60.0, 22.0))
    );
    assert_eq!(
        terminal.link_at((60.0, 74.0)).as_deref(),
        Some("https://example.com")
    );
    assert!(heca_grid_ui::fire_hint(root.as_mut(), path));
    assert_eq!(
        *opened.borrow(),
        ["open_link Some(Text(\"https://example.com\"))"]
    );
    let replaced = span(3, 4, 9, "https://new.example");
    let row_damage =
        heca_core::backend::TerminalDamage::Rows(vec![heca_core::backend::TerminalRowRange::new(
            3, 4,
        )]);
    assert!(terminal.show_screen(&zoom, &[replaced], &row_damage));
    layout(&mut root);
    let (_, _, new_path) = targets(root.as_ref()).pop().expect("replacement link");
    assert!(heca_grid_ui::fire_hint(root.as_mut(), &new_path));
    assert_eq!(
        opened.borrow().last().unwrap(),
        "open_link Some(Text(\"https://new.example\"))"
    );
    terminal.show_screen(&zoom, &[], &row_damage);
    layout(&mut root);
    assert!(targets(root.as_ref()).is_empty());
}

#[test]
fn idle_frames_and_unrelated_snapshots_do_not_project_links_again() {
    use super::super::super::links::PROJECTED;
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};

    let (terminal, root, ..) = with_a_link();
    let size = Size::new(300.0, 200.0);
    let mut window = WindowTree::new(root, Theme::default());
    window.frame(size, 0.0);
    PROJECTED.set(0);
    assert!(!terminal.show_links(&[span(3, 4, 9, "https://example.com")]));
    assert!(terminal.show_screen(
        &scrolled(5),
        &[span(3, 4, 9, "https://example.com")],
        &heca_core::backend::TerminalDamage::None
    ));
    for _ in 0..5 {
        window.invalidate_layout();
        window.frame(size, 0.0);
    }
    assert_eq!(PROJECTED.get(), 0, "a stable span was projected again");
    let mut zoom = scrolled(5);
    zoom.cell = (12.5, 23.5);
    terminal.show(&zoom);
    window.frame(size, 0.0);
    assert_eq!(
        PROJECTED.get(),
        1,
        "only the cell change needs a new extent"
    );
}

#[test]
fn links_live_with_the_shared_terminal_not_the_view_that_created_it() {
    use heca_reactive::{Scope, SignalGet, with_scope};
    let view_scope = Scope::new();
    let reference = with_scope(view_scope, || Terminal::unbound().reference());
    view_scope.dispose();
    let terminal = reference.node();
    terminal.show(&scrolled(0));
    terminal.show_links(&[span(0, 1, 3, "https://example.com")]);
    let fields = terminal.shared.links.read_only();
    drop(reference);
    assert_eq!(
        terminal.link_at_stable(0, 1).as_deref(),
        Some("https://example.com")
    );
    drop(terminal);
    assert!(
        fields.try_get_untracked().is_none(),
        "retired terminal retained its URLs"
    );
}
