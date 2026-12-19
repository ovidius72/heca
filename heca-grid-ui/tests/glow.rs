//! **Each widget keeps its own glow, and the default theme draws it as it always was** — a widget's
//! halo is a spacing step (fixed px on the grid) times the widget's own share (`widgets.<w>.glow`),
//! and the share is chosen so the halo at the default theme and font is the pixel radius it had
//! before glows became steps.

use heca_grid_ui::style::Space;
// Read the way a widget reads it: each scale at the font it is a share of.
use heca_grid_ui::style::SpaceExt as _;
use heca_grid_ui::widgets::{
    Alert, Badge, BadgeButton, Button, Checkbox, DockFrame, Gauge, Icon, IconButton, MarkerGroup,
    Pane, ProgressBar, RailCell, Row, ScrollBar, ScrollRegion, Select, Spinner, StatusDot, Tabs,
    Tag, Toast, Toggle,
};
use heca_grid_ui::{
    Component, DotStatus, DrawCommand, Glyph, LayoutEngine, PaintCx, Scene, Size, Theme,
};
use heca_theme::WidgetMetrics;

/// The font a widget is drawn at, once laid out under the default theme.
fn font_of(mut widget: impl Component) -> f32 {
    LayoutEngine::new().compute(&mut widget, Size::new(800.0, 600.0));
    widget.base().font
}

/// One glow of one widget: its step and its share, read from the metrics.
type Measure = fn(&WidgetMetrics) -> (Space, f32);

/// **Every glow at the default theme and font is today's**, widget by widget: the radius each one
/// had in pixels before the steps, within a rounding of the share.
#[test]
fn every_widgets_glow_is_todays_at_the_default_theme() {
    let theme = Theme::default();
    let icon = || Icon::new(Glyph::Gear);
    // (widget, its font, its glow, the pixels it had)
    let table: Vec<(&str, f32, Measure, f32)> = vec![
        (
            "alert",
            font_of(Alert::new("a")),
            |w| (w.alert.glow_radius, w.alert.glow),
            10.0,
        ),
        (
            "badge",
            font_of(Badge::new("3")),
            |w| (w.badge.glow_radius, w.badge.glow),
            10.0,
        ),
        (
            "badge_button",
            font_of(BadgeButton::new("3")),
            |w| (w.badge_button.glow_radius, w.badge_button.glow),
            10.0,
        ),
        (
            "button",
            font_of(Button::from("b")),
            |w| (w.button.glow_radius, w.button.glow),
            16.0,
        ),
        (
            "button rest",
            font_of(Button::from("b")),
            |w| (w.button.rest_glow_radius, w.button.rest_glow),
            12.0,
        ),
        (
            "checkbox",
            font_of(Checkbox::new()),
            |w| (w.checkbox.glow_radius, w.checkbox.glow),
            14.0,
        ),
        (
            "icon_button",
            font_of(IconButton::new(icon())),
            |w| (w.icon_button.glow_radius, w.icon_button.glow),
            10.0,
        ),
        (
            "marker_group",
            font_of(MarkerGroup::new()),
            |w| (w.marker_group.bar_glow_radius, w.marker_group.bar_glow),
            8.0,
        ),
        (
            "pane",
            font_of(Pane::new()),
            |w| (w.pane.glow_radius, w.pane.glow),
            12.0,
        ),
        (
            "progress",
            font_of(ProgressBar::new()),
            |w| (w.progress.glow_radius, w.progress.glow),
            12.0,
        ),
        (
            "rail_cell halo",
            font_of(RailCell::new(icon())),
            |w| (w.rail_cell.icon_halo_radius, w.rail_cell.icon_halo),
            6.0,
        ),
        (
            "rail_cell active",
            font_of(RailCell::new(icon())),
            |w| (w.rail_cell.active_glow_radius, w.rail_cell.active_glow),
            9.0,
        ),
        (
            "scroll_region",
            font_of(ScrollRegion::new()),
            |w| {
                (
                    w.scroll_region.surface_glow_radius,
                    w.scroll_region.surface_glow,
                )
            },
            12.0,
        ),
        (
            "select",
            font_of(Select::from(["a"])),
            |w| (w.select.glow_radius, w.select.glow),
            16.0,
        ),
        // A dot's halo is drawn at the window's base font: a strip of dots has no widget each.
        (
            "status_dot",
            theme.font_size(),
            |w| (w.status_dot.glow_radius, w.status_dot.glow),
            8.0,
        ),
        (
            "tabs",
            font_of(Tabs::from(["a"])),
            |w| (w.tabs.glow_radius, w.tabs.glow),
            12.0,
        ),
        (
            "tag",
            font_of(Tag::new("t")),
            |w| (w.tag.glow_radius, w.tag.glow),
            8.0,
        ),
        (
            "toast",
            font_of(Toast::new("t")),
            |w| (w.toast.glow_radius, w.toast.glow),
            14.0,
        ),
        (
            "toggle",
            font_of(Toggle::new()),
            |w| (w.toggle.glow_radius, w.toggle.glow),
            16.0,
        ),
        (
            "dock_frame cursor",
            font_of(DockFrame::new("d")),
            |w| (w.dock_frame.nav_glow_radius, w.dock_frame.nav_glow),
            8.0,
        ),
        (
            "row selection",
            font_of(Row::new()),
            |w| (w.row.selection_glow_radius, w.row.selection_glow),
            8.0,
        ),
        (
            "row bar",
            font_of(Row::new()),
            |w| (w.row.bar_glow_radius, w.row.bar_glow),
            8.0,
        ),
        (
            "gauge",
            font_of(Gauge::new()),
            |w| (w.gauge.glow_radius, w.gauge.glow),
            8.0,
        ),
        (
            "scroll_bar",
            font_of(ScrollBar::new()),
            |w| (w.scroll_bar.glow_radius, w.scroll_bar.glow),
            10.0,
        ),
        (
            "spinner",
            font_of(Spinner::new()),
            |w| (w.spinner.glow_radius, w.spinner.glow),
            6.0,
        ),
        // A keycap's halo is drawn at the window's base font, whatever its letter's size.
        (
            "keycap",
            theme.font_size(),
            |w| (w.key_hint.keycap_glow_radius, w.key_hint.keycap_glow_share),
            6.0,
        ),
    ];
    let wrong: Vec<String> = table
        .into_iter()
        .filter_map(|(name, font, measure, today)| {
            let (step, share) = measure(&theme.colors.widgets);
            let now = step.resolve(font) * share;
            ((now - today).abs() > 1e-4).then(|| format!("{name}: {today} px → {now} px at {font}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The halo radii a widget paints under `theme`.
fn halos(widget: &dyn Component, theme: &Theme) -> Vec<f32> {
    let mut scene = Scene::new();
    heca_grid_ui::paint_child(widget, &mut PaintCx::new(&mut scene, theme));
    scene
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Rect(rect) => rect.glow.map(|glow| glow.radius),
            _ => None,
        })
        .collect()
}

/// **A widget's own share changes that widget's glow and no other**: a theme that doubles the
/// badge's share paints the badge's halo twice as wide and leaves the status dot's as it was.
#[test]
fn a_widgets_own_glow_share_changes_only_that_widget() {
    let mut badge = Badge::new("3");
    let mut dot = StatusDot::new(DotStatus::Online);
    let theme = Theme::default();
    LayoutEngine::new().compute(&mut badge, Size::new(200.0, 100.0));
    LayoutEngine::new().compute(&mut dot, Size::new(200.0, 100.0));
    let (badge_before, dot_before) = (halos(&badge, &theme), halos(&dot, &theme));
    assert!(
        !badge_before.is_empty() && !dot_before.is_empty(),
        "both glow"
    );

    let mut wider = Theme::default();
    wider.colors.widgets.badge.glow = 2.0 * theme.colors.widgets.badge.glow;
    // A reloaded theme is laid out before it is drawn, as in the app.
    LayoutEngine::new()
        .theme(&wider)
        .compute(&mut badge, Size::new(200.0, 100.0));
    LayoutEngine::new()
        .theme(&wider)
        .compute(&mut dot, Size::new(200.0, 100.0));
    let badge_after = halos(&badge, &wider);
    for (before, after) in badge_before.iter().zip(&badge_after) {
        assert!((after - 2.0 * before).abs() < 1e-3, "{before} → {after}");
    }
    assert_eq!(
        halos(&dot, &wider),
        dot_before,
        "another widget's glow is untouched"
    );
}

#[test]
fn nested_controls_keep_their_ink_mix_and_glyph_glow_without_tinting_siblings() {
    use heca_grid_ui::{Flex, GlowLevel, Label, Parent, ToneExt, component::ContentStyle};

    let active = heca_reactive::signal(false);
    let mut row = Flex::row()
        .content_style(|_, cx| ContentStyle::new().color(cx.theme().colors.success))
        .child(Badge::danger("alarm"))
        .child(RailCell::new(Icon::new(Glyph::Gear)).current(active))
        .child(Label::new("next"));
    let glyph = Glyph::Gear.primary_char().unwrap().to_string();
    for (mix, icon_share, level) in [(0.25, 0.4, GlowLevel::Thin), (0.8, 1.3, GlowLevel::Large)] {
        let mut theme = Theme::default();
        theme.colors.widgets.badge.text_mix = mix;
        theme.colors.widgets.icon.glow = icon_share;
        theme.colors.glow_size = level;
        LayoutEngine::new()
            .theme(&theme)
            .compute(&mut row, Size::new(600.0, 100.0));
        let mut scene = Scene::new();
        heca_grid_ui::paint_child(&row, &mut PaintCx::new(&mut scene, &theme));
        let text = |s: &str| {
            scene
                .iter()
                .find_map(|cmd| match cmd {
                    DrawCommand::Text(t) if t.text == s => Some(t),
                    _ => None,
                })
                .expect("text was painted")
        };
        let expected = theme.colors.danger.lerp(theme.colors.foreground, mix);
        assert_eq!(text("alarm").color, expected);
        assert_eq!(text("next").color, theme.colors.success);
        assert!(text("next").glow.is_none());
        let icon = text(&glyph);
        assert_eq!(icon.color, theme.colors.success);
        let halo = icon.glow.expect("the resting cell lights its glyph");
        assert!((halo.radius - icon.size * icon_share * level.radius_scale()).abs() < 1e-4);
    }
}

/// **Every line a widget used to draw at a hand-written width is that width at the default theme**
/// — a line step times the widget's own share, exact, because a line a third thicker shows.
#[test]
fn every_line_is_todays_at_the_default_theme() {
    let theme = Theme::default();
    let w = &theme.colors.widgets;
    let select = font_of(Select::from(["a"]));
    let table = [
        (
            "button underline",
            w.button.underline_width.resolve(15.0) * w.button.underline_share,
            1.5,
        ),
        (
            "select chevron width",
            w.select.chevron_mark.resolve(select) * w.select.chevron_mark_share,
            9.0,
        ),
        (
            "select chevron stroke",
            w.select.chevron_stroke.resolve(select) * w.select.chevron_stroke_share,
            1.5,
        ),
        (
            "select chevron step",
            w.select.chevron_step.resolve(select),
            2.0,
        ),
        (
            "dock_frame cursor floor",
            w.dock_frame.nav_border_floor.resolve(15.0) * w.dock_frame.nav_border_share,
            2.5,
        ),
        (
            "row selection floor",
            w.row.selection_border_floor.resolve(15.0),
            2.0,
        ),
        (
            "landing_slot edge floor",
            w.landing_slot.edge_floor.resolve(15.0) * w.landing_slot.edge_share,
            1.5,
        ),
    ];
    let wrong: Vec<String> = table
        .iter()
        .filter(|(_, now, today)| (now - today).abs() > 1e-4)
        .map(|(name, now, today)| format!("{name}: {today} px → {now} px"))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
