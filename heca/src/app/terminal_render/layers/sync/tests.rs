use super::{retained_damage_to_apply, retained_terminal_texture_size, terminal_layer_render_key};
use heca_core::backend::{TerminalDamage, TerminalRowRange};
use heca_core::layout::{Point, Rectangle, Size};
use heca_renderer::terminal::{TerminalFontFamilies, TerminalStyle};

// --- `terminal-00c` app-path retained-presentation coverage -----------------
//
// The retained-content foundation (`terminal-00b`) keeps the last frame's
// content in a per-pane layer and only re-renders dirty rows. These tests
// pin the pure policy that protects unchanged rows: `retained_damage_to_apply`
// decides skip / Full / passthrough, `retained_terminal_texture_size` sizes
// the offscreen scratch, and `terminal_layer_render_key` detects style and projection changes.

pub(super) fn style(font_size: f32, surface_alpha: f32) -> TerminalStyle<'static> {
    TerminalStyle {
        font_size,
        families: TerminalFontFamilies {
            normal: "Maple Mono Normal NF",
            bold: None,
            italic: None,
            bold_italic: None,
        },
        surface_alpha,
        ligatures: true,
        hyperlink_style: heca_renderer::terminal::HyperlinkDecor::Underline,
        hyperlink_color: [0.4, 0.6, 1.0, 1.0],
    }
}

#[test]
fn retained_terminal_texture_size_scales_and_rounds_up() {
    let rect = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 40.0));
    // scale 2.0 → 200x80, ceiled.
    let sz = retained_terminal_texture_size(rect, 2.0);
    assert_eq!((sz.width, sz.height), (200, 80));
    // Fractional physical pixels round up (.ceil) so partial rows aren't lost.
    let sz = retained_terminal_texture_size(
        Rectangle::new(Point::new(0.0, 0.0), Size::new(10.5, 5.25)),
        2.0,
    );
    assert_eq!((sz.width, sz.height), (21, 11));
}

#[test]
fn retained_terminal_texture_size_never_zero_for_positive_rect() {
    // A sub-pixel pane still yields at least 1x1 so the texture is valid.
    let sz = retained_terminal_texture_size(
        Rectangle::new(Point::new(0.0, 0.0), Size::new(0.1, 0.1)),
        1.0,
    );
    assert_eq!((sz.width, sz.height), (1, 1));
}

fn style_key(style: &TerminalStyle<'_>) -> u64 {
    terminal_layer_render_key(style, Size::new(100.0, 100.0))
}

#[test]
fn terminal_layer_render_key_is_stable_for_identical_style() {
    assert_eq!(style_key(&style(14.0, 0.8)), style_key(&style(14.0, 0.8)));
}

#[test]
fn terminal_layer_render_key_changes_with_font_size() {
    assert_ne!(style_key(&style(14.0, 0.8)), style_key(&style(15.0, 0.8)));
}

#[test]
fn terminal_layer_render_key_changes_with_surface_alpha() {
    assert_ne!(style_key(&style(14.0, 0.8)), style_key(&style(14.0, 0.6)));
}

#[test]
fn terminal_layer_render_key_changes_with_font_family() {
    let a = TerminalStyle {
        font_size: 14.0,
        families: TerminalFontFamilies {
            normal: "Mono A",
            bold: None,
            italic: None,
            bold_italic: None,
        },
        surface_alpha: 0.8,
        ligatures: true,
        hyperlink_style: heca_renderer::terminal::HyperlinkDecor::Underline,
        hyperlink_color: [0.4, 0.6, 1.0, 1.0],
    };
    let b = TerminalStyle {
        font_size: 14.0,
        families: TerminalFontFamilies {
            normal: "Mono B",
            bold: None,
            italic: None,
            bold_italic: None,
        },
        surface_alpha: 0.8,
        ligatures: true,
        hyperlink_style: heca_renderer::terminal::HyperlinkDecor::Underline,
        hyperlink_color: [0.4, 0.6, 1.0, 1.0],
    };
    assert_ne!(style_key(&a), style_key(&b));
}

#[test]
fn terminal_layer_render_key_changes_with_ligatures() {
    // Toggling ligatures must change the render key so the retained terminal
    // layer re-renders (the `terminal_ligatures` setting applies live).
    let on = style(14.0, 0.8);
    let mut off = style(14.0, 0.8);
    off.ligatures = false;
    assert_ne!(style_key(&on), style_key(&off));
}

#[test]
fn retained_terminal_repaints_when_only_the_logical_size_changes() {
    let style = style(15.0, 0.0);
    let old = Size::new(51.2, 51.2);
    let physical = |size| retained_terminal_texture_size(Rectangle::from_size(size), 1.25);
    let key = |size| terminal_layer_render_key(&style, size);
    let update = |size, damage| {
        retained_damage_to_apply(
            physical(old) != physical(size),
            key(old) != key(size),
            false,
            damage,
            &[],
            &[],
        )
    };
    let row = TerminalDamage::Rows(vec![TerminalRowRange::new(0, 1)]);
    assert_eq!(update(old, &TerminalDamage::None), None);
    assert_eq!(update(old, &row), Some(row.clone()));
    for new in [Size::new(50.5, old.h), Size::new(old.w, 50.5)] {
        assert_eq!(physical(old), physical(new));
        for damage in [&TerminalDamage::None, &row] {
            assert_eq!(update(new, damage), Some(TerminalDamage::Full));
        }
    }
}
