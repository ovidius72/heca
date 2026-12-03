//! The `workspaces` container's render seam: the store and the build context read once, and the
//! [`DockView`] built from them.

use super::dock_view::DockView;
use super::seams::{DockRegistries, DockSeams};
use crate::chrome::{BuildCx, WidgetModel};
use crate::providers::ChromeCtx;
use heca_grid_ui::widgets::Flex;

/// The render seam: project the frame's workspace tree into the container body.
///
/// Every input is read off the two contexts — nothing is captured — so one plain `fn`
/// serves as the build hook for every mount of this container.
///
/// Outside a render pass the context carries no tree/theme/emitter
/// ([`ChromeCtx::new`] vs [`ChromeCtx::for_build`]), so there is nothing to project:
/// the body is an empty column. That is a real state — a host may build a
/// contribution just to read its metadata — not an error, so it does not panic.
pub(super) fn build_body(ctx: &ChromeCtx<'_>, bx: &mut BuildCx<'_>) -> WidgetModel {
    let (Some(theme), Some(emit)) = (ctx.theme(), ctx.emit_intent()) else {
        return heca_grid_ui::WidgetModel::new(Flex::column());
    };
    let state = ctx.state();
    // **This component's model and catalog come from its own state** — the shared
    // context carries only what is true for any component. The borrow is a `RefCell`: it lasts for
    // the projection, which reads the store but never writes back into it.
    let tree = state.workspaces().tree();
    let programs = state.workspaces().programs();
    // The three registries are borrowed as *disjoint* fields, which is exactly why they
    // are plain fields on `BuildCx` and not accessor methods: `bx.signals()` three times
    // in one call would be three overlapping `&mut *bx` borrows.
    // This placement's own scroll offset, keyed by mount id: place the container twice and each
    // keeps its own position, while the workspaces it shows come from the shared store either way.
    let scroll = state.container_scroll(bx.container_id());
    let ws_state = state.workspaces();
    // Read the id out before the registries are taken: `container_id()` borrows `bx`, and the two
    // registries below borrow it mutably.
    let mount = bx.container_id().to_string();
    // **The only file that touches `ChromeCtx`.** Everything below this line takes plain data plus
    // the seams it binds, so every component of this dock can be built in a test without a window.
    let seams = DockSeams {
        // This placement's id — the rows' cursor signals are keyed by it, so two seatings of one
        // container light different rows.
        mount: &mount,
        theme,
        programs: &programs,
        emit,
        catalog: ctx.action_catalog().expect("a render pass has the catalog"),
        ws_state,
        panes: state.panes(),
        // Read once here rather than by each row: a workspace, a column and a card all ask the
        // same question of it, and asking the store three hundred times is three hundred chances
        // to ask it differently.
        active_pane: ws_state.active_pane(),
    };
    // The three registries are borrowed as *disjoint* fields, which is exactly why they
    // are plain fields on `BuildCx` and not accessor methods: `bx.signals()` twice
    // in one call would be two overlapping `&mut *bx` borrows.
    let mut reg = DockRegistries {
        signals: bx.signals,
        drag: bx.drag,
    };
    heca_grid_ui::WidgetModel::new(
        DockView {
            tree: &tree,
            scroll,
        }
        .build(&seams, &mut reg),
    )
}
