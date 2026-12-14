//! [`Row`](super::Row)'s paint tests.

use super::*;
use crate::component::{PaintCx, paint_child};
use crate::scene::{DrawCommand, Scene};
use crate::widgets::Label;
use crate::{FlashExt, FlashHandle, LayoutEngine, Parent, Size, Tone};
use heca_reactive::SignalUpdate as _;

/// How many borders in the theme's accent a row draws — the cursor ring is one.
fn accent_rings(row: &Row) -> usize {
    let theme = crate::theme::Theme::default();
    let mut scene = Scene::new();
    paint_child(row, &mut PaintCx::new(&mut scene, &theme));
    let accent = theme.colors.accent;
    scene
        .iter()
        .filter(|command| {
            matches!(command, DrawCommand::Rect(rect)
                if rect.border.is_some_and(|b| b.color.r == accent.r && b.color.g == accent.g && b.color.b == accent.b && b.color.a > 0))
        })
        .count()
}

/// While a row asks for attention, its flash is its border: the cursor ring is not drawn under
/// it. When the flash stops asking, the ring is back.
#[test]
fn the_cursor_ring_yields_to_a_flash_asking_for_attention() {
    let flash = FlashHandle::new();
    let mut row = Row::new().flash(flash).child(Label::new("bob"));
    row.nav.set(true);
    LayoutEngine::new().compute(&mut row, Size::new(200.0, 40.0));
    assert!(accent_rings(&row) > 0, "the cursor ring shows");
    flash.repeat(Tone::Warning);
    assert_eq!(
        accent_rings(&row),
        0,
        "the flash asking for attention is the only border"
    );
    flash.clear();
    assert!(accent_rings(&row) > 0, "the ring is back");
}
