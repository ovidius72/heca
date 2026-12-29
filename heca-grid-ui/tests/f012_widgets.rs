use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};
mod common;
use heca_grid_ui::FrameWalk as _;
use heca_grid_ui::prelude::*;
use heca_grid_ui::scene::ArrowHeads;
use heca_grid_ui::{
    DrawCommand, LayoutEngine, Line, MessageList, PaintCx, Point, Scene, Size, TreeLayout,
};

fn layout(widget: &mut dyn Component, theme: &Theme) {
    LayoutEngine::new()
        .theme(theme)
        .compute(widget, Size::new(600.0, 400.0));
}

#[test]
fn multiline_grows_to_its_limit_and_preserves_committed_text_and_selection() {
    let theme = Theme::default();
    let mut input = Input::new().multiline(true).max_lines(2).width(200.0);
    common::give_keyboard(&mut input);
    layout(&mut input, &theme);
    let empty_height = input.base().bounds.size.h;
    common::type_text(&mut input, "A  中\né\nthird\nfourth");
    layout(&mut input, &theme);
    assert_eq!(input.value_str(), "A  中\né\nthird\nfourth");
    assert!(input.base().bounds.size.h > empty_height);
    assert!(
        input.base().bounds.size.h
            <= theme.font_size() as f64 * 1.4 * 2.0
                + theme
                    .colors
                    .input
                    .padding
                    .normal
                    .resolve_in(theme.font_size(), &theme.colors) as f64
                    * 2.0
                + 1.0
    );
    let viewport = input.base().children[0].base().bounds;
    let caret = input.base().children[0].base().children[0].base().children[1]
        .base()
        .bounds;
    assert!(caret.loc.y >= viewport.loc.y);
    assert!(caret.loc.y + caret.size.h <= viewport.loc.y + viewport.size.h + 1.0);
    assert!(
        heca_grid_ui::dispatch(&mut input, &Event::Widget(WidgetIntent::EditSelectAll))
            == Handled::Yes
    );
    assert_eq!(
        input.selected_text().as_deref(),
        Some("A  中\né\nthird\nfourth")
    );
    common::type_text(&mut input, "replacement");
    assert_eq!(input.value_str(), "replacement");
    layout(&mut input, &theme);
    assert_eq!(input.base().bounds.size.h, empty_height);
}

#[test]
fn an_input_inside_a_scrolled_container_selects_the_word_under_the_pointer() {
    let mut viewport = ScrollRegion::new()
        .width(220.0)
        .height(90.0)
        .child(Flex::column().height(120.0))
        .child(Input::new().default_value("alpha beta"));
    layout(&mut viewport, &Theme::default());
    viewport.scroll_to(120.0);
    let origin = viewport.base().children[1].base().children[0]
        .base()
        .bounds
        .loc;
    let point = Point::new(origin.x + 70.0, origin.y + 10.0);
    common::click_at(&mut viewport, point, PointerButton::Left);
    common::click_at(&mut viewport, point, PointerButton::Left);
    heca_grid_ui::dispatch(&mut viewport, &Event::TextInput("X".into()));
    let scene = common::paint(&viewport, &Theme::default());
    assert!(
        scene
            .iter()
            .any(|draw| matches!(draw, DrawCommand::Text(text) if text.text == "alpha X")),
        "selection and replacement use the displayed coordinates after outer scrolling"
    );
}

#[test]
fn enter_adds_a_newline_and_submission_is_a_separate_intent() {
    use std::{cell::RefCell, rc::Rc};
    let sent = Rc::new(RefCell::new(Vec::new()));
    let sink = sent.clone();
    let mut input = Input::new()
        .multiline(true)
        .default_value("draft")
        .on_submit(move |action| sink.borrow_mut().push(action));
    common::give_keyboard(&mut input);
    layout(&mut input, &Theme::default());
    heca_grid_ui::dispatch(
        &mut input,
        &Event::Key {
            key: GridKey::Enter,
            pressed: true,
        },
    );
    assert_eq!(input.value_str(), "draft\n");
    assert!(sent.borrow().is_empty());
    heca_grid_ui::dispatch(&mut input, &Event::Widget(WidgetIntent::EditSubmit));
    assert_eq!(
        *sent.borrow(),
        ["draft\n"],
        "submitting hands over the whole text"
    );
    assert_eq!(input.value_str(), "draft\n");
}

/// **A list that grows keeps the entries it shows**: a new line arrives as a new entry, wrapped
/// to the width, and the first entry is the same widget it was.
#[test]
fn a_growing_list_appends_wrapped_entries_without_replacing_old_widgets() {
    use heca_grid_ui::MapChildren as _;
    use heca_reactive::{SignalGet as _, SignalUpdate as _};
    let lines = heca_reactive::signal(vec![(0, "First entry".to_string())]);
    let mut list = MessageList::new()
        .width(160.0)
        .height(90.0)
        .child(lines.keyed(
            |(i, _): &(usize, String)| *i,
            |line| {
                let name = format!("entry{}", line.get_untracked().0);
                Label::new(move || line.get().1).wrap(true).key(name)
            },
        ));
    layout(&mut list, &Theme::default());
    let entry = |list: &MessageList, i: usize| {
        let node = heca_grid_ui::node_with_key(list, &format!("entry{i}")).expect("an entry");
        (node.base().focus_id(), node.base().bounds.size.h)
    };
    let first = entry(&list, 0).0;
    heca_grid_ui::take_needs_layout(&list);
    lines.update(|l| {
        l.push((
            1,
            "A long entry that needs several wrapped lines to fit the viewport.".into(),
        ))
    });
    list.tick(0.0);
    assert!(
        heca_grid_ui::take_needs_layout(&list),
        "arrival requests layout, not only a repaint"
    );
    layout(&mut list, &Theme::default());
    let now = [entry(&list, 0), entry(&list, 1)];
    assert_eq!(now[0].0, first, "the first entry is the same widget");
    assert!(now[1].1 > now[0].1, "the long one wraps");
}

#[test]
fn natural_sizes_follow_the_font_and_yield_to_explicit_dimensions() {
    for font in [10.0, 20.0] {
        let theme = Theme::default().with_font_size(font);
        let height = |mut list: MessageList| {
            layout(&mut list, &theme);
            list.base().bounds.size.h
        };
        let mut line = Line::new();
        layout(&mut line, &theme);
        let single = f64::from(line.base().font * heca_grid_ui::font::MONO_LINE_RATIO);
        assert_eq!(line.base().bounds.size.w, 600.0);
        assert!((line.base().bounds.size.h - single).abs() <= 0.5);
        let list = MessageList::new;
        assert!((height(list().visible_lines(0)) - single).abs() <= 0.5);
        assert!((height(list().visible_lines(2)) - 2.0 * single).abs() <= 0.5);
        assert_eq!(height(list().height(41.0).visible_lines(2)), 41.0);
        assert_eq!(height(list().visible_lines(2).height(41.0)), 41.0);
    }

    let mut rule = Separator::horizontal()
        .height(41.0)
        .length(25.0)
        .orientation(Orientation::Vertical);
    layout(&mut rule, &Theme::default());
    assert_eq!(rule.base().bounds.size.h, 41.0);
}

/// **The list's gap is the space between its entries** — set on the list, it reaches the part
/// that holds them, and `none` leaves no space at all.
#[test]
fn a_message_lists_gap_spaces_its_entries() {
    let space_between = |gap: &str| {
        let mut list = MessageList::new()
            .width(160.0)
            .height(200.0)
            .gap(gap)
            .message("one")
            .message("two");
        layout(&mut list, &Theme::default());
        // Where each entry's words are drawn: the space between them is the gap.
        let scene = common::paint(&list, &Theme::default());
        let words = common::texts(&scene);
        let at = |text: &str| words.iter().find(|t| t.text == text).expect(text).rect;
        let (a, b) = (at("one"), at("two"));
        b.loc.y - (a.loc.y + a.size.h)
    };
    assert!(space_between("0").abs() < 0.5, "no gap: entries touch");
    assert!(
        space_between("4") > space_between("2"),
        "a larger gap spaces them further"
    );
}

#[test]
fn nested_trees_share_space_and_leave_controls_in_the_dispatch_tree() {
    let clicked = signal(false);
    let mut tree = TreeLayout::new(Label::new("root"))
        .branch(Label::new("one"))
        .branch(
            TreeLayout::new(Label::new("two"))
                .branch(Button::from("leaf").on_click(move |_| clicked.set(true))),
        )
        .width(500.0);
    layout(&mut tree, &Theme::default());
    let branches = &tree.base().children[0].base().children[1].base().children;
    assert_eq!(branches.len(), 2);
    assert!((branches[0].base().bounds.size.w - branches[1].base().bounds.size.w).abs() <= 1.0);
    let scene = common::paint(&tree, &Theme::default());
    assert!(
        scene
            .iter()
            .any(|draw| matches!(draw, DrawCommand::Text(t) if t.text == "leaf"))
    );
    assert!(
        scene
            .iter()
            .any(|draw| matches!(draw, DrawCommand::Line(_)))
    );
    fn button_bounds(widget: &dyn Component) -> Option<heca_grid_ui::Rectangle> {
        if widget.base().focusable {
            return Some(widget.base().bounds);
        }
        widget
            .base()
            .children
            .iter()
            .find_map(|child| button_bounds(child.as_ref()))
    }
    let bounds = button_bounds(&tree).unwrap();
    common::click_at(
        &mut tree,
        Point::new(
            bounds.loc.x + bounds.size.w / 2.0,
            bounds.loc.y + bounds.size.h / 2.0,
        ),
        PointerButton::Left,
    );
    assert!(
        clicked.get_untracked(),
        "a branch button receives ordinary routed input"
    );
}

#[test]
fn input_metrics_reflow_when_the_layout_theme_changes() {
    let mut theme = Theme::default();
    let mut input = Input::new()
        .multiline(true)
        .size(WidgetSize::Large)
        .default_value("one\ntwo\nthree");
    layout(&mut input, &theme);
    let initial = input.base().bounds.size.h;
    theme.colors.input.max_lines = 1;
    theme.colors.input.padding = heca_theme::BySize::all(heca_theme::Space::Px(4.0));
    let theme = theme.with_font_size(20.0);
    layout(&mut input, &theme);
    assert!(input.base().bounds.size.h < initial);
    // One 28px line and 4px of padding each side, inside its border (part of the box).
    let border = f64::from(heca_grid_ui::theme::edge_width(&theme.colors));
    assert!(
        (input.base().bounds.size.h - (36.0 + 2.0 * border)).abs() <= 1.0,
        "bounds: {:?}, font: {}",
        input.base().bounds,
        input.base().font
    );
}

#[test]
fn lines_follow_scale_opacity_and_nested_clipping() {
    let theme = Theme::default();
    let mut line = Line::new()
        .arrows(ArrowHeads::Both)
        .width(100.0)
        .height(20.0);
    layout(&mut line, &theme);
    let mut scene = Scene::new();
    let clip = heca_grid_ui::Rectangle::new(Point::new(0.0, 0.0), Size::new(40.0, 40.0));
    let mut cx = PaintCx::new(&mut scene, &theme);
    cx.with_clip(clip, |cx| {
        cx.with_scale(2.0, Point::new(0.0, 0.0), |cx| {
            cx.with_opacity(0.5, |cx| heca_grid_ui::paint_widget(&line, cx))
        })
    });
    let command = scene
        .iter()
        .find_map(|draw| match draw {
            DrawCommand::Line(line) => Some(line),
            _ => None,
        })
        .unwrap();
    assert_eq!(command.end.x, 200.0);
    assert_eq!(command.width, theme.border_width() * 2.0);
    assert_eq!(command.arrows, ArrowHeads::Both);
    assert!(command.color.a < theme.colors.accent.a);
    assert!(
        scene
            .iter()
            .any(|draw| matches!(draw, DrawCommand::PushClip(_)))
    );
}
