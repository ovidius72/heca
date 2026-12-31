//! **A subtree that is hidden is not written to, whichever key-addressed write it is** — the words,
//! the selection and the letter all go through one walk, so they cannot come to disagree about what
//! they may touch.

use crate::builders::{HintExt, IdentityExt, Parent, PlaceExt};
use crate::hint::*;
use crate::widgets::{Flex, KeyHint, Label, Row, Surface};
use heca_reactive::SignalGet;

/// Whether the cursor is on a row: an unfocused row asks to be kept in view exactly when its
/// cursor is lit.
fn lit(row: &dyn crate::component::Component) -> bool {
    row.base().wants_visible()
}

#[test]
fn a_hidden_subtree_is_left_alone_by_every_write_addressed_by_key() {
    let words = heca_reactive::signal("old".to_string());
    let label = Label::new(words).key("words");
    let row = Row::new().key("row").area("row");
    let pick = KeyHint::new()
        .child(Surface::new().key("target"))
        .on_hint(|| {});

    let hidden = crate::builders::PresenceExt::visible(Flex::column(), false)
        .child(label)
        .child(row)
        .child(pick);
    let root = Flex::column().child(hidden);
    let hidden_row = || crate::component::area(&root, "row").expect("the row");

    assert!(!set_text_by_key(&root, "words", "new"));
    assert_eq!(words.get_untracked(), "old");

    assert!(!set_selected_by_key(
        &root,
        &["row".to_string()],
        Some("row")
    ));
    assert!(!lit(hidden_row()));

    assert!(!offer_hint_by_key(&root, "target", Some("a".to_string())));
}

/// A region's cursor lights its row by key and darkens the rest; rows outside the region are left
/// alone, so two docks each keep their own cursor.
#[test]
fn a_regions_cursor_lights_one_row_by_key() {
    let (a, b, other) = (
        Row::new().key("a").area("rooms-a"),
        Row::new().key("b").area("rooms-b"),
        Row::new().key("a").area("files-a"),
    );
    let root = Flex::row()
        .child(Flex::column().scope_key("rooms").child(a).child(b))
        .child(Flex::column().scope_key("files").child(other));
    let row = |name: &str| lit(crate::component::area(&root, name).expect("the row"));

    assert!(select_key_in_scope(&root, "rooms", Some("b")));
    assert!(!row("rooms-a") && row("rooms-b"));
    assert!(
        !row("files-a"),
        "another dock's row with the same key stays dark"
    );

    select_key_in_scope(&root, "rooms", Some("a"));
    assert!(row("rooms-a") && !row("rooms-b"), "the cursor is single");
    select_key_in_scope(&root, "rooms", None);
    assert!(!row("rooms-a") && !row("rooms-b"));
}
