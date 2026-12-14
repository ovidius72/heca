//! [`FolderLine`](super::FolderLine)'s tests: laid out and painted, read from what was drawn.

use super::*;
use heca_grid_ui::builders::PlaceExt as _;
use heca_grid_ui::scene::TextCmd;
use heca_grid_ui::widgets::Grid;
use heca_grid_ui::{DrawCommand, FrameWalk as _, LayoutEngine, PaintCx, Scene, Size, Theme};
use heca_reactive::{SignalUpdate as _, signal};

const PATH: &str = "~/projects/heca";

/// Lay `root` out in a box `width` wide, paint it with `theme`, and return every run of text drawn.
fn painted(root: &mut dyn Component, width: f64, theme: &Theme) -> Vec<TextCmd> {
    LayoutEngine::new()
        .base_font(15.0)
        .compute(root, Size::new(width, 200.0));
    let mut scene = Scene::new();
    heca_grid_ui::paint_widget(root, &mut PaintCx::new(&mut scene, theme));
    scene
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCommand::Text(t) if !t.text.is_empty() => Some(t.clone()),
            _ => None,
        })
        .collect()
}

fn run<'a>(runs: &'a [TextCmd], text: &str) -> &'a TextCmd {
    runs.iter()
        .find(|t| t.text == text)
        .unwrap_or_else(|| panic!("{text:?} was not drawn: {runs:?}"))
}

/// The glyph: a run that is neither the name nor the path (a two-tone glyph draws two).
fn glyph<'a>(runs: &'a [TextCmd], besides: &[&str]) -> &'a TextCmd {
    runs.iter()
        .find(|t| !besides.contains(&t.text.as_str()))
        .expect("the folder glyph is drawn")
}

/// **A folder glyph and the path — and both smaller than the name above them.**
#[test]
fn it_draws_a_glyph_and_the_path_smaller_than_the_name() {
    use heca_grid_ui::style::WidgetSize;
    let mut column = Flex::column()
        .child(Label::new("name"))
        .child(FolderLine::new(PATH).size(WidgetSize::Caption));
    let runs = painted(&mut column, 400.0, &Theme::default());
    let (name, path) = (run(&runs, "name"), run(&runs, PATH));
    let glyph = glyph(&runs, &["name", PATH]);
    assert!(
        path.size < name.size,
        "the path is smaller: {} vs {}",
        path.size,
        name.size
    );
    assert!(
        glyph.size < name.size,
        "the glyph is smaller: {} vs {}",
        glyph.size,
        name.size
    );
}

/// **The size and the inset reach the line** — `.size(..)`, the builder every widget has, draws
/// the path larger, and the inset moves it in from where the line starts.
#[test]
fn the_size_and_the_inset_reach_the_line() {
    let path_of = |mut line: heca_grid_ui::WidgetModel| {
        run(&painted(line.as_mut(), 400.0, &Theme::default()), PATH).clone()
    };
    let plain = path_of(heca_grid_ui::WidgetModel::new(FolderLine::new(PATH)));
    let large = path_of(heca_grid_ui::WidgetModel::new(
        FolderLine::new(PATH).size(heca_grid_ui::style::WidgetSize::Large),
    ));
    let inset = path_of(heca_grid_ui::WidgetModel::new(
        FolderLine::new(PATH).indent(Spacing::S4),
    ));
    assert!(
        large.size > plain.size,
        "Large draws larger: {} vs {}",
        large.size,
        plain.size
    );
    assert!(
        inset.rect.loc.x > plain.rect.loc.x,
        "the inset moves the line in: {} vs {}",
        inset.rect.loc.x,
        plain.rect.loc.x
    );
}

/// **Cut from the front**: in a box too narrow for it, the end of the path is what survives.
#[test]
fn a_narrow_line_keeps_the_end_of_the_path() {
    let mut column = Flex::column().child(FolderLine::new("~/projects/a/long/folder/heca"));
    let runs = painted(&mut column, 80.0, &Theme::default());
    let path = runs
        .iter()
        .find(|t| t.text.ends_with("heca"))
        .expect("the path's end is drawn");
    assert!(
        path.text.starts_with('…'),
        "cut at its front: {:?}",
        path.text
    );
    assert!(
        path.rect.loc.x + path.rect.size.w <= 80.5,
        "inside the box: {:?}",
        path.rect
    );
    // The glyph is not squeezed with it: as wide as on a line with room to spare.
    let mut at_ease = Flex::column().child(FolderLine::new(PATH));
    let at_ease = painted(&mut at_ease, 400.0, &Theme::default());
    assert_eq!(
        glyph(&runs, &[&path.text]).rect.size.w,
        glyph(&at_ease, &[PATH]).rect.size.w,
        "the folder keeps its width"
    );
}

/// **Hovered, a cut path offers itself whole — and follows a `cd`**; a path that fits has nothing
/// to add. The label does it by itself: nothing is written for it here.
#[test]
fn a_cut_path_offers_the_whole_path_on_hover_and_follows_directory_changes() {
    use heca_grid_ui::widgets::tooltip::set_default_delay;
    use heca_grid_ui::{Event, Point};
    set_default_delay(heca_grid_ui::Motion::Time(std::time::Duration::ZERO));
    let window = Size::new(800.0, 200.0);
    // Rest the pointer on the line's middle — the column holds nothing else — and read the overlay.
    let hover_words = |column: &mut Flex| {
        LayoutEngine::new().base_font(15.0).compute(column, window);
        let rect = column.base().bounds;
        let middle = Point::new(
            rect.loc.x + rect.size.w / 2.0,
            rect.loc.y + rect.size.h / 2.0,
        );
        heca_grid_ui::dispatch(column, &Event::pointer_moved(middle));
        let theme = Theme::default();
        let mut scene = Scene::new();
        heca_grid_ui::paint_child(
            column,
            &mut PaintCx::new(&mut scene, &theme).with_viewport(window),
        );
        scene
            .overlay_layer()
            .iter()
            .filter_map(|cmd| match cmd {
                DrawCommand::Text(t) => Some(t.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let path = signal("~/projects/a/long/folder".to_string());
    let mut narrow = Flex::column().width(90.0).child(FolderLine::new(path));
    let words = hover_words(&mut narrow);
    assert!(
        words.iter().any(|w| w == "~/projects/a/long/folder"),
        "{words:?}"
    );
    path.set("~/projects/another/folder".into());
    narrow.tick(0.0);
    let words = hover_words(&mut narrow);
    assert!(
        words.iter().any(|w| w == "~/projects/another/folder"),
        "and follows: {words:?}"
    );

    let mut wide = Flex::column().width(600.0).child(FolderLine::new(PATH));
    let words = hover_words(&mut wide);
    assert!(
        words.is_empty(),
        "a path that fits has nothing to add: {words:?}"
    );
}

/// **Nothing to say, nothing shown, and no gap spent on it** — and a path that arrives later shows
/// the line, in place, and follows a `cd`.
#[test]
fn an_empty_path_hides_the_line_and_its_gap_until_one_arrives() {
    let path = signal(String::new());
    let mut column = Flex::column()
        .gap(Spacing::S3)
        .child(Label::new("name"))
        .child(FolderLine::new(path));
    let mut bare = Flex::column().gap(Spacing::S3).child(Label::new("name"));
    painted(&mut bare, 400.0, &Theme::default());
    assert_eq!(
        painted(&mut column, 400.0, &Theme::default()).len(),
        1,
        "only the name"
    );
    assert_eq!(
        column.base().bounds.size.h,
        bare.base().bounds.size.h,
        "an empty line takes no room and no gap"
    );

    path.set("~/x".into());
    column.tick(0.0);
    run(&painted(&mut column, 400.0, &Theme::default()), "~/x");
    path.set("~/y".into());
    column.tick(0.0);
    run(&painted(&mut column, 400.0, &Theme::default()), "~/y");
}

/// **It is placed like any widget** — here in a grid area, after the name.
#[test]
fn it_takes_a_grid_area_like_any_widget() {
    let mut grid = Grid::new()
        .template_column("auto 1fr")
        .template_area(["name folder"])
        .child(Label::new("name").area("name"))
        .child(FolderLine::new(PATH).area("folder"));
    let runs = painted(&mut grid, 400.0, &Theme::default());
    let (name, path) = (run(&runs, "name"), run(&runs, PATH));
    assert!(
        path.rect.loc.x >= name.rect.loc.x + name.rect.size.w,
        "the line sits in its own area, after the name"
    );
}

/// **The line takes its colour when it is drawn**: painted under two themes, it writes its path in
/// each theme's text colour — nothing was copied in when it was built.
#[test]
fn the_line_follows_the_theme_it_is_painted_with() {
    let mut line = Flex::column().child(FolderLine::new(PATH));
    let colour_under = |line: &mut Flex, foreground| {
        let mut theme = Theme::default();
        theme.colors.foreground = foreground;
        run(&painted(line, 400.0, &theme), PATH).color
    };
    let (one, two) = (
        heca_grid_ui::Color::rgb(0x11, 0x22, 0x33),
        heca_grid_ui::Color::rgb(0xdd, 0xcc, 0xbb),
    );
    assert_eq!(colour_under(&mut line, one), one);
    assert_eq!(
        colour_under(&mut line, two),
        two,
        "the new theme, no rebuild"
    );
}
