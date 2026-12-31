use heca_reactive::{Signal, SignalUpdate as _, signal};
mod common;

use heca_grid_ui::prelude::*;
use heca_grid_ui::{DrawCommand, LayoutEngine, Size, Theme};

#[test]
fn key_hint_overlays_letter_only_when_set() {
    use heca_grid_ui::{FontRole, Glyph, Icon, KeyHint};

    let hint: Signal<Option<String>> = signal(None);
    let mut wrapped = KeyHint::new()
        .child(Icon::new(Glyph::Terminal).size(20.0))
        .hint(hint);

    let paint = |w: &mut KeyHint| -> (Vec<String>, usize) {
        LayoutEngine::new().compute(w, Size::new(80.0, 80.0));
        let theme = Theme::default();
        // `paint_via_child` (which paints through `paint_child`, not `w.paint`): the framework
        // draws the hint letter for whatever it is handed, which is what lets any widget carry one
        // instead of only a `KeyHint`. Calling `paint` directly is painting
        // *around* the framework.
        let scene = common::paint_via_child(w, &theme);
        let mut texts = Vec::new();
        let mut icons = 0usize;
        for c in scene.iter() {
            if let DrawCommand::Text(t) = c {
                match t.font {
                    // Both glyph faces count as an icon run here: this test is about how many
                    // glyphs vs words a KeyHint paints, not which font supplied them.
                    FontRole::Icon | FontRole::NerdFont => icons += 1,
                    FontRole::Text => texts.push(t.text.clone()),
                }
            }
        }
        (texts, icons)
    };

    // No hint: the child icon paints, no keycap letter.
    let (texts, icons) = paint(&mut wrapped);
    assert!(icons >= 2, "wrapped icon still paints (duotone = 2 runs)");
    assert!(
        texts.iter().all(|t| t != "a"),
        "no keycap letter while hint is None"
    );

    // Hint set: the letter overlays; the child icon still paints underneath.
    hint.set(Some("a".to_string()));
    let (texts, icons) = paint(&mut wrapped);
    assert!(icons >= 2, "child icon still paints under the keycap");
    assert!(
        texts.iter().any(|t| t == "a"),
        "keycap letter paints while hint is Some"
    );
}

/// **A widget that is not a `KeyHint` gets its letter drawn too**.
///
/// This is the whole point of moving the drawing into `paint_child`: being pickable stopped
/// depending on being wrapped. Before it, only `KeyHint::paint` knew how to draw a cap, so any
/// widget that wanted one had to be put inside a wrapper — and a plugin's widget could not be
/// pickable at all without knowing that.
#[test]
fn any_widget_carrying_a_letter_gets_a_keycap_not_only_key_hint() {
    use heca_grid_ui::{FontRole, Label};

    let letter: Signal<Option<String>> = signal(None);
    // A plain `Label` — no `KeyHint` anywhere in this tree.
    let mut plain = Label::new("nvim");
    plain.base_mut().hint_label = letter;

    let caps = |w: &mut Label| -> Vec<String> {
        LayoutEngine::new().compute(w, Size::new(120.0, 40.0));
        let theme = Theme::default();
        let scene = common::paint_via_child(w, &theme);
        scene
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Text(t) if t.font == FontRole::Text => Some(t.text.clone()),
                _ => None,
            })
            .collect()
    };

    assert!(
        !caps(&mut plain).iter().any(|t| t == "b"),
        "no letter while none is offered"
    );

    letter.set(Some("b".to_string()));
    let texts = caps(&mut plain);
    assert!(
        texts.iter().any(|t| t == "b"),
        "the framework draws the letter over a bare Label"
    );
    assert!(
        texts.iter().any(|t| t == "nvim"),
        "and the widget's own content still paints"
    );
}

#[test]
fn key_hint_is_transparent_to_focus_and_activation() {
    use heca_grid_ui::{FocusManager, KeyHint};
    use std::cell::Cell;
    use std::rc::Rc;

    // A focusable child wrapped in a KeyHint must stay reachable + activatable.
    let clicks = Rc::new(Cell::new(0u32));
    let sink = clicks.clone();
    let mut wrapped = KeyHint::new().child(
        Row::new()
            .variant(RowVariant::List)
            .child(Label::new("file.rs"))
            .on_click(move |_| sink.set(sink.get() + 1)),
    );
    LayoutEngine::new().compute(&mut wrapped, Size::new(200.0, 60.0));

    // Focus traversal recurses through the wrapper with no box of its own to the child.
    let mut focus = FocusManager::new();
    focus.advance(&mut wrapped, true);
    assert_eq!(
        focus.focused(&mut wrapped),
        Some(0),
        "wrapped child is reachable by Tab"
    );

    // Events route through the wrapper to the child.
    common::press_key(&mut wrapped, heca_grid_ui::GridKey::Enter);
    assert_eq!(clicks.get(), 1, "Enter activates the wrapped child");
}

#[test]
fn an_anchored_letter_sits_on_its_part() {
    use heca_grid_ui::widgets::{Flex, HintPosition};

    let letter_box = |anchor: Option<&str>| {
        let target = Flex::column()
            .padding(Spacing::S8)
            .child(Label::new("work").area("header"))
            .child(Flex::column().height(heca_grid_ui::style::Size::S96))
            .hint_position(HintPosition::TopRight);
        let mut target = match anchor {
            Some(area) => target.hint_anchor(area),
            None => target,
        };
        target.base_mut().hint_label = signal(Some("w".to_string()));
        LayoutEngine::new().compute(&mut target, heca_grid_ui::Size::new(300.0, 600.0));
        let header = heca_grid_ui::area(&target, "header")
            .expect("laid out")
            .base()
            .bounds;
        let scene = common::paint_via_child(&target, &Theme::default());
        let cap = scene
            .iter()
            .find_map(|c| match c {
                DrawCommand::Text(t) if t.text == "w" => Some(t.rect),
                _ => None,
            })
            .expect("the letter is drawn");
        (cap, header)
    };
    let (cap, header) = letter_box(Some("header"));
    assert!(
        cap.loc.y >= header.loc.y && cap.loc.y + cap.size.h <= header.loc.y + header.size.h + 1.0,
        "inside the header row: {cap:?} in {header:?}",
    );
    let (loose, header) = letter_box(None);
    assert!(
        loose.loc.y < header.loc.y,
        "unanchored, against the whole target's top, above the padded row: {loose:?}",
    );
}

/// **A button captions its letter under itself**, so its words and icon stay readable — whatever
/// its size, with nothing declared. What the author writes replaces that default, as an author's
/// style replaces a browser's.
#[test]
fn a_button_wears_its_letter_under_itself_unless_told_otherwise() {
    use heca_grid_ui::widgets::{Glyph, HintPosition, Icon, IconButton};

    fn letter_and_box(
        mut target: impl Component,
    ) -> (heca_grid_ui::Rectangle, heca_grid_ui::Rectangle) {
        target.base_mut().hint_label = signal(Some("w".to_string()));
        let mut row = Flex::row().padding(Spacing::S16).child(target);
        LayoutEngine::new().compute(&mut row, Size::new(400.0, 300.0));
        let target = row.base().children[0].base().bounds;
        let scene = common::paint_via_child(&row, &Theme::default());
        let cap = scene
            .iter()
            .find_map(|c| match c {
                DrawCommand::Text(t) if t.text == "w" => Some(t.rect),
                _ => None,
            })
            .expect("the letter is drawn");
        (cap, target)
    }
    let below = |(cap, target): (heca_grid_ui::Rectangle, heca_grid_ui::Rectangle)| {
        cap.loc.y >= target.loc.y + target.size.h
    };
    assert!(
        below(letter_and_box(Button::from("Save"))),
        "a button with words"
    );
    assert!(
        below(letter_and_box(IconButton::new(Icon::new(Glyph::Close)))),
        "an icon button"
    );
    let (cap, target) = letter_and_box(Button::from("Save").hint_outside(false));
    assert!(
        cap.loc.y >= target.loc.y && cap.loc.y + cap.size.h <= target.loc.y + target.size.h,
        "told to stay over it, it does: {cap:?} in {target:?}",
    );
    let (cap, target) = letter_and_box(Button::from("Save").hint_position(HintPosition::Top));
    assert!(
        cap.loc.y + cap.size.h <= target.loc.y,
        "told above, it goes above: {cap:?}"
    );
}
