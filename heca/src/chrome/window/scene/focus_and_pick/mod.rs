use crate::chrome::*;
use heca_grid_ui::builders::DragExt;

/// Wrap a container body in the two things the **host** owns about it: the region it names itself
/// as (so the keyboard can be given to it, and a press inside it resolves back to it), and its
/// letter while a dock pick is open.
///
/// Both are host state, not container state — a container cannot know which letter it was given
/// among its siblings — so they are applied here rather than left to each provider to remember.
/// Neither wrapper has a box of its own (`display: contents`): the body is laid out in the region
/// as if unwrapped, and events, focus and drag go straight through to it.
///
/// The focus ring is not wired: the region draws it itself while the keyboard is anywhere inside it
/// (`FocusScope`), so the ring and the keys can never disagree about which dock has focus.
pub(super) fn focus_and_pick(
    body: WidgetModel,
    container: &str,
    has_cursor: bool,
    movable: bool,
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
            FocusScope::new()
                .child(body)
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
        None => FocusScope::new().child(body),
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
            .hint_position(HintPosition::Top)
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
            .drag_by_handle(true)
            .accepts_beside([crate::chrome::DOCK_DRAG_KIND]),
    )
}
