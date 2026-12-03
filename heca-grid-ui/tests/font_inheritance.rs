//! **The font is inherited, as in CSS** — a widget's own font size when it sets one; else the font
//! of the size variant it chose itself; else its parent's.

use heca_grid_ui::prelude::*;
use heca_grid_ui::{DrawCommand, LayoutEngine, PaintCx, Scene, Size, Theme, paint_widget};

/// Lay `root` out, paint it and return the size `text` was drawn at.
fn drawn_size(mut root: impl Component, text: &str) -> f32 {
    let theme = Theme::default();
    LayoutEngine::new().compute(&mut root, Size::new(400.0, 200.0));
    let mut scene = Scene::new();
    paint_widget(&root, &mut PaintCx::new(&mut scene, &theme));
    scene
        .iter()
        .find_map(|cmd| match cmd {
            DrawCommand::Text(t) if t.text == text => Some(t.size),
            _ => None,
        })
        .expect("the text is drawn")
}

/// A row at `px`, holding a column that sets nothing, holding `inner`.
fn nested(px: f32, inner: impl Component + 'static) -> impl Component {
    Surface::row()
        .font_size(heca_theme::TextToken::Px(px))
        .child(Flex::column().child(inner))
}

/// **A label two levels down takes the font set above it** — the column between them sets
/// nothing, so it passes on what it got.
#[test]
fn a_label_takes_the_font_set_two_levels_above_it() {
    assert_eq!(drawn_size(nested(22.0, Label::new("deep")), "deep"), 22.0);
}

/// **Its own font size wins** over the one it would inherit.
#[test]
fn a_label_with_its_own_font_size_keeps_it() {
    let label = Label::new("own").font_size(heca_theme::TextToken::Px(11.0));
    assert_eq!(drawn_size(nested(22.0, label), "own"), 11.0);
}

/// **A size variant the widget chose itself wins** over the inherited font — `.size(..)` is the
/// widget's own declaration, so it is read like its own font size.
#[test]
fn a_chosen_size_variant_wins_over_the_inherited_font() {
    let caption = WidgetSize::Caption.font(&heca_theme::Theme::default());
    let label = Label::new("small").size(WidgetSize::Caption);
    assert_eq!(drawn_size(nested(22.0, label), "small"), caption);
}
