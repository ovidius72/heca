use super::*;
use crate::style::Length;
use crate::widgets::{Button, Input};

fn confirm() -> Dialog {
    Dialog::new("Delete pane?")
        .action(Button::from("Cancel"))
        .action(Button::from("Delete"))
        .size(crate::WidgetSize::Large)
        .default_open(true)
}

#[test]
fn short_dialogs_have_a_font_relative_floor_and_follow_font_changes() {
    let mut dialog = confirm();
    for font in [12.0, 15.0, 24.0, 12.0] {
        crate::LayoutEngine::new()
            .base_font(font)
            .compute(&mut dialog, Size::new(1600.0, 900.0));
        let width = dialog.panel_bounds().size.w;
        assert!(
            (width - 22.0 * font as f64).abs() < 1.0,
            "short content should have a 22em baseline at font {font}, got {width}"
        );
    }
}

#[test]
fn larger_content_is_not_reduced_to_the_dialog_floor() {
    let mut dialog = Dialog::new("Rename pane")
        .body(Input::new().width("35em"))
        .size(crate::WidgetSize::Large)
        .default_open(true);
    crate::LayoutEngine::new()
        .base_font(16.0)
        .compute(&mut dialog, Size::new(1600.0, 900.0));
    assert!(
        dialog.panel_bounds().size.w > 35.0 * 16.0,
        "the floor does not replace the content's natural width and padding"
    );
}

#[test]
fn a_dialog_stays_inside_a_viewport_narrower_than_its_baseline() {
    let mut dialog = confirm();
    let mut engine = crate::LayoutEngine::new().base_font(20.0);
    for width in [800.0, 240.0, 160.0, 800.0] {
        let viewport = Size::new(width, 600.0);
        engine.compute(&mut dialog, viewport);
        let panel = dialog.panel_bounds();
        assert!(
            panel.loc.x >= 0.0 && panel.loc.x + panel.size.w <= width,
            "the font-relative baseline must give way to the viewport: {panel:?}"
        );
    }
}

#[test]
fn explicit_panel_width_remains_an_explicit_size() {
    let mut dialog = confirm().panel_size(Length::Px(200.0), Length::Auto);
    crate::LayoutEngine::new().compute(&mut dialog, Size::new(800.0, 600.0));
    assert!(
        (dialog.panel_bounds().size.w - 200.0).abs() < 1.0,
        "panel_size keeps its existing sizing contract"
    );
}

#[test]
fn the_baseline_follows_the_inherited_size_variant() {
    for variant in [
        crate::WidgetSize::Small,
        crate::WidgetSize::Normal,
        crate::WidgetSize::Header,
    ] {
        let mut dialog = confirm().size(variant);
        crate::LayoutEngine::new()
            .base_font(20.0)
            .compute(&mut dialog, Size::new(1600.0, 900.0));
        assert!(
            (dialog.panel_bounds().size.w
                - 22.0
                    * f64::from(variant.font(&heca_theme::Theme::default().with_root_font(20.0))))
            .abs()
                < 1.0
        );
    }
}

/// **A dialog opened in a window lands centred, on both axes** — laid out closed first, as a
/// window holds it until something opens it, then opened by its handle and stepped and laid out as
/// a frame does.
#[test]
fn a_dialog_opened_in_a_window_lands_centred() {
    use crate::FrameWalk as _;
    let viewport = Size::new(1600.0, 900.0);
    let open = heca_reactive::signal(false);
    let mut dialog = Dialog::new("Rename Pane")
        .open(open)
        .body(Input::new())
        .action(Button::from("Cancel"))
        .action(Button::from("Rename"));
    let mut engine = crate::LayoutEngine::new();
    engine.compute(&mut dialog, viewport);
    heca_reactive::SignalUpdate::set(&open, true);
    for _ in 0..3 {
        dialog.tick(crate::testing::FRAME_SECONDS);
        engine.compute(&mut dialog, viewport);
    }
    let panel = dialog.panel_bounds();
    let (cx, cy) = (
        panel.loc.x + panel.size.w / 2.0,
        panel.loc.y + panel.size.h / 2.0,
    );
    assert!(
        panel.size.w > 0.0 && panel.size.h > 0.0,
        "the panel is laid out: {panel:?}"
    );
    assert!(
        (cx - viewport.w / 2.0).abs() < 1.0,
        "centred across: {panel:?}"
    );
    assert!(
        (cy - viewport.h / 2.0).abs() < 1.0,
        "centred down: {panel:?}"
    );
}

/// **A dialog seated in a window as a surface lands centred** — the seat is the window's, written
/// on the dialog's own box; written through the dialog's builders it styled the panel instead and
/// put it in the window's top-left corner.
#[test]
fn a_dialog_seated_as_a_surface_lands_centred() {
    use crate::FrameWalk as _;
    use crate::builders::LayoutExt as _;
    let viewport = Size::new(1600.0, 900.0);
    let open = heca_reactive::signal(false);
    let dialog = Dialog::new("Rename Pane")
        .open(open)
        .body(Input::new())
        .action(Button::from("Rename"));
    let mut window = crate::widgets::Flex::column()
        .width(Length::FULL)
        .height(Length::FULL);
    window
        .base_mut()
        .seat_surface("rename", crate::WidgetModel::new(dialog));
    let mut engine = crate::LayoutEngine::new();
    engine.compute(&mut window, viewport);
    heca_reactive::SignalUpdate::set(&open, true);
    for _ in 0..3 {
        window.tick(crate::testing::FRAME_SECONDS);
        engine.compute(&mut window, viewport);
    }
    let panel = crate::component::area(&window, crate::widgets::overlay::PANEL_AREA)
        .expect("the dialog's panel")
        .base()
        .bounds;
    let (cx, cy) = (
        panel.loc.x + panel.size.w / 2.0,
        panel.loc.y + panel.size.h / 2.0,
    );
    assert!(panel.size.w > 0.0, "the panel is laid out: {panel:?}");
    assert!(
        (cx - viewport.w / 2.0).abs() < 1.0,
        "centred across: {panel:?}"
    );
    assert!(
        (cy - viewport.h / 2.0).abs() < 1.0,
        "centred down: {panel:?}"
    );
}

/// **A part a dialog does not have takes no row and no gap** — an untitled dialog's body starts
/// where its layout does, and one gap parts each pair of parts it does have.
#[test]
fn a_missing_part_takes_no_row_and_no_gap() {
    let place = |dialog: Dialog| {
        let mut dialog = dialog
            .body(crate::widgets::Label::new("Are you sure?"))
            .action(Button::from("Cancel"))
            .default_open(true);
        crate::LayoutEngine::new()
            .base_font(16.0)
            .compute(&mut dialog, Size::new(1600.0, 900.0));
        let at = |name: &str| crate::area(&dialog, name).map(|part| part.base().bounds);
        (
            at(LAYOUT_AREA).expect("laid out"),
            at(TITLE_AREA).filter(|title| title.size.h > 0.0),
            at(BODY_AREA).expect("a body"),
            at(ACTIONS_AREA).expect("actions"),
        )
    };
    let (layout, title, body, actions) = place(Dialog::new(""));
    assert!(title.is_none(), "no title, no title row");
    assert_eq!(
        body.loc.y, layout.loc.y,
        "the body starts where the layout does"
    );
    let (titled, title, titled_body, titled_actions) = place(Dialog::new("Delete pane?"));
    let title = title.expect("a titled dialog shows its title");
    assert_eq!(
        title.loc.y, titled.loc.y,
        "the title starts where the layout does"
    );
    let gap = titled_body.loc.y - (title.loc.y + title.size.h);
    assert!(gap > 0.0, "a gap parts the title and the body");
    assert_eq!(
        actions.loc.y - (body.loc.y + body.size.h),
        gap,
        "one gap parts the body and the actions"
    );
    assert_eq!(
        titled_actions.loc.y - (titled_body.loc.y + titled_body.size.h),
        gap
    );
}
