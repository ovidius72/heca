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
mod sidebar_shell;

use crate::chrome::*;
use bar::BarShell;
use chrome_root::{ChromeFrame, chrome_root};
use dock_gap::dock_gap;
use heca_grid_ui::builders::DragExt;
use heca_grid_ui::builders::PlaceExt as _;
use heca_grid_ui::builders::PresenceExt as _;
use heca_grid_ui::style::Overflow;
use heca_grid_ui::widgets::{DockFrame, Grid};
pub(super) use sidebar_shell::build_sidebar_shell;

/// Wrap a container body in the two things the **host** owns about it: the region it names itself
/// as (so the keyboard can be given to it, and a press inside it resolves back to it), and its
/// letter while a dock pick is open.
///
/// Both are host state, not container state — a container cannot know which letter it was given
/// among its siblings — so they are applied here rather than left to each provider to remember.
/// Both wrappers are transparent: they hug the body and route events, focus and drag straight
/// through, so the container behaves exactly as it does unwrapped.
///
/// The focus ring is not wired: the region draws it itself while the keyboard is anywhere inside it
/// (`FocusScope`), so the ring and the keys can never disagree about which dock has focus.
fn focus_and_pick(
    body: WidgetModel,
    container: &str,
    has_cursor: bool,
    movable: bool,
    headed: bool,
    ctx: &crate::providers::ChromeCtx<'_>,
) -> WidgetModel {
    let move_key = ctx
        .move_key()
        .unwrap_or(heca_config::theme::ModifierKey::Super);
    // Stamp the placement id on the outermost wrapper, so a press anywhere inside — including on a
    // widget that consumes it — resolves back to this container (`nav::scope_at`).
    // It goes here because this is the one place the host already wraps every
    // mount, so a container gets click-to-focus with nothing declared, a plugin's included.
    // **A click anywhere inside this container focuses it** — declared as a handler on the wrapper
    // the host already puts round every mount, so a container gets click-to-focus with nothing
    // written, a plugin's included. It bubbles: a click on a row runs the row's handler first and
    // then this one, and a click on the container's padding reaches only this one — which is the
    // rule "clicking a container's padding is not a request to move the cursor", free, instead of
    // read off a second geometric hit-test.
    //
    // No guard: `FocusDock` only focuses, and focusing the dock that already has the keyboard is a
    // no-op. `ToggleDock` carries the toggle.
    //
    // **Whatever a widget inside names goes out as this dock's own** — seated here and judged as a
    // gesture in this region, exactly what `fires` / `picks` do. So a row writes
    // `.on_activate(Intent::new(..))` or `ev.dispatch(..)`, a plugin's included, and never carries
    // the mount or the emitter to do it.
    let focus_scope = match ctx.emit_intent() {
        Some(emit) => {
            let focus = emit.clone();
            let route = emit.clone();
            let id = container.to_string();
            let seat = id.clone();
            FocusScope::new(body)
                .on_click(move |_| {
                    focus.fire(crate::app::interaction::InteractionIntent::ActivateAction(
                        crate::input::WmAction::FocusDock {
                            dock: Some(id.clone()),
                        },
                    ));
                })
                .on_dispatch(move |intent| {
                    route.fire_intent(crate::chrome::input::emitter::seated(&seat, intent))
                })
        }
        None => FocusScope::new(body),
    };
    heca_grid_ui::WidgetModel::new(
        focus_scope
            // **The dock's own letter belongs to the dock pick, not the ordinary one.** Clicking
            // this wrapper focuses the container, which is what makes it actionable and therefore
            // lettered — but that is a keyboard destination `prefix+Shift+e` already offers, so in
            // `prefix+/` it was a letter per placement pointing at something with its own key.
            .hint_scope([crate::chrome::DOCK_PICK_SCOPE])
            // Top-centre over a tall dock, in the `warning` tone, so a dock letter reads distinctly
            // from a pane pick (accent) and a column pick (success) — a meaning, resolved against
            // the theme when the letter is drawn.
            .hint_placement(HintPlacement::TopCenter)
            .hint_tone(heca_grid_ui::Tone::Warning)
            // **A dock with its own cursor keeps the keyboard itself**, so `Enter` and `j`/`k` act
            // on its cursor, never on whichever row was clicked last.
            .keeps_keyboard(has_cursor)
            // Still declared: `offer_hint_by_key` matches it so the DOCK PICK can letter this
            // container (`chrome/hint/letters.rs`). It is no longer read by any hit-test.
            .scope_key(container)
            // **A dock is carried by the window's move key and lands beside another** — the same
            // key that carries a pane, so moving a container is one gesture wherever it is. Held,
            // it wins over the rows inside (`DragExt::draggable_when`). A dock that says it does
            // not move is still a place to land beside. What the drop means is the host's
            // (`chrome::dock_drop_action`), posted as a `chrome.container.*` action.
            .draggable_as(movable.then_some(crate::chrome::DOCK_DRAG_KIND))
            .draggable_when(move |held| crate::modifier::held(move_key, held))
            // With a header, its grip picks the dock up with no key as well.
            .drag_by_handle(headed)
            .accepts_beside([crate::chrome::DOCK_DRAG_KIND]),
    )
}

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
    // What each dock built, before the host wraps it: whether there are headers depends on how
    // many there are, so they are all built first.
    struct Built {
        order: heca_grid_ui::order::Order,
        id: String,
        title: String,
        body: WidgetModel,
        parts: f32,
        navigable: bool,
        movable: bool,
    }
    let mut built = host
        .contributions(region)
        .iter()
        .filter_map(|mounted| match mounted.provider().build_contribution(ctx) {
            Contribution::Container(c) => {
                drag.register(c.id.clone(), ChromeDragItem::Dock(c.id.clone()));
                let mut bx = BuildCx::new(&c.id, signals, drag);
                let body = (c.build)(ctx, &mut bx);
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
                let order = placed.order.or(own.order).unwrap_or_default();
                Some(Built {
                    order,
                    id: c.id.clone(),
                    title: c.title.clone(),
                    body,
                    parts,
                    navigable: mounted.keyboard_navigable(),
                    movable: c.movable,
                })
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    // Lower first; ties — and every dock that said nothing — keep the order they were added.
    built.sort_by_key(|dock| dock.order);
    // **Every dock has a header**: its name, the grip it is dragged by, and the fold — alone in its
    // region too, so a dock looks and moves the same whatever sits beside it.
    let headed = !built.is_empty();
    let bodies = built
        .into_iter()
        .map(|dock| {
            let folded = headed && ctx.state().is_container_collapsed(&dock.id);
            // A folded dock is its header alone, sized to it; the others share what is left.
            let parts = if folded { 0.0 } else { dock.parts };
            let body = match headed {
                true => with_header(dock.body, &dock.id, &dock.title, folded, parts),
                false => dock.body,
            };
            // The part goes on the OUTERMOST node, so it has to be applied after the wrappers:
            // a part set only on the body would leave the wrapper content-sized and divide
            // nothing (one level up).
            (
                dock.order,
                dock.id.clone(),
                // The part goes on the OUTERMOST node, so it is said after the wrappers: a part set
                // only on the body would leave the wrapper content-sized and divide nothing.
                focus_and_pick(body, &dock.id, dock.navigable, dock.movable, headed, ctx)
                    .flex(parts)
                    .overflow_y(Overflow::Hidden),
            )
        })
        .collect::<Vec<_>>();
    let ids: Vec<String> = bodies.iter().map(|(_, id, _)| id.clone()).collect();
    let mut bodies: Vec<WidgetModel> = bodies.into_iter().map(|(_, _, body)| body).collect();
    match bodies.len() {
        0 => None,
        // One container owns the region: its own share already makes it fill the region, so
        // there is nothing to wrap it in.
        1 => bodies.pop(),
        // Several containers share a region: a column of them in the host's order (the order
        // `reorder`/`move_container` maintain), **each taking the part its own `.flex` asked for**.
        // A list of like things, so a `Flex` — never a grid, whose template would be a size list
        // written for a fixed number of docks.
        //
        // The column itself takes the whole region (`.flex(1.0)`), so it is the region's box that
        // gets divided rather than its content's height.
        _ => {
            let gap = host
                .layout(region)
                .gap
                .unwrap_or(heca_grid_ui::style::Space::Step(
                    heca_grid_ui::style::Spacing::S2,
                ));
            // No gap on the column itself: the space between two docks is a widget of its own, so a
            // dock dropped there has somewhere to land (after the dock above). It is the same space
            // as before — the gap above the rule, the rule, the gap below.
            // Docks in the host's order, with the space between each pair before the one below.
            let mut bodies = bodies.into_iter();
            let first = bodies.next();
            let rest: Vec<WidgetModel> = ids
                .windows(2)
                .zip(bodies)
                .flat_map(|(pair, body)| [dock_gap(&pair[0], &pair[1], gap, drag, ctx), body])
                .collect();
            Some(heca_grid_ui::WidgetModel::new(
                Flex::column()
                    .flex(1.0)
                    .overflow_y(Overflow::Hidden)
                    .child(first)
                    .child(rest),
            ))
        }
    }
}

/// **A dock's header**, shown while its region holds more than one: the grip it is dragged by, its
/// name, and the fold at the end — then the body, hidden while folded. A `Row` (the row a dock's
/// cursor can stand on) holding the small widgets, at the region's normal size; the rows inside a
/// dock are smaller.
fn with_header(body: WidgetModel, id: &str, title: &str, folded: bool, parts: f32) -> WidgetModel {
    // A folded dock is its header alone: the body is not shown.
    let body = WidgetModel::new(
        heca_grid_ui::widgets::Visibility::new()
            .visible(!folded)
            .child(body),
    );
    let fold = Intent::new("chrome.container.toggle_collapsed")
        .arg("container_id", PropValue::Text(id.to_string()));
    let caret = match folded {
        true => heca_grid_ui::Glyph::CaretRight,
        false => heca_grid_ui::Glyph::CaretDown,
    };
    // A `Row` so the dock's cursor can stand on it (it lights by its key, like any row), holding
    // the parts: the grip, the name, the caret.
    let header = heca_grid_ui::widgets::Row::new()
        // The theme's surface behind it — a shade apart from the dock's rows (their titles have
        // none, its pane cards the `Tinted` veil), so the dock reads as the thing that holds them.
        .variant(heca_grid_ui::widgets::RowVariant::Filled)
        .key(crate::chrome::dock_header_key(id))
        .on_press(fold)
        // The parts straight in the row, so its own air is the only air: grip, name, caret.
        .align("center")
        .gap(heca_grid_ui::style::Spacing::S2)
        .child(Label::new(DockFrame::GRIP).drag_handle())
        .child(Label::new(title).grow(1.0))
        .child(Icon::new(caret));
    // With a share, the body fills what is left under the header and the column fills the dock's
    // slot; with none ("size me to my content") neither grows — a zero base size inside a
    // content-sized parent would collapse it to nothing.
    let fills = |model: WidgetModel| match parts > 0.0 {
        true => model.flex(1.0).overflow_y(Overflow::Hidden),
        false => model,
    };
    fills(WidgetModel::new(
        Flex::column().child(header).child(fills(body)),
    ))
}

/// **Lay the whole window tree out at `size`** — the one way the window is laid out, by the frame's
/// first pass and by the paint alike. Returns how many nodes the pass changed.
///
/// Always the whole tree from its root: the layout is kept on the root between passes, so a second
/// pass in the same frame answers from it and redoes only what changed in between. Laying a part
/// of the tree out on its own would keep a second copy over the same nodes, and the two would undo
/// each other on every pass — each frame paying for two full layouts.
pub(crate) fn lay_out_window(root: &mut Flex, size: Size, theme: &GuiTheme) -> usize {
    let mut engine = LayoutEngine::new().theme(theme);
    engine.compute(root, size);
    engine.updated_nodes()
}

/// Layout + paint a (retained) chrome root tree into a [`Scene`] at the window size.
/// Re-run every frame; cheap and creates no signals (those live in the retained tree).
pub(crate) fn paint_chrome_root(root: &mut Flex, w: f32, h: f32, theme: &GuiTheme) -> Scene {
    let mut scene = Scene::new();
    {
        let _s = crate::slow_steps::step("frame.chrome_layout");
        lay_out_window(root, Size::new(w as f64, h as f64), theme);
    }
    {
        let _s = crate::slow_steps::step("frame.chrome_paint");
        let mut cx = PaintCx::new(&mut scene, theme).with_viewport(Size::new(w as f64, h as f64));
        heca_grid_ui::paint_child(root, &mut cx);
    }
    scene
}

/// Build the chrome root tree from app state (the expensive part — creates the
/// widget tree and its signals). Call only when [`ChromeShape::signature`] changes.
pub(crate) fn build_chrome_root(
    state: &crate::app_state::AppState,
) -> (
    Grid,
    DragItemRegistry,
    crate::app::interaction::InteractionSource,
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
    let root = chrome_root(
        ChromeFrame {
            top_bar: bar(BarId::Top),
            bottom_bar: bar(BarId::Bottom),
            sidebar_gap: state.appearance.effective_sidebar_gap(),
        },
        left_sidebar,
        right_sidebar,
    );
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
    let source = emit_intent.source();
    (root, drag_items, source)
}

#[cfg(test)]
mod tests;
