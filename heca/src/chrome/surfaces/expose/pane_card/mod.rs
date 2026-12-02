//! **One pane, as a card** — the leaf of the map and the only thing in it with a surface.
//!
//! It owns what a card *is*: its name, whether it is its workspace's active pane, the cursor
//! signal that makes it the keyboard's target, what a click does, and what the delete letters do to
//! it. It owns nothing about **where** it goes or **how big** it is — a tiled card takes its share
//! of its [`ColumnCard`](super::column_card::ColumnCard), a floating one is placed at its own rect
//! by its [`WorkspaceRow`](super::workspace_row::WorkspaceRow). That split is why the same card
//! serves both.

use heca_core::layout::PaneId;
use heca_grid_ui::Component;
use heca_grid_ui::RowVariant;
use heca_grid_ui::builders::{EventExt, HintExt, IdentityExt, LayoutExt, Parent};
use heca_grid_ui::style::Length;
use heca_grid_ui::widgets::{Flex, GridCell, HintPlacement, Row};

/// The `key` of a pane's box — the row's one identity, so the cursor, the right-click target
/// and later a drag are three readers of a single declaration.
pub(crate) fn pane_key(pane_id: PaneId) -> String {
    format!("expose.pane.{}", pane_id.0)
}

/// Dispatch a registry action by name with integer arguments — the one door the map's delete keys
/// go through, so `x`, `X` and `d` are ordinary actions rather than a private path.
pub(crate) type DispatchAction = std::rc::Rc<dyn Fn(&str, &[(&str, i64)])>;

/// **Which typed characters the map's cards answer to**, one list per thing that can be deleted.
///
/// Plain data, so the map stays a composition that takes plain data and needs no `AppState`
/// — the lists are read from the built keymaps by [`register`](super::register) and handed
/// in. Empty lists are a working state, not a bug: a user who unbinds them gets a map with no
/// delete keys.
#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) struct ExposeDeleteKeys {
    /// `delete_pane` — the card the cursor is on.
    pub(crate) pane: Vec<String>,
    /// `delete_column` — the column that card sits in.
    pub(crate) column: Vec<String>,
    /// `delete_workspace` — the workspace that column sits in.
    pub(crate) workspace: Vec<String>,
}

/// **The seams the map binds**, gathered once and passed down the tree.
///
/// Each is an app concept — an action name, an intent — which is exactly what makes these
/// components rather than widgets. Passing the group rather than seven arguments per level
/// keeps a component's own properties readable as the properties they are.
pub(crate) struct ExposeCallbacks {
    /// Activate a card: focus the pane, hand the keyboard back, put the map away.
    pub(crate) choose: std::rc::Rc<dyn Fn(PaneId)>,
    /// Choose an empty workspace's card: go to that workspace, the same three-part act.
    pub(crate) choose_workspace: std::rc::Rc<dyn Fn(usize)>,
    /// Dispatch a registry action by name — how the delete letters act.
    pub(crate) delete: DispatchAction,
    /// Move the map's own highlight, the same intent `CardGrid::on_move` sends.
    pub(crate) cursor_to: std::rc::Rc<dyn Fn(PaneId)>,
    /// Put the map away — the `close_overlay` action, so a dismissal is the same act however it
    /// was asked for.
    pub(crate) dismiss: std::rc::Rc<dyn Fn()>,
    /// The letters, resolved from `[[keys.surface]] heca.expose`.
    pub(crate) keys: ExposeDeleteKeys,
}

/// One pane in the map. Properties in, a card and its cursor cell out.
pub(crate) struct PaneCard<'a> {
    /// Which pane this is — its identity in every intent the card sends.
    pub(crate) pane_id: PaneId,
    /// The display name, already composed by the one name composer (`pane_info_view`).
    pub(crate) name: &'a str,
    /// Is this its workspace's focused pane?
    pub(crate) active: bool,
    /// **Where the pane is** — its working directory, home-relative, or `None` when there is none
    /// to show. Shown under the name by the same [`FolderLine`](crate::components::FolderLine) the
    /// sidebar's row uses, so the map and the dock describe a pane the same way.
    pub(crate) folder: Option<&'a str>,
    /// **Is this where back-and-forth would take you?** (`prefix+i`.) The faintest of the marks —
    /// the map is where "where would I land" is most worth knowing.
    pub(crate) previous: bool,
    /// Where it sits, for the letters that delete the column and the workspace around it.
    pub(crate) ws_idx: usize,
    pub(crate) col_idx: usize,
    /// **Where the cursor goes if this card is deleted** — resolved by the row while this card and
    /// its neighbour both still exist, because afterwards there is nothing left to ask.
    pub(crate) next: Option<PaneId>,
    pub(crate) cb: &'a ExposeCallbacks,
}

impl PaneCard<'_> {
    /// Build the card and the cell the grid navigates it by.
    ///
    /// Returns the concrete [`Row`] rather than a boxed component **on purpose**: the parent still
    /// has to give it its size — a share of a column, or a rect of a row — and a box has no
    /// builders left to do it with.
    ///
    /// **It declares its own pick.** It used to be wrapped in a `KeyHint`, which is the shape from
    /// before `on_hint` moved onto every widget — and the wrapper then cost a
    /// letter of its own, because a picker saw two targets where an author had written one thing.
    /// `KeyHint` is for a region that is not a widget you can put a builder on; a card is one.
    pub(crate) fn build(self) -> (Row, GridCell) {
        // The card's own cursor signal, created before anything reads it: the `GridCell` lights it,
        // the card is focused by it, and both are the same value rather than two kept in step.
        let card = Row::new();
        let cell =
            GridCell::new(self.pane_id.0.to_string(), card.nav_state()).hovered(card.hovered());
        let mut card = card
            // **A card in the map is a SURFACE, not a wash.**
            //
            // It used to be `foreground` at `card_background_alpha` — 2% — which is a tint for a
            // card sitting on a background you control. This one sits on a full-screen overlay
            // above a *blurred photograph of the session*, whose brightness nothing here decides.
            // At 2% the card contributed nothing, so what made it visible at all was the theme's
            // glow: grid_tron has one and its cards read; mocha sets `glow_size = "none"` and its
            // cards vanished into the scrim, pale `foreground` text and all. An opaque `surface` is
            // a box in every theme, and `foreground` on `surface` is legible by the palette's own
            // construction.
            .variant(RowVariant::Filled)
            // **The name sits in the middle of the card.** A card in the map is a picture of a
            // pane, not a row in a list: there is no column of names to align down, and a label
            // against the left edge reads as the start of a list item. `Row` already centres on its
            // cross axis; this is the main one.
            .justify("center")
            .current(self.active)
            .previous(self.previous)
            // A card's states read on a card's scale — the active one wears the focused-pane frame,
            // the last visited one the theme's card-sized mark — and the `Filled` look owns both.
            // A view of that pane — the same letter it wears everywhere else.
            .key(pane_key(self.pane_id));
        // **The card the cursor is on holds the keyboard**, so its own handlers are what a key
        // reaches — and what it does not take bubbles up to the `CardGrid` for the nav keys,
        // exactly as a browser's listbox option does. The cursor signal *is* the
        // focus signal, so there is nothing to keep in step.
        let nav = card.nav_state();
        card.base_mut().follow_focus(nav);
        let card = card
            .on_text_input(delete_keys(
                self.cb.keys.clone(),
                self.cb.delete.clone(),
                self.cb.cursor_to.clone(),
                self.pane_id,
                self.next,
                self.ws_idx,
                self.col_idx,
            ))
            // Click to go there. `Row` already provides the hover tint and the press handling, so
            // the mouse costs one line rather than a second input path.
            .on_click({
                let choose = self.cb.choose.clone();
                let id = self.pane_id;
                move |_| choose(id)
            })
            .child({
                // The name, and under it where the pane is — one column so a card with no folder
                // to show lays out exactly as it did before (a one-child column adds no gap).
                // Nothing to show *is* the setting being off — `model` resolved both into the same
                // absence, an empty path, so a card has one question to answer rather than two. A
                // card centres its content, so there is nothing to step in from (no indent).
                let folder =
                    crate::components::FolderLine::new().path(self.folder.unwrap_or_default());
                Flex::column()
                    .align("center")
                    .gap(heca_grid_ui::style::Spacing::Px)
                    // **A card is a share of the strip, so its content absorbs the squeeze** —
                    // which is how a widget asks for it here (`Style::flex_shrink`: nothing shrinks
                    // unless it says so). Without it the block keeps its natural width, the card
                    // cannot be narrower than the longest path inside it, and a narrow window drew
                    // every card's text across its neighbours.
                    .shrink(1.0)
                    .max_width(Length::FULL)
                    // The name as every surface shows it — and it stays inside the card, however
                    // narrow the window makes it (`components::PaneName`).
                    .child(
                        // Regular, and the readable foreground the card hands its content.
                        crate::components::PaneName::new(self.name)
                            .weight(heca_grid_ui::style::FontWeight::Regular)
                            .build(),
                    )
                    .child(folder)
            });
        // **Type a letter to jump to any card**. One line on the widget, which is
        // the whole of it: the framework collects the declaration out of the laid-out tree
        // (`collect_hint_targets` already walks every visible layer) and paints the letters itself.
        // Nothing is registered, so nothing has to be un-registered when the map rebuilds — and a
        // plugin's own surface gets the picker by writing this same line (⭐⭐ RULE ZERO).
        //
        // **A pick and a click point at the same closure here, and that is worth saying out loud**
        // because the default assumption is the opposite: the two are different gestures and a
        // surface may answer them differently. In the sidebar a pick means *look at that one* and
        // keeps the keyboard, while a click means *go there and leave*. In the map both mean choose
        // that pane — the map exists to be left.
        let card = card
            .on_hint({
                let choose = self.cb.choose.clone();
                let id = self.pane_id;
                move || choose(id)
            })
            // **Top-left, inside the card.** `CenterRight` put the letter on the card's right
            // border, where it reads as falling out of the box — and it was invisible as a choice
            // until now, because the deleted host pass drew every large target's cap in a top band
            // and ignored what the widget declared.
            .hint_placement(HintPlacement::TopLeft);
        (card, cell)
    }
}

/// What `x` / `X` / `d` do to the card they are pressed on: delete the pane, its column, or the
/// whole workspace.
///
/// One handler for both the tiled cards and the floating ones, because a float answers `x` the same
/// way — it is a pane. `X` and `d` name the column and workspace the card sits in, which the card
/// knows because it was built inside them; nothing is looked up and no cursor is consulted.
///
/// **The letters come from `[[keys.surface]] heca.expose`**, not from this file.
/// They used to be literals here, which made them the one part of the map a user could not rebind
/// while the workspaces dock's identical `x` sat in `keybindings.default.toml`. The *handler* stays
/// on the card, because the card is what knows which pane, column and workspace it is — the host
/// resolves which letters, the widget resolves what they act on.
fn delete_keys(
    keys: ExposeDeleteKeys,
    delete: DispatchAction,
    cursor_to: std::rc::Rc<dyn Fn(PaneId)>,
    pane_id: PaneId,
    next: Option<PaneId>,
    ws_idx: usize,
    col_idx: usize,
) -> impl FnMut(&mut heca_grid_ui::event::EventCx<'_>) + 'static {
    use heca_grid_ui::event::Event;
    move |cx| {
        // **The typed character, not the key** — because `x` and `X` are the same *key*.
        // `Event::Key` deliberately carries no modifiers (a chord is resolved in the keymap, so a
        // widget sees `Char('x')` with or without Shift); the case lives in the text the platform
        // committed, which is exactly what `TextInput` is for — `Shift+2` is `Char('2')` as a key
        // and `"@"` as text. Reading the key made `X` do what `x` does.
        let Event::TextInput(typed) = cx.event() else {
            return;
        };
        let typed = typed.as_str();
        let matches = |bound: &[String]| bound.iter().any(|k| k == typed);
        let dispatched = if matches(&keys.pane) {
            // **Hand the cursor on before the card goes.** The neighbour was resolved while this
            // row still had both of them; after the delete there is nothing left to ask. Sent
            // first so the rebuild the delete triggers already finds the cursor moved — the events
            // are queued and processed in order.
            if let Some(next) = next {
                cursor_to(next);
            }
            delete("close_pane_by_id", &[("pane_id", pane_id.0 as i64)]);
            true
        } else if matches(&keys.column) {
            // A column is named by the workspace holding it, so both indices go in one intent.
            //
            // The shipped default is `r`, not `X`: `x` and `X` are the same *key* and only differ
            // as typed text, so the pair read as one gesture with a modifier that the key layer
            // cannot see. Three plain letters, one per thing — pane, column, workspace — is what a
            // user can actually keep in their head.
            delete(
                "delete_column",
                &[("ws_idx", ws_idx as i64), ("col_idx", col_idx as i64)],
            );
            true
        } else if matches(&keys.workspace) {
            delete("delete_workspace", &[("ws_idx", ws_idx as i64)]);
            true
        } else {
            false
        };
        // Claim only what was acted on, so every other key still bubbles to the grid for the nav.
        if dispatched {
            cx.stop_propagation();
        }
    }
}

#[cfg(test)]
mod tests;
