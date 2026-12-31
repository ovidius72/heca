use heca_reactive::{SignalGet as _, SignalUpdate as _};
mod common;

use heca_grid_ui::FrameWalk as _;
use heca_grid_ui::prelude::*;
use heca_grid_ui::{DrawCommand, LayoutEngine, Point, Resizable, Size};

fn layout(widget: &mut dyn Component) {
    LayoutEngine::new()
        .theme(&Theme::default())
        .compute(widget, Size::new(500.0, 500.0));
}

fn drag(widget: &mut Resizable, delta: f64) {
    drag_in(widget, delta, &Theme::default());
}

fn drag_in(widget: &mut Resizable, delta: f64, theme: &Theme) {
    let handle = widget.base().children[1].base().children[1].base().bounds;
    let from = Point::new(
        handle.loc.x + handle.size.w / 2.0,
        handle.loc.y + handle.size.h / 2.0,
    );
    let to = Point::new(from.x, from.y + delta);
    common::press_at(widget, from, PointerButton::Left);
    heca_grid_ui::dispatch(widget, &Event::pointer_moved(to));
    widget.tick(0.0);
    assert!(heca_grid_ui::take_needs_layout(widget));
    LayoutEngine::new()
        .theme(theme)
        .compute(widget, Size::new(500.0, 500.0));
    common::release_at(widget, to, PointerButton::Left);
}

#[test]
fn an_input_cannot_be_dragged_below_one_readable_line_at_any_theme_font() {
    for multiline in [false, true] {
        let mut input = Input::new().multiline(multiline).default_value("readable");
        common::give_keyboard(&mut input);
        let mut widget = Resizable::new().child(input).width(220.0);
        for font in [12.0, 24.0] {
            let theme = Theme::default().with_font_size(font);
            LayoutEngine::new()
                .theme(&theme)
                .compute(&mut widget, Size::new(500.0, 500.0));
            drag_in(&mut widget, -1000.0, &theme);
            let input = widget.base().children[0].base();
            let viewport = input.children[0].base().bounds;
            let caret = input.children[0].base().children[0].base().children[1]
                .base()
                .bounds;
            assert!(
                viewport.size.h + 1.0 >= (input.font * heca_grid_ui::font::MONO_LINE_RATIO) as f64,
                "a complete text line fits: font {}, viewport {:?}",
                input.font,
                viewport
            );
            assert!(caret.loc.y >= viewport.loc.y);
            assert!(caret.loc.y + caret.size.h <= viewport.loc.y + viewport.size.h + 1.0);
            assert!(input.bounds.size.h <= widget.base().bounds.size.h);
        }
    }
}

#[test]
fn zero_padding_stays_zero_when_a_field_is_dragged_to_its_minimum() {
    let mut field = Resizable::new().child(Input::new().padding(0.0).key("editor"));
    layout(&mut field);
    drag(&mut field, -1000.0);
    let input = heca_grid_ui::node_with_key(&field, "editor")
        .expect("editor")
        .base();
    let line = f64::from(input.font * heca_grid_ui::font::MONO_LINE_RATIO);
    let inner = input.bounds.size.h - 2.0 * f64::from(input.border_width(&Theme::default().colors));
    assert!((inner - line).abs() <= 0.5, "{inner} vs {line}");
}

#[test]
fn resizing_respects_both_limits_and_keeps_the_editor_and_scrollbar_alive() {
    let text = heca_reactive::signal("one\ntwo\nthree\nfour\nfive\nsix".to_owned());
    let mut input = Input::new().multiline(true).value(text);
    common::give_keyboard(&mut input);
    let mut widget = Resizable::new()
        .child(input)
        .width(220.0)
        .min_height(70.0)
        .max_height(160.0);
    layout(&mut widget);
    let footer = widget.base().children[1].base();
    let grip = footer.children[1].base().bounds;
    assert!(
        grip.loc.x > widget.base().bounds.loc.x + widget.base().bounds.size.w / 2.0,
        "widget {:?}, grip {:?}",
        widget.base().bounds,
        grip
    );
    assert!(
        grip.loc.x + grip.size.w < widget.base().bounds.loc.x + widget.base().bounds.size.w,
        "the grip is inset inside the right edge"
    );
    assert!(
        grip.loc.y + grip.size.h < widget.base().bounds.loc.y + widget.base().bounds.size.h,
        "the grip is inset inside the bottom edge"
    );
    drag(&mut widget, 400.0);
    assert_eq!(widget.base().bounds.size.h, 160.0);
    // Its frame is drawn outside it and takes no layout space.
    assert_eq!(
        widget.base().children[0].base().bounds.size.h,
        160.0,
        "the content fills the height the grip chose"
    );
    drag(&mut widget, -400.0);
    assert_eq!(widget.base().bounds.size.h, 70.0);
    let input = widget.base().children[0].base();
    let viewport = input.children[0].base().bounds;
    let caret = input.children[0].base().children[0].base().children[1]
        .base()
        .bounds;
    assert!(viewport.loc.y + viewport.size.h <= input.bounds.loc.y + input.bounds.size.h);
    assert!(caret.loc.y >= viewport.loc.y);
    assert!(caret.loc.y + caret.size.h <= viewport.loc.y + viewport.size.h + 1.0);
    common::type_text(&mut widget, "X");
    assert_eq!(text.get_untracked(), "one\ntwo\nthree\nfour\nfive\nsixX");
}

#[test]
fn the_same_control_resizes_non_editor_content() {
    let mut widget = Resizable::new()
        .child(ScrollRegion::new().child(Label::new("content")))
        .width(200.0)
        .min_height(60.0)
        .max_height(200.0);
    layout(&mut widget);
    let before = widget.base().bounds.size.h;
    drag(&mut widget, 40.0);
    assert_eq!(widget.base().bounds.size.h, before + 40.0);
    assert!(!common::texts(&common::paint(&widget, &Theme::default())).is_empty());
}

#[test]
fn pressing_the_grip_hands_focus_to_the_editor_instead_of_an_unrelated_control() {
    let text = heca_reactive::signal(String::new());
    let input = Input::new().multiline(true).value(text);
    let mut other = Input::new().default_value("other");
    common::give_keyboard(&mut other);
    let mut root = Flex::column()
        .width(300.0)
        .child(Resizable::new().child(input).width("100%"))
        .child(other);
    layout(&mut root);
    let grip = root.base().children[0].base().children[1].base().children[1]
        .base()
        .bounds;
    common::click_at(
        &mut root,
        Point::new(
            grip.loc.x + grip.size.w / 2.0,
            grip.loc.y + grip.size.h / 2.0,
        ),
        PointerButton::Left,
    );
    common::type_text(&mut root, "editor");
    assert_eq!(text.get_untracked(), "editor");
    assert!(!root.base().children[1].base().focused.get_untracked());
}

/// **`grip(glyph)` draws that glyph in the corner** instead of the default strokes.
#[test]
fn a_custom_grip_draws_its_glyph() {
    let glyph = Glyph::DotsThreeVertical;
    let mut widget = Resizable::new()
        .child(Input::new().multiline(true))
        .grip(glyph)
        .width(220.0);
    layout(&mut widget);
    let wanted = glyph
        .primary_char()
        .expect("the glyph has a character")
        .to_string();
    let scene = common::paint(&widget, &Theme::default());
    assert!(
        scene
            .iter()
            .any(|draw| matches!(draw, DrawCommand::Text(t) if t.text == wanted)),
        "the custom grip is painted"
    );
}

#[test]
fn content_follows_its_authored_height_until_the_grip_is_dragged() {
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};

    let height = heca_reactive::signal(heca_grid_ui::Length::Px(40.0));
    let widget = Resizable::new()
        .child(Input::new().multiline(true).height(height))
        .width(220.0)
        .max_height(200.0);
    let mut window = WindowTree::new(widget, Theme::default());
    let size = Size::new(500.0, 500.0);
    window.frame(size, 0.0);

    height.set(heca_grid_ui::Length::Px(60.0));
    window.frame(size, 0.0);
    assert_eq!(content_height(window.tree()), 60.0);

    window.interact(|widget| drag(widget, 100.0));
    height.set(heca_grid_ui::Length::Px(100.0));
    window.frame(size, 0.0);
    let box_height = window.tree().base().bounds.size.h;
    assert_eq!(box_height, 160.0);
    assert_eq!(content_height(window.tree()), box_height);
}

#[test]
fn an_explicit_resizable_height_masks_live_content_height_until_auto() {
    use heca_grid_ui::Length;
    use heca_grid_ui::runtime::{WindowFrame, WindowTree};

    let content = heca_reactive::signal(Length::Px(40.0));
    let height = heca_reactive::signal(Length::Px(160.0));
    let widget = Resizable::new()
        .child(Input::new().multiline(true).height(content))
        .width(220.0)
        .height(height);
    let mut window = WindowTree::new(widget, Theme::default());
    let size = Size::new(500.0, 500.0);
    window.frame(size, 0.0);
    assert_eq!(content_height(window.tree()), 160.0);

    content.set(Length::Px(80.0));
    window.frame(size, 0.0);
    assert!(
        !window.was_measured(),
        "a masked height change does not request layout"
    );

    height.set(Length::Auto);
    window.frame(size, 0.0);
    assert_eq!(content_height(window.tree()), 80.0);
    assert_eq!(window.tree().base().bounds.size.h, 80.0);
}

/// Content with a literal height uses it until a drag gives the holder a height of its own.
#[test]
fn content_with_a_literal_height_fills_the_dragged_height() {
    let mut widget = Resizable::new()
        .child(Input::new().multiline(true).height(40.0))
        .width(220.0)
        .max_height(200.0);
    layout(&mut widget);
    assert_eq!(content_height(&widget), 40.0);

    drag(&mut widget, 100.0);

    assert_eq!(content_height(&widget), 140.0);
}

#[test]
fn the_holder_still_lays_out_after_its_content_is_dropped() {
    let mut widget = Resizable::new()
        .child(Input::new().multiline(true))
        .width(220.0)
        .height(100.0);
    layout(&mut widget);
    let content = widget
        .base()
        .children
        .iter()
        .position(|child| child.base().grid_area.as_deref() == Some("content"))
        .expect("resizable content");
    drop(heca_grid_ui::unmount_child(&mut widget, content).expect("detached content"));

    layout(&mut widget);

    assert_eq!(widget.base().bounds.size.h, 100.0);
}

#[test]
fn detached_content_uses_its_authored_height_even_after_the_holder_is_dropped() {
    let height = heca_reactive::signal(heca_grid_ui::Length::Px(40.0));
    let mut widget = Resizable::new()
        .child(Input::new().multiline(true).height(height))
        .width(220.0)
        .height(100.0);
    layout(&mut widget);
    let at = widget
        .base()
        .children
        .iter()
        .position(|child| child.base().grid_area.as_deref() == Some("content"))
        .expect("resizable content");
    let mut content = heca_grid_ui::unmount_child(&mut widget, at).expect("detached content");
    drop(widget);
    height.set(heca_grid_ui::Length::Px(65.0));

    layout(content.as_mut());

    assert_eq!(content.base().bounds.size.h, 65.0);
}

#[test]
fn a_drag_expands_the_editors_scroll_viewport_past_its_natural_line_cap() {
    let mut widget = Resizable::new()
        .child(Input::new().multiline(true).max_lines(1).value(
            "one
two
three
four
five
six
seven
eight",
        ))
        .width(220.0);
    layout(&mut widget);
    let viewport_height = |widget: &Resizable| {
        heca_grid_ui::area(widget, "region")
            .expect("editor viewport")
            .base()
            .bounds
            .size
            .h
    };
    let before = viewport_height(&widget);

    drag(&mut widget, 100.0);

    assert!(viewport_height(&widget) > before + 50.0);
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct AuthoredEditor {}

impl heca_grid_ui::component::View for AuthoredEditor {
    fn render(&self) -> impl Component {
        Input::new().multiline(true).height(40.0)
    }
}

/// A `View` is its root: the place the resizable gives its content is laid on the editor the view
/// renders, which fills the holder.
#[test]
fn a_view_in_resizable_fills_its_holder_as_its_root() {
    let mut widget = Resizable::new()
        .child(AuthoredEditor::new())
        .width(220.0)
        .height(160.0);

    layout(&mut widget);

    assert_eq!(content_height(&widget), 160.0);
    let view = heca_grid_ui::area(&widget, "content").expect("the placed view");
    let editor = view.base().children[0].base();
    assert_eq!(editor.grid_area.as_deref(), Some("content"));
    assert_eq!(editor.bounds.size.h, 160.0);
}

#[test]
fn a_nested_resizable_passes_its_effective_height_to_the_editor() {
    let height = heca_reactive::signal(heca_grid_ui::Length::Px(160.0));
    let editor = Input::new().multiline(true).height(40.0);
    let mut widget = Resizable::new()
        .child(Resizable::new().child(editor))
        .width(220.0)
        .height(height);

    layout(&mut widget);
    let inner_height = |widget: &Resizable| {
        let inner = heca_grid_ui::area(widget, "content").expect("nested resizable");
        inner
            .base()
            .children
            .iter()
            .find_map(|child| heca_grid_ui::area(child.as_ref(), "content"))
            .expect("nested content")
            .base()
            .bounds
            .size
            .h
    };
    assert_eq!(inner_height(&widget), 160.0);

    height.set(heca_grid_ui::Length::Auto);
    layout(&mut widget);
    assert_eq!(inner_height(&widget), 40.0);
}

fn content_height(widget: &Resizable) -> f64 {
    heca_grid_ui::area(widget, "content")
        .expect("resizable content")
        .base()
        .bounds
        .size
        .h
}

/// **Each `child` adds to the content** — as on any parent: two calls, or a list, give one column
/// holding both, stacked in the order given, and the grip stays over the corner.
#[test]
fn each_child_adds_to_the_content() {
    let row = |key: &'static str| Flex::row().height(20.0).key(key);
    for mut widget in [
        Resizable::new().child(row("first")).child(row("second")),
        Resizable::new().child([row("first"), row("second")]),
        Resizable::new()
            .child(row("first"))
            .child(Vec::<Flex>::new())
            .child(row("second")),
    ] {
        layout(&mut widget);
        let top = |key| {
            heca_grid_ui::node_with_key(&widget, key)
                .expect(key)
                .base()
                .bounds
                .loc
                .y
        };
        assert_eq!(top("second") - top("first"), 20.0, "stacked, in order");
        assert_eq!(widget.base().bounds.size.h, 40.0, "it hugs both");
        assert_eq!(
            widget.base().children.len(),
            2,
            "one content box and the grip"
        );
    }
}

/// **A first child placed beside a second is itself again** — the content's area goes to the
/// content's column, and the child keeps the name its author gave it.
#[test]
fn a_first_child_beside_a_second_keeps_the_name_its_author_gave_it() {
    let widget = Resizable::new()
        .child(Flex::row().height(20.0).area("first"))
        .child(Flex::row().height(20.0).key("second"));
    let first = heca_grid_ui::area(&widget, "first").expect("found by its own name");
    assert_eq!(first.base().style.layout.height, Length::Px(20.0));
    assert_eq!(
        widget.base().children.len(),
        2,
        "one content box and the grip"
    );
}
