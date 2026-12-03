//! Builders that take a value which changes, and follow it: a minimum size, and what opens a
//! surface.

use heca_grid_ui::prelude::*;
use heca_grid_ui::style::Space;
use heca_grid_ui::{LayoutEngine, Length, Overlay, Size};
use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};

fn lay(root: &mut dyn Component) {
    LayoutEngine::new().compute(root, Size::new(600.0, 400.0));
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
    assert!(!overlay.open_signal().get());
    word.set("bo".into());
    assert!(overlay.open_signal().get(), "up once the value reads true");
    word.set(String::new());
    assert!(
        !overlay.open_signal().get(),
        "down again when it reads false"
    );
}

/// **A value handed to a builder repaints its widget when it changes** — with no polling: the icon
/// has no per-frame step, and is drawn again only because the library follows the glyph it was given.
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
        .scroll_top(move || offset.get());
    lay(&mut bar);
    assert_eq!(bar.content_extent_signal().get_untracked(), 240.0);
    assert_eq!(bar.viewport_extent_signal().get_untracked(), 48.0);
    bar.base().clear_needs_paint();
    offset.set(96.0);
    assert_eq!(bar.offset_signal().get_untracked(), 96.0);
    assert!(
        bar.base().needs_paint(),
        "the new offset marks the bar to be drawn again"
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

/// **A gap follows a value** — CSS `gap` changed in place: the next layout spaces the children by it.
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
