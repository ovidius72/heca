//! The badge's box: its text, in the font of what holds it, and padding in `em` of that text —
//! never narrower than tall.

use heca_grid_ui::prelude::*;
use heca_grid_ui::{DrawCommand, LayoutEngine, PaintCx, Scene, Size, Theme, paint_widget};

/// What a badge draws: its pill (the bordered rectangle) and its text's size.
struct Drawn {
    w: f64,
    h: f64,
    border: f32,
    text_size: f32,
}

/// Lay `root` out, paint it and read back the badge showing `text`.
fn drawn(mut root: impl Component, text: &str) -> Drawn {
    let theme = Theme::default();
    LayoutEngine::new().compute(&mut root, Size::new(400.0, 200.0));
    let mut scene = Scene::new();
    paint_widget(&root, &mut PaintCx::new(&mut scene, &theme));
    let pill = scene
        .iter()
        .find_map(|cmd| match cmd {
            DrawCommand::Rect(r) if r.border.is_some() => Some(*r),
            _ => None,
        })
        .expect("the pill is drawn");
    let text_size = scene
        .iter()
        .find_map(|cmd| match cmd {
            DrawCommand::Text(t) if t.text == text => Some(t.size),
            _ => None,
        })
        .expect("the text is drawn");
    Drawn {
        w: pill.rect.size.w,
        h: pill.rect.size.h,
        border: pill.border.map_or(0.0, |b| b.width),
        text_size,
    }
}

/// A badge of `size` in a plain row.
fn sized(text: &str, size: WidgetSize) -> Drawn {
    drawn(
        Flex::row()
            .align(Align::Start)
            .child(Badge::neutral(text).size(size)),
        text,
    )
}

/// **A one-character badge is a circle and a long one a pill** — `min_width_to_height`: as wide
/// as it is tall when its text is short, wider than tall once its text needs the room.
#[test]
fn a_one_character_badge_is_round_and_a_long_one_grows_wider() {
    for size in [WidgetSize::Caption, WidgetSize::Normal, WidgetSize::Large] {
        let round = sized("3", size);
        assert!(
            (round.w - round.h).abs() < 0.5,
            "{size:?}: one character is round: {} × {}",
            round.w,
            round.h
        );
        let long = sized("REVIEW", size);
        assert!(
            long.w > long.h + 1.0,
            "{size:?}: a long label is a pill: {} × {}",
            long.w,
            long.h
        );
        assert!(
            (long.h - round.h).abs() < 0.5,
            "{size:?}: the same height either way"
        );
    }
}

/// **Round at any font** — one character is a touch narrower than it is tall with its padding,
/// which a whole pixel hides at a small font and shows at a large one; the badge is never an
/// upright oval.
#[test]
fn a_one_character_badge_is_round_at_a_large_font() {
    let round = drawn(
        Surface::row()
            .align(Align::Start)
            .font_size(heca_theme::TextToken::Px(48.0))
            .child(Badge::neutral("3")),
        "3",
    );
    assert!(
        (round.w - round.h).abs() < 0.5,
        "one character is round at a large font: {} × {}",
        round.w,
        round.h
    );
}

/// **A badge's text takes the font of what holds it** — nobody hands the badge a font: a row at
/// a larger font gets a larger badge, text and padding alike.
#[test]
fn a_badge_takes_the_font_of_what_holds_it() {
    let at = |px: f32| {
        drawn(
            Surface::row()
                .align(Align::Start)
                .font_size(heca_theme::TextToken::Px(px))
                .child(Badge::neutral("REVIEW")),
            "REVIEW",
        )
    };
    let (small, large) = (at(12.0), at(24.0));
    assert_eq!(small.text_size, 12.0, "the row's font reaches the text");
    assert_eq!(large.text_size, 24.0, "the row's font reaches the text");
    assert!(
        large.h > small.h && large.w > small.w,
        "the pill grows with its text: {} × {} → {} × {}",
        small.w,
        small.h,
        large.w,
        large.h
    );
}

/// **The box is its text, plus the padding in `em` of that text, plus its border** — the size the
/// badge had when it counted its characters by hand, now laid out by the library (which lands
/// every box on a whole pixel, hence the one-pixel slack).
#[test]
fn a_badge_is_its_text_plus_em_padding_plus_its_border() {
    let theme = heca_theme::Theme::default();
    for size in [WidgetSize::Caption, WidgetSize::Normal] {
        let badge = sized("REVIEW", size);
        let font = badge.text_size;
        let pad_x = theme.widgets.badge.padding_x.resolve_in(font, &theme);
        let pad_y = theme.widgets.badge.padding_y.resolve_in(font, &theme);
        let want_w =
            6.0 * font * heca_grid_ui::font::MONO_ADVANCE_RATIO + 2.0 * pad_x + 2.0 * badge.border;
        let want_h = font * heca_grid_ui::font::MONO_LINE_RATIO + 2.0 * pad_y + 2.0 * badge.border;
        assert!(
            (badge.w - f64::from(want_w)).abs() <= 1.0,
            "{size:?}: width {}, want {want_w}",
            badge.w
        );
        assert!(
            (badge.h - f64::from(want_h)).abs() <= 1.0,
            "{size:?}: height {}, want {want_h}",
            badge.h
        );
    }
}
