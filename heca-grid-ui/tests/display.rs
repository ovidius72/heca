use heca_reactive::SignalUpdate as _;
mod common;

use heca_grid_ui::FrameWalk as _;
use heca_grid_ui::prelude::*;
use heca_grid_ui::{DrawCommand, LayoutEngine, Size, Theme};

#[test]
fn card_carries_title_label() {
    let theme = Theme::default();
    let mut card = Card::new("UPLINK").child(Label::new("ONLINE"));
    // Laid out first — see `paint_emits_background_rect_and_label_text`.
    LayoutEngine::new()
        .base_font(13.0)
        .compute(&mut card, Size::new(300.0, 120.0));

    let scene = common::paint(&card, &theme);
    let texts: Vec<&str> = scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"UPLINK"), "card title should render");
    assert!(texts.contains(&"ONLINE"), "card body should render");
}

// ── Phase C: display widgets ──

#[test]
fn badge_colored_has_fill_outline_has_none() {
    let theme = Theme::default();
    let fill_of = |badge: Badge| {
        let mut badge = badge;
        LayoutEngine::new().compute(&mut badge, Size::new(200.0, 80.0));
        let scene = common::paint(&badge, &theme);
        scene
            .iter()
            .find_map(|c| match c {
                DrawCommand::Rect(r) => Some(r.fill),
                _ => None,
            })
            .unwrap()
    };
    assert!(
        fill_of(Badge::success("OK")).a > 0,
        "colored badge has a translucent fill"
    );
    assert_eq!(
        fill_of(Badge::outline("OK")).a,
        0,
        "outline badge has no fill"
    );
}

#[test]
fn badge_renders_its_label() {
    let theme = Theme::default();
    let mut badge = Badge::new("LIVE");
    LayoutEngine::new().compute(&mut badge, Size::new(200.0, 80.0));
    let scene = common::paint(&badge, &theme);
    assert!(
        scene
            .iter()
            .any(|c| matches!(c, DrawCommand::Text(t) if t.text == "LIVE")),
        "badge renders its label"
    );
}

#[test]
fn status_dot_color_and_glow_track_status() {
    let theme = Theme::default();
    let status = heca_reactive::signal(DotStatus::Offline);
    let mut dot = StatusDot::new(status);
    LayoutEngine::new().compute(&mut dot, Size::new(50.0, 50.0));
    let probe = || {
        let scene = common::paint(&dot, &theme);
        scene
            .iter()
            .find_map(|c| match c {
                DrawCommand::Rect(r) => Some((r.fill, r.glow.is_some())),
                _ => None,
            })
            .unwrap()
    };
    let (offline, offline_glow) = probe();
    dot.base().clear_needs_paint();
    status.set(DotStatus::Online);
    assert!(dot.base().needs_paint());
    assert!(!dot.base().needs_layout());
    let (online, online_glow) = probe();
    assert_eq!(online, theme.colors.success);
    assert!(online_glow, "active dot glows");
    assert_eq!(offline, theme.colors.muted);
    assert!(!offline_glow, "offline dot does not glow");
}

/// The current one is the theme's accent, with a glow — and it follows the theme.
#[test]
fn an_active_status_dot_is_the_themes_accent_and_glows() {
    let mut theme = Theme::default();
    let probe = |theme: &Theme| {
        let mut dot = StatusDot::active();
        LayoutEngine::new().compute(&mut dot, Size::new(50.0, 50.0));
        common::paint(&dot, theme)
            .iter()
            .find_map(|c| match c {
                DrawCommand::Rect(r) => Some((r.fill, r.glow.is_some())),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(probe(&theme), (theme.colors.accent, true));
    theme.colors.accent = heca_grid_ui::Color::rgb(0x12, 0x34, 0x56);
    assert_eq!(
        probe(&theme).0,
        theme.colors.accent,
        "the same dot, the new theme"
    );
}

/// A dim dot is the muted colour at a fraction of its strength, without a glow — further back than
/// an offline one, and it follows the theme's muted.
#[test]
fn a_dim_status_dot_is_fainter_than_an_offline_one_and_does_not_glow() {
    let mut theme = Theme::default();
    theme.colors.muted = heca_grid_ui::Color::rgb(0x80, 0x80, 0x90);
    let probe = |dot: StatusDot| {
        let mut dot = dot;
        LayoutEngine::new().compute(&mut dot, Size::new(50.0, 50.0));
        common::paint(&dot, &theme)
            .iter()
            .find_map(|c| match c {
                DrawCommand::Rect(r) => Some((r.fill, r.glow.is_some())),
                _ => None,
            })
            .unwrap()
    };
    let (dim, dim_glow) = probe(StatusDot::dim());
    let (offline, _) = probe(StatusDot::offline());
    assert_eq!(
        (dim.r, dim.g, dim.b),
        (offline.r, offline.g, offline.b),
        "the same hue as muted"
    );
    assert!(
        dim.a < offline.a,
        "fainter: {} against {}",
        dim.a,
        offline.a
    );
    assert!(!dim_glow, "a dim dot does not glow");
}

/// **The frame of a dot strip stays in the middle and is as wide as the stretch in view; the dots
/// move through it.** A window of half a dot at its left edge puts the frame's edge through the
/// middle of that dot, and the dots inside the window are the muted ones, outside it the dim ones,
/// the current one the accent.
#[test]
fn a_dot_strip_moves_its_dots_through_a_still_frame() {
    use heca_grid_ui::{DotStrip, DotStripState};
    let theme = Theme::default();
    let probe = |lit: Vec<bool>, window: (f32, f32)| {
        let mut strip = DotStrip::new().state(DotStripState { lit, window });
        LayoutEngine::new()
            .base_font(15.0)
            .compute(&mut strip, Size::new(400.0, 50.0));
        let own = strip.base().bounds;
        let scene = common::paint(&strip, &theme);
        let dots: Vec<(f64, heca_grid_ui::Color)> = scene
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Rect(r) if r.border.is_none() => {
                    Some((r.rect.loc.x + r.rect.size.w / 2.0, r.fill))
                }
                _ => None,
            })
            .collect();
        let frame = scene.iter().find_map(|c| match c {
            DrawCommand::Rect(r) => r.border.map(|border| (r.rect, border.color)),
            _ => None,
        });
        let (frame, colour) = frame.expect("a frame");
        (own, dots, frame, colour)
    };

    // Four dots; the window is the second dot and the first half of the third (1.0..2.5).
    let (own, dots, frame, colour) = probe(vec![false, false, true, false], (1.0, 2.5));
    // The distance between two dots' centres, whatever the theme's spacing makes it.
    let pitch = dots[1].0 - dots[0].0;
    assert_eq!(
        colour, theme.colors.muted,
        "a frame that can be found among the dots"
    );
    assert!(
        (frame.size.w - 1.5 * pitch).abs() < 0.01,
        "as wide as the stretch in view: {}",
        frame.size.w
    );
    assert!(
        (frame.loc.x + frame.size.w / 2.0 - (own.loc.x + own.size.w / 2.0)).abs() < 0.01,
        "in the middle of the widget"
    );
    // The frame's right edge goes through the middle of the third dot.
    assert!((frame.loc.x + frame.size.w - dots[2].0).abs() < 0.01);
    assert_eq!(dots[2].1, theme.colors.accent, "the current one");
    assert_eq!(dots[1].1, theme.colors.muted, "in the window");
    assert!(
        dots[3].1.a < theme.colors.muted.a && dots[0].1.a < theme.colors.muted.a,
        "outside it, dimmer"
    );

    // Move the window along: the frame does not move, the dots do.
    let (_, moved, frame_again, _) = probe(vec![false, false, true, false], (2.0, 3.5));
    assert!(
        (frame_again.loc.x - frame.loc.x).abs() < 0.01,
        "the frame is still"
    );
    assert!(
        moved[2].0 < dots[2].0,
        "the dots went the other way: {} against {}",
        moved[2].0,
        dots[2].0
    );
}

/// An outlined surface is a frame in the theme's border — colour, width and radius — with nothing
/// behind it, and it follows the theme with no rebuild. A surface not asked for one paints nothing.
#[test]
fn an_outlined_surface_is_a_frame_in_the_themes_border() {
    let mut theme = Theme::default();
    let probe = |theme: &Theme, outlined: bool| {
        let mut surface = Surface::row()
            .outlined(outlined)
            .width(Length::Px(40.0))
            .height(Length::Px(20.0));
        LayoutEngine::new().compute(&mut surface, Size::new(100.0, 100.0));
        common::paint(&surface, theme)
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Rect(r) => Some((r.fill, r.border, r.radius)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let drawn = probe(&theme, true);
    assert_eq!(drawn.len(), 1, "one frame: {drawn:?}");
    let (fill, border, radius) = drawn[0];
    assert_eq!(fill, heca_grid_ui::Color::TRANSPARENT, "nothing behind it");
    let border = border.expect("a border");
    assert_eq!(border.color, theme.colors.border);
    assert_eq!(border.width, theme.border_width());
    assert!(
        radius > 0.0 && radius < theme.border_radius(),
        "a frame, less round than the theme's own corners: {radius} against {}",
        theme.border_radius()
    );

    theme.colors.border = heca_grid_ui::Color::rgb(0xaa, 0x00, 0x55);
    assert_eq!(
        probe(&theme, true)[0].1.expect("a border").color,
        theme.colors.border,
        "the same surface, the new theme"
    );
    assert!(
        probe(&theme, false).is_empty(),
        "unasked, it paints nothing"
    );
}

#[test]
fn horizontal_separator_spans_container_width() {
    let mut col = Flex::column()
        .width(Length::Px(120.0))
        .height(Length::Px(40.0))
        .child(Separator::horizontal());
    LayoutEngine::new().compute(&mut col, Size::new(120.0, 40.0));
    let sep = &col.base().children[0];
    assert_eq!(
        sep.base().bounds.size.w,
        120.0,
        "horizontal separator stretches to the container width"
    );
    assert!(sep.base().bounds.size.h <= 1.0, "separator is thin");
}

/// A separator's two properties do not depend on each other, in either order.
///
/// `length` used to write straight onto `width`, assuming the rule was horizontal. Set the
/// orientation afterwards — which a described separator does, since properties arrive sorted by
/// name and `length` sorts before `orientation` — and the length landed on the axis the rule runs
/// *across*, leaving the span unset. The widget now recomputes both axes from the pair, so this
/// passes whichever way round it is written.
#[test]
fn a_separators_length_and_orientation_can_be_set_in_either_order() {
    use heca_grid_ui::{PropInput, SetProp};

    for (first, second) in [("length", "orientation"), ("orientation", "length")] {
        let apply = |sep: Separator, key: &str| match key {
            "length" => sep.set_prop("length", &PropInput::Number(60.0)),
            _ => sep.set_prop("orientation", &PropInput::Text("vertical".into())),
        };
        let sep = apply(apply(Separator::horizontal(), first), second);

        let mut row = Flex::row()
            .width(Length::Px(200.0))
            .height(Length::Px(200.0))
            .child(sep);
        LayoutEngine::new().compute(&mut row, Size::new(200.0, 200.0));
        let bounds = row.base().children[0].base().bounds;

        assert_eq!(
            bounds.size.h, 60.0,
            "setting {first} then {second}: a vertical rule runs 60px down",
        );
        assert!(
            bounds.size.w <= 1.0,
            "setting {first} then {second}: a vertical rule stays thin ({}px wide)",
            bounds.size.w,
        );
    }

    // And `vertical()` still means what it always meant, without any property being set.
    let mut row = Flex::row()
        .width(Length::Px(200.0))
        .height(Length::Px(80.0))
        .child(Separator::vertical());
    LayoutEngine::new().compute(&mut row, Size::new(200.0, 80.0));
    let bounds = row.base().children[0].base().bounds;
    assert_eq!(
        bounds.size.h, 80.0,
        "a vertical rule stretches to the container height"
    );
    assert!(bounds.size.w <= 1.0, "and stays thin");
}

/// A `Panel`'s heading is a real composed child, and setting it works **whichever side of the
/// children it happens on** — which is what a description needs, since properties are applied after
/// children are attached.
///
/// There was once no `Panel` widget at all: `WidgetId::Panel` realized to a bare
/// `Surface`, so the published examples showed `Panel::new().title("…")` against something with no
/// title, and no reader could tell.
#[test]
fn a_panel_titles_itself_whichever_order_it_is_built_in() {
    use heca_grid_ui::Panel;

    // Title first, then content.
    let a = Panel::new()
        .title("Containers")
        .child(Label::new("nginx"))
        .child(Label::new("redis"));
    // Content first, then title — the order `realize` uses.
    let b = Panel::new()
        .child(Label::new("nginx"))
        .child(Label::new("redis"))
        .title("Containers");

    // A title is a live value: the heading follows it from the next layout, as any `.hidden(..)`
    // does. What a reader sees decides: the heading drawn or not, and where the content starts —
    // at the padding when the heading and its rule take no room, below them when they show.
    let size = Size::new(300.0, 200.0);
    let content_at_padding = {
        let mut bare = Flex::column()
            .padding(heca_grid_ui::style::Space::theme(heca_grid_ui::measure!(
                widgets.panel.padding
            )))
            .child(Label::new("nginx"));
        drawn_at(&mut bare, size, "nginx")
    };
    let draws = |panel: &mut Panel, text: &str| {
        LayoutEngine::new().compute(panel, size);
        common::paint(panel, &Theme::default())
            .iter()
            .any(|c| matches!(c, DrawCommand::Text(t) if t.text == text))
    };
    for (which, mut panel) in [("title first", a), ("children first", b)] {
        assert!(
            draws(&mut panel, "Containers"),
            "{which}: the heading shows once titled"
        );
        assert!(
            drawn_at(&mut panel, size, "nginx").y > content_at_padding.y,
            "{which}: the content starts below the heading and its rule"
        );
    }

    // An untitled panel keeps the heading out of the layout rather than leaving a blank line.
    let mut plain = Panel::new().child(Label::new("nginx"));
    assert_eq!(
        drawn_at(&mut plain, size, "nginx"),
        content_at_padding,
        "no title means no heading and no bare rule across the top of the content",
    );

    // And a title can be cleared back to nothing — on a panel already on screen, too.
    let mut cleared = Panel::titled("Gone").title("").child(Label::new("nginx"));
    assert_eq!(drawn_at(&mut cleared, size, "nginx"), content_at_padding);
    let title = heca_reactive::signal("Shown".to_string());
    let mut mounted = Panel::titled(title).child(Label::new("nginx"));
    assert!(draws(&mut mounted, "Shown"));
    title.set(String::new());
    assert_eq!(
        drawn_at(&mut mounted, size, "nginx"),
        content_at_padding,
        "retitled to nothing, the heading and its rule go"
    );
}

/// Where `text` is drawn in `widget`, laid out in `size` — what a reader sees, whatever the tree.
fn drawn_at(
    widget: &mut dyn heca_grid_ui::Component,
    size: Size,
    text: &str,
) -> heca_grid_ui::Point {
    LayoutEngine::new().compute(widget, size);
    common::paint(widget, &Theme::default())
        .iter()
        .find_map(|c| match c {
            DrawCommand::Text(t) if t.text == text => Some(t.rect.loc),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{text:?} is not drawn"))
}

/// **An untitled panel's content starts at its padding**: the hidden heading and rule take no room
/// and no gap, as absent elements do.
#[test]
fn an_untitled_panel_starts_its_content_at_its_padding() {
    use heca_grid_ui::Panel;
    let size = Size::new(300.0, 200.0);
    let mut panel = Panel::new().child(Label::new("body"));
    let mut bare = Flex::column()
        .padding(heca_grid_ui::style::Space::theme(heca_grid_ui::measure!(
            widgets.panel.padding
        )))
        .child(Label::new("body"));
    assert_eq!(
        drawn_at(&mut panel, size, "body"),
        drawn_at(&mut bare, size, "body")
    );
}

/// **A hidden slot takes no gap** — the text after it starts where it would with no slot at all.
#[test]
fn a_hidden_slot_takes_no_room_and_no_gap() {
    let size = Size::new(300.0, 40.0);
    let mut with_slot = Flex::row()
        .gap(Spacing::S4)
        .child(Flex::row().hidden(true))
        .child(Label::new("text"));
    let mut without = Flex::row().gap(Spacing::S4).child(Label::new("text"));
    assert_eq!(
        drawn_at(&mut with_slot, size, "text"),
        drawn_at(&mut without, size, "text")
    );
}

/// A separator with no length spans its container **even when the container centres its children**.
///
/// Found by looking at it: the showcase row centres, like most rows do, so the rule was laid out
/// one pixel by zero and simply did not appear. The widget's answer used to be a line in its docs
/// telling the caller to pass a `length` — a workaround repeated at every call site for something
/// the rule can say once about itself, and one that silently produces nothing when forgotten.
#[test]
fn a_separator_spans_a_container_that_centres_its_children() {
    let mut row = Flex::row()
        .align(Align::Center)
        .width(Length::Px(200.0))
        .height(Length::Px(40.0))
        .child(Separator::vertical())
        .child(Separator::vertical().length(24.0));
    LayoutEngine::new().compute(&mut row, Size::new(200.0, 40.0));

    let stretched = row.base().children[0].base().bounds;
    assert_eq!(
        stretched.size.h, 40.0,
        "with no length, the rule spans the row despite Align::Center",
    );

    let cut = row.base().children[1].base().bounds;
    assert_eq!(cut.size.h, 24.0, "an explicit length still wins");
    assert!(
        cut.loc.y > stretched.loc.y,
        "…and the container's own alignment centres the shorter one",
    );

    // Same story the other way round: a column that centres still gets a full-width rule.
    let mut col = Flex::column()
        .align(Align::Center)
        .width(Length::Px(200.0))
        .height(Length::Px(40.0))
        .child(Separator::horizontal());
    LayoutEngine::new().compute(&mut col, Size::new(200.0, 40.0));
    assert_eq!(
        col.base().children[0].base().bounds.size.w,
        200.0,
        "a horizontal rule spans a centring column too",
    );
}

#[test]
fn spinner_animates_and_paints_its_ring() {
    let theme = Theme::default();
    let mut spinner = Spinner::new();
    LayoutEngine::new().compute(&mut spinner, Size::new(40.0, 40.0));
    assert!(
        spinner.tick(heca_grid_ui::testing::FRAME_SECONDS),
        "spinner keeps requesting frames"
    );

    let scene = common::paint(&spinner, &theme);
    let dots = common::rects(&scene).len();
    assert_eq!(dots, 8, "the ring paints 8 dots");
}

#[test]
fn alert_renders_title_body_and_accent_bar() {
    let theme = Theme::default();
    let mut alert = Alert::success("DEPLOYED").body("grid online");
    LayoutEngine::new().compute(&mut alert, Size::new(400.0, 100.0));

    let scene = common::paint(&alert, &theme);
    let texts: Vec<&str> = scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"DEPLOYED"), "alert renders its title");
    assert!(texts.contains(&"grid online"), "alert renders its body");

    let rects = common::rects(&scene).len();
    assert_eq!(rects, 2, "alert paints a surface + accent bar");
}

#[test]
fn progress_bar_fill_eases_toward_value() {
    let theme = Theme::default();
    let fill_w = |bar: &ProgressBar| {
        let scene = common::paint(bar, &theme);
        // Track is the first Rect; the fill (if any) is the second.
        scene
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Rect(r) => Some(r.rect.size.w),
                _ => None,
            })
            .nth(1)
    };

    let done = heca_reactive::signal(0.0_f32);
    let mut bar = ProgressBar::new().value(done).width(Length::Px(200.0));
    LayoutEngine::new().compute(&mut bar, Size::new(200.0, 20.0));
    assert_eq!(fill_w(&bar), None, "no fill at zero");

    done.set(0.5);
    for _ in 0..40 {
        bar.tick(heca_grid_ui::testing::FRAME_SECONDS);
    }
    let w = fill_w(&bar).expect("fill present after raising value");
    assert!(
        w > 90.0 && w < 110.0,
        "fill eases to ~half the 200px track, got {w}"
    );
}

#[test]
fn gauge_lights_segments_by_value() {
    let theme = Theme::default();
    let lit = |g: &Gauge| {
        let scene = common::paint(g, &theme);
        // Lit segments carry a glow; unlit do not.
        scene
            .iter()
            .filter(|c| matches!(c, DrawCommand::Rect(r) if r.glow.is_some()))
            .count()
    };

    let mut empty = Gauge::new();
    LayoutEngine::new().compute(&mut empty, Size::new(168.0, 18.0));
    let mut full = Gauge::new().value(1.0);
    LayoutEngine::new().compute(&mut full, Size::new(168.0, 18.0));

    assert_eq!(lit(&empty), 0, "empty gauge lights nothing");
    assert_eq!(lit(&full), 12, "full gauge lights all 12 segments");

    // The caller's value, followed: nothing rebuilt.
    let load = heca_reactive::signal(0.0_f32);
    let mut following = Gauge::new().value(load);
    LayoutEngine::new().compute(&mut following, Size::new(168.0, 18.0));
    assert_eq!(lit(&following), 0, "at the caller's zero");
    heca_reactive::SignalUpdate::set(&load, 1.0);
    assert_eq!(lit(&following), 12, "and full when the caller's value is");
}

#[test]
fn icon_lays_out_as_a_square() {
    use heca_grid_ui::{Glyph, Icon};
    let mut icon = Icon::new(Glyph::GitBranch).size(24.0);
    // Large == the reference (un-scaled) size; the explicit px is taken verbatim.
    // `set_size` (not a raw `style.size = ..`) because the variant must be marked *explicit*,
    // or the layout pass replaces it with the one inherited from the parent — here, the root
    // default. `Icon::size` is glyph pixels, so it can't be the variant builder.
    icon.base_mut().style.layout.set_size(WidgetSize::Large);
    LayoutEngine::new().compute(&mut icon, Size::new(200.0, 200.0));
    let b = icon.base().bounds;
    assert_eq!(b.size.w, 24.0, "icon width = glyph size");
    assert_eq!(b.size.h, 24.0, "icon is square");

    // Pixels are pixels whatever the variant; an icon that names no size takes the font, so the
    // variant's text step sizes it: Small draws it smaller than Large.
    let mut small = Icon::new(Glyph::GitBranch).size(24.0);
    small.base_mut().style.layout.set_size(WidgetSize::Small);
    LayoutEngine::new().compute(&mut small, Size::new(200.0, 200.0));
    assert_eq!(small.base().bounds.size.w, 24.0, "an explicit size is kept");
    let side = |variant: WidgetSize| {
        let mut icon = Icon::new(Glyph::GitBranch);
        icon.base_mut().style.layout.set_size(variant);
        LayoutEngine::new().compute(&mut icon, Size::new(200.0, 200.0));
        icon.base().bounds.size.w
    };
    assert!(
        side(WidgetSize::Small) < side(WidgetSize::Large),
        "an icon with no size follows the variant's text step"
    );
}

#[test]
fn icon_paints_duotone_layers_in_the_icon_font() {
    use heca_grid_ui::{DrawCommand, FontRole, Glyph, Icon};
    let mut icon = Icon::new(Glyph::Folder).size(24.0);
    LayoutEngine::new().compute(&mut icon, Size::new(100.0, 100.0));

    let theme = Theme::default();
    let scene = common::paint(&icon, &theme);
    let glyphs: Vec<(String, FontRole)> = scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) => Some((t.text.clone(), t.font)),
            _ => None,
        })
        .collect();

    // Two stacked layers: secondary (:before) then primary (secondary+1), both
    // shaped with the icon font.
    assert_eq!(glyphs.len(), 2, "duotone icon paints two layers");
    assert!(
        glyphs.iter().all(|(_, f)| *f == FontRole::Icon),
        "both shaped with the icon font"
    );
    assert_eq!(
        glyphs[0].0,
        char::from_u32(0xe24a).unwrap().to_string(),
        "secondary layer first"
    );
    assert_eq!(
        glyphs[1].0,
        char::from_u32(0xe24b).unwrap().to_string(),
        "primary layer on top"
    );
}

#[test]
fn tag_lays_out_leading_and_label_and_hugs_content() {
    use heca_grid_ui::{Glyph, Icon, Tag};
    let mut tag = Tag::new("main 1+").leading(Icon::new(Glyph::GitBranch).size(13.0));
    LayoutEngine::new().compute(&mut tag, Size::new(300.0, 40.0));

    // The first segment holds [leading, label].
    let seg0 = tag.base().children[0].base();
    assert_eq!(
        seg0.children.len(),
        2,
        "first segment holds [leading, label]"
    );
    assert!(
        seg0.children[0].base().bounds.size.w > 0.0,
        "leading icon is laid out"
    );
    assert!(
        seg0.children[1].base().bounds.size.w > 0.0,
        "label is laid out"
    );
    assert!(
        tag.base().bounds.size.w < 300.0,
        "chip hugs its content, not the full width"
    );
}

#[test]
fn tag_with_multiple_segments_lays_them_in_a_row() {
    use heca_grid_ui::{Component, Glyph, Icon, Label, Tag, TagSegment};
    let mut tag = Tag::new("main")
        .leading(Icon::new(Glyph::GitBranch).size(13.0))
        .segment(
            TagSegment::new(Label::new("5 +152 -12")).leading(Icon::new(Glyph::File).size(13.0)),
        );
    LayoutEngine::new().compute(&mut tag, Size::new(400.0, 40.0));

    assert_eq!(tag.base().children.len(), 2, "two segments");
    let s0 = tag.base().children[0].base().bounds;
    let s1 = tag.base().children[1].base().bounds;
    assert!(
        s1.loc.x > s0.loc.x + s0.size.w - 1.0,
        "the second segment sits right of the first"
    );
}

/// **An icon that names no size is a square of the font it inherits** — at every size variant, and
/// for the Nerd Font icon as for the glyph icon.
#[test]
fn an_icon_with_no_size_is_a_square_of_its_font() {
    use heca_grid_ui::{Glyph, Icon, LayoutExt, NfGlyph, NfIcon};
    for variant in [WidgetSize::Small, WidgetSize::Normal, WidgetSize::Large] {
        // The variant, not the glyph's pixels: `LayoutExt::size`.
        let mut icon = LayoutExt::size(Icon::new(Glyph::GitBranch), variant);
        let mut nf = LayoutExt::size(NfIcon::new(NfGlyph::Command), variant);
        for (name, widget) in [
            ("Icon", &mut icon as &mut dyn Component),
            ("NfIcon", &mut nf),
        ] {
            LayoutEngine::new().compute(widget, Size::new(200.0, 200.0));
            let (bounds, font) = (widget.base().bounds, f64::from(widget.base().font));
            assert_eq!(
                (bounds.size.w, bounds.size.h),
                (font, font),
                "{name} at {variant:?}"
            );
        }
    }
}
