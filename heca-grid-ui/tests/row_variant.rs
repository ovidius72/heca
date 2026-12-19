//! A row's background at rest, by name — `RowVariant` — and the hand-set style that wins over it.

use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};
mod common;

use heca_grid_ui::prelude::*;
use heca_grid_ui::{DrawCommand, LayoutEngine, Size, Theme};

/// The rect a row paints for its own background, if any (the first filled rect at its bounds).
fn background(row: Row) -> Option<(heca_grid_ui::Color, f32)> {
    let mut root = Flex::column().child(row);
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let bounds = root.base().children[0].base().bounds;
    let scene = common::paint_via_child(&root, &Theme::default());
    scene.iter().find_map(|cmd| match cmd {
        DrawCommand::Rect(r) if r.rect == bounds && r.fill.a > 0 => Some((r.fill, r.radius)),
        _ => None,
    })
}

#[test]
fn each_variant_paints_its_theme_look_and_plain_paints_none() {
    let theme = Theme::default();
    let label = || Label::new("zsh");
    assert_eq!(
        background(Row::new().child(label())),
        None,
        "Plain: no background at rest"
    );
    assert_eq!(
        background(Row::new().variant(RowVariant::Tinted).child(label())),
        Some((
            theme
                .colors
                .foreground
                .with_alpha_f32(theme.colors.card_background_alpha),
            theme.control_radius()
        )),
    );
    assert_eq!(
        background(Row::new().variant(RowVariant::Filled).child(label())),
        Some((theme.colors.surface, theme.control_radius())),
    );
}

#[test]
fn a_hand_set_background_or_radius_wins_over_the_variant() {
    let theme = Theme::default();
    let painted = background(
        Row::new()
            .variant(RowVariant::Tinted)
            .background(theme.colors.danger)
            .child(Label::new("x")),
    );
    assert_eq!(painted.map(|(fill, _)| fill), Some(theme.colors.danger));
    let painted = background(
        Row::new()
            .variant(RowVariant::Filled)
            .radius(1.0)
            .child(Label::new("x")),
    );
    assert_eq!(painted.map(|(_, radius)| radius), Some(1.0));
}

#[test]
fn a_variant_brings_its_air_and_a_later_padding_wins() {
    let width = |row: Row| {
        let mut root = Flex::row().child(row);
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
        root.base().children[0].base().bounds.size.w
    };
    let plain = width(Row::new().child(Label::new("zsh")));
    let tinted = width(
        Row::new()
            .variant(RowVariant::Tinted)
            .child(Label::new("zsh")),
    );
    let filled = width(
        Row::new()
            .variant(RowVariant::Filled)
            .child(Label::new("zsh")),
    );
    assert!(
        tinted > filled && filled > plain,
        "Sm air > Xs air > none: {tinted} {filled} {plain}"
    );
    let overridden = width(
        Row::new()
            .variant(RowVariant::Tinted)
            .padding(Spacing::S1)
            .child(Label::new("zsh")),
    );
    assert_eq!(overridden, filled, "a padding set after the variant wins");
}

/// **A row follows "am I the selected one" in place** — a list hands each row a live value once,
/// and moving the selection restyles the rows with nothing pushed into them and nothing rebuilt.
#[test]
fn a_row_follows_a_live_active_value() {
    let theme = Theme::default();
    let selected = signal(Some(1usize));
    let row = |index: usize| {
        Row::new()
            .current(move || selected.get() == Some(index))
            .child(Label::new("zsh"))
    };
    let mut list = Flex::column().child(row(0)).child(row(1));
    LayoutEngine::new().compute(&mut list, Size::new(300.0, 100.0));
    // Whether row `index` draws the selected row's fill, inside its own bounds.
    let active = |list: &Flex, index: usize| {
        let bounds = list.base().children[index].base().bounds;
        common::paint_via_child(list, &theme).iter().any(|cmd| {
            matches!(cmd, DrawCommand::Rect(r)
                if r.fill.a == theme.colors.interaction.row_active_fill
                    && r.rect.loc.y >= bounds.loc.y
                    && r.rect.loc.y < bounds.loc.y + bounds.size.h)
        })
    };
    assert!(!active(&list, 0));
    assert!(active(&list, 1));
    selected.set(Some(0));
    assert!(active(&list, 0), "the selection moved to it");
    assert!(!active(&list, 1), "and away from this one");
}

/// **The selected row's pill keeps its line inside the row** — the pill is a mark painted on a rect
/// inset into the row, so its line is drawn inside that rect and never reaches the row's edge.
#[test]
fn the_selected_pill_draws_its_line_inside_the_row() {
    let card = Row::new().variant(RowVariant::Tinted).current(true);
    let mut root = Flex::column().child(card.child(Label::new("zsh")));
    LayoutEngine::new().compute(&mut root, Size::new(300.0, 100.0));
    let bounds = root.base().children[0].base().bounds;
    let scene = common::paint_via_child(&root, &Theme::default());
    let pill = scene
        .iter()
        .find_map(|cmd| match cmd {
            DrawCommand::Rect(r) if r.rect != bounds => r.border.map(|line| (r.rect, line)),
            _ => None,
        })
        .expect("the selected row draws a pill with a line");
    let (rect, line) = pill;
    assert_eq!(line.placement, heca_grid_ui::scene::BorderPlacement::Inside);
    assert!(
        rect.loc.x >= bounds.loc.x && rect.loc.y >= bounds.loc.y,
        "the pill {rect:?} sits inside the row {bounds:?}"
    );
}

/// **A list row's text reads bold while the row is current** — published by the row, taken by every
/// text inside that declares no weight of its own, and given back when the row stops being current.
#[test]
fn a_list_rows_text_is_bold_while_it_is_current_and_a_text_with_its_own_weight_keeps_it() {
    use heca_grid_ui::style::FontWeight;
    let current = heca_reactive::signal(false);
    let mut row = Row::new()
        .variant(RowVariant::List)
        .current(current)
        .child(Label::new("name"))
        .child(Label::new("own").font_weight(FontWeight::Medium));
    let weight_of = |row: &mut Row, text: &str| {
        LayoutEngine::new().compute(row, Size::new(300.0, 60.0));
        common::texts(&common::paint(row, &Theme::default()))
            .into_iter()
            .find(|run| run.text == text)
            .map(|run| run.style.weight)
            .expect("the row paints its text")
    };
    assert_eq!(weight_of(&mut row, "name"), FontWeight::Regular);
    heca_reactive::SignalUpdate::set(&current, true);
    assert_eq!(
        weight_of(&mut row, "name"),
        FontWeight::Bold,
        "current: bold"
    );
    assert_eq!(
        weight_of(&mut row, "own"),
        FontWeight::Medium,
        "its own weight wins"
    );
    heca_reactive::SignalUpdate::set(&current, false);
    assert_eq!(
        weight_of(&mut row, "name"),
        FontWeight::Regular,
        "and gives it back"
    );
}
