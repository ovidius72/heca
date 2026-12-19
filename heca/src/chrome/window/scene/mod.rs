//! **Building and painting the chrome scene** — the root tree, the sidebar shell, and every
//! drawing pass the host runs over it (bell flash, link hints, scrollback search).
//!
//! ⚠️ A drag is **not** one of these passes. The insertion line, the swap outline and the picture
//! of the thing under the pointer are drawn by the widgets the drag passes through, inside
//! `heca_grid_ui::paint_child` — so nothing opts in and a plugin's row gets them free.
//!
//! ⚠️ The app must **never** draw a hint letter itself. A widget carrying a letter has it drawn by
//! the framework inside `heca_grid_ui::paint_child`; a host pass that stamps its own keycap is the
//! mistake that was deleted once already, and it is the reason the passes below draw everything
//! except letters.
//!
//! Split out of `chrome/mod.rs`. Nothing here is new; the passes are unchanged.

mod bar;
mod chrome_root;
mod dock_gap;
mod dock_stack;
mod focus_and_pick;
mod sidebar_shell;
mod with_header;

use crate::chrome::*;
use bar::BarShell;
use chrome_root::{ChromeFrame, ChromeRoot};
use dock_gap::dock_gap;
pub(super) use dock_stack::rearrange_docks;
use focus_and_pick::focus_and_pick;

pub(super) use sidebar_shell::build_sidebar_shell;
use with_header::with_header;

/// Build the body of a chrome **region** from whatever the [`ChromeHost`] has seated in
/// it — the render half of the pluggable-chrome contract.
///
/// For each mounted container, in the host's order: ask its provider for a
/// [`Contribution`] and call the container's `build` seam. The other contribution kinds
/// belong to other hosts (bars take `ToolbarGroup`/`StatusSegment`, overlays go to the
/// overlay host), so a region ignores them rather than guessing.
///
/// `None` — not an empty widget — when nothing is mounted, so the shell can tell "no
/// provider here" from "a provider that built an empty body".
///
/// Takes the three registries rather than a ready-made [`BuildCx`] because the context is **per
/// container**, not per region: each build hook is told which mount it is building, so it can ask
/// for state that is per mount (its own scroll offset). One `BuildCx` for a whole region could not
/// carry that.
pub(in crate::chrome) fn build_region_content(
    host: &ChromeHost,
    region: RegionId,
    ctx: &crate::providers::ChromeCtx<'_>,
    signals: &mut ChromeSignals,
    drag: &mut DragItemRegistry,
) -> Option<WidgetModel> {
    let seats = host
        .contributions(region)
        .iter()
        .filter_map(|mounted| match mounted.provider().build_contribution(ctx) {
            Contribution::Container(c) => {
                let id = mounted.id();
                drag.register(id, ChromeDragItem::Dock(id.to_owned()));
                let mut bx = BuildCx::new(id, signals, drag);
                let body = mounted.present((c.build)(ctx, &mut bx));
                // **How big it is and where it sits.** Whoever added the dock may have said
                // (`.flex` / `.order` on the dock as it was appended), and that wins; otherwise the
                // dock's own body says (`.flex(n)` / `.order(..)`, natively or as a described
                // property); otherwise one equal part, in the order added. The region never writes
                // a size of its own: it is a list anyone may append to.
                let placed = mounted.placement();
                let own = &body.base().style.layout;
                // A share the user gave by hand (resizing) wins over both.
                let parts = mounted
                    .hand_share()
                    .or(placed.flex)
                    .or(own.flex)
                    .unwrap_or(1.0);
                mounted.set_body_order(own.order);
                let folded = ctx.state().is_container_collapsed(id);
                let parts = if folded { 0.0 } else { parts };
                let body = with_header(body, id, &c.title, folded, parts);
                let seat = focus_and_pick(body, id, mounted.keyboard_navigable(), c.movable, ctx)
                    .flex(parts)
                    .min_height(Length::ZERO);
                Some((mounted.shown_order(), id.to_owned(), seat))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    (!seats.is_empty()).then(|| {
        dock_stack::stack(dock_stack::children(
            host,
            region,
            seats,
            drag,
            ctx.emit_intent(),
        ))
    })
}

/// Render a chrome fixture using the same frame operation as a window.
#[cfg(test)]
pub(crate) fn paint_chrome_root(root: &mut Flex, w: f32, h: f32, theme: &GuiTheme) -> Scene {
    heca_grid_ui::testing::scene(root, Size::new(w.into(), h.into()), theme)
}

/// Build the chrome root tree from app state (the expensive part — creates the
/// widget tree and its signals). Call only when [`ChromeShape::signature`] changes.
pub(crate) fn build_chrome_root(
    state: &crate::app_state::AppState,
) -> (
    impl heca_grid_ui::Component,
    DragItemRegistry,
    ChromeIntentEmitter,
) {
    let (side_bg, _sidebar_bg) = chrome_colors(state);
    let theme = chrome_gui_theme(state);
    let mut signals = ChromeSignals::default();
    let mut drag_items = DragItemRegistry::default();
    let emit_intent = ChromeIntentEmitter::new(
        &state.event_proxy,
        crate::app::interaction::InteractionSource::MouseLeftSidebar,
    );

    // Left and right are two instances of the SAME `build_sidebar_shell` (one
    // component), differing only by side and mounted content: the left hosts the
    // `WorkspacesContainer`, the right is an empty placeholder until it gains a Provider.
    // The region body is whatever the `ChromeHost` has seated in that region — the app
    // no longer knows that the left sidebar happens to hold the workspace tree. Moving
    // the `workspaces` container to the right region (`ChromeHost::move_container`) moves
    // its UI with it, with no change here.
    //
    // The context carries only what every component needs — the frame's theme and the intent sink.
    // A component's own model is its own to read, so the host no longer borrows
    // one component's tree here on everybody's behalf.
    let ctx = crate::providers::ChromeCtx::for_build(
        &state.chrome_state,
        &theme,
        &emit_intent,
        &state.action_catalog,
    )
    .with_move_key(state.settings.interactive_move_modifier);

    // Each sidebar follows its own width and whether it is shown, so both are built always: a
    // hidden one takes no room, and a toggle or a new width rebuilds nothing.
    let mut sidebar = |region: RegionId, width, look: &SidebarLook| {
        let content = build_region_content(
            &state.chrome_host,
            region,
            &ctx,
            &mut signals,
            &mut drag_items,
        );
        let shown = state.chrome_state.shown(region);
        build_sidebar_shell(region, width, move || !shown.get(), look, content)
    };
    let left_sidebar = sidebar(
        RegionId::LeftSidebar,
        state.chrome_state.left.size,
        &SidebarLook::left(state),
    );
    let right_sidebar = sidebar(
        RegionId::RightSidebar,
        state.chrome_state.right.size,
        &SidebarLook::right(state),
    );

    // The two bars: whatever items each holds, in the parts they were placed in, each at least its
    // least height and hidden while it is not shown. The toggles that bring a hidden sidebar back
    // are items like any other, so they are in the top bar whenever it is.
    let bar = |id: BarId| {
        BarShell {
            bar: id,
            host: &state.bars,
            ctx: &ctx,
            fill: side_bg,
            least: state.bar_least_height(id),
            shown: state.bar_shown(id),
        }
        .build()
    };
    let mut root = ChromeRoot::frame(
        ChromeFrame {
            top_bar: bar(BarId::Top),
            bottom_bar: bar(BarId::Bottom),
            sidebar_gap: state.appearance.effective_sidebar_gap(),
        },
        left_sidebar,
        right_sidebar,
    );
    // A seat replacement restores keyboard ownership immediately. Its children
    // must already be present when the window installs it, before the next layout.
    heca_grid_ui::Component::remeasure(&mut root);
    // The identity rule's warning half: a collection of ours whose items were
    // never keyed loses its cursor position and its hint letters on the next rebuild, and nothing
    // fails when it does. Said once per distinct finding, in debug builds only.
    crate::chrome::input::identity::report_ambiguous_widgets("chrome", &root);
    // **What a widget in the chrome names goes out as a chrome gesture** — through this tree's own
    // emitter, the source `pick_source` reads for the chrome. A dock seated inside listens for
    // itself (nearer wins) and adds its seat.
    let root = {
        let emit = emit_intent.clone();
        root.on_dispatch(move |intent| emit.fire_intent(intent))
    };
    (root, drag_items, emit_intent)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(in crate::chrome) use tests::dock_window;
