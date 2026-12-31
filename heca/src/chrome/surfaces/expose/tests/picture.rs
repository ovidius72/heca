//! What is drawn: only panes and empty workspaces have a surface, the map fits the window, and
//! every card is a pick target.

use super::*;

/// **Every card in the map is a pane or an empty workspace, and nothing else has a surface.** The
/// workspace name was a fixed gutter column that pushed every strip inwards, so a row stopped lining
/// up with the screen it is a picture of; niri's overview labels nothing either. An empty
/// workspace is an empty card, with no words: a workspace is always selectable, in the map too.
#[test]
fn a_row_carries_no_workspace_label() {
    let s = session();
    let rows = model(s.l(), |p| p.title.clone(), false);
    let mut root = map(
        &rows,
        None,
        &LayoutOptions::default(),
        &shipped_keys(),
        None,
    );
    root.show(); // as the layer stack shows it — see `built`

    // What is *drawn*, not what the tree holds — the question is whether a workspace name ever
    // reaches the screen.
    let viewport = heca_grid_ui::Size::new(1200.0, 800.0);
    let theme = heca_grid_ui::theme::Theme::default();
    let scene = heca_grid_ui::testing::scene(root.as_mut(), viewport, &theme);
    let seen: Vec<String> = scene
        .iter()
        .filter_map(|c| match c {
            heca_grid_ui::DrawCommand::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        !seen
            .iter()
            .any(|t| t == "Editing" || t.starts_with("Workspace ")),
        "no workspace name is drawn; the map showed: {seen:?}",
    );
    assert!(
        seen.iter().any(|t| t == "a"),
        "the pane names are still there: {seen:?}"
    );

    // **Everything the map DRAWS lives in the scene's OVERLAY layer**, because `Overlay` paints
    // through `PaintCx::with_overlay`. A host deciding whether to flush the layer pass by
    // asking "did the base layer draw anything" gets `no` and skips it, and `prefix+Tab` shows
    // nothing at all — which is exactly what happened.
    //
    // The one thing in the base layer is the **frost request**, and it is there on purpose: the
    // host performs the requests between flushing the base and flushing the overlay bands, so a
    // backdrop recorded with the visuals would blur the frame *after* the surface it is meant
    // to sit under. Nothing is drawn there — the blur is GPU work the host does, not a shape.
    assert!(
        scene
            .base_layer()
            .iter()
            .all(|c| matches!(c, heca_grid_ui::DrawCommand::Host(_))),
        "the map draws nothing into the base layer — do not gate its flush on that",
    );
    assert!(
        scene.has_overlay(),
        "and everything it draws is in the overlay layer"
    );
}

/// **The map fills the window it is given, inside the panel's own padding.** The assembled
/// layer is where the overlay's viewport margin and the panel padding actually appear — the two
/// terms a hand-computed fit kept forgetting — so this is the assembled version of
/// `ExposeGrid`'s box test.
#[test]
fn the_assembled_map_stays_inside_the_window() {
    for (w, h) in [(1280.0, 800.0), (1900.0, 1200.0), (800.0, 600.0)] {
        let s = session();
        let rows = model(s.l(), |p| p.title.clone(), false);
        let mut root = map(
            &rows,
            Some(PaneId(1)),
            &LayoutOptions::default(),
            &shipped_keys(),
            None,
        );
        heca_grid_ui::testing::scene(
            root.as_mut(),
            heca_grid_ui::Size::new(w, h),
            &Default::default(),
        );
        let drawn = crate::chrome::surfaces::expose::testing::cards_bounds(root.as_ref())
            .expect("the map has cards");
        assert!(
            drawn.loc.x >= 0.0
                && drawn.loc.y >= 0.0
                && drawn.loc.x + drawn.size.w <= w + 1.0
                && drawn.loc.y + drawn.size.h <= h + 1.0,
            "in {w}x{h} the cards reach {drawn:?}",
        );
        let card =
            card_of(root.as_ref(), &pane_card::pane_key(PaneId(1))).expect("the first pane's card");
        assert!(
            card.size.h > h * 0.3,
            "and a card is a pane-shaped box, not a sliver: {card:?} in {w}x{h}",
        );
    }
}

/// **The map declares its own picker, and its cards declare their own picks**.
///
/// Both halves, because either alone is silent: an action nothing declares is a no-op that
/// looks exactly like a typo, and a picker over cards that declare nothing shows no letters.
#[test]
fn the_map_owns_its_picker_and_every_card_is_a_target() {
    let s = session();
    let rows = model(s.l(), |p| p.title.clone(), false);
    let mut root = map(
        &rows,
        Some(PaneId(1)),
        &LayoutOptions::default(),
        &shipped_keys(),
        None,
    );
    // Open, as the host shows it: a closed map is gone to every walk, its picker included.
    root.show();
    heca_grid_ui::testing::scene(
        root.as_mut(),
        heca_grid_ui::Size::new(1280.0, 800.0),
        &Default::default(),
    );

    assert!(
        heca_grid_ui::collect_actions(root.as_ref()).contains(&PICK_ACTION.to_string()),
        "the map declares its own pick action, rather than borrowing the app's",
    );
    assert_eq!(
        heca_grid_ui::collect_hints(root.as_ref()).len(),
        3,
        "one pick target per card in the fixture's session — two panes and the empty workspace",
    );
}

/// **The map's backdrop is the theme's background at its scrim opacity, read when drawn** — the
/// map is built with no theme at all, and painted under a new theme it takes that theme's colours.
#[test]
fn the_backdrop_is_the_painting_themes_background_at_its_scrim() {
    let s = session();
    let rows = model(s.l(), |p| p.title.clone(), false);
    let mut root = map(
        &rows,
        None,
        &LayoutOptions::default(),
        &shipped_keys(),
        None,
    );
    root.show();
    let viewport = heca_grid_ui::Size::new(1200.0, 800.0);
    let mut theme = heca_grid_ui::theme::Theme::default();
    theme.colors.background = heca_grid_ui::Color::rgb(0x21, 0x43, 0x65);
    theme.colors.interaction.scrim = 77;
    let scene = heca_grid_ui::testing::scene(root.as_mut(), viewport, &theme);
    let veil = theme.colors.background.with_alpha(77);
    assert!(
        scene
            .iter()
            .any(|c| matches!(c, heca_grid_ui::DrawCommand::Rect(r) if r.fill == veil)),
        "the backdrop is the painting theme's background at its scrim"
    );
}

/// **A card's letter is drawn in its top-left corner, set in from both edges** — where
/// [`card_letter`] puts it, read from what is drawn: against the same corner with no offset, the
/// letter moves in by the same step on both axes.
#[test]
fn a_cards_letter_is_drawn_set_in_from_its_top_left_corner() {
    use heca_grid_ui::{Component as _, HintExt as _, LayoutExt as _};
    fn letter_at(card: heca_grid_ui::widgets::Row) -> heca_grid_ui::Point {
        let mut card = card.width(240.0).height(160.0);
        card.base_mut().hint_label = heca_reactive::signal(Some("q".to_owned()));
        let theme = heca_grid_ui::theme::Theme::default();
        let scene =
            heca_grid_ui::testing::scene(&mut card, heca_grid_ui::Size::new(400.0, 300.0), &theme);
        scene
            .iter()
            .find_map(|c| match c {
                heca_grid_ui::DrawCommand::Text(t) if t.text == "q" => Some(t.rect.loc),
                _ => None,
            })
            .expect("the letter is drawn")
    }
    let row = heca_grid_ui::widgets::Row::new;
    let placed = letter_at(card_letter(row()));
    let corner = letter_at(row().hint_position(heca_grid_ui::widgets::HintPosition::TopLeft));
    let centre = letter_at(row().hint_position(heca_grid_ui::widgets::HintPosition::Center));
    let (dx, dy) = (placed.x - corner.x, placed.y - corner.y);
    assert!(
        dx > 0.0 && (dx - dy).abs() < 0.5,
        "set in by one step: {dx}, {dy}"
    );
    assert!(
        placed.x < centre.x && placed.y < centre.y,
        "in the top-left, not the middle"
    );
}
