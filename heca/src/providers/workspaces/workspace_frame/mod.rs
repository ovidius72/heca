//! One **workspace** of the dock.
//!
//! It owns the frame: the header and its count badge, the collapse toggle, the workspace's own
//! states, its menu, its drop target and its pick letter — and the order its children go in,
//! columns then floats. It owns **nothing** about what a column or a pane row looks like.
//!
//! A floating pane is a [`PaneRow`] with no column rather than a second row shape: it is in no
//! column, so its menu simply lacks the entries that need one. That is the whole difference, and
//! writing it as one line here is what stops a near-duplicate growing beside `ColumnGroup` — which
//! is exactly what `column_view()` had become.

use super::seams::{DockRegistries, DockSeams};
use super::{
    ChromeDragItem, MENU_WORKSPACE, WorkspaceEntry, column_group::ColumnGroup, pane_row::PaneRow,
    row_hint, workspace_key, workspace_row_items,
};
use heca_grid_ui::Tone;
use heca_grid_ui::builders::{DragExt, HintExt, IdentityExt, LayoutExt, MenuExt, Parent};
use heca_grid_ui::builders::{PresenceExt, ToneExt};
use heca_grid_ui::style::Spacing;
use heca_grid_ui::widgets::{Badge, BadgeVariant, DockFrame, Flex, HintPosition, Label};
use std::rc::Rc;

/// A `.frameless(true)` [`DockFrame`] whose header carries the workspace's total pane count, and
/// whose body is the workspace's columns followed by its floating panes.
pub(crate) struct WorkspaceFrame<'a> {
    /// The workspace this frame draws, already reduced to plain data by `model.rs`.
    pub(crate) workspace: &'a WorkspaceEntry,
}

impl WorkspaceFrame<'_> {
    /// Build the frame, returning the concrete widget so the parent still sizes it.
    pub(crate) fn build(
        self,
        seams: &DockSeams<'_>,
        reg: &mut DockRegistries<'_>,
    ) -> heca_grid_ui::widgets::DockFrame {
        let ws = self.workspace;
        let ws_idx = ws.ws_idx;
        // Its identity, for keys; `ws_idx` stays for the actions, which act on a position.
        let ws_id = ws.ws_id;
        let pane_count =
            ws.columns.iter().map(|c| c.panes.len()).sum::<usize>() + ws.floating_panes.len();
        // **A workspace is "active" while it hosts the active pane** — read from the store, so the
        // count badge and the frame follow focus with nothing rebuilt.
        let ws_pane_ids: Rc<[heca_core::layout::PaneId]> = ws
            .columns
            .iter()
            .flat_map(|c| &c.panes)
            .chain(&ws.floating_panes)
            .map(|p| p.pane_id)
            .collect();
        let holds_focus = {
            let (store, ids) = (seams.ws_state.clone(), ws_pane_ids.clone());
            move || store.active_pane().is_some_and(|a| ids.contains(&a))
        };
        let badge = Badge::neutral(pane_count.to_string()).variant({
            let holds_focus = holds_focus.clone();
            move || match holds_focus() {
                true => BadgeVariant::Accent,
                false => BadgeVariant::Neutral,
            }
        });
        // Folding sends the workspace's action; the app flips its collapsed state (canonical, in
        // `chrome_state.workspaces`), and the frame follows that same state.
        let numbers = seams.ws_state.workspace_numbers;
        let collapsed = seams.ws_state.collapsed_ws;
        let mut dock = DockFrame::new(ws.name.clone())
            // **What the fold control's letter means** — this is the file that assigns the
            // vocabulary: a workspace's own letter is `warning` a few lines down, a pane's is the
            // accent, a column's is `success`. Folding is a structural control rather than
            // somewhere to navigate, so it reads `muted`. The widget places the letter (only it
            // knows where its chevron is) and says nothing about what it means.
            .fold_hint_tone(Tone::Muted)
            // A row of the dock's list, smaller than the dock's own header: the title row only, so
            // the panes inside keep their size.
            .title_size(heca_grid_ui::style::WidgetSize::Caption)
            .frameless(true)
            .gap(Spacing::S1) // tighten the workspace header → body spacing
            .open(move || !heca_reactive::SignalWith::with(&collapsed, |set| set.contains(&ws_id)))
            // Folding names its action; the dock's listener sends it seated on this dock.
            .on_toggle(
                crate::chrome::Intent::new("toggle_workspace_collapsed")
                    .arg("ws_idx", crate::chrome::PropValue::Int(ws_idx as i64)),
            )
            .header_actions(badge)
            // Its number, as a key would name it — shown while `workspace_numbers` is on — then
            // its name. The number takes the theme accent: an index beside the name, never read as
            // part of it, and still easy to find.
            .header(
                Flex::row().align("center").gap(Spacing::S2).child([
                    heca_grid_ui::WidgetModel::new(
                        Label::new(workspace_number(ws_idx))
                            .content_tone(Tone::Accent)
                            .hidden(move || !heca_reactive::SignalGet::get(&numbers)),
                    ),
                    heca_grid_ui::WidgetModel::new(Label::new(ws.name.clone()).grow(1.0)),
                ]),
            );
        // **The frame follows focus itself**: active while it holds the active pane, "previous"
        // while it is the workspace back-and-forth would return to — both read from the store's
        // signals through the frame's own builders, so nothing is written into it. The theme may
        // enable a workspace-wide wash through `active_wash_alpha` (off by default); the count
        // badge also identifies this workspace.
        dock = dock.current(holds_focus).previous({
            let store = seams.ws_state.clone();
            move || store.previous_ws() == Some(ws_id)
        });
        dock = dock.nav_selected(false);
        // **The row's one identity, declared like every other row's.** A pane card and a column
        // both call `key`, and `key_at` — which is how a right-click finds out what it
        // landed on — reads exactly that. The workspace header pushed its key into the signal list
        // and never told the widget, so the hit-test found nothing there: right-clicking a pane or
        // a column opened its menu, a workspace opened none.
        dock = dock.key(workspace_key(ws_id));
        // The workspace row's own menu, declared like the other two. The bug in the comment above
        // is the reason this phase exists: a menu resolved from a *position* needs a declaration
        // nobody remembers to write, and this one is the declaration itself.
        dock = dock.context_menu({
            let menu = crate::chrome::surfaces::context_menu::menu_from_items(
                "Workspace",
                "What you can do with this workspace",
                MENU_WORKSPACE,
                workspace_row_items(ws_idx, ws.custom_name.is_some()),
                seams.catalog,
                seams.emit,
            );
            heca_grid_ui::widgets::ContextMenu::new(MENU_WORKSPACE).child(menu)
        });
        // The whole workspace is a column drop target (F4.5 step 2 scope C): dropping a
        // column anywhere on it that isn't a deeper column/pane target moves the column
        // into this workspace. Innermost-first hit-testing lets columns/panes override.
        reg.drag.register(
            workspace_key(ws_id),
            ChromeDragItem::Workspace { ws: ws_idx },
        );
        // A workspace takes either: a pane dropped on its header or empty area moves in — the only
        // way into an empty one — and a column moves to its end. **And it is carried by its grip
        // and lands beside another workspace** — a reorder, so before or after, never onto
        // (`providers/workspaces/drop.rs` turns it into `move_workspace`).
        dock = dock
            .accepts(["pane", "column"])
            .draggable_as(crate::chrome::WORKSPACE_DRAG_KIND)
            .accepts_beside([crate::chrome::WORKSPACE_DRAG_KIND]);
        // Columns stacked tighter than the panes inside one: each column's own marker bar is what
        // tells them apart, so the gap only keeps two bars from touching. Floating panes have no
        // column.
        let mut cols = Flex::column().gap(Spacing::S0_5);
        for column in &ws.columns {
            cols = cols.child(ColumnGroup { column, ws_idx }.build(seams, reg));
        }
        for float in &ws.floating_panes {
            cols = cols.child(PaneRow::new(float).build(seams, reg));
        }
        // **The dock says all of this about itself** — no wrapper.
        //
        // `KeyHint` is for a region that is not a widget you can put a builder on; a `DockFrame`
        // is one. Its `paint` only paints its child, because the letter is drawn by `paint_child`
        // for any widget carrying one — so wrapping bought a node in the tree and nothing else.
        //
        // The tone says what the target IS and the theme colours it: a workspace reads distinctly
        // from a pane, without this file naming a colour. On the right and centred down the dock's
        // header row, like the pane rows' letters below it, so the layout lines it up with the
        // name.
        dock.child(cols)
            .on_hint(seams.picks(row_hint(workspace_key(ws_id))))
            .hint_tone(Tone::Warning)
            .hint_position(HintPosition::Right)
            .hint_anchor(DockFrame::HEADER)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{self, Fixture};
    use super::*;
    use heca_core::layout::PaneId;

    /// A floating pane is a row in the frame's body beside the columns — **not** a second row
    /// shape. If this ever needs its own component, the difference has grown into something real
    /// and should be named; today it is one `None`.
    #[test]
    fn a_frame_holds_its_columns_then_its_floats() {
        let mut fx = Fixture::default();
        let mut tree = testing::tree();
        tree.workspaces[0]
            .floating_panes
            .push(testing::pane(PaneId(9), "float"));
        let frame = {
            let (seams, mut reg) = fx.split("left");
            WorkspaceFrame {
                workspace: &tree.workspaces[0],
            }
            .build(&seams, &mut reg)
        };

        let declared = testing::declared_keys(&frame);
        for expected in [
            workspace_key(heca_core::layout::WorkspaceId(0)),
            super::super::column_key(heca_core::layout::ColumnId(0)),
            super::super::pane_key(PaneId(1)),
            super::super::pane_key(PaneId(9)),
        ] {
            assert!(
                declared.contains(&expected),
                "{expected:?} missing from the frame: {declared:?}",
            );
        }
    }

    /// **The position number is drawn in the theme accent, the name is not** — an index beside the
    /// name ("1  Workspace 1"), never part of it, and easy to find (muted, it all but disappeared
    /// on a dark theme).
    #[test]
    fn the_position_number_is_drawn_in_the_accent() {
        let mut fx = Fixture::default();
        let tree = testing::tree();
        let frame = {
            let (seams, mut reg) = fx.split("left");
            WorkspaceFrame {
                workspace: &tree.workspaces[0],
            }
            .build(&seams, &mut reg)
        };
        let mut theme = heca_grid_ui::theme::Theme::default();
        theme.colors.accent = heca_grid_ui::Color::rgb(0xff, 0x88, 0x22);
        let mut root = Flex::column().child(frame);
        let scene = crate::chrome::paint_chrome_root(&mut root, 300.0, 200.0, &theme);
        let colour_of = |text: &str| {
            scene.iter().find_map(|c| match c {
                heca_grid_ui::DrawCommand::Text(t) if t.text == text => Some(t.color),
                _ => None,
            })
        };
        assert_eq!(
            colour_of("1"),
            Some(theme.colors.accent),
            "the number is in the accent"
        );
        let name = tree.workspaces[0].name.clone();
        assert_ne!(
            colour_of(&name),
            Some(theme.colors.accent),
            "the name is not"
        );
    }

    /// The frame's own two states follow focus from the store, for the same reason a row's do:
    /// change them after the frame is built and it follows, with nothing handed to the host.
    #[test]
    fn a_frame_follows_both_of_its_states() {
        let mut fx = Fixture::default();
        let tree = testing::tree();
        let build = |fx: &mut Fixture| {
            let (seams, mut reg) = fx.split("left");
            WorkspaceFrame {
                workspace: &tree.workspaces[0],
            }
            .build(&seams, &mut reg)
        };
        let mut frame = build(&mut fx);
        let store = fx.store.workspaces.clone();
        store.set_active_pane(Some(PaneId(1)));
        let active = testing::look(&mut frame);
        assert_eq!(
            active,
            testing::look(&mut build(&mut fx)),
            "the workspace you are in"
        );
        store.set_active_pane(Some(PaneId(99)));
        let quiet = testing::look(&mut frame);
        assert_ne!(quiet, active, "and not once focus leaves it");
        assert_eq!(quiet, testing::look(&mut build(&mut fx)));
        store.set_previous_ws(Some(tree.workspaces[0].ws_id));
        let previous = testing::look(&mut frame);
        assert_ne!(
            previous, quiet,
            "and the one prefix+Shift+i would return to",
        );
        assert_eq!(previous, testing::look(&mut build(&mut fx)));
    }

    /// **The count badge follows focus too** — the accent while you are in the workspace, quiet
    /// once focus leaves it, with the tree never rebuilt.
    #[test]
    fn the_count_badge_follows_focus() {
        use heca_grid_ui::builders::Parent;
        use heca_grid_ui::{DrawCommand, Flex};
        let mut fx = Fixture::default();
        let tree = testing::tree();
        let frame = {
            let (seams, mut reg) = fx.split("left");
            WorkspaceFrame {
                workspace: &tree.workspaces[0],
            }
            .build(&seams, &mut reg)
        };
        let mut root = Flex::column().child(frame);
        let accent = fx.theme.colors.accent;
        let accented = |root: &mut Flex| {
            crate::chrome::paint_chrome_root(root, 340.0, 800.0, &fx.theme)
                .iter()
                .any(|command| {
                    matches!(command, DrawCommand::Rect(r)
                        if r.glow.is_some_and(|g| g.color == accent)
                            && r.border.is_some_and(|b| b.color == accent))
                })
        };
        let store = fx.store.workspaces.clone();
        store.set_active_pane(Some(PaneId(1)));
        assert!(accented(&mut root), "the accent while you are in it");
        store.set_active_pane(Some(PaneId(99)));
        assert!(!accented(&mut root), "quiet once focus leaves it");
    }
}

/// **The number a workspace row shows**: 1 to 9, then `0` for the tenth (the keyboard's order),
/// then 11, 12, … — `ws_idx` counts from 0.
pub(crate) fn workspace_number(ws_idx: usize) -> String {
    match ws_idx + 1 {
        10 => "0".to_string(),
        n => n.to_string(),
    }
}

#[cfg(test)]
mod number_tests {
    #[test]
    fn a_workspace_is_numbered_as_the_keyboard_counts() {
        let shown: Vec<String> = [0, 1, 8, 9, 10]
            .into_iter()
            .map(super::workspace_number)
            .collect();
        assert_eq!(shown, ["1", "2", "9", "0", "11"]);
    }
}
