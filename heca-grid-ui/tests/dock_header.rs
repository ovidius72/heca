//! A dock header's live properties, events and drag handle.
mod common;

use common::{centre, click_at};
use heca_grid_ui::prelude::*;
use heca_grid_ui::{LayoutEngine, Size, Theme};
use heca_reactive::{SignalGet as _, SignalUpdate as _};

#[test]
fn dock_frame_header_click_folds_the_callers_value_and_sends_its_action() {
    use heca_grid_ui::DockFrame;
    use heca_view::{Intent, PropValue};
    use std::cell::RefCell;
    use std::rc::Rc;

    let sent: Rc<RefCell<Vec<Intent>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = sent.clone();
    heca_grid_ui::intent::install_intent_sink(move |intent| sink.borrow_mut().push(intent));
    let open = heca_reactive::signal(true);
    let mut dock = DockFrame::new("FILES")
        .open(open)
        .on_toggle(Intent::new("fold"));
    LayoutEngine::new().compute(&mut dock, Size::new(220.0, 400.0));

    let toggle = heca_grid_ui::component::area(&dock, "toggle")
        .unwrap()
        .base()
        .bounds;
    click_at(&mut dock, centre(toggle), PointerButton::Left);

    assert!(
        !open.get_untracked(),
        "the fold is written into the caller's value"
    );
    assert_eq!(
        sent.borrow().last(),
        Some(&Intent::new("fold").arg("expanded", PropValue::Bool(false))),
        "the action goes with the new state",
    );
}

/// **What sits beside the title takes the title's size** — a count in `header_actions` under a
/// caption title is a caption badge, with no size of its own at the call site.
#[test]
fn a_header_action_takes_the_title_size() {
    use heca_grid_ui::style::WidgetSize;
    use heca_grid_ui::widgets::Flex;
    use heca_grid_ui::{Badge, Component, DockFrame};
    let theme = Theme::default();
    // The badge's text size and the height of its pill: the smallest rect around its "3".
    let badge = |root: &mut dyn Component| {
        LayoutEngine::new()
            .theme(&theme)
            .compute(root, Size::new(320.0, 240.0));
        let scene = common::paint(root, &theme);
        let text = common::texts(&scene)
            .into_iter()
            .find(|t| t.text == "3")
            .expect("the count is drawn");
        let pill = common::rects(&scene)
            .into_iter()
            .filter(|r| r.fill.a > 0 && r.rect.contains_rect(text.rect))
            .map(|r| r.rect.size.h)
            .fold(f64::INFINITY, f64::min);
        (text.size, pill)
    };
    let in_header = badge(
        &mut DockFrame::new("Workspace")
            .title_size(WidgetSize::Caption)
            .header_actions(Badge::new("3")),
    );
    let caption = badge(&mut Flex::row().child(Badge::new("3").size(WidgetSize::Caption)));
    let normal = badge(&mut Flex::row().child(Badge::new("3")));
    assert!(
        caption.1 < normal.1,
        "a caption badge is smaller: {caption:?} vs {normal:?}"
    );
    assert_eq!(
        in_header.0, caption.0,
        "the header's badge has a caption badge's text"
    );
    // The same box, give or take the whole pixel each box is landed on where it stands.
    assert!(
        (in_header.1 - caption.1).abs() <= 1.0,
        "the header's badge is a caption badge: {in_header:?} vs {caption:?}"
    );
}

/// The x of each text the frame paints, by text.
fn text_x(dock: &heca_grid_ui::DockFrame, what: &str) -> Option<f64> {
    common::paint(dock, &Theme::default())
        .iter()
        .find_map(|cmd| match cmd {
            heca_grid_ui::DrawCommand::Text(text) if text.text == what => Some(text.rect.loc.x),
            _ => None,
        })
}

/// **The variant places the chevron, and follows a value that changes**: before the title in a
/// `Dock`, at the end of the row in a `Section` — moved in place, nothing made again.
#[test]
fn the_chevron_sits_where_the_variant_says_and_moves_with_it() {
    use heca_grid_ui::{DockFrame, DockFrameVariant};
    let variant = heca_reactive::signal(DockFrameVariant::Dock);
    let mut dock = DockFrame::new("FILES").variant(variant);
    LayoutEngine::new().compute(&mut dock, Size::new(300.0, 400.0));
    let (chevron, title) = (text_x(&dock, "▾").unwrap(), text_x(&dock, "FILES").unwrap());
    assert!(chevron < title, "a Dock's chevron is before its title");
    variant.set(DockFrameVariant::Section);
    LayoutEngine::new().compute(&mut dock, Size::new(300.0, 400.0));
    let (chevron, title) = (text_x(&dock, "▾").unwrap(), text_x(&dock, "FILES").unwrap());
    assert!(
        chevron > title,
        "a Section's chevron is at the end of the row"
    );
    assert_eq!(text_x(&dock, "⠿"), None, "and a Section has no grip");
}

/// **A frame is picked up by its grip, and only while it shows one** — a `Dock` with its grip; a
/// `Section` or a `Dock` without a grip is not held by a handle.
#[test]
fn a_frame_is_held_by_its_grip_only_while_it_shows_one() {
    use heca_grid_ui::{DockFrame, DockFrameVariant};
    let by_handle = |dock: DockFrame| dock.base().drag_by_handle.get_untracked();
    assert!(by_handle(DockFrame::new("FILES")), "a Dock with its grip");
    assert!(
        !by_handle(DockFrame::new("FILES").grip(false)),
        "no grip, no handle"
    );
    assert!(
        !by_handle(DockFrame::new("FILES").variant(DockFrameVariant::Section)),
        "a Section has no grip"
    );
}
