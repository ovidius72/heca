use heca_reactive::SignalUpdate as _;
mod common;

use common::click_at;
use heca_grid_ui::prelude::*;
use heca_grid_ui::{DrawCommand, Event, LayoutEngine, Point, Size, Theme};

#[test]
fn pane_draws_rounded_accent_border_no_brackets() {
    let theme = Theme::default();
    let mut pane = Pane::new()
        .background(theme.colors.surface)
        .border(theme.colors.accent, theme.border_width())
        .child(Label::new("X"));
    LayoutEngine::new().compute(&mut pane, Size::new(200.0, 300.0));

    let scene = common::paint(&pane, &theme);
    // New design: the corner brackets are segments of a *rounded border* (so they
    // share the theme radius), drawn with rects + dimmed straights — not the flat,
    // always-square `BracketCmd` primitive, and never glowing.
    let brackets = scene
        .iter()
        .filter(|c| matches!(c, DrawCommand::Brackets(_)))
        .count();
    assert_eq!(
        brackets, 0,
        "pane no longer uses the square bracket primitive"
    );

    let rounded_border = scene.iter().any(|c| {
        matches!(
            c,
            DrawCommand::Rect(r)
                if r.border.is_some() && r.radius == theme.border_radius()
        )
    });
    assert!(
        rounded_border,
        "pane draws a rounded accent border at the theme radius"
    );

    // The surface carries the faint theme REST glow (`interaction.control_rest_glow`)
    // so the `glow_size` setting visibly scales panes at rest too.
    let expected_i = theme.colors.interaction.control_rest_glow as f32 / 255.0;
    let rest_glow = scene.iter().any(|c| {
        matches!(
            c,
            DrawCommand::Rect(r)
                if r.border.is_some()
                    && r.glow.is_some_and(|g| (g.intensity - expected_i).abs() < 1e-6)
        )
    });
    assert!(rest_glow, "pane surface carries the theme rest glow");
}

#[test]
fn row_activates_on_click_and_key_when_interactive() {
    use heca_grid_ui::Row;
    use std::cell::Cell;
    use std::rc::Rc;

    let clicks = Rc::new(Cell::new(0u32));
    let sink = clicks.clone();
    let mut row = Row::new()
        .child(Label::new("PANE 1"))
        .on_click(move |_| sink.set(sink.get() + 1));
    LayoutEngine::new().compute(&mut row, Size::new(200.0, 40.0));

    assert!(row.focusable(), "an interactive row is focusable");

    let b = row.base().bounds;
    let center = Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    let outside = Point::new(b.loc.x + b.size.w + 50.0, b.loc.y);

    click_at(&mut row, outside, PointerButton::Left);
    assert_eq!(clicks.get(), 0, "a click outside the row does nothing");
    // **A key reaches the widget that owns the keyboard.** Unfocused, the row does not take
    // Enter — which is what stopped it eating keys meant for the list it sits in.
    common::press_key(&mut row, GridKey::Enter);
    assert_eq!(clicks.get(), 0, "an unfocused row ignores Enter");
    click_at(&mut row, center, PointerButton::Left);
    assert_eq!(clicks.get(), 1, "a click inside the row activates it");
    // …and the click gave it the keyboard, as clicking a control does anywhere else.
    common::press_key(&mut row, GridKey::Enter);
    assert_eq!(clicks.get(), 2, "Enter activates the row that was clicked");
}

/// **A focused row does not take `j` or `k`**, as text or as keys, so they bubble to the dock above
/// it — which is how the sidebar's cursor keys keep working now that the tree is offered a key
/// before the dock's own bindings are.
#[test]
fn a_focused_row_leaves_j_and_k_to_the_container_above() {
    use heca_grid_ui::Row;
    let mut row = Row::new().child(Label::new("pane")).on_click(|_| {});
    LayoutEngine::new().compute(&mut row, Size::new(200.0, 40.0));
    row.base().focus(false);

    for c in ['j', 'k'] {
        assert_eq!(
            heca_grid_ui::dispatch(&mut row, &Event::TextInput(c.to_string())),
            Handled::No
        );
        let key = Event::Key {
            key: GridKey::Char(c),
            pressed: true,
        };
        assert_eq!(heca_grid_ui::dispatch(&mut row, &key), Handled::No);
    }
}

#[test]
fn row_without_on_activate_is_not_focusable() {
    use heca_grid_ui::Row;
    let row = Row::new().child(Label::new("static"));
    assert!(!row.focusable(), "a display-only row is not focusable");
}

#[test]
fn a_selected_row_keeps_text_readable_inside_a_quiet_outline() {
    let theme = Theme::default();
    let cursor = heca_reactive::signal(false);
    let mut row = Row::new()
        .current(true)
        .nav_selected(cursor)
        .child(Label::new("Session"));
    LayoutEngine::new()
        .theme(&theme)
        .compute(&mut row, Size::new(320.0, 60.0));
    let scene = common::paint(&row, &theme);
    assert!(scene.iter().any(|cmd| matches!(cmd, DrawCommand::Text(text)
        if text.text == "Session" && text.color == theme.colors.foreground)));
    assert!(scene.iter().any(|cmd| matches!(cmd, DrawCommand::Rect(rect)
        if rect.fill.a == theme.colors.interaction.row_active_fill
            && rect.border.is_some_and(|border|
                border.color == theme.colors.accent.with_alpha(theme.colors.interaction.row_active_border)
                    && border.width == theme.focus_border_width())
            && rect.glow.is_none())));
    cursor.set(true);
    let scene = common::paint(&row, &theme);
    assert!(
        scene.iter().any(|cmd| matches!(cmd, DrawCommand::Rect(rect)
        if rect.fill.a == 0 && rect.border.is_some() && rect.glow.is_some())),
        "the keyboard cursor keeps its stronger glowing ring"
    );
}

#[test]
fn the_previous_row_keeps_its_configured_highlight_and_yields_to_the_active_state() {
    let mut theme = Theme::default();
    theme.colors.previous_background = Some(Color::new(60, 72, 96, 180));
    let previous = theme.colors.effective_previous_background();
    let (was_here, current) = (heca_reactive::signal(true), heca_reactive::signal(false));
    let mut row = Row::new()
        .previous(was_here)
        .current(current)
        .child(Label::new("Previous session"));
    LayoutEngine::new()
        .theme(&theme)
        .compute(&mut row, Size::new(320.0, 60.0));
    let has_previous_fill = |row: &Row| {
        common::paint(row, &theme).iter().any(|cmd|
        matches!(cmd, DrawCommand::Rect(rect) if rect.fill == previous && rect.border.is_none()))
    };
    assert!(
        has_previous_fill(&row),
        "the previous-pane color must keep its configured opacity"
    );
    was_here.set(false);
    assert!(
        !has_previous_fill(&row),
        "the mark follows focus history without rebuilding"
    );
    was_here.set(true);
    current.set(true);
    assert!(
        !has_previous_fill(&row),
        "the current pane keeps its own quiet selection style"
    );
}

#[test]
fn rail_cell_lays_out_a_square_with_centered_icon() {
    use heca_grid_ui::{Glyph, Icon, RailCell};

    let mut cell = RailCell::new(Icon::new(Glyph::Terminal).size(20.0)).cell_size(44.0);
    LayoutEngine::new().compute(&mut cell, Size::new(200.0, 200.0));

    let b = cell.base().bounds;
    assert_eq!(b.size.w, 44.0, "cell is its configured width");
    assert_eq!(b.size.h, 44.0, "cell is square");

    // The single icon child sits centered in the square.
    let icon = cell.base().children[0].base().bounds;
    let icon_cx = icon.loc.x + icon.size.w / 2.0;
    let icon_cy = icon.loc.y + icon.size.h / 2.0;
    assert!(
        (icon_cx - (b.loc.x + b.size.w / 2.0)).abs() < 1.0,
        "icon centered horizontally"
    );
    assert!(
        (icon_cy - (b.loc.y + b.size.h / 2.0)).abs() < 1.0,
        "icon centered vertically"
    );
}

#[test]
fn rail_cell_activates_on_click_and_enter() {
    use heca_grid_ui::{Glyph, Icon, RailCell};
    use std::cell::Cell;
    use std::rc::Rc;

    let clicks = Rc::new(Cell::new(0u32));
    let sink = clicks.clone();
    let mut cell = RailCell::new(Icon::new(Glyph::GitBranch).size(20.0))
        .on_click(move |_| sink.set(sink.get() + 1));
    LayoutEngine::new().compute(&mut cell, Size::new(200.0, 200.0));

    let b = cell.base().bounds;
    let center = Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    // A raw key reaches only the widget that owns the keyboard — focus it, as a real surface
    // would before sending one.
    cell.base().focus(true);
    click_at(&mut cell, center, PointerButton::Left);
    common::press_key(&mut cell, heca_grid_ui::GridKey::Enter);
    assert_eq!(clicks.get(), 2, "click + Enter both activate the cell");
}

/// **A row's padding above and below is a share of its own font** — half an `em`, so a caption row
/// gets less than a normal one by itself: what keeps a dock's caption-size title row short.
#[test]
fn a_rows_padding_is_half_its_own_font() {
    use heca_grid_ui::style::WidgetSize;
    let padding_at = |size: WidgetSize| {
        let mut row = Row::new()
            .variant(RowVariant::List)
            .size(size)
            .child(Label::new("ws1"));
        heca_grid_ui::LayoutEngine::new().compute(&mut row, heca_grid_ui::Size::new(300.0, 100.0));
        let label = heca_grid_ui::Component::base(&row)
            .children
            .iter()
            .map(|child| child.base().bounds)
            .filter(|bounds| bounds.size.h > 0.0)
            .map(|bounds| bounds.loc.y)
            .fold(f64::MAX, f64::min);
        let base = heca_grid_ui::Component::base(&row);
        (base.font, base.bounds.loc.y, label)
    };
    for size in [WidgetSize::Caption, WidgetSize::Normal] {
        let (font, top, content) = padding_at(size);
        assert!(
            (content - top - f64::from(font) / 2.0).abs() < 0.5,
            "{size:?}: content starts half its {font} px font below the top: {content} from {top}",
        );
    }
    assert!(padding_at(WidgetSize::Caption).0 < padding_at(WidgetSize::Normal).0);
}

/// **Unsized, a rail cell is a square of the theme's cell**, a step of the interface's scale — a
/// larger interface font, a larger square.
#[test]
fn an_unsized_rail_cell_is_the_themes_square() {
    use heca_grid_ui::{Glyph, Icon, RailCell};
    let side = |font: f32| {
        let theme = Theme::default().with_font_size(font);
        let mut cell = RailCell::new(Icon::new(Glyph::Terminal));
        LayoutEngine::new()
            .theme(&theme)
            .compute(&mut cell, Size::new(400.0, 400.0));
        let b = cell.base().bounds;
        assert_eq!(b.size.w, b.size.h, "a square");
        b.size.w
    };
    assert!(side(13.0) > 0.0);
    assert!(side(20.0) > side(13.0), "it follows the interface's scale");
}
