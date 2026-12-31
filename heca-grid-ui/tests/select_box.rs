//! The select's own box: one line plus its padding and border, however tall its options are, and
//! as wide as its widest option — or the theme's empty width while it has none.

use heca_grid_ui::prelude::*;
use heca_grid_ui::style::WidgetSize;
use heca_grid_ui::widgets::Choice;
use heca_grid_ui::{DrawCommand, LayoutEngine, PaintCx, Scene, Size, Theme, paint_widget};

/// The trigger as drawn: its box (the first bordered rectangle) and its border's width.
fn trigger(select: Select) -> (f64, f64, f32) {
    let theme = Theme::default();
    let mut root = Flex::row().align(Align::Start).child(select);
    LayoutEngine::new().compute(&mut root, Size::new(600.0, 400.0));
    let mut scene = Scene::new();
    paint_widget(&root, &mut PaintCx::new(&mut scene, &theme));
    scene
        .iter()
        .find_map(|cmd| match cmd {
            DrawCommand::Rect(r) if r.border.is_some() => Some((
                r.rect.size.w,
                r.rect.size.h,
                r.border.map_or(0.0, |b| b.width),
            )),
            _ => None,
        })
        .expect("the trigger is drawn")
}

/// An option two lines tall.
fn two_lines() -> Choice {
    Choice::new("tall").child(
        Flex::column()
            .child(Label::new("first line"))
            .child(Label::new("second line")),
    )
}

/// **The trigger is one line, its padding and its border** — a native `<select>`: at each size,
/// `1lh + 2 × padding_y + 2 × border`, and a two-line option does not make it taller.
#[test]
fn the_trigger_is_one_line_plus_its_padding_whatever_its_options() {
    let theme = heca_theme::Theme::default();
    for size in [WidgetSize::Caption, WidgetSize::Normal] {
        let font = size.font(&theme);
        let line = font * heca_grid_ui::font::MONO_LINE_RATIO;
        let pad = size
            .pick(&theme.widgets.select.padding_y)
            .resolve_in(font, &theme);
        let (_, short_h, border) = trigger(Select::from(["LOW", "HIGH"]).size(size));
        let want = line + 2.0 * pad + 2.0 * border;
        assert!(
            (short_h - f64::from(want)).abs() <= 1.0,
            "{size:?}: {short_h}, want {want}"
        );
        let (_, tall_h, _) = trigger(Select::new().child(two_lines()).size(size));
        assert!(
            (tall_h - short_h).abs() <= 1.0,
            "{size:?}: a two-line option leaves the trigger one line: {tall_h} vs {short_h}"
        );
    }
}

/// **An empty select keeps the theme's width; one with options hugs the widest** — the empty width
/// is a least width while there is nothing to hug, never a floor that widens a short select.
#[test]
fn an_empty_select_keeps_the_themes_width_and_a_short_one_hugs_its_options() {
    let theme = heca_theme::Theme::default();
    let font = WidgetSize::Normal.font(&theme);
    let empty_width = f64::from(
        heca_theme::SizeToken::Theme(heca_theme::measure!(widgets.select.empty_width))
            .resolve_by_size(font, &theme)
            .normal,
    );
    let (empty_w, _, _) = trigger(Select::new());
    assert!(
        (empty_w - empty_width).abs() <= 1.0,
        "empty: {empty_w}, want {empty_width}"
    );
    let (short_w, _, _) = trigger(Select::from(["A"]));
    assert!(
        short_w < empty_width - 1.0,
        "a one-letter select is narrower than the empty width: {short_w} vs {empty_width}"
    );
}

/// **Every row spans the list and starts its content on the control's inset** — a row of the list
/// is as wide as the list beside its scrollbar's room (its pill and hover tint reach from the left
/// edge to that room), and its content sits `widgets.select.padding_x` in, as the trigger's own
/// text does, whatever the row's length.
#[test]
fn every_row_spans_the_list_and_starts_its_content_on_the_inset() {
    let theme = heca_theme::Theme::default();
    let mut sel = Select::from(["A", "A MUCH LONGER OPTION"]);
    LayoutEngine::new().compute(&mut sel, Size::new(600.0, 400.0));
    let list = heca_grid_ui::area(&sel, "list").expect("the select's list");
    let font = WidgetSize::Normal.font(&theme);
    let inset = f64::from(
        WidgetSize::Normal
            .pick(&theme.widgets.select.padding_x)
            .resolve_in(font, &theme),
    );
    // The list keeps its scrollbar's room whether it scrolls or not; a row spans the rest.
    let width = list.base().content_rect().size.w;
    assert!(width < list.base().bounds.size.w, "the bar's room is kept");
    for row in &list.base().children {
        let (bounds, content) = (row.base().bounds, row.base().children[0].base().bounds);
        assert!(
            (bounds.size.w - width).abs() < 0.5,
            "a row spans the list beside the bar's room: {} vs {width}",
            bounds.size.w
        );
        assert!(
            (content.loc.x - bounds.loc.x - inset).abs() < 0.5,
            "its content starts {inset} in: {}",
            content.loc.x - bounds.loc.x
        );
    }
}
