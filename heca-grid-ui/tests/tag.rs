use heca_reactive::SignalGet as _;
mod common;

use heca_grid_ui::prelude::*;
use heca_grid_ui::{
    DrawCommand, Ellipsis, Glyph, Icon, LayoutEngine, Size, Tag, TagSegment, Theme,
};

#[test]
fn shrinking_segments_never_restore_their_full_text_at_zero_width() {
    let mut row = Flex::row()
        .width("100%")
        .child(
            Tag::of(
                TagSegment::new(Label::new("/projects/a/very/long/path").truncate(Ellipsis::Start))
                    .leading(Icon::new(Glyph::Folder)),
            )
            .segment(
                TagSegment::new(Label::new("zsh"))
                    .leading(Icon::new(Glyph::Terminal))
                    .shrink(0.0),
            )
            .segment(
                TagSegment::new(Label::new("feature/a-very-long-branch"))
                    .leading(Icon::new(Glyph::GitBranch)),
            ),
        )
        .child(Icon::new(Glyph::DotsThreeVertical));
    let theme = Theme::default();
    let mut layout = LayoutEngine::new();
    for width in (20..=500).rev() {
        layout.compute(&mut row, Size::new(f64::from(width), 60.0));
        let scene = common::paint_via_child(&row, &theme);
        for command in scene.iter() {
            if let DrawCommand::Text(text) = command {
                if text.font != heca_grid_ui::scene::FontRole::Text {
                    continue;
                }
                let needed = text.text.chars().count() as f64
                    * f64::from(text.size)
                    * f64::from(heca_grid_ui::font::MONO_ADVANCE_RATIO);
                assert!(
                    needed <= text.rect.size.w + 0.5,
                    "width {width}: {:?} needs {needed} in {:?}",
                    text.text,
                    text.rect
                );
            }
        }
    }
}

#[test]
fn segment_paint_is_confined_to_its_box_and_the_chip_without_clipping_tooltips() {
    let mut tag = Tag::of(TagSegment::new(Label::new("short")).shrink(0.0)).segment(
        TagSegment::new(Label::new("a long branch name")).leading(Icon::new(Glyph::GitBranch)),
    );
    let mut layout = LayoutEngine::new();
    let theme = Theme::default();
    for width in [300.0, 100.0, 40.0, 10.0, 300.0] {
        tag.base_mut().style.layout.width = Length::Px(width);
        layout.compute(&mut tag, Size::new(f64::from(width), 60.0));
        let scene = common::paint_via_child(&tag, &theme);
        let mut clips = Vec::new();
        for command in scene.iter() {
            match command {
                DrawCommand::PushClip(rect) => clips.push(*rect),
                DrawCommand::PopClip => {
                    clips.pop();
                }
                DrawCommand::Text(text) if !text.text.is_empty() => {
                    assert!(
                        clips.contains(&tag.base().bounds),
                        "the chip must contain its paint"
                    );
                    assert!(
                        tag.base()
                            .children
                            .iter()
                            .any(|segment| clips.contains(&segment.base().bounds)),
                        "each segment must contain its own paint, including leading icons"
                    );
                }
                _ => {}
            }
        }
        assert!(clips.is_empty());
        // What the branch segment offers on hover: its whole text while the chip cuts it, nothing
        // once it fits again.
        let tip = tip_text(tag.base().children[1].as_ref());
        match width {
            300.0 => assert_eq!(tip, None, "at full width nothing is cut, so nothing to add"),
            100.0 => assert_eq!(
                tip.as_deref(),
                Some("a long branch name"),
                "partly shown, it offers its whole text"
            ),
            _ => {}
        }
    }
}

/// The tooltip text found on a widget or the first of its descendants that has one.
fn tip_text(w: &dyn heca_grid_ui::Component) -> Option<String> {
    w.base()
        .tooltip
        .as_ref()
        .map(|t| t.text.get_untracked())
        .or_else(|| w.base().children.iter().find_map(|c| tip_text(c.as_ref())))
}

#[test]
fn a_truncated_segments_tooltip_can_extend_beyond_the_chip() {
    let full = "/projects/a/very/long/path";
    heca_grid_ui::widgets::tooltip::set_default_delay(heca_grid_ui::Motion::Time(
        std::time::Duration::from_millis(0),
    ));
    let mut tag = Tag::new(full).width(100.0);
    LayoutEngine::new().compute(&mut tag, Size::new(500.0, 200.0));
    let bounds = tag.base().children[0].base().bounds;
    heca_grid_ui::dispatch(
        &mut tag,
        &heca_grid_ui::Event::pointer_moved(heca_grid_ui::Point::new(
            bounds.loc.x + bounds.size.w / 2.0,
            bounds.loc.y + bounds.size.h / 2.0,
        )),
    );
    let scene = common::paint_via_child(&tag, &Theme::default());
    assert!(scene.iter().any(|command| matches!(command,
        DrawCommand::Text(text) if text.text == full && text.rect.size.w > tag.base().bounds.size.w)),
        "the full hover value must not be squeezed into the truncated segment");
}

/// **A text write addressed to a tag reaches the words in its first segment** — the label there
/// answers, as any label answers a write by key.
#[test]
fn a_text_write_by_key_reaches_the_tags_words() {
    let root = Flex::row().child(Tag::new("old").key("chip"));
    assert!(heca_grid_ui::set_text_by_key(&root, "chip", "new"));
    assert_eq!(root.text_summary().as_deref(), Some("new"));
}

/// **What `leading` adds comes before the words**, wherever it is written — the chip's first
/// segment shows its icon, then its label.
#[test]
fn the_leading_content_comes_before_the_words() {
    use heca_grid_ui::{Glyph, Icon, IdentityExt as _, Label};
    let mut tag = Tag::of(TagSegment::new(Label::new("main").key("words")))
        .leading(Icon::new(Glyph::GitBranch).key("icon"))
        .segment(
            TagSegment::new(Label::new("zsh").key("later words"))
                .leading(Icon::new(Glyph::Terminal).key("later icon")),
        );
    LayoutEngine::new().compute(&mut tag, Size::new(300.0, 40.0));
    let x = |key: &str| {
        heca_grid_ui::node_with_key(&tag, key)
            .expect(key)
            .base()
            .bounds
            .loc
            .x
    };
    assert!(
        x("icon") < x("words"),
        "icon at {}, words at {}",
        x("icon"),
        x("words")
    );
    assert!(
        x("later icon") < x("later words"),
        "a later segment's icon at {}, its words at {}",
        x("later icon"),
        x("later words")
    );
}

#[test]
fn clipped_segment_keeps_its_tip_current() {
    use heca_reactive::{SignalUpdate, signal};
    let text = signal(String::from("git +12345"));
    let mut tag = Tag::of(TagSegment::new(Label::new("shell")).shrink(0.))
        .segment(
            TagSegment::new(Label::new(text))
                .width(150.)
                .shrink(0.)
                .area("status"),
        )
        .segment(
            TagSegment::new(Label::new(text))
                .shrink(0.)
                .area("explicit")
                .tooltip("Details"),
        )
        .width(100.);
    let mut layout = LayoutEngine::new();
    let room = Size::new(500., 200.);
    heca_grid_ui::widgets::tooltip::set_default_delay(heca_grid_ui::Motion::Time(
        std::time::Duration::ZERO,
    ));
    layout.compute(&mut tag, room);
    let status = heca_grid_ui::area(&tag, "status").unwrap().base().bounds;
    let hover = common::centre(status.intersection(tag.base().bounds).unwrap());
    heca_grid_ui::dispatch(&mut tag, &heca_grid_ui::Event::pointer_moved(hover));
    for value in ["git +12345", "git +98765"] {
        text.set(value.to_owned());
        layout.compute(&mut tag, room);
        let bubble = common::paint_in(&tag, &Theme::default(), room).overlay_layer();
        assert!(
            bubble
                .iter()
                .any(|cmd| matches!(cmd, DrawCommand::Text(t) if t.text == value))
        );
        assert!(heca_grid_ui::collect_damage(&tag).is_some());
        for (area, expected) in [("status", value), ("explicit", "Details")] {
            let segment = heca_grid_ui::area(&tag, area).unwrap();
            assert_eq!(
                segment
                    .base()
                    .tooltip
                    .as_ref()
                    .unwrap()
                    .text
                    .get_untracked(),
                expected
            );
        }
    }
}

#[test]
fn the_chip_never_replaces_or_drops_a_buttons_own_words() {
    use heca_reactive::{SignalUpdate, signal};
    let words = signal(String::from("Save"));
    let mut button = Button::from(move || words.get())
        .icon(Glyph::Check)
        .icon_only(true)
        .area("button");
    *button.base_mut() = std::mem::take(button.base_mut()).accessible_name("Store changes");
    let mut tag = Tag::of(TagSegment::new(Label::new("shell")).shrink(0.))
        .segment(button)
        .width("100%");
    let mut layout = LayoutEngine::new();
    for (width, expected) in [(25., "Save"), (25., "Save all"), (400., "Save all")] {
        words.set(expected.to_owned());
        layout.compute(&mut tag, Size::new(width, 80.));
        let button = heca_grid_ui::area(&tag, "button").unwrap();
        assert_eq!(tip_text(button).as_deref(), Some(expected));
    }
}

#[test]
fn the_label_takes_over_the_chip_tip_as_soon_as_its_own_text_is_cut() {
    use heca_reactive::{SignalUpdate, signal};
    let text = signal("ok".to_owned());
    let label = || Label::new(text).min_width(80.).max_width(80.).shrink(0.);
    let mut tag = Tag::of(TagSegment::new(Label::new("shell")).shrink(0.))
        .segment(label().area("direct"))
        .segment(label().area("named").tooltip("Details"))
        .width("100%");
    let mut layout = LayoutEngine::new();
    for (width, words, expected) in [
        (30., "ok", Some("ok")),
        (
            400.,
            "too long for the label",
            Some("too long for the label"),
        ),
        (400., "fits", None),
        (30., "fits", Some("fits")),
    ] {
        text.set(words.to_owned());
        layout.compute(&mut tag, Size::new(width, 80.));
        let named = heca_grid_ui::area(&tag, "named").unwrap();
        assert_eq!(tip_text(named).as_deref(), Some("Details"));
        let label = heca_grid_ui::area(&tag, "direct").unwrap();
        assert_eq!(
            tip_text(label).as_deref(),
            expected,
            "text {words} at {width}"
        );
    }
}
