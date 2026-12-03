use super::*;
use crate::chrome::surfaces::expose::model::ExposePane;
use crate::chrome::surfaces::expose::testing::{actions, callbacks, chose_pane, lay_out, theme};
use heca_grid_ui::Component as _;
use heca_grid_ui::event::Event;
use heca_reactive::SignalUpdate;

/// **A card keeps everything it draws inside itself**, at every width the map can squeeze it to.
///
/// This is the test the components rules ask of anything sized by its container — *lay it out
/// in a box and assert it never exceeds it* — and its absence is why narrowing the window made
/// every card's name paint across its neighbours until three of them were one smear.
#[test]
fn a_card_draws_nothing_outside_itself_however_narrow_it_gets() {
    for box_w in [400.0, 160.0, 80.0, 40.0, 16.0] {
        let (cb, _sink) = callbacks();
        let (row, _cell) = PaneCard {
            pane_id: PaneId(7),
            folder: Some("~/projects/heca"),
            name: "editor",
            active: false,
            previous: false,
            ws_idx: 0,
            col_idx: 0,
            next: None,
            cb: &cb,
        }
        .build();
        // The card is a **share** of the strip it sits in (`Percent`), so it is laid out inside a
        // parent that gives it one — as the map does. At the root of a layout a percentage has
        // nothing to be a percentage of.
        use heca_grid_ui::builders::{LayoutExt as _, Parent as _};
        let strip = heca_grid_ui::widgets::Flex::row()
            .width(heca_grid_ui::Length::Px(box_w as f32))
            .child(row);
        let root = lay_out(strip, box_w, 200.0);
        if box_w == 80.0 {
            fn dump(n: &dyn heca_grid_ui::Component, d: usize) {
                eprintln!("{:i$}{:?}", "", n.base().bounds, i = d * 2);
                for c in &n.base().children {
                    dump(c.as_ref(), d + 1);
                }
            }
            dump(root.as_ref(), 0);
        }
        let mut scene = heca_grid_ui::Scene::new();
        heca_grid_ui::paint_widget(&root, &mut heca_grid_ui::PaintCx::new(&mut scene, &theme()));

        for cmd in scene.iter() {
            if let heca_grid_ui::DrawCommand::Text(t) = cmd
                // An empty run paints nothing; a card too small for even one character has
                // cut its text away entirely, which is the right answer at that size.
                && !t.text.is_empty()
            {
                assert!(
                    t.rect.loc.x + t.rect.size.w <= box_w + 0.5,
                    "at {box_w}px the card drew {:?} out to {}",
                    t.text,
                    t.rect.loc.x + t.rect.size.w,
                );
            }
        }
    }
}

/// **A card says where its pane is**, with the same line the sidebar's row uses — so the map
/// and the dock describe a pane the same way. Nothing to show is nothing drawn: `model` folds
/// "no cwd" and "`[appearance.expose] show_cwd` is off" into one absence before a card ever sees it.
#[test]
fn a_card_shows_the_folder_its_pane_is_in() {
    let text_of = |folder: Option<&str>| {
        let (cb, _sink) = callbacks();
        let (row, _cell) = PaneCard {
            pane_id: PaneId(7),
            folder,
            name: "editor",
            active: false,
            previous: false,
            ws_idx: 0,
            col_idx: 0,
            next: None,
            cb: &cb,
        }
        .build();
        let root = lay_out(row, 400.0, 200.0);
        let mut scene = heca_grid_ui::Scene::new();
        heca_grid_ui::paint_widget(&root, &mut heca_grid_ui::PaintCx::new(&mut scene, &theme()));
        scene
            .iter()
            .filter_map(|c| match c {
                heca_grid_ui::DrawCommand::Text(t) => Some(t.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let shown = text_of(Some("~/projects/heca"));
    assert!(shown.iter().any(|t| t == "editor"), "the name: {shown:?}");
    assert!(
        shown.iter().any(|t| t == "~/projects/heca"),
        "and the folder: {shown:?}"
    );

    let bare = text_of(None);
    assert!(
        bare.iter().any(|t| t == "editor"),
        "the name is always there: {bare:?}"
    );
    assert!(
        !bare.iter().any(|t| t.contains('/')),
        "and nothing is drawn where there is no folder: {bare:?}",
    );
}

/// **Where you are, where Enter goes and where you were differ in kind.** The current card is
/// filled with the selected colour, the cursor is the accent outline, and last-visited is a
/// grey fill — two accent tints on one ramp read as one colour at card size.
#[test]
fn the_current_card_is_filled_and_the_last_visited_one_grey() {
    // What a card paints: (the selected fill, the card-sized previous mark, how many outlines).
    let painted = |active: bool| {
        let (cb, _sink) = callbacks();
        let (row, _cell) = PaneCard {
            pane_id: PaneId(7),
            folder: None,
            name: "editor",
            active,
            previous: !active,
            ws_idx: 0,
            col_idx: 0,
            next: None,
            cb: &cb,
        }
        .build();
        let root = lay_out(row.width(Length::FULL).height(Length::FULL), 300.0, 200.0);
        let mut scene = heca_grid_ui::Scene::new();
        heca_grid_ui::paint_child(
            root.as_ref(),
            &mut heca_grid_ui::PaintCx::new(&mut scene, &theme()),
        );
        let rects: Vec<_> = scene
            .iter()
            .filter_map(|c| match c {
                heca_grid_ui::DrawCommand::Rect(r) => Some(*r),
                _ => None,
            })
            .collect();
        let frame = rects
            .iter()
            .any(|r| r.fill == theme().colors.effective_selected_background());
        let previous = rects
            .iter()
            .any(|r| r.fill == theme().colors.effective_card_previous_background());
        let outlines = rects.iter().filter(|r| r.border.is_some()).count();
        (frame, previous, outlines)
    };

    assert_eq!(
        painted(true),
        (true, false, 0),
        "the current card: filled with the selected colour, no outline (that is the cursor's), \
         no previous mark"
    );
    assert_eq!(
        painted(false),
        (false, true, 0),
        "and last-visited keeps only its card-sized grey mark, so the two cannot read as one",
    );
}

/// Build one card on its own — the whole point of the component being one.
type Built = (
    heca_grid_ui::WidgetModel,
    heca_reactive::Signal<bool>,
    crate::chrome::surfaces::expose::testing::Sink,
);

fn card(active: bool, next: Option<PaneId>) -> Built {
    let (cb, sink) = callbacks();
    let pane = ExposePane {
        pane_id: PaneId(7),
        folder: None,
        name: "editor".into(),
        active,
        height: 300.0,
    };
    let (row, cell) = PaneCard {
        pane_id: pane.pane_id,
        folder: None,
        name: &pane.name,
        active: pane.active,
        previous: false,
        ws_idx: 2,
        col_idx: 3,
        next,
        cb: &cb,
    }
    .build();
    // The card's own cursor signal — the one the `GridCell` was handed, so lighting it here is
    // exactly what the grid does when the cursor arrives.
    let cursor = cell.selected();
    (lay_out(row, 200.0, 100.0), cursor, sink)
}

/// **It renders its name and reports its cursor state.** The cell the grid navigates by and the
/// focus the keyboard follows are the *same* signal, so there is nothing to keep in step.
#[test]
fn a_card_shows_its_name_and_its_cell_shares_the_cards_cursor_signal() {
    let (root, cursor, _) = card(true, None);
    let mut scene = heca_grid_ui::Scene::new();
    heca_grid_ui::paint_widget(
        &root,
        &mut heca_grid_ui::PaintCx::new(&mut scene, &theme())
            .with_viewport(heca_grid_ui::Size::new(200.0, 100.0)),
    );
    let drawn: Vec<String> = scene
        .iter()
        .filter_map(|c| match c {
            heca_grid_ui::DrawCommand::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        drawn.iter().any(|t| t == "editor"),
        "the card shows its name: {drawn:?}"
    );
    let inner = root.base();
    assert_eq!(
        inner.key.as_deref(),
        Some(pane_key(PaneId(7)).as_str()),
        "and answers to its pane's one identity",
    );
    // (the one-target guard lives in `a_card_is_one_pick_target_not_two`)
    // **Centred, not against the left edge** — a card is a picture of a pane, not a list row.
    let card = inner.bounds;
    let label = inner.children[0].base().bounds;
    let slack =
        (label.loc.x - card.loc.x) - ((card.loc.x + card.size.w) - (label.loc.x + label.size.w));
    // One pixel of asymmetry is centred: a 49px label in a 200px card has 75.5px either side,
    // and boxes are whole pixels.
    assert!(
        slack.abs() <= 1.0,
        "the name sits in the middle: label {label:?} in card {card:?}",
    );
    // The signal the cell was handed is the card's own: lighting it focuses the card.
    assert!(!root.base().is_focused());
    cursor.set(true);
    assert!(
        root.base().is_focused(),
        "the card the cursor is on is the card that holds the keyboard",
    );
}

/// **The delete letters act on the pane, the column and the workspace this card sits in** —
/// which it knows because it was built inside them. Nothing is looked up and no cursor is
/// consulted, and an unbound letter is nobody's.
#[test]
fn the_delete_letters_act_on_what_this_card_sits_in() {
    let (mut root, cursor, sink) = card(true, Some(PaneId(8)));
    // **The card the cursor is on is the one that gets the keys** — nothing focused, nothing
    // delivered (AGENTS § 0c). In the map the grid lights this signal; here the test does.
    cursor.set(true);
    let mut press = |c: &str| {
        heca_grid_ui::dispatch(root.as_mut(), &Event::TextInput(c.to_string()));
    };

    press("x");
    // The cursor is handed to the neighbour FIRST, while it can still be resolved, then the
    // card's pane is closed.
    assert_eq!(
        actions(&sink),
        vec![
            (
                "expose_cursor_to".to_string(),
                vec![("pane_id".to_string(), 8)]
            ),
            (
                "close_pane_by_id".to_string(),
                vec![("pane_id".to_string(), 7)]
            ),
        ],
    );

    sink.borrow_mut().clear();
    press("r");
    assert_eq!(
        actions(&sink),
        vec![(
            "delete_column".to_string(),
            vec![("col_idx".to_string(), 3), ("ws_idx".to_string(), 2)],
        )],
    );

    sink.borrow_mut().clear();
    press("d");
    assert_eq!(
        actions(&sink),
        vec![(
            "delete_workspace".to_string(),
            vec![("ws_idx".to_string(), 2)]
        )],
    );

    sink.borrow_mut().clear();
    press("z");
    assert!(
        actions(&sink).is_empty(),
        "an unclaimed letter dispatches nothing"
    );
}

/// **A click activates it** — the same act the cursor performs, so the mouse and the keyboard
/// cannot drift apart. Driven as a real pointer press and release, because a click is both: a
/// host that delivers only presses produces no clicks at all.
#[test]
fn clicking_a_card_chooses_its_pane() {
    use heca_grid_ui::event::{PointerButton, RawPointer, RawPointerKind};
    let (mut root, _cursor, sink) = card(false, None);
    // The card's own middle, read off the laid-out tree — a card hugs its label, so a guess
    // at the box's centre can land outside it.
    let b = root.base().bounds;
    let at = heca_grid_ui::Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    for kind in [RawPointerKind::Pressed, RawPointerKind::Released] {
        heca_grid_ui::dispatch(
            root.as_mut(),
            &Event::Raw(RawPointer {
                kind,
                pos: at,
                button: PointerButton::Left,
                modifiers: Default::default(),
                delta_x: 0.0,
                delta_y: 0.0,
                delta_pixels: None,
            }),
        );
    }
    assert_eq!(
        actions(&sink),
        chose_pane(7),
        "it focuses its own pane, hands the keyboard back and puts the map away",
    );
}

/// **Every card declares a pick, and it chooses that card's pane**.
///
/// The declaration is the whole feature: `collect_hints` walks the laid-out tree of every
/// visible layer, so a card that declares one is in the picker and a card that does not is
/// invisible to it — there is no registry to forget to update. This asserts the declaration is
/// there and that firing it is the same act as choosing the card, which is what lets `s` and a
/// click agree.
#[test]
fn a_card_declares_a_pick_that_chooses_its_pane() {
    let (mut root, _cursor, sink) = card(false, None);
    let hints = heca_grid_ui::collect_hints(root.as_ref());
    assert_eq!(hints.len(), 1, "one card, one pick: {hints:?}");

    assert!(
        heca_grid_ui::fire_hint(root.as_mut(), &hints[0].0),
        "and the declaration runs",
    );
    assert_eq!(
        actions(&sink),
        chose_pane(7),
        "the pick chooses this card's pane, exactly as a click does",
    );
}
/// **A card is ONE pick target, not two.**
///
/// It used to be wrapped in a `KeyHint` — the shape from before `on_hint` moved onto every
/// widget. The wrapper declared the pick and the card inside was actionable, so a picker saw
/// two targets where the author had written one thing, and the exposé drew two keycaps on
/// every card under its own `s` picker.
///
/// `KeyHint` is for a region that is not a widget you can put a builder on. A card is one.
#[test]
fn a_card_is_one_pick_target_not_two() {
    let (cb, _sink) = callbacks();
    let (mut card, _) = PaneCard {
        pane_id: PaneId(7),
        folder: None,
        name: "editor",
        active: true,
        previous: false,
        ws_idx: 0,
        col_idx: 0,
        next: None,
        cb: &cb,
    }
    .build();
    heca_grid_ui::LayoutEngine::new().compute(&mut card, heca_grid_ui::Size::new(200.0, 100.0));

    let targets = heca_grid_ui::collect_hints(&card);
    assert_eq!(
        targets.len(),
        1,
        "one card, one letter — a wrapper around it would be a second target",
    );
    assert!(
        card.base().hint.is_some(),
        "and the card itself is what declares the pick",
    );
}
