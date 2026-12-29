use super::*;
use crate::FrameWalk as _;
use crate::style::SpaceExt as _;

#[test]
fn an_overlay_uses_its_own_window_after_another_tree_was_laid_out() {
    let mut layer = Overlay::new()
        .corner(crate::widgets::ToastPosition::BottomRight)
        .panel(Label::new("notice"))
        .default_open(true);
    crate::LayoutEngine::new().compute(&mut layer, Size::new(800.0, 600.0));
    let original = layer.panel_bounds();
    assert!(original.loc.x > 400.0);
    crate::LayoutEngine::new().compute(&mut Flex::column(), Size::new(380.0, 240.0));
    layer.on_placed();
    assert_eq!(layer.panel_bounds(), original);
}

#[test]
fn sibling_surfaces_do_not_displace_a_centered_overlay() {
    for viewport in [Size::new(420.0, 400.0), Size::new(900.0, 700.0)] {
        let mut root = Flex::column()
            .width(viewport.w as f32)
            .height(viewport.h as f32)
            .child(Label::new("Unrelated content"))
            .child(Overlay::new().panel(Label::new("Closed sibling")))
            .child(
                Overlay::new()
                    .panel(Label::new("Centered surface"))
                    .panel_size(Length::Px(200.0), Length::Px(100.0))
                    .default_open(true),
            );
        crate::LayoutEngine::new().compute(&mut root, viewport);
        let panel = root.base().children[2].base().children[0].base().bounds;
        // Within half a pixel: content of an odd width centred in whole pixels sits half a pixel
        // to one side.
        let (cx, cy) = (
            panel.loc.x + panel.size.w / 2.0,
            panel.loc.y + panel.size.h / 2.0,
        );
        assert!(
            (cx - viewport.w / 2.0).abs() <= 0.5 && (cy - viewport.h / 2.0).abs() <= 0.5,
            "a sibling must not move a viewport-centered surface: ({cx}, {cy}) in {viewport:?}"
        );
    }
}

/// The size lands on the panel child whichever order the builders are called
/// in — `panel()` clears and re-pushes the child, so the overlay has to keep
/// the size and re-apply it.
#[test]
fn panel_size_applies_regardless_of_builder_order() {
    let want_w = Length::Percent(0.6);
    let want_h = Length::Px(420.0);

    // size first, then panel
    let a = Overlay::new()
        .panel_size(want_w, want_h)
        .panel(Flex::column().child(Label::new("body")));
    let style = &a.base.children[0].base().style.layout;
    assert_eq!(style.width, want_w);
    assert_eq!(style.height, want_h);

    // panel first, then size
    let b = Overlay::new()
        .panel(Flex::column().child(Label::new("body")))
        .panel_size(want_w, want_h);
    let style = &b.base.children[0].base().style.layout;
    assert_eq!(style.width, want_w);
    assert_eq!(style.height, want_h);
}

/// **Regression guard.** A panel must never be larger than the viewport it is
/// centered in: an oversized one gets cut off by the window edge on *both*
/// sides (a dialog bigger than the window — user-reported). The cap is
/// unconditional, so it also protects a content-sized panel, not just a
/// `panel_size`d one.
#[test]
fn panel_never_exceeds_the_viewport() {
    use crate::widgets::ScrollRegion;
    // Ask for a panel far bigger than the viewport we lay out in.
    let mut o = Overlay::new()
        .panel_size(Length::Px(4000.0), Length::Px(3000.0))
        .panel(ScrollRegion::new().child(Label::new("tall")))
        .default_open(true);
    crate::LayoutEngine::new().compute(&mut o, Size::new(800.0, 600.0));
    let panel = o.panel_bounds();
    assert!(
        panel.size.w <= 800.0,
        "panel width capped, got {}",
        panel.size.w
    );
    assert!(
        panel.size.h <= 600.0,
        "panel height capped, got {}",
        panel.size.h
    );
}

/// Unset (the default) leaves the panel hugging its own content — the sizing
/// API must not silently impose a size on every existing overlay.
#[test]
fn panel_size_is_opt_in() {
    let o = Overlay::new().panel(Flex::column().child(Label::new("body")));
    let style = &o.base.children[0].base().style.layout;
    assert_eq!(style.width, Length::Auto, "untouched by default");
    assert_eq!(style.height, Length::Auto);
}

/// End-to-end: an anchored overlay bakes the placement into the panel child's
/// bounds once layout has finished (so paint/hit-testing follow), and it is idempotent.
#[test]
fn anchored_overlay_places_panel_child_once_layout_finishes() {
    let anchor = Rectangle::new(Point::new(40.0, 100.0), Size::new(120.0, 30.0));
    let mut o = Overlay::new()
        .blocking(false)
        .anchored(anchor)
        .panel(Flex::column().child(Label::new("hi")))
        .default_open(true);
    // Simulate a layout pass: taffy placed the panel somewhere with a real size.
    o.base.children[0].base_mut().bounds =
        Rectangle::new(Point::new(300.0, 300.0), Size::new(120.0, 80.0));
    o.base.viewport = Size::new(800.0, 600.0);
    o.on_placed();
    let placed = o.panel_bounds();
    assert_eq!(
        placed.loc,
        Point::new(40.0, 134.0),
        "panel anchored below trigger"
    );
    // Idempotent: a second pass must not compound the offset.
    o.on_placed();
    assert_eq!(o.panel_bounds().loc, placed.loc, "re-placing is idempotent");
}

/// Paint `o` into a fresh scene and report every host request it recorded, split by band.
///
/// The split is the point: a backdrop must land in the **base** commands, never the deferred
/// overlay band, because the host performs the requests between flushing the two.
fn host_draws(o: &Overlay) -> (Vec<HostCmd>, Vec<HostCmd>) {
    let theme = crate::theme::Theme::default();
    let mut scene = Scene::new();
    {
        let mut cx = PaintCx::new(&mut scene, &theme).with_viewport(Size::new(800.0, 600.0));
        crate::component::paint_widget(o, &mut cx);
    }
    let host = |s: &Scene| -> Vec<HostCmd> {
        s.iter()
            .filter_map(|c| match c {
                DrawCommand::Host(h) => Some(h.clone()),
                _ => None,
            })
            .collect()
    };
    (host(&scene.base_layer()), host(&scene.overlay_layer()))
}

/// **A frosted surface blurs exactly what it occludes, and asks for it in the base band.**
///
/// The band is the whole mechanism: everything an overlay *draws* is deferred so it composites
/// above its siblings, but a backdrop is the opposite — it must be performed after what is beneath
/// it and before the surface itself. The host flushes base, performs the requests, then flushes the
/// overlay bands, so a request recorded in the wrong band blurs the wrong frame.
#[test]
fn a_frosted_overlay_records_its_blur_in_the_base_band_over_what_it_occludes() {
    let mut o = Overlay::new()
        .blur(true)
        .panel(Flex::column().child(Label::new("hi")))
        .default_open(true);
    crate::layout::LayoutEngine::new().compute(&mut o, Size::new(800.0, 600.0));

    let (base, overlay) = host_draws(&o);
    let radius = crate::theme::Theme::default().colors.overlay_frost_radius;
    assert_eq!(
        base,
        vec![HostCmd {
            draw: HostDraw::Backdrop {
                radius,
                corner: 0.0
            },
            rect: Rectangle::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0)),
            alpha: 1.0,
            echo: false,
            rounded: None,
        }],
        "blocking, so it blurs the viewport it covers — and in the base band",
    );
    assert!(
        overlay.is_empty(),
        "a backdrop is never deferred with what the surface draws"
    );
}

/// **A surface that did not ask for a frost summons no blur pass.** The blur is a GPU pass over
/// the whole frame; a dialog that never wanted one must not be paying for it.
#[test]
fn a_plain_overlay_records_no_backdrop() {
    let o = open_overlay();
    assert!(host_draws(&o).0.is_empty());
}

/// **A non-blocking frosted surface blurs its panel, not the screen.** It occludes only its panel,
/// and the frost reads the same reach the input policy does — so the two can never disagree about
/// how far this surface goes.
#[test]
fn a_non_blocking_frost_reaches_only_as_far_as_the_panel() {
    let mut o = Overlay::new()
        .blocking(false)
        .blur(true)
        .panel(Flex::column().child(Label::new("hi")))
        .default_open(true);
    crate::layout::LayoutEngine::new().compute(&mut o, Size::new(800.0, 600.0));

    let (base, _) = host_draws(&o);
    assert_eq!(base.len(), 1);
    assert_eq!(
        base[0].rect,
        o.panel_bounds(),
        "the panel's reach, not the viewport's"
    );
}

/// **The backdrop dissolves with the surface that asked for it.**
///
/// Left at full strength it holds the whole session out of focus for the length of the fade and
/// then snaps sharp in one frame — the exact pop the fade exists to remove. It takes the
/// animation's *opacity* and nothing else: a blurred region that also zoomed would be blurring
/// somewhere the surface is not.
#[test]
fn a_frosted_overlays_backdrop_fades_with_it() {
    let mut o = Overlay::new()
        .blur(true)
        .animation(Animation::ZoomFade)
        .panel(Flex::column().child(Label::new("hi")))
        .default_open(true);
    crate::layout::LayoutEngine::new().compute(&mut o, Size::new(800.0, 600.0));
    o.show();
    crate::testing::settle(|| o.tick(0.05));

    o.close();
    o.tick(0.05);
    let (base, _) = host_draws(&o);
    assert_eq!(base.len(), 1, "still asking while it leaves");
    assert!(
        base[0].alpha < 1.0,
        "and asking more faintly: {}",
        base[0].alpha
    );
    assert_eq!(
        base[0].rect,
        Rectangle::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0)),
        "the zoom moves the panel, never the region being blurred",
    );
}

/// **An undecorated overlay is its backdrop and its content** — the scrim still dims the page, but
/// the panel draws no fill, border or shadow of its own; a decorated one (the default) does.
#[test]
fn an_undecorated_overlay_draws_the_scrim_and_no_panel() {
    let rects = |decorated: bool| {
        let mut o = Overlay::new()
            .blocking(true)
            .decorated(decorated)
            .panel(Flex::column().child(Label::new("hi")))
            .default_open(true);
        crate::layout::LayoutEngine::new().compute(&mut o, Size::new(800.0, 600.0));
        let theme = crate::theme::Theme::default();
        let mut scene = crate::scene::Scene::new();
        crate::component::paint_child(&o, &mut crate::component::PaintCx::new(&mut scene, &theme));
        let all: Vec<_> = scene
            .iter()
            .filter_map(|c| match c {
                crate::scene::DrawCommand::Rect(r) => Some(*r),
                _ => None,
            })
            .collect();
        // Without a host paint viewport, the scrim still covers exactly the laid-out window.
        let scrim = all.iter().any(|r| {
            Some(r.rect) == o.hit_bounds()
                && r.fill
                    == theme
                        .colors
                        .background
                        .with_alpha(theme.colors.interaction.scrim)
        });
        let panel = all
            .iter()
            .any(|r| r.shadow.is_some() || r.fill == theme.colors.surface);
        (scrim, panel)
    };
    assert_eq!(
        rects(true),
        (true, true),
        "decorated: the scrim and the panel"
    );
    assert_eq!(
        rects(false),
        (true, false),
        "undecorated: the scrim, no panel"
    );
}

/// A light panel beside a control that keeps the keyboard: opening it leaves the keyboard alone,
/// and Tab is not held inside it.
#[test]
fn an_overlay_that_does_not_take_the_keyboard_leaves_it_where_it_is() {
    let open = heca_reactive::signal(false);
    let mut o = Overlay::new()
        .blocking(false)
        .keyboard(false)
        .open(open)
        .panel(Flex::column().child(Label::new("hi")));
    open.set(true);
    assert!(!o.base().is_focused(), "it does not take the keyboard");
    let tab = Event::Key {
        key: crate::component::GridKey::Tab,
        pressed: true,
    };
    assert_eq!(o.on_event(&tab), Handled::No, "Tab passes on");
    // The order of the builders does not matter.
    let open = heca_reactive::signal(false);
    let o = Overlay::new()
        .open(open)
        .keyboard(false)
        .panel(Flex::column());
    open.set(true);
    assert!(!o.base().is_focused());
}

/// A trigger that moves: the panel follows its rect, and an anchored layer inside a small widget
/// keeps its panel whole instead of squeezing it into that widget's box.
#[test]
fn an_anchored_overlay_follows_a_moving_anchor_and_ignores_its_holders_box() {
    let caret = heca_reactive::signal(Rectangle::new(
        Point::new(40.0, 100.0),
        Size::new(8.0, 20.0),
    ));
    use crate::runtime::{WindowFrame, WindowTree};

    let root = Flex::column().width(600.0).height(400.0).child(
        Flex::row().width(60.0).height(20.0).child(
            Overlay::new()
                .blocking(false)
                .keyboard(false)
                .anchored_to(caret)
                .default_open(true)
                .panel(Flex::column().width(200.0).height(120.0)),
        ),
    );
    let mut window = WindowTree::new(root, crate::Theme::default());
    let size = Size::new(600.0, 400.0);
    let panel = |root: &Flex| {
        crate::area(root, super::super::PANEL_AREA)
            .expect("the overlay's panel")
            .base()
            .bounds
    };
    // The theme's gap, at the overlay's font.
    let gap = |root: &Flex| {
        let font = crate::area(root, super::super::PANEL_AREA)
            .expect("the overlay's panel")
            .base()
            .font;
        f64::from(crate::layout::metrics().overlay.anchor_gap.resolve(font))
    };
    window.frame(size, 0.0);
    let first = panel(window.tree());
    assert_eq!(
        first.size,
        Size::new(200.0, 120.0),
        "whole, not the 60×20 holder"
    );
    assert_eq!(
        first.loc.y,
        100.0 + 20.0 + gap(window.tree()),
        "under the anchor"
    );
    window.frame(size, 0.0);
    assert!(
        !window.was_measured(),
        "the window is idle before the trigger moves"
    );
    caret.set(Rectangle::new(
        Point::new(90.0, 150.0),
        Size::new(8.0, 20.0),
    ));
    window.frame(size, 0.0);
    let moved = panel(window.tree());
    assert_eq!(
        moved.loc,
        Point::new(90.0, 150.0 + 20.0 + gap(window.tree())),
        "it followed"
    );
}

#[test]
fn an_open_overlay_repositions_after_a_live_point_write() {
    use crate::runtime::{WindowFrame, WindowTree};

    let point = heca_reactive::signal(Point::new(40.0, 100.0));
    let overlay = Overlay::new()
        .at_point_to(point, crate::style::Spacing::S0, false)
        .default_open(true)
        .panel(Flex::column().width(120.0).height(80.0));
    let mut window = WindowTree::new(overlay, crate::Theme::default());
    let size = Size::new(600.0, 400.0);
    window.frame(size, 0.0);

    let next = Point::new(120.0, 150.0);
    point.set(next);
    window.frame(size, 0.0);
    assert_eq!(window.tree().panel_bounds().loc, next);
}

/// **Every floating placement is the overlay's** — beside a rect (a tooltip), at a point (a menu) and
/// in a corner (notifications) — each placed once layout finishes, from its own rule.
#[test]
fn an_overlay_places_beside_at_a_point_and_in_a_corner() {
    use crate::style::{Space, Spacing};
    use crate::widgets::{BesideSide, ToastPosition};
    use crate::{PropInput, SetProp};
    let place = |o: Overlay| {
        let mut o = o
            .blocking(false)
            .panel(Flex::column().child(Label::new("hi")))
            .default_open(true);
        o.base.children[0].base_mut().bounds =
            Rectangle::new(Point::new(300.0, 300.0), Size::new(100.0, 40.0));
        o.base.viewport = Size::new(800.0, 600.0);
        o.on_placed();
        (o.panel_bounds().loc, o.base.font)
    };
    let anchor = Rectangle::new(Point::new(200.0, 200.0), Size::new(50.0, 20.0));
    let gap = Space::Step(Spacing::S1);
    let (below, font) = place(Overlay::new().beside(anchor, BesideSide::Bottom, gap));
    assert_eq!(
        below.y,
        anchor.loc.y + anchor.size.h + f64::from(gap.resolve(font)),
        "beside and below the anchor"
    );
    let (at, _) = place(Overlay::new().at_point(Point::new(500.0, 100.0), Spacing::S0, false));
    assert_eq!(at, Point::new(500.0, 100.0), "at the point");
    let (corner, _) = place(Overlay::new().corner(ToastPosition::BottomRight));
    let described = Overlay::new().set_prop("corner", &PropInput::Text("bottom_right".into()));
    assert_eq!(place(described).0, corner);
    assert!(Overlay::HOST_ONLY_BUILDERS.contains(&"in_flow"));
    // The panel's edge is inside its box, so the panel stands in the corner.
    assert_eq!(
        corner,
        Point::new(700.0, 560.0),
        "in the bottom-right corner"
    );
}

#[test]
fn the_beside_gap_uses_the_current_theme_step() {
    use crate::style::{Space, Spacing};

    let anchor = Rectangle::new(Point::new(200.0, 200.0), Size::new(50.0, 20.0));
    let gap = Space::Step(Spacing::S2);
    let mut overlay = Overlay::new()
        .beside(anchor, BesideSide::Bottom, gap)
        .default_open(true)
        .panel(Flex::column().child(Label::new("panel")));
    let mut previous = 0.0;
    for font in [12.0, 24.0] {
        let theme = crate::Theme::default().with_font_size(font);
        crate::LayoutEngine::new()
            .theme(&theme)
            .compute(&mut overlay, Size::new(800.0, 600.0));
        let offset = overlay.panel_bounds().loc.y - anchor.loc.y - anchor.size.h;
        assert_eq!(offset, f64::from(gap.resolve(overlay.base.font)));
        assert!(offset > previous);
        previous = offset;
    }
}

/// **Placing the panel where it already was asks for nothing.** Every layout puts the panel back
/// where the layout engine would have it, and the overlay moves it to its place again — the same
/// place. Asking for a frame each time kept the window drawing without pause whenever anything was
/// laid out every frame (the exposé open), for a notification layer with nothing in it.
#[test]
fn placing_the_panel_where_it_already_was_asks_for_no_frame() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let asked = Arc::new(AtomicUsize::new(0));
    let seen = asked.clone();
    crate::install_frame_request(move || {
        seen.fetch_add(1, Ordering::Relaxed);
    });
    let mut o = Overlay::new()
        .blocking(false)
        .corner(crate::widgets::ToastPosition::BottomRight)
        .panel(Flex::column().child(Label::new("hi")))
        .default_open(true);
    o.base.viewport = Size::new(800.0, 600.0);
    let layout = |o: &mut Overlay| {
        // Each pass is a new frame: the last one was served.
        crate::component::frame_served();
        // What a layout pass does to the panel: back where the engine lays it out.
        o.base.children[0].base_mut().bounds =
            Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 40.0));
        o.on_placed();
    };
    layout(&mut o);
    let after_first = asked.load(Ordering::Relaxed);
    layout(&mut o);
    layout(&mut o);
    assert_eq!(
        asked.load(Ordering::Relaxed),
        after_first,
        "the panel went back to the same place: no frame asked"
    );
    assert_eq!(
        o.panel_bounds().loc,
        Point::new(700.0, 560.0),
        "and it is in its corner"
    );
}

/// **The panel's edge is the panel's border** — inside the panel's box (`box-sizing:
/// border-box`), so what the panel holds is laid out inside it, and the layer that holds the panel
/// wears nothing. An undecorated overlay's panel wears no edge.
#[test]
fn the_panels_edge_is_the_panels_border_and_the_layer_wears_none() {
    use crate::builders::PlaceExt;
    let theme = crate::theme::Theme::default();
    let open = |decorated: bool| {
        let mut root = Flex::column().width(400.0).height(300.0).child(
            Overlay::new()
                .decorated(decorated)
                .panel(
                    Flex::column().width(100.0).height(50.0).child(
                        Flex::column()
                            .width(Length::FULL)
                            .height(Length::FULL)
                            .area("inside"),
                    ),
                )
                .default_open(true)
                .area("layer"),
        );
        crate::LayoutEngine::new().compute(&mut root, Size::new(400.0, 300.0));
        let layer = crate::area(&root, "layer").expect("the layer");
        let panel = crate::area(&root, PANEL_AREA).expect("the panel");
        let inside = crate::area(&root, "inside")
            .expect("laid out")
            .base()
            .bounds;
        (
            layer.base().border_width(&theme.colors),
            f64::from(panel.base().border_width(&theme.colors)),
            panel.base().bounds,
            inside,
        )
    };
    let (layer, edge, panel, inside) = open(true);
    assert_eq!(layer, 0.0, "the layer wears nothing");
    assert!(edge > 0.0, "the panel wears the edge");
    assert_eq!(
        (inside.loc.x, inside.size.w),
        (panel.loc.x + edge, panel.size.w - 2.0 * edge),
        "what the panel holds is inside its edge"
    );
    let (_, edge, panel, inside) = open(false);
    assert_eq!(edge, 0.0, "an undecorated panel wears no edge");
    assert_eq!(inside, panel);
}

/// **The panel's edge follows a live `decorated`** — declared once where the panel is composed,
/// worn while the value holds: turned off after the overlay is built, the next layout lays what the
/// panel holds out to its box, with nobody reaching into the panel.
#[test]
fn the_panels_edge_follows_a_live_decorated() {
    use crate::builders::PlaceExt;
    use heca_reactive::SignalUpdate as _;
    let theme = crate::theme::Theme::default();
    let decorated = heca_reactive::signal(true);
    let mut root = Flex::column().width(400.0).height(300.0).child(
        Overlay::new()
            .decorated(decorated)
            .panel(
                Flex::column().width(100.0).height(50.0).child(
                    Flex::column()
                        .width(Length::FULL)
                        .height(Length::FULL)
                        .area("inside"),
                ),
            )
            .default_open(true),
    );
    let lay_out = |root: &mut Flex| {
        crate::LayoutEngine::new().compute(root, Size::new(400.0, 300.0));
        let panel = crate::area(root, PANEL_AREA).expect("the panel");
        let inside = crate::area(root, "inside").expect("laid out").base().bounds;
        (
            panel.base().border_width(&theme.colors),
            panel.base().bounds,
            inside,
        )
    };
    let (edge, panel, inside) = lay_out(&mut root);
    assert!(
        edge > 0.0 && inside != panel,
        "decorated: the panel wears its edge"
    );
    decorated.set(false);
    let (edge, panel, inside) = lay_out(&mut root);
    assert_eq!(edge, 0.0, "undecorated now: no edge");
    assert_eq!(inside, panel, "what the panel holds fills it");
}

#[test]
fn returning_to_flow_releases_a_live_rect() {
    let left = heca_reactive::signal(Length::Px(30.0));
    let mut layer = Overlay::new()
        .at_rect(left, Length::Auto, Length::Auto, Length::Auto)
        .in_flow()
        .panel(Label::new("Menu"))
        .default_open(true);
    let mut engine = crate::LayoutEngine::new();
    let viewport = Size::new(420.0, 400.0);
    engine.compute(&mut layer, viewport);
    assert!(layer.base().style.layout.placement.is_none());
    left.set(Length::Px(60.0));
    engine.compute(&mut layer, viewport);
    assert!(layer.base().style.layout.placement.is_none());
}

#[test]
fn a_corner_selector_is_not_read_again_when_only_animation_paints() {
    use crate::runtime::{WindowFrame, WindowTree};
    use crate::widgets::ToastPosition;
    use std::{cell::Cell, rc::Rc};

    let count = Rc::new(Cell::new(0));
    let calls = count.clone();
    let open = heca_reactive::signal(false);
    let overlay = Overlay::new()
        .corner(move || {
            calls.set(calls.get() + 1);
            ToastPosition::BottomRight
        })
        .animation(Animation::Zoom.from(0.8))
        .open(open)
        .panel(Label::new("body"));
    let mut window = WindowTree::new(overlay, crate::Theme::default());
    let size = Size::new(800.0, 600.0);
    window.frame(size, 0.0);
    let measured = count.get();
    assert!(measured > 0);

    open.set(true);
    window.frame(size, 0.05);
    assert!(!window.was_measured());
    assert_ne!(window.tree().presence().unwrap().frame().scale, 1.0);
    assert_eq!(count.get(), measured);
}

#[test]
fn zoom_uses_the_current_panel_center_after_its_tree_shifts() {
    use crate::runtime::{WindowFrame, WindowTree};

    let open = heca_reactive::signal(false);
    let overlay = Overlay::new()
        .anchored(Rectangle::new(
            Point::new(260.0, 220.0),
            Size::new(40.0, 20.0),
        ))
        .in_flow()
        .animation(Animation::Zoom.from(0.8))
        .open(open)
        .panel(Flex::column().width(100.0).height(80.0));
    let mut window = WindowTree::new(overlay, crate::Theme::default());
    let size = Size::new(800.0, 600.0);
    window.frame(size, 0.0);
    let before = window.tree().panel_bounds();
    window.interact(|overlay| {
        let panel = overlay
            .base_mut()
            .child_in_area(Overlay::PANEL)
            .expect("panel");
        crate::component::shift_subtree(panel.as_mut(), 0.0, -120.0);
    });
    assert_eq!(window.tree().panel_bounds().loc.y, before.loc.y - 120.0);

    open.set(true);
    let scene = window.frame(size, 0.05);
    assert!(!window.was_measured());
    let panel = window.tree().panel_bounds();
    let drawn = scene
        .iter()
        .find_map(|draw| match draw {
            DrawCommand::Rect(rect) if rect.shadow.is_some() => Some(rect.rect),
            _ => None,
        })
        .expect("the panel frame");
    let center = |rect: Rectangle| {
        Point::new(
            rect.loc.x + rect.size.w / 2.0,
            rect.loc.y + rect.size.h / 2.0,
        )
    };
    assert!((center(drawn).y - center(panel).y).abs() < 0.001);
}
