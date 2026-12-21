//! **What a widget shows of its state is drawn by the framework, once** — its press flash, its dim
//! while disabled and its focus ring, on its box with its declared corner.

use crate::builders::{EventExt, LayoutExt, Parent};
use crate::component::{Base, Component, FrameWalk as _, PaintCx, paint_widget};
use crate::scene::{DrawCommand, RectCmd, Scene};
use crate::theme::Theme;
use crate::widgets::{
    BadgeButton, Choice, Glyph, Icon, IconButton, Input, Row, RowVariant, Select, Tabs, Toast,
    Toggle,
};
use crate::{Button, LayoutEngine, Size, Tone};
use heca_reactive::SignalUpdate;

/// The box every widget here is laid out in.
const BOX: Size = Size::new(100.0, 30.0);

/// Long enough for any press flash to have faded, in seconds.
const FADED: f32 = 10.0;

/// A control and nothing else: what it shows of its state is the framework's.
struct Probe {
    base: Base,
}

impl Probe {
    /// A control that listens to a click — which is what makes a control a keyboard stop.
    fn new(base: Base) -> Self {
        Self {
            base: base.control(true),
        }
        .on_click(|_| {})
    }
}

impl Component for Probe {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

/// What the framework drew over one widget, sorted by kind.
#[derive(Default)]
struct Drawn {
    flashes: Vec<RectCmd>,
    dims: Vec<RectCmd>,
    rings: Vec<RectCmd>,
}

fn same_hue(a: crate::Color, b: crate::Color) -> bool {
    (a.r, a.g, a.b) == (b.r, b.g, b.b)
}

/// Paint `widget`, laid out in [`BOX`], and sort what was drawn on its box: a flash is the
/// foreground over the box, a dim the background over it, a ring a line round it.
fn drawn(widget: &mut dyn Component, theme: &Theme) -> Drawn {
    LayoutEngine::new().compute(widget, BOX);
    let mut scene = Scene::new();
    paint_widget(widget, &mut PaintCx::new(&mut scene, theme));
    let bounds = widget.base().bounds;
    let mut out = Drawn::default();
    for command in scene.iter() {
        let DrawCommand::Rect(r) = command else {
            continue;
        };
        let on_box = r.rect == bounds && r.border.is_none();
        let around_box = r.border.is_some()
            && r.rect.size.w > bounds.size.w
            && r.rect.size.h > bounds.size.h
            && r.fill.a == 0;
        if on_box && same_hue(r.fill, theme.colors.foreground) && r.fill.a > 0 {
            out.flashes.push(*r);
        } else if on_box && same_hue(r.fill, theme.colors.background) && r.fill.a > 0 {
            out.dims.push(*r);
        } else if around_box {
            out.rings.push(*r);
        }
    }
    out
}

/// The keyboard moves onto it, through the one door — which is what makes the ring draw.
fn focus_by_keyboard(widget: &dyn Component) {
    widget.base().focus(true);
}

#[test]
fn a_used_control_flashes_once_at_the_theme_strength() {
    crate::clock::hold();
    let theme = Theme::default();
    let mut probe = Probe::new(Base::new());
    probe.base.trigger_press();
    let d = drawn(&mut probe, &theme);
    assert_eq!(d.flashes.len(), 1, "one flash");
    let strength = theme.colors.widgets.control.flash;
    assert_eq!(
        d.flashes[0].fill.a,
        (strength * 255.0).round() as u8,
        "at the controls' strength"
    );
}

#[test]
fn a_theme_reload_reweighs_a_press_already_lit() {
    crate::clock::hold();
    let mut probe = Probe::new(Base::new());
    probe.base.trigger_press();
    let first = Theme::default();
    let mut reloaded = Theme::default();
    reloaded.colors.widgets.control.flash = first.colors.widgets.control.flash / 2.0;
    let before = drawn(&mut probe, &first).flashes[0].fill.a;
    let after = drawn(&mut probe, &reloaded).flashes[0].fill.a;
    assert_ne!(before, after, "the new theme's strength is read at paint");
}

#[test]
fn the_flash_clock_fades_the_press() {
    let theme = Theme::default();
    let mut probe = Probe::new(Base::new());
    crate::clock::hold();
    probe.base.trigger_press();
    assert_eq!(drawn(&mut probe, &theme).flashes.len(), 1);
    assert!(probe.next_redraw().is_some());
    crate::collect_damage(&probe);
    probe.base.clear_needs_paint();
    crate::clock::advance(std::time::Duration::from_secs_f32(FADED));
    assert_eq!(probe.next_redraw(), Some(0.0));
    probe.tick(FADED);
    assert!(drawn(&mut probe, &theme).flashes.is_empty(), "faded");
    assert!(crate::collect_damage(&probe).is_some());
    assert_eq!(probe.next_redraw(), None);
}

#[test]
fn a_disabled_widget_that_dims_is_dimmed_once_and_does_not_flash() {
    let theme = Theme::default();
    let mut probe = Probe::new(Base::new().dims_when_disabled(true));
    probe.base.trigger_press();
    probe.base.disabled.set(true);
    let d = drawn(&mut probe, &theme);
    assert_eq!(d.dims.len(), 1, "one dim");
    assert!(d.flashes.is_empty(), "a disabled control does not flash");
}

#[test]
fn a_disabled_widget_that_does_not_declare_a_dim_is_not_dimmed() {
    let theme = Theme::default();
    let mut probe = Probe::new(Base::new());
    probe.base.disabled.set(true);
    assert!(drawn(&mut probe, &theme).dims.is_empty());
}

#[test]
fn a_keyboard_focused_widget_is_ringed_once() {
    let theme = Theme::default();
    let mut probe = Probe::new(Base::new());
    focus_by_keyboard(&probe);
    let d = drawn(&mut probe, &theme);
    assert_eq!(d.rings.len(), 1, "one ring");
    assert_eq!(
        d.rings[0].border.map(|b| b.color),
        Some(theme.colors.effective_focus_ring()),
        "in the theme's ring colour"
    );
}

#[test]
fn a_widget_without_a_focus_ring_is_not_ringed() {
    let theme = Theme::default();
    let mut probe = Probe::new(Base::new().focus_ring(false));
    focus_by_keyboard(&probe);
    assert!(drawn(&mut probe, &theme).rings.is_empty());
}

#[test]
fn the_ring_takes_its_declared_tone() {
    let theme = Theme::default();
    let mut probe = Probe::new(Base::new().focus_ring_tone(Some(Tone::Danger)));
    focus_by_keyboard(&probe);
    let d = drawn(&mut probe, &theme);
    assert_eq!(
        d.rings[0].border.map(|b| b.color),
        Some(theme.colors.focus_ring_tone(theme.colors.danger)),
    );
}

#[test]
fn a_pill_corner_rings_a_pill() {
    let theme = Theme::default();
    let mut probe = Probe::new(Base::new().radius(heca_theme::Radius::Full))
        .width(BOX.w)
        .height(BOX.h);
    focus_by_keyboard(&probe);
    let d = drawn(&mut probe, &theme);
    let bounds = probe.base.bounds;
    assert_eq!(
        probe.base.corner(&theme),
        (bounds.size.h / 2.0) as f32,
        "a pill"
    );
    // The ring stands off the box (CSS `outline-offset`), so its corner is the box's plus that.
    let offset = ((d.rings[0].rect.size.h - bounds.size.h) / 2.0) as f32;
    assert_eq!(
        d.rings[0].radius,
        probe.base.corner(&theme) + offset,
        "the ring follows the pill"
    );
}

/// Every widget that used to draw these itself, built so it can be pressed and focused.
fn controls() -> Vec<(&'static str, Box<dyn Component>)> {
    let used = |_: &mut crate::event::EventCx<'_>| {};
    vec![
        ("button", Box::new(Button::from("Go").on_click(used))),
        (
            "icon_button",
            Box::new(IconButton::new(Icon::new(Glyph::Search)).on_click(used)),
        ),
        ("choice", Box::new(Choice::new("a").on_click(used))),
        (
            "list row",
            Box::new(
                Row::new()
                    .variant(RowVariant::List)
                    .child(crate::widgets::Label::new("a"))
                    .on_click(used),
            ),
        ),
        ("row", Box::new(Row::new().on_click(used))),
        ("toast", Box::new(Toast::new("t").on_click(used))),
        ("select", Box::new(Select::new())),
        ("tabs", Box::new(Tabs::new())),
        ("input", Box::new(Input::new())),
        ("toggle", Box::new(Toggle::new())),
        (
            "badge_button",
            Box::new(BadgeButton::new("2").on_click(used)),
        ),
    ]
}

#[test]
fn every_control_is_ringed_once_when_the_keyboard_has_it() {
    let theme = Theme::default();
    for (name, mut widget) in controls() {
        focus_by_keyboard(widget.as_ref());
        assert_eq!(drawn(widget.as_mut(), &theme).rings.len(), 1, "{name}");
    }
}

#[test]
fn every_control_that_flashes_flashes_once_when_used() {
    let theme = Theme::default();
    // A badge button shows its press in its own colours instead of a flash laid over it.
    let own_press = ["badge_button"];
    for (name, mut widget) in controls() {
        if !widget.base().is_control() {
            continue;
        }
        widget.base_mut().trigger_press();
        let want = usize::from(!own_press.contains(&name));
        assert_eq!(drawn(widget.as_mut(), &theme).flashes.len(), want, "{name}");
    }
}

#[test]
fn the_controls_that_dim_are_dimmed_once_and_the_others_not_at_all() {
    let theme = Theme::default();
    let dimming = [
        "icon_button",
        "choice",
        "list row",
        "row",
        "select",
        "tabs",
        "toggle",
    ];
    for (name, mut widget) in controls() {
        widget.base().disabled.set(true);
        let want = usize::from(dimming.contains(&name));
        assert_eq!(drawn(widget.as_mut(), &theme).dims.len(), want, "{name}");
    }
}

#[test]
fn picking_books_a_visible_press_but_not_one_hidden_by_its_parent() {
    use crate::builders::{Parent as _, PresenceExt as _};
    use crate::runtime::{WindowFrame, WindowTree};
    use heca_reactive::SignalGet as _;
    crate::clock::hold();
    let shown = heca_reactive::signal(true);
    let hide = heca_reactive::signal(false);
    let root = crate::Flex::row()
        .visible(shown)
        .child(Button::from("Dismiss").on_click(move |_| shown.set(!hide.get_untracked())));
    let mut window = WindowTree::new(root, Theme::default());
    window.frame(BOX, 0.);
    let (letter, _) = crate::hint::collect_hints(window.tree())
        .into_iter()
        .next()
        .unwrap();
    crate::hint::fire_hint(window.tree_mut(), &letter);
    window.frame(BOX, 0.);
    assert!(window.next_redraw().is_some());
    hide.set(true);
    crate::hint::fire_hint(window.tree_mut(), &letter);
    window.frame(BOX, 0.);
    assert!(!shown.get_untracked());
    assert_eq!(window.next_redraw(), None);
}

#[test]
fn the_paint_theme_can_cut_a_press_after_layout() {
    crate::clock::hold();
    let mut probe = Probe::new(Base::new());
    probe.base.trigger_press();
    let mut theme = Theme::default();
    theme.colors.motion.normal = std::time::Duration::ZERO;
    assert!(drawn(&mut probe, &theme).flashes.is_empty());
    assert_eq!(probe.next_redraw(), None);
}

#[test]
fn a_clipped_echo_preserves_the_visible_press_deadline() {
    use heca_core::layout::{Point, Rectangle};
    crate::clock::hold();
    let mut probe = Probe::new(Base::new());
    LayoutEngine::new().compute(&mut probe, BOX);
    probe.base.trigger_press();
    let mut scene = Scene::new();
    let theme = Theme::default();
    let mut cx = PaintCx::new(&mut scene, &theme);
    crate::paint_child(&probe, &mut cx);
    let deadline = probe.next_redraw().unwrap();
    cx.with_clip(Rectangle::new(Point::new(0., BOX.h * 2.), BOX), |cx| {
        paint_widget(&probe, cx);
    });
    assert_eq!(probe.next_redraw(), Some(deadline));
}
