//! Widgets follow live properties in place: layout, presentation and editing state.

use heca_grid_ui::prelude::*;
use heca_grid_ui::style::Space;
use heca_grid_ui::{LayoutEngine, Length, Overlay, Size};
use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};

fn lay(root: &mut dyn Component) {
    LayoutEngine::new().compute(root, Size::new(600.0, 400.0));
}

#[test]
fn replacing_a_fields_value_settles_its_selection_before_the_next_keystroke() {
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};
    use std::{cell::RefCell, rc::Rc};

    let text = signal(String::from("old"));
    let edits = Rc::new(RefCell::new(Vec::new()));
    let heard = edits.clone();
    let field = Input::new()
        .value(text)
        .on_change(move |s| heard.borrow_mut().push(s));
    field.base().focus(false);
    let mut window = WindowTree::new(field, Theme::default());
    window.frame(Size::new(300.0, 60.0), 0.0);
    window.handle(&Event::Widget(WidgetIntent::EditSelectAll));
    assert_eq!(window.tree().selected_text().as_deref(), Some("old"));

    text.set("café".to_owned());
    window.handle(&Event::TextInput("!".to_owned()));
    assert_eq!(text.get_untracked(), "café!");
    assert_eq!(
        &*edits.borrow(),
        &["café!"],
        "only the user's edit is reported"
    );
}

#[test]
fn a_rejected_input_edit_keeps_the_caret_in_the_displayed_text() {
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};
    use std::{cell::RefCell, rc::Rc};

    let edits = Rc::new(RefCell::new(Vec::new()));
    let heard = edits.clone();
    let field = Input::new()
        .value("aé")
        .on_change(move |s| heard.borrow_mut().push(s));
    field.base().focus(false);
    let mut window = WindowTree::new(field, Theme::default());
    window.frame(Size::new(300.0, 60.0), 0.0);
    window.handle(&Event::TextInput("ignored".to_owned()));
    window.handle(&Event::Key {
        key: GridKey::Backspace,
        pressed: true,
    });

    assert_eq!(window.tree().value_str(), "aé");
    assert_eq!(&*edits.borrow(), &["aéignored", "a"]);
}

#[test]
fn measuring_a_replaced_field_does_not_draw_the_old_selection() {
    let text = signal(String::from("old"));
    let mut field = Input::new().value(text);
    field.base().focus(false);
    lay(&mut field);
    heca_grid_ui::dispatch(&mut field, &Event::Widget(WidgetIntent::EditSelectAll));
    text.set("replacement".to_owned());
    lay(&mut field);
    assert_eq!(field.selected_text(), None);
}

#[test]
fn a_minimum_width_follows_a_value() {
    let narrowest = signal(Length::Px(100.0));
    let mut root = Flex::column().child(Flex::row().min_width(narrowest));
    lay(&mut root);
    assert_eq!(root.base().children[0].base().bounds.size.w, 100.0);
    narrowest.set(Length::Px(240.0));
    lay(&mut root);
    assert_eq!(
        root.base().children[0].base().bounds.size.w,
        240.0,
        "the next layout follows the new value"
    );
}

#[test]
fn a_surface_opens_while_a_value_reads_true() {
    let word = signal(String::new());
    let overlay = Overlay::new()
        .blocking(false)
        .keyboard(false)
        .open(move || !word.get().is_empty())
        .panel(Label::new("hi"));
    assert!(!overlay.is_shown());
    word.set("bo".into());
    assert!(overlay.is_shown(), "up once the value reads true");
    word.set(String::new());
    assert!(!overlay.is_shown(), "down again when it reads false");
}

/// **A value handed to a builder repaints its widget when it changes** — with no polling: the icon
/// has no per-frame step, and is drawn again only because the library follows the glyph it was
/// given.
#[test]
fn a_live_glyph_repaints_its_icon_when_it_changes() {
    let open = signal(false);
    let mut icon = Icon::new(Glyph::Folder).glyph(move || {
        if open.get() {
            Glyph::FolderOpen
        } else {
            Glyph::Folder
        }
    });
    lay(&mut icon);
    icon.base().clear_needs_paint();
    open.set(true);
    assert!(
        icon.base().needs_paint(),
        "the new glyph marks the icon to be drawn again"
    );
    assert!(
        !icon.base().needs_layout(),
        "a glyph fills the same square: nothing is measured again"
    );
}

/// **A scrollbar follows the offset it is given** — fixed values are shown at once, and a live
/// offset moves the thumb when it changes, nothing written into the bar from outside.
#[test]
fn a_live_scroll_top_repaints_its_scrollbar_when_it_changes() {
    let offset = signal(0.0_f32);
    let mut bar = heca_grid_ui::ScrollBar::new()
        .scroll_height(240.0)
        .client_height(48.0)
        .value(move || offset.get())
        .height(Length::Px(200.0));
    lay(&mut bar);
    // The thumb, as drawn: the one rect the bar paints.
    let thumb = |bar: &heca_grid_ui::ScrollBar| {
        let theme = heca_grid_ui::Theme::default();
        let mut scene = heca_grid_ui::Scene::new();
        heca_grid_ui::paint_child(bar, &mut heca_grid_ui::PaintCx::new(&mut scene, &theme));
        scene
            .iter()
            .find_map(|command| match command {
                heca_grid_ui::DrawCommand::Rect(r) => Some(r.rect),
                _ => None,
            })
            .expect("the thumb is drawn")
    };
    let track = bar.base().bounds;
    let at_top = thumb(&bar);
    assert_eq!(
        at_top.size.h,
        track.size.h * 48.0 / 240.0,
        "the fixed extents size the thumb"
    );
    assert_eq!(
        at_top.loc.y, track.loc.y,
        "a zero offset puts it at the top"
    );
    bar.base().clear_needs_paint();
    offset.set(96.0);
    assert!(
        bar.base().needs_paint(),
        "the new offset marks the bar to be drawn again"
    );
    assert_eq!(
        thumb(&bar).loc.y,
        track.loc.y + (track.size.h - at_top.size.h) / 2.0,
        "half the way down the content puts the thumb half the way down the track"
    );
}

/// **A value its size depends on re-measures the widget when it changes** — whether a label wraps.
#[test]
fn a_live_wrap_lays_its_label_out_again_when_it_changes() {
    let wraps = signal(false);
    let mut label = Label::new("a line that may wrap").wrap(wraps);
    lay(&mut label);
    label.base().clear_needs_layout();
    wraps.set(true);
    assert!(
        label.base().needs_layout(),
        "a label that now wraps is measured again"
    );
}

/// **A gap follows a value** — CSS `gap` changed in place: the next layout spaces the children by
/// it.
#[test]
fn a_gap_follows_a_value() {
    let air = signal(Space::Px(4.0));
    let mut row = Flex::row()
        .gap(move || air.get())
        .child([Flex::row().width(10.0), Flex::row().width(10.0)]);
    lay(&mut row);
    let second = |row: &Flex| row.base().children[1].base().bounds.loc.x;
    assert_eq!(second(&row), 14.0);
    air.set(Space::Px(20.0));
    lay(&mut row);
    assert_eq!(
        second(&row),
        30.0,
        "the next layout spaces them by the new gap"
    );
}

/// **A side padding follows a value**: the left+right padding moves what the row holds in as the
/// value grows.
#[test]
fn a_side_padding_follows_a_value() {
    let inset = signal(Space::Px(4.0));
    let mut row = Flex::row()
        .padding_x(move || inset.get())
        .child(Flex::row().width(10.0));
    lay(&mut row);
    let first = |row: &Flex| row.base().children[0].base().bounds.loc.x;
    assert_eq!(first(&row), 4.0);
    inset.set(Space::Px(20.0));
    lay(&mut row);
    assert_eq!(
        first(&row),
        20.0,
        "the next layout insets it by the new value"
    );
}

/// **The `padding` shorthand said after a followed side wins**, as in CSS: the side stops following
/// its value and does not write itself back on the next layout.
#[test]
fn the_padding_shorthand_after_a_followed_side_wins() {
    let inset = signal(Space::Px(30.0));
    let mut row = Flex::row()
        .padding_x(move || inset.get())
        .padding_left(move || inset.get())
        .padding(Space::Px(2.0))
        .child(Flex::row().width(10.0));
    lay(&mut row);
    inset.set(Space::Px(40.0));
    lay(&mut row);
    assert_eq!(row.base().children[0].base().bounds.loc.x, 2.0);
}

/// **Where the children pile follows a value**: `justify` and `align` given as values move the
/// child to the other end on the next layout.
#[test]
fn justify_and_align_follow_a_value() {
    use heca_grid_ui::style::{Align, Justify};
    let at_end = signal(false);
    let mut column = Flex::column()
        .width(200.0)
        .height(100.0)
        .justify(move || {
            if at_end.get() {
                Justify::End
            } else {
                Justify::Start
            }
        })
        .align(move || {
            if at_end.get() {
                Align::End
            } else {
                Align::Start
            }
        })
        .child(Flex::row().width(10.0).height(10.0));
    lay(&mut column);
    let at = |c: &Flex| c.base().children[0].base().bounds.loc;
    assert_eq!((at(&column).x, at(&column).y), (0.0, 0.0));
    at_end.set(true);
    lay(&mut column);
    assert_eq!(
        (at(&column).x, at(&column).y),
        (190.0, 90.0),
        "the next layout moves it"
    );
}

/// **A button shows only its icon while a value says so**: square and wordless while it reads
/// `true`, its words back — and wider — when it reads `false`, nothing rebuilt.
#[test]
fn a_button_follows_a_changing_icon_only() {
    let only = signal(false);
    let mut button = Button::from("Split the column")
        .icon(heca_grid_ui::widgets::Glyph::SquareSplitVertical)
        .icon_only(only);
    let width = |button: &mut Button| {
        heca_grid_ui::testing::frame(button, Size::new(600.0, 400.0));
        button.base().bounds.size.w
    };
    let worded = width(&mut button);
    only.set(true);
    let square = width(&mut button);
    assert!(
        square < worded,
        "only the icon: narrower ({square} vs {worded})"
    );
    assert!(
        (square - button.base().bounds.size.h).abs() < 1.0,
        "and square: {square} × {}",
        button.base().bounds.size.h
    );
    only.set(false);
    assert_eq!(width(&mut button), worded, "its words come back");
}
