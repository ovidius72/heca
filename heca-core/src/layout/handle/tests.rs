use crate::layout::testing::Windowed;
use crate::layout::types::{LayoutOptions, SessionId, Size};
use crate::layout::{Pane, PaneId, Session, WindowView};

fn window() -> Windowed {
    Windowed::new(Size::new(1280.0, 800.0), 2.0)
}

/// Remove workspace `idx` from the session, and tell the window it went.
fn remove(w: &mut Windowed, idx: usize) -> bool {
    let removed = w.session.remove_workspace(idx);
    if removed {
        w.m().workspace_removed(idx);
    }
    removed
}

fn session_with_workspaces(count: usize) -> Windowed {
    let mut w = window();
    // `Session::new` creates one workspace; add more if needed.
    for _ in 1..count {
        w.m().add_workspace();
    }
    w
}

#[test]
fn test_remove_workspace_active_after_removed() {
    // 3 workspaces; active is 2. Remove ws 0.
    // active workspace (2) > removed (0) → shift down to 1.
    let mut w = session_with_workspaces(3);
    w.show(2);
    assert!(remove(&mut w, 0));
    assert_eq!(w.session.workspaces.len(), 2);
    assert_eq!(w.l().active_workspace_idx(), 1);
}

#[test]
fn test_remove_workspace_active_is_last() {
    // 3 workspaces; active is 2. Remove ws 2 (last).
    // active workspace (2) >= len (2) after removal → clamp to 1.
    let mut w = session_with_workspaces(3);
    w.show(2);
    assert!(remove(&mut w, 2));
    assert_eq!(w.session.workspaces.len(), 2);
    assert_eq!(w.l().active_workspace_idx(), 1);
}

#[test]
fn test_remove_workspace_active_before_removed() {
    // 3 workspaces; active is 0. Remove ws 1.
    // active workspace (0) is not > removed (1) and not >= len (2) → unchanged at 0.
    let mut w = session_with_workspaces(3);
    w.show(0);
    assert!(remove(&mut w, 1));
    assert_eq!(w.session.workspaces.len(), 2);
    assert_eq!(w.l().active_workspace_idx(), 0);
}

#[test]
fn test_remove_workspace_can_remove_last_leaving_empty() {
    // Removing the sole workspace is allowed; the session is left empty and
    // `active_workspace()` returns `None` (no underflow on the index clamp).
    let mut w = session_with_workspaces(1);
    assert!(remove(&mut w, 0));
    assert_eq!(w.session.workspaces.len(), 0);
    assert_eq!(w.l().active_workspace_idx(), 0);
    assert!(w.l().active_workspace().is_none());
}

#[test]
fn test_remove_workspace_out_of_bounds() {
    let mut w = session_with_workspaces(2);
    assert!(!remove(&mut w, 5));
    assert_eq!(w.session.workspaces.len(), 2);
}

#[test]
fn test_remove_workspace_active_is_removed() {
    // 3 workspaces; active is 1. Remove ws 1.
    // active workspace (1) is not > removed (1) and not >= len (2)
    // → unchanged at 1, which now points to the former workspace 2.
    let mut w = session_with_workspaces(3);
    w.show(1);
    assert!(remove(&mut w, 1));
    assert_eq!(w.session.workspaces.len(), 2);
    assert_eq!(w.l().active_workspace_idx(), 1);
}

/// The shown workspace is an **id**, read against the current session every time, so it is never
/// stale: a workspace removed before it leaves this window on the **same** workspace, now one index
/// lower — with no per-window fix-up needed. A stored index would point at the wrong workspace (or
/// out of range) until something renumbered it, which is the bug this change removes.
#[test]
fn the_shown_workspace_is_never_stale_because_it_is_an_id() {
    let mut session = Session::new(SessionId(1), LayoutOptions::default());
    let mut view = WindowView::new(Size::new(1000.0, 800.0), 1.0);
    session.add_workspace();
    session.add_workspace(); // three workspaces now
    let shown = session.workspaces[2].id;
    session.through_mut(&mut view).switch_to_workspace(2);

    // The session removes workspace 0. This view is told nothing.
    assert!(session.remove_workspace(0));

    // The id still resolves to the same workspace, now at index 1 — no fix-up ran.
    let idx = session.through(&view).active_workspace_idx();
    assert_eq!(idx, 1, "its index shifted down on its own");
    assert_eq!(
        session.workspaces[idx].id, shown,
        "still the same workspace"
    );
}

/// **Two windows on one session move independently**: the content is
/// shared, so a column one window adds is there for both, but where each is looking is its own.
#[test]
fn two_windows_on_one_session_keep_their_own_focus_and_scroll() {
    let mut session = Session::new(SessionId(1), LayoutOptions::default());
    let size = Size::new(1000.0, 800.0);
    let (mut a, mut b) = (WindowView::new(size, 1.0), WindowView::new(size, 1.0));
    for id in 1..=4 {
        session
            .through_mut(&mut a)
            .add_pane(Pane::new(PaneId(id), ""), None, true);
    }
    let first = session.workspaces[0].id;
    assert_eq!(
        a.scroll(first).active_column,
        3,
        "A added four columns and is on the last"
    );
    assert_eq!(
        b.scroll(first).active_column,
        0,
        "B has not looked: its view is the blank one"
    );

    // A moves left by one; B moves right by one. Neither sees the other move.
    session.through_mut(&mut a).focus_left();
    session.through_mut(&mut b).focus_right();
    assert_eq!(a.scroll(first).active_column, 2);
    assert_eq!(b.scroll(first).active_column, 1);

    // B reads the content A built.
    assert_eq!(
        session
            .through(&b)
            .workspace(0)
            .unwrap()
            .scrolling
            .columns
            .len(),
        4
    );
}

/// A window's size is its own: resizing one leaves the other laid out in its old size.
#[test]
fn resizing_one_window_does_not_resize_the_other() {
    let mut session = Session::new(SessionId(1), LayoutOptions::default());
    let size = Size::new(1000.0, 800.0);
    let (mut a, b) = (WindowView::new(size, 1.0), WindowView::new(size, 1.0));
    session
        .through_mut(&mut a)
        .add_pane(Pane::new(PaneId(1), ""), None, true);
    session
        .through_mut(&mut a)
        .update_viewport(Size::new(500.0, 400.0));

    let id = session.workspaces[0].id;
    assert_eq!(a.scroll(id).area.size, Size::new(500.0, 400.0));
    assert_eq!(b.scroll(id).area.size, size);
}

/// **The reads answer for the window that asks**, not for some other: two windows on one session
/// are each told their own focus, through the same `Layout` door.
#[test]
fn a_window_reads_its_own_focus_through_the_layout() {
    let mut session = Session::new(SessionId(1), LayoutOptions::default());
    let size = Size::new(1000.0, 800.0);
    let (mut a, mut b) = (WindowView::new(size, 1.0), WindowView::new(size, 1.0));
    for id in 1..=4 {
        session
            .through_mut(&mut a)
            .add_pane(Pane::new(PaneId(id), ""), None, true);
    }
    session.through_mut(&mut a).focus_left();
    session.through_mut(&mut b).focus_right();

    let focus = |view: &WindowView| {
        session
            .through(view)
            .active_workspace()
            .map(|ws| ws.scroll().active_column_idx())
    };
    assert_eq!(focus(&a), Some(2));
    assert_eq!(focus(&b), Some(1));
}

#[test]
fn a_new_window_on_existing_content_keeps_its_pane_in_place_when_clicked() {
    let mut source = Windowed::with_shape(&[&[&[1]]]);
    let mut view = WindowView::new(source.l().viewport(), 1.0);
    let before = source
        .session
        .through(&view)
        .active_workspace()
        .unwrap()
        .scroll()
        .panes_with_positions();
    source
        .session
        .through_mut(&mut view)
        .active_workspace_mut()
        .unwrap()
        .activate_pane(PaneId(1));
    let after = source
        .session
        .through(&view)
        .active_workspace()
        .unwrap()
        .scroll()
        .panes_with_positions();
    assert_eq!(
        before, after,
        "first paint and refocus must use the same configured gaps"
    );
}

#[test]
fn attached_views_fit_every_workspace_using_its_configured_layout_policy() {
    use crate::layout::types::CenterFocusedColumn;
    let source = Windowed::with_shape(&[&[&[1]], &[&[2]]]);
    let size = Size::new(1000.0, 800.0);
    for pad in [0.0, 8.0, 24.0] {
        for center in [
            CenterFocusedColumn::Never,
            CenterFocusedColumn::OnOverflow,
            CenterFocusedColumn::Always,
        ] {
            for single in [false, true] {
                let options = LayoutOptions {
                    padding: heca_theme::Padding {
                        left: pad,
                        right: pad,
                        top: pad,
                        bottom: pad,
                    },
                    center_focused_column: center,
                    always_center_single_column: single,
                    ..Default::default()
                };
                let mut session = source.session.content().rebuild(SessionId(2), options);
                let mut view = WindowView::new(size, 1.0);
                for (workspace, pane) in [(0, PaneId(1)), (1, PaneId(2))] {
                    let before = session
                        .through(&view)
                        .workspace(workspace)
                        .unwrap()
                        .scroll()
                        .panes_with_positions();
                    let rect = before[0].1;
                    assert!(
                        rect.loc.x >= pad,
                        "initial border needs its configured padding"
                    );
                    assert!(rect.loc.x + rect.size.w <= size.w - pad);
                    session
                        .through_mut(&mut view)
                        .workspace_mut(workspace)
                        .unwrap()
                        .activate_pane(pane);
                    let after = session
                        .through(&view)
                        .workspace(workspace)
                        .unwrap()
                        .scroll()
                        .panes_with_positions();
                    assert_eq!(
                        before, after,
                        "padding={pad}, center={center:?}, single={single}"
                    );
                }
            }
        }
    }
}

#[test]
fn attaching_a_new_view_does_not_change_an_existing_windows_scroll() {
    let mut source = Windowed::with_shape(&[&[&[1], &[2], &[3]]]);
    source.scrolled(0, -100.0, 1);
    let before = source
        .l()
        .active_workspace()
        .unwrap()
        .scroll()
        .panes_with_positions();
    let mut other = WindowView::new(source.l().viewport(), 1.0);
    source
        .session
        .through_mut(&mut other)
        .active_workspace_mut()
        .unwrap()
        .activate_pane(PaneId(1));
    source.ws().scroll_mut().advance_animations();
    assert_eq!(
        source
            .l()
            .active_workspace()
            .unwrap()
            .scroll()
            .panes_with_positions(),
        before
    );
}

/// **Resizing the window carries its floating panes along** — they keep their share of the window.
/// The layout has to read each workspace's old area before it sets the new one, so a resize that
/// changed the area first would leave the floats at their old pixel size.
#[test]
fn resizing_the_window_rescales_the_floating_panes() {
    use crate::layout::types::{Point, Rectangle};
    let mut w = window();
    w.m().add_pane(Pane::new(PaneId(1), ""), None, true);
    let rect = Rectangle::new(Point::new(100.0, 80.0), Size::new(640.0, 400.0));
    // Content add, then this window places the float where it draws it.
    w.ws().add_floating_pane(Pane::new(PaneId(2), ""), None);
    w.ws().float_in_view(PaneId(2), rect);

    w.m().update_viewport(Size::new(2560.0, 1600.0));

    // The geometry is this window's own, so it is the window's view that was rescaled.
    let drawn = w
        .ws()
        .reader()
        .floating()
        .into_iter()
        .find(|p| p.pane.id == PaneId(2))
        .expect("the float")
        .rect;
    assert_eq!(
        drawn.size,
        Size::new(1280.0, 800.0),
        "twice the window, twice the float"
    );
    assert_eq!(drawn.loc, Point::new(200.0, 160.0));
}

/// A pane that arrives from another workspace slides in from where this window drew it there.
#[test]
fn a_pane_from_another_workspace_slides_in_from_where_it_was_drawn() {
    let mut w = Windowed::with_shape(&[&[&[1], &[2]], &[&[3]]]);
    w.show(1);
    let before = w.l().before();
    let moved = w
        .session
        .move_pane_to_workspace(PaneId(2), 1, 0, true, 800.0)
        .expect("it moves");
    for (ws, effects) in &moved.arranged.effects {
        w.m().show_change(*ws, effects, &before);
    }
    let drawn = w
        .ws()
        .scroll()
        .panes_with_positions()
        .into_iter()
        .find(|(id, _)| *id == PaneId(2));
    let slot = w.ws().scroll().pane_slot(PaneId(2)).expect("in a column");
    let view = w.ws().scroll().view_pos();
    let area = w.ws().scroll().area();
    let offset = drawn
        .map(|(_, rect)| rect.loc.y - area.loc.y - slot.y)
        .expect("drawn");
    let sideways = drawn
        .map(|(_, rect)| rect.loc.x + view - area.loc.x - slot.x)
        .expect("drawn");
    assert!(
        offset.abs() > 1.0 || sideways.abs() > 1.0,
        "it slides in: {sideways}, {offset}"
    );
}
