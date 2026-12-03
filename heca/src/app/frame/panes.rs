//! **Preparing the frame**: the window painted into a scene, and the terminals' render state and
//! textures.

use std::collections::HashSet;

use heca_core::layout::PaneId;
use heca_grid_ui::{FrameWalk, Scene as GuiScene};
use heca_renderer::terminal::TerminalStyle;

use super::{FrameTerminals, FrameValues};
use crate::app::terminal_render::{
    TerminalRenderState, hyperlink_decor_from, sync_retained_terminal_layers,
    terminal_font_families_from,
};
use crate::app_state::AppState;
use crate::chrome::panes::terminal::TerminalId;

/// **Lay the window's frame out and hand the panes their box** — once a frame, before the
/// workspace is told what it holds.
///
/// The chrome is built again when what it shows changed (otherwise the kept tree is reused), then
/// laid out: the grid gives each bar its row — at least its configured height, taller when its
/// content needs it — and the panes cell what is left. The tiling engine is told the cell's size
/// when it changed, the same call a resize made before, so it keeps its columns, its scroll and
/// its slides, and lays them out for the box the panes are about to be drawn in. Nothing is
/// measured to correct a later frame: the first frame is already right.
pub(in crate::app) fn lay_out_frame(state: &mut AppState) {
    let chrome_sig = chrome_shape(state).signature();
    if state.chrome_tree.as_ref().map(|t| t.sig) != Some(chrome_sig) {
        let _rebuild = crate::slow_steps::step("frame.rebuild_chrome");
        let (chrome_root, drag_items, intent_source) = crate::chrome::build_chrome_root(state);
        // **Seat the chrome subtree, keep the window root.** Every surface hangs beside the
        // chrome rather than inside it, so a rebuild — a new dock, a theme reload — leaves them
        // untouched.
        crate::chrome::seat_chrome(&mut state.window_root, chrome_root);
        state.chrome_tree = Some(crate::chrome::RetainedChrome {
            sig: chrome_sig,
            drag_items,
            intent_source,
        });
    }
    {
        let _s = crate::slow_steps::step("frame.lay_out_frame");
        let theme = crate::chrome::chrome_gui_theme(state);
        let window = state.window_size();
        crate::chrome::lay_out_window(&mut state.window_root, window, &theme);
    }
    let panes = state.pane_area().size;
    if state.layout().viewport() != panes {
        state.layout_mut().update_viewport(panes);
    }
}

/// **Paint the window**: the workspace, the chrome and every surface, in one walk into one scene.
///
/// This lays the whole tree out and paints it, so every terminal's room is known for this frame and
/// the host reads where each was drawn from the scene at the flush. The scene is flushed later,
/// once.
pub(in crate::app) fn paint_window(state: &mut AppState, v: &FrameValues) -> GuiScene {
    // Push value-state (selection + status) into the retained tree's bound signals so
    // focus/mode changes update in place without a rebuild (the signature excludes them).
    {
        let _s = crate::slow_steps::step("frame.sync_chrome_signals");
        crate::chrome::sync_chrome_signals(state)
    };
    // **Flush signal-driven structure before this frame is laid out.**
    //
    // Wrappers like `Visibility` apply their `hidden` flip in `tick`, so a row revealed by a
    // signal has no box until one runs. The frame pass already ticked, but that was before the
    // store was brought up to date — and a pane's runtime now reaches its row through the row's
    // own subscription, which fires during that update. Without this the reveal would land a
    // frame late, and it used to be skipped entirely whenever the sync pass reported no change.
    //
    // Unconditional, because "did anything change" is no longer a question one return value
    // can answer once rows subscribe for themselves. A tick with no time and nothing pending is
    // a walk that finds nothing.
    state.window_root.tick(0.0);
    let (w, h) = (v.w, v.h);
    let theme = crate::chrome::chrome_gui_theme(state);
    let scene = {
        let _s = crate::slow_steps::step("frame.layout_and_paint_chrome");
        crate::chrome::paint_chrome_root(&mut state.window_root, w, h, &theme)
    };
    // **A drag draws itself.** The insertion line, the swap outline and the picture of the
    // thing under the pointer are painted by the widgets the drag passes through, inside
    // `paint_child` — so nothing opts in, and a plugin's own row gets the same feedback.
    // The host pass that drew this for the left sidebar alone is gone.

    // The trees just built may have declared terminals: one more frame starts and draws them.
    if crate::chrome::panes::terminal::declared_waiting() {
        state.mark_full_redraw();
    }
    scene
}

/// **The terminals a frame draws, by what holds them**: the active workspace's tiled panes and
/// floating panes, and those no pane owns (a dock's, an overlay's). A pane in another workspace is
/// not on screen, whatever it is printing.
///
/// The one answer to "is this terminal on screen", read by the frame that collects them and by the
/// loop that decides whether a terminal's new output is worth a frame — so the two cannot
/// disagree about which terminals count.
pub(crate) struct OnScreen {
    tiled: Vec<PaneId>,
    floating: Vec<PaneId>,
    /// In a stable order: the oldest id first.
    unowned: Vec<TerminalId>,
}

impl OnScreen {
    pub(crate) fn of(state: &AppState) -> Self {
        let (tiled, floating): (Vec<PaneId>, Vec<PaneId>) = state
            .layout()
            .active_workspace()
            .map(|ws| {
                (
                    ws.scroll()
                        .panes_with_positions()
                        .into_iter()
                        .map(|(pane, _)| pane)
                        .collect(),
                    ws.floating_panes
                        .iter()
                        .map(|float| float.pane.id)
                        .collect(),
                )
            })
            .unwrap_or_default();
        let mut unowned: Vec<TerminalId> = state
            .terminals
            .keys()
            .copied()
            .filter(|id| state.client.backends.pane_of(*id).is_none())
            .collect();
        unowned.sort_by_key(|id| id.0);
        Self {
            tiled,
            floating,
            unowned,
        }
    }

    /// The ids of the terminals that are on screen — a pane with no terminal yet has none.
    pub(crate) fn ids(&self, state: &AppState) -> HashSet<TerminalId> {
        self.tiled
            .iter()
            .chain(&self.floating)
            .filter_map(|pane| state.client.backends.identity_of(*pane))
            .chain(self.unowned.iter().copied())
            .collect()
    }
}

/// **Every terminal this frame draws**: the tiled panes', the floating panes', and those no pane
/// owns — a dock's, an overlay's — each with its snapshot and how see-through it is. Where each is
/// drawn and what cuts it come from the scene, so nothing here says where it is.
pub(in crate::app) fn collect_panes(state: &mut AppState, v: &FrameValues) -> FrameTerminals {
    let OnScreen {
        tiled,
        floating,
        unowned,
    } = OnScreen::of(state);
    let mut terminals = Vec::new();
    let panes = tiled.into_iter().map(|pane| (pane, v.surface_alpha)).chain(
        floating
            .into_iter()
            .map(|pane| (pane, v.floating_surface_alpha)),
    );
    for (pane, opacity) in panes {
        let id = state.client.backends.id_for(pane);
        terminals.push(TerminalRenderState::collect(state, id, Some(pane), opacity));
    }
    for id in unowned {
        terminals.push(TerminalRenderState::collect(
            state,
            id,
            None,
            v.surface_alpha,
        ));
    }
    FrameTerminals(terminals)
}

/// **Bring every terminal's retained texture up to date**, and show each its viewport.
pub(in crate::app) fn sync_terminal_layers(
    state: &mut AppState,
    v: &FrameValues,
    terminals: &FrameTerminals,
) {
    // The chip and the scrollbar are children of each terminal and were painted before this
    // frame's snapshots were read: a change shows on the next frame, so ask for one.
    if crate::chrome::panes::terminal::show_viewports(
        state,
        terminals
            .all()
            .filter_map(|t| t.mount.as_ref().map(|m| (t.id, &m.snapshot))),
    ) {
        state.mark_full_redraw();
    }

    let font_config = state.font_config.clone();
    // Effective global terminal size (config + global zoom). Per-pane offsets are applied inside
    // `sync_retained_terminal_layers`; this is the base/fallback.
    let app_font_size = state.app_font_size();
    let hyperlink_style = hyperlink_decor_from(state.appearance.terminal.hyperlink_style);
    // Link color: config override → theme accent.
    let hyperlink_color = state
        .appearance
        .terminal
        .hyperlink_color
        .unwrap_or(state.theme.accent)
        .to_f32x4();
    let ligatures = state.appearance.terminal.ligatures;
    let style = TerminalStyle {
        font_size: app_font_size,
        families: terminal_font_families_from(&font_config.family),
        surface_alpha: v.surface_alpha,
        ligatures,
        hyperlink_style,
        hyperlink_color,
    };
    sync_retained_terminal_layers(state, &terminals.0, style, (v.w, v.h), v.phys_size);
}

/// **What the chrome tree is built from, read out of the app** — the window's rebuild rule
/// ([`ChromeShape::signature`](crate::chrome::ChromeShape::signature)) is a function of this alone.
fn chrome_shape(state: &AppState) -> crate::chrome::ChromeShape<'_> {
    let following = state.client.following().map(|id| {
        let leader = state.windows.iter().find(|window| window.id == id);
        (id, leader.map(|window| window.title.as_str()))
    });
    crate::chrome::ChromeShape {
        scale_factor: state.scale_factor,
        views: state.pane_lines.views(&state.appearance.sidebar),
        active_workspace: state.layout().active_workspace_idx(),
        host: &state.chrome_host,
        bars: &state.bars,
        chrome: &state.chrome_state,
        title: &state.client.title,
        following,
    }
}
