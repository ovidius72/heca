//! **The measures each widget is drawn with** — paddings, glows, bar widths, durations — one
//! group per widget, in the theme like every other value, so a widget writes no number of its
//! own and a theme can retune any of them (`[widgets.badge] glow_radius = 12.0`).
//!
//! A widget reads its group through the theme it is laid out with; the name of a value is
//! `widgets.<group>.<field>` wherever the theme is read by name ([`Theme::number_named`]).
//!
//! [`Theme::number_named`]: super::Theme::number_named

use super::{
    BorderToken, BorderWidth, BySize, Calc, Container, Motion, Radius, RadiusToken, Size,
    SizeToken, Space, Spacing, Speed, Term, TextSize, TextToken,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// **A measure read by name** — as a number (`Length::theme`, `Theme::number_named`) or as pixels
/// at a font (`Token::theme`). A plain number answers both; a step answers only at a font, because
/// it has no size until the font it is used at is known.
pub trait Measure {
    /// The number, when it is one.
    fn number(&self) -> Option<f32>;
    /// The pixels it is at `font_px` in `theme`.
    fn px(&self, font_px: f32, theme: &super::Theme) -> Option<f32>;
    /// **The pixels it is at each size variant** — the same for all of them unless the measure is
    /// written per size ([`BySize`]), so a widget reads the one for its own size at layout.
    fn px_by_size(&self, font_px: f32, theme: &super::Theme) -> Option<BySize<f32>> {
        self.px(font_px, theme).map(BySize::all)
    }
}

impl Measure for f32 {
    fn number(&self) -> Option<f32> {
        Some(*self)
    }
    fn px(&self, _: f32, _: &super::Theme) -> Option<f32> {
        Some(*self)
    }
}

impl Measure for f64 {
    /// A share a position is computed with, kept exact so a page step returns to zero — narrowed.
    fn number(&self) -> Option<f32> {
        Some(*self as f32)
    }
    fn px(&self, _: f32, _: &super::Theme) -> Option<f32> {
        Some(*self as f32)
    }
}

impl<S: super::Scale> Measure for super::Token<S> {
    fn number(&self) -> Option<f32> {
        match self {
            super::Token::Px(v) => Some(*v),
            _ => None,
        }
    }
    fn px(&self, font_px: f32, theme: &super::Theme) -> Option<f32> {
        match self {
            // A theme's own measure is a step or pixels — never another name.
            super::Token::Theme(_) => None,
            token => Some(token.resolve_in(font_px, theme)),
        }
    }
}

/// **A widget field read by name as a measure, when it is one.** Every length and number is; a
/// timing ([`Motion`]) is not, and answers no measure name — a time is read through its field
/// ([`Timing::theme`](super::Timing::theme)).
pub trait AsMeasure {
    /// Whether a field of this type is a measure — so its name is one a measure can hold.
    const IS_MEASURE: bool;
    /// The field as a measure, or `None` for a field that is not one.
    fn as_measure(&self) -> Option<&dyn Measure>;
}

impl<T: Measure> AsMeasure for T {
    const IS_MEASURE: bool = true;
    fn as_measure(&self) -> Option<&dyn Measure> {
        Some(self)
    }
}

/// A count is how many, never how big: its name is not one a measure can hold.
impl AsMeasure for usize {
    const IS_MEASURE: bool = false;
    fn as_measure(&self) -> Option<&dyn Measure> {
        None
    }
}

impl AsMeasure for Motion {
    const IS_MEASURE: bool = false;
    fn as_measure(&self) -> Option<&dyn Measure> {
        None
    }
}

/// Declare the widget groups once: each becomes a struct with its defaults, a field of
/// [`WidgetMetrics`], and an answer to its name — so a value added here needs nothing else.
macro_rules! widget_metrics {
    ($( $(#[$gdoc:meta])* $group:ident: $Group:ident {
        $( $(#[$fdoc:meta])* $field:ident: $ty:ty = $value:expr, )*
    } )*) => {
        $(
            $(#[$gdoc])*
            #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
            #[serde(default)]
            pub struct $Group {
                $( $(#[$fdoc])* #[serde(deserialize_with = "super::tokens::theme_value")] pub $field: $ty, )*
            }

            impl Default for $Group {
                fn default() -> Self {
                    Self { $( $field: $value, )* }
                }
            }
        )*

        /// **Every widget's own measures**, one group per widget — see the module docs.
        #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct WidgetMetrics {
            $( $(#[$gdoc])* pub $group: $Group, )*
        }

        impl WidgetMetrics {
            /// The number named `group.field` (`"badge.glow"`), or `None` — also for a step, which
            /// is a name on one of the theme's scales (read its pixels with
            /// [`Theme::px_named`](crate::theme::Theme::px_named)).
            pub fn number_named(&self, name: &str) -> Option<f32> {
                self.measure_named(name)?.number()
            }

            /// **The full name of a measure, kept for good** — `"widgets.panel.padding"` read
            /// back as the name [`Space::theme`] holds. `None` for a name that is not one of the
            /// theme's widget measures: the set is closed, so nothing read from outside is kept.
            pub fn measure_name(name: &str) -> Option<&'static str> {
                match name {
                    // A timing is a field too, but no measure: its name is never one a measure
                    // holds.
                    $( $( concat!("widgets.", stringify!($group), ".", stringify!($field))
                        if <$ty as AsMeasure>::IS_MEASURE =>
                    {
                        Some(concat!("widgets.", stringify!($group), ".", stringify!($field)))
                    } )* )*
                    _ => None,
                }
            }

            /// The measure named `group.field` (`"panel.padding"`), or `None`.
            pub fn measure_named(&self, name: &str) -> Option<&dyn Measure> {
                let (group, field) = name.split_once('.')?;
                match group {
                    $( stringify!($group) => match field {
                        $( stringify!($field) => self.$group.$field.as_measure(), )*
                        _ => None,
                    }, )*
                    _ => None,
                }
            }
        }
    };
}

widget_metrics! {
    /// The measures of the `Alert` widget.
    alert: AlertMetrics {
        /// Inner padding.
        padding: Space = Space::Step(Spacing::S3_5),
        /// Width of the colored left accent bar.
        bar_width: BorderToken = BorderToken::Step(BorderWidth::Thick),
        /// The body's text step, under the title (which uses the alert's font).
        body_size: TextToken = TextToken::Step(TextSize::Sm),
        /// Gap between title and body.
        gap: Space = Space::Step(Spacing::S1_5),
        /// Default alert width.
        default_width: SizeToken = SizeToken::Step(Size::S96),
        /// Rest-glow spread radius — the alert's share of the theme rest halo.
        glow_radius: Space = Space::Step(Spacing::S3),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 10 px, where `md` is 12 px.
        glow: f32 = 10.0 / 12.0,
        /// The body text, as a mix from the foreground toward `muted`.
        text_mix: f32 = 0.2,
    }
    /// The measures of the `Badge` widget.
    badge: BadgeMetrics {
        /// Horizontal padding inside the pill, in `em` of the text it holds — the text takes the
        /// font of what holds the pill, so the pill grows with it.
        padding_x: Space = Space::Em(0.5),
        /// Vertical padding inside the pill, in `em` of its text.
        padding_y: Space = Space::Em(0.125),
        /// Glow spread radius.
        glow_radius: Space = Space::Step(Spacing::S3),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 10 px, where `md` is 12 px.
        glow: f32 = 10.0 / 12.0,
        /// Glow intensity.
        glow_intensity: f32 = 0.07,
        /// The label, as a mix from the badge colour toward the foreground.
        text_mix: f32 = 0.25,
    }
    /// The measures of the `BadgeButton` widget.
    badge_button: BadgeButtonMetrics {
        /// Horizontal padding inside the pill, in `em` of the text it holds — the text takes the
        /// font of what holds the pill, so the pill grows with it.
        padding_x: Space = Space::Em(0.5),
        /// Vertical padding inside the pill, in `em` of its text.
        padding_y: Space = Space::Em(0.125),
        /// Glow spread radius.
        glow_radius: Space = Space::Step(Spacing::S3),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 10 px, where `md` is 12 px.
        glow: f32 = 10.0 / 12.0,
        /// Resting glow intensity.
        glow_intensity: f32 = 0.07,
        /// Hover glow intensity.
        hover_glow_intensity: f32 = 0.11,
        /// The label, as a mix from the badge colour toward the foreground.
        text_mix: f32 = 0.25,
        /// The label under the pointer, as the same mix.
        hover_text_mix: f32 = 0.15,
        /// How far the pulse lifts the border toward the lift colour, at its peak.
        pulse_border_mix: f32 = 0.15,
        /// How far the pulse lifts the fill, at its peak.
        pulse_fill_mix: f32 = 0.08,
        /// How far the pulse lifts the label, at its peak.
        pulse_text_mix: f32 = 0.10,
    }
    /// The measures of the window's top and bottom bars — the bar's own air, so an item sets none
    /// of it: the same distance from the top as from the bottom, whatever it is.
    bar: BarMetrics {
        /// Above and below the bar's content: with a chip's frame round it, a bar at a 15 px UI
        /// font is its default 32 px.
        padding_y: Space = Space::Step(Spacing::S0_5),
        /// At the bar's sides.
        padding_x: Space = Space::Step(Spacing::S2),
        /// Between the items of one side.
        gap: Space = Space::Step(Spacing::S2),
    }
    /// The measures of the `Button` widget.
    button: ButtonMetrics {
        /// A full hover transition. A step of `[motion]`, or a time with its unit.
        hover_duration: Motion = Motion::Step(Speed::Fast),
        /// Hover glow spread radius — how far the halo reaches (bigger = wider).
        /// Matches the other controls' hover halos (Select/Toggle 16, Checkbox 14);
        /// the previous 30 made a hovered button visibly out of family (user-reported).
        glow_radius: Space = Space::Step(Spacing::S4),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 16 px, where `hairline` is 1 px.
        glow: f32 = 1.0,
        /// Hover glow peak intensity — how bright (smaller = thinner/fainter).
        glow_intensity: f32 = 0.12,
        /// REST glow spread radius — deliberately much tighter than the hover halo
        /// so a resting button reads like every other control (Input/Select ≈ 12), not
        /// like a hovered one.
        rest_glow_radius: Space = Space::Step(Spacing::S3),
        /// **This widget's own adaptation of the glow** — a share of `rest_glow_radius`, the step
        /// it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 12 px, where `hairline` is 1 px.
        rest_glow: f32 = 1.0,
        /// An outline button's hover halo, as a share of its hover glow (`glow_radius` × `glow`).
        outline_glow: f32 = 0.8,
        /// Opacity of the `Secondary` variant's **fill** — a faint `muted` tint. `muted` (a
        /// foreground-family colour that always contrasts the surface and never equals it) instead
        /// of `surface` gives Secondary a consistent "subtly filled" look on every theme: `surface`
        /// sits near `background` on some themes (the fill vanishes) and can even equal `border` on
        /// others (the border vanishes).
        secondary_fill_alpha: f32 = 0.141,
        /// The button's padding, one step per size: a compact button takes a smaller step. All of
        /// it round a button showing only its icon.
        base_padding: BySize<Space> = BySize::each(
            Space::Step(Spacing::S1),
            Space::Step(Spacing::S1),
            Space::Step(Spacing::S2),
            Space::Step(Spacing::S2_5),
            Space::Step(Spacing::S1),
        ),
        /// **The left and right padding of a button showing words** — its step plus one character
        /// (`calc(<step> + 1ch)`): the room is there for text, so an icon-only button has none.
        text_padding_x: BySize<Space> = BySize::each(
            Space::Calc(Calc::add(Term::Step(Spacing::S1), Term::Ch(1.0))),
            Space::Calc(Calc::add(Term::Step(Spacing::S1), Term::Ch(1.0))),
            Space::Calc(Calc::add(Term::Step(Spacing::S2), Term::Ch(1.0))),
            Space::Calc(Calc::add(Term::Step(Spacing::S2_5), Term::Ch(1.0))),
            Space::Calc(Calc::add(Term::Step(Spacing::S1), Term::Ch(1.0))),
        ),
        /// Gap between composed content items (icon ↔ label …), in `em` of the button's own font, so
        /// the cluster breathes proportionally at every size instead of at a fixed px.
        ///
        /// `0.5em` = **half a character's height**: the text advance is `MONO_ADVANCE_RATIO`
        /// (`0.6`) of the font size, so this is a hair under one character width — the same optical
        /// spacing a space would give between an icon and the word after it, without the pair
        /// drifting apart.
        gap: Space = Space::Em(0.5),
        /// A secondary button's border under the pointer, as a mix from `muted` toward the
        /// foreground.
        secondary_border_mix: f32 = 0.4,
        /// An outline button's fill under the pointer, as an opacity share of the accent.
        outline_fill_alpha: f32 = 0.1,
        /// An outline button's hover halo strength, as a share of `glow_intensity`.
        outline_glow_intensity: f32 = 0.6,
        /// A link's text on press, as a mix from the accent toward the foreground.
        link_flash_mix: f32 = 0.7,
        /// The press flash over a filled button (primary, destructive) — stronger, to read over the
        /// fill.
        filled_flash: f32 = 0.95,
        /// The press flash over any other button.
        flash: f32 = 0.6,
        /// A link's underline — a line step; `underline_share` adapts it.
        underline_width: BorderToken = BorderToken::Step(BorderWidth::Thin),
        /// The underline's share of its step: today's 1.5 px.
        underline_share: f32 = 1.5,
    }
    /// The measures of the `ButtonGroup` widget.
    button_group: ButtonGroupMetrics {
        /// Extra room a button must have before the group takes it back — hysteresis, so the two
        /// thresholds cannot meet and dragging across one width cannot strobe.
        sticky_margin: Space = Space::Step(Spacing::S3),
    }
    /// The measures of the `Card` widget.
    card: CardMetrics {
        /// The title's text step: a small header.
        title_size: TextToken = TextToken::Step(TextSize::Xs),
        /// The air inside the card.
        padding: Space = Space::Step(Spacing::S4),
        /// The air between the title and each part of the body.
        gap: Space = Space::Step(Spacing::S2_5),
    }
    /// The measures of the `Checkbox` widget.
    checkbox: CheckboxMetrics {
        /// The box's side, one size per variant.
        box_size: BySize<SizeToken> = BySize::each(
            SizeToken::Step(Size::S2_5),
            SizeToken::Step(Size::S2_5),
            SizeToken::Step(Size::S5),
            SizeToken::Step(Size::S5),
            SizeToken::Step(Size::S2),
        ),
        /// Checked indicator size as a fraction of the box at full-on.
        inner_frac: f64 = 0.55,
        /// Indicator corner radius.
        inner_radius: RadiusToken = RadiusToken::Step(Radius::Xs),
        /// Gap between the box and its label.
        label_gap: BySize<Space> = BySize::each(
            Space::Step(Spacing::S1),
            Space::Step(Spacing::S1),
            Space::Step(Spacing::S2),
            Space::Step(Spacing::S2),
            Space::Step(Spacing::S1),
        ),
        /// The label's text step, one per size variant — a step below the control's own, as the
        /// check box's words are secondary to its box.
        label_font_size: BySize<TextToken> = BySize::each(
            TextToken::Step(TextSize::Xs2),
            TextToken::Step(TextSize::Xs),
            TextToken::Step(TextSize::Xs),
            TextToken::Step(TextSize::Sm),
            TextToken::Step(TextSize::Lg),
        ),
        /// A full check/uncheck pop. A step of `[motion]`, or a time with its unit.
        anim_duration: Motion = Motion::Step(Speed::Fast),
        /// Checked-state glow spread radius.
        glow_radius: Space = Space::Step(Spacing::S4),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 14 px, where `lg` is 16 px.
        glow: f32 = 14.0 / 16.0,
        /// Checked-state glow peak intensity.
        glow_intensity: f32 = 0.09,
        /// The press flash.
        flash: f32 = 0.6,
    }
    /// The measures of the `Choice` widget.
    choice: ChoiceMetrics {
        /// An option's inner padding, one step per size: an option in a compact `Select` is tighter
        /// than one in a roomy tab strip without either caller computing pixels.
        base_padding: BySize<Space> = BySize::each(
            Space::Step(Spacing::S1),
            Space::Step(Spacing::S1),
            Space::Step(Spacing::S2),
            Space::Step(Spacing::S2),
            Space::Step(Spacing::S1),
        ),
        /// Gap between composed content items (icon ↔ label …), in `em` of the option's own font —
        /// the same half-character rhythm `Button` uses, so an icon+label option and an icon+label
        /// button read identically.
        gap: Space = Space::Em(0.5),
    }
    /// The measures of the `ChromeRegion` widget.
    chrome_region: ChromeRegionMetrics {
        /// Default expanded extent along the collapsing (cross) axis — sidebar width /
        /// bar height. Configurable via `ChromeRegion::expanded_size`.
        default_expanded: SizeToken = SizeToken::Step(Size::S60),
        /// Default collapsed icon-rail extent. Configurable via
        /// `ChromeRegion::rail_size`.
        default_rail: SizeToken = SizeToken::Step(Size::S12),
    }
    /// The measures of the `CommandPalette` widget.
    command_palette: CommandPaletteMetrics {
        /// **The selected result's outline** — a flat one-pixel line over the selection's fill, as
        /// a pane's frame.
        selection_border_width: BorderToken = BorderToken::Step(BorderWidth::Thin),
        /// **How wide a row's shortcuts may grow, in `em`** — a long chord on its line gives way
        /// before the title loses its room.
        shortcuts_max_em: f32 = 20.0,
        /// **How long the panel takes to dissolve in and out** — quick, so it is there as you type.
        panel_fade: Motion = Motion::Step(Speed::Fast),
        /// **The panel's greatest height, as a share of the room the overlay gives it** — with its
        /// top at the overlay's top placement, it ends at about 60% of the window's height,
        /// whatever the size says about rows; past that the list scrolls.
        panel_height_share: f32 = 0.52,
        /// The panel's width at the small size.
        width_sm: SizeToken = SizeToken::Step(Size::Container(Container::Xl)),
        /// The panel's width at the default size.
        width_md: SizeToken = SizeToken::Step(Size::Container(Container::Xl2)),
        /// The panel's width at the large size.
        width_lg: SizeToken = SizeToken::Step(Size::Container(Container::Xl5)),
    }
    /// The measures of the `ContextMenu` widget.
    context_menu: ContextMenuMetrics {
        /// Panel inner padding (around the list).
        padding: Space = Space::Step(Spacing::S1),
        /// Vertical / horizontal padding inside each row.
        row_padding_y: Space = Space::Step(Spacing::S1_5),
        row_padding_x: Space = Space::Step(Spacing::S3),
        /// Gap between an icon and the label in a **sugar** row.
        icon_gap: Space = Space::Step(Spacing::S2_5),
        /// Minimum gap between a row's content and its right-aligned shortcut.
        shortcut_gap: Space = Space::Step(Spacing::S7),
        /// Content-width clamp for the panel.
        min_width: SizeToken = SizeToken::Step(Size::S40),
        max_width: SizeToken = SizeToken::Step(Size::S96),
        /// Inset of the anchor from the cursor so the menu doesn't sit directly under it.
        anchor_inset: Space = Space::Step(Spacing::S0_5),
        /// Inset of the quick-pick keycap from the row's right edge. The chip is a `Keycap`
        /// at the caption size, so the menu never re-derives the chip metrics.
        keycap_inset: Space = Space::Step(Spacing::S2),
        /// A sugar row's icon — a touch larger than the words beside it.
        icon_size: SizeToken = SizeToken::Step(Size::S4),
        /// The menu's halo, as a share of the theme's glow radius.
        glow: f32 = 1.2,
        /// The menu halo's strength, as a share of the theme's glow strength.
        glow_strength: f32 = 0.3 / 0.55,
    }
    /// What every control's size variant takes — the text step of its font, one per variant, so a
    /// smaller control takes a smaller step and never a multiple of the base font.
    control: ControlMetrics {
        /// The text step each size variant sets its font to, as a share of the window's base UI
        /// font: caption and small `xs`, normal `sm`, large `base`, header `xl`.
        text: BySize<TextToken> = BySize::each(
            TextToken::Step(TextSize::Xs),
            TextToken::Step(TextSize::Xs),
            TextToken::Step(TextSize::Sm),
            TextToken::Step(TextSize::Base),
            TextToken::Step(TextSize::Xl),
        ),
        /// The press flash over a control, as an opacity share of the foreground — what a control
        /// that declares no strength of its own shows when it is used.
        flash: f32 = 0.5,
        /// Opacity of a **disabled** control's content — a button's label, a checkbox's label. It
        /// is drawn in the theme `muted` tone at this reduced alpha so the disabled state reads on
        /// every control, including a transparent Ghost/Link button whose *enabled* rest label is
        /// already `muted` (only the lowered alpha tells them apart).
        disabled_content_alpha: f32 = 0.38,
    }
    /// The measures of the `DockFrame` widget.
    dock_frame: DockFrameMetrics {
        /// The frame's rest halo, as a share of the theme's glow radius (`active_glow_radius`).
        glow: f32 = 1.2,
        /// Size of the centered glyph shown in `RegionMode::CollapsedRail`.
        rail_icon_size: SizeToken = SizeToken::Step(Size::S5),
        /// The keyboard cursor's halo — a step; `nav_glow` adapts it.
        nav_glow_radius: Space = Space::Step(Spacing::S2),
        /// The cursor halo's share of `nav_glow_radius`: today's 8 px, where `sm` is 8 px.
        nav_glow: f32 = 1.0,
        /// The cursor halo's strength.
        nav_glow_intensity: f32 = 0.25,
        /// The keyboard cursor's outline, as a share of the theme's selection edge — heavier than a
        /// selected row's edge, so the cursor reads apart from the selection.
        nav_border_scale: f32 = 2.0,
        /// The keyboard cursor's least outline width — a line step; `nav_border_share` adapts it.
        nav_border_floor: BorderToken = BorderToken::Step(BorderWidth::Medium),
        /// The least outline's share of its step: today's 2.5 px.
        nav_border_share: f32 = 1.25,
    }
    /// The measures of the `DotStrip` widget.
    dot_strip: DotStripMetrics {
        /// A dot's diameter, as a share of the font — a little more than a `StatusDot`'s,
        /// since a strip's dots are the whole of what it says.
        dot_em: f32 = 0.8,
        /// How many dots fit across the widget. A strip longer than that shows its middle and cuts
        /// the ends, which are the items furthest from what is in view.
        capacity: f32 = 9.0,
    }
    /// The measures of the marks a drag draws: the chip under the cursor, the insertion line, the
    /// wash and outline over a target, and the double frame of a swap.
    drag: DragMetrics {
        /// The chip's text, as a share of the chip's height…
        ghost_font_share: f32 = 0.55,
        /// …never smaller than this…
        ghost_font_min: TextToken = TextToken::Px(10.0),
        /// …and never larger than this.
        ghost_font_max: TextToken = TextToken::Px(15.0),
        /// The chip's accent fill, as an alpha.
        ghost_fill_alpha: f32 = 217.0,
        /// The swap chip's inner frame, in the background colour, as an alpha.
        ghost_inner_alpha: f32 = 180.0,
        /// The outline of the chip and of a target something lands onto.
        mark_width: BorderToken = BorderToken::Px(1.5),
        /// The accent wash over a target something lands onto, as an alpha.
        onto_wash_alpha: f32 = 45.0,
        /// The insertion line before or after a target.
        line_width: BorderToken = BorderToken::Step(BorderWidth::Medium),
        /// The insertion line's corner radius.
        line_radius: Space = Space::Step(Spacing::Px),
        /// The accent wash over a target being swapped, as an alpha.
        swap_wash_alpha: f32 = 28.0,
        /// The swap's outer frame, as a share of the theme's border width…
        swap_outer_share: f32 = 2.0,
        /// …never thinner than this.
        swap_outer_floor: BorderToken = BorderToken::Px(2.5),
        /// How far in the swap's second frame is drawn, in the chip and over a target.
        swap_inset: Space = Space::Px(3.0),
        /// The swap's second frame.
        swap_inner_width: BorderToken = BorderToken::Step(BorderWidth::Thin),
        /// The swap's second frame over a target, as an alpha.
        swap_inner_alpha: f32 = 120.0,
    }
    /// The measures of the `Gauge` widget.
    gauge: GaugeMetrics {
        /// Default width.
        default_width: SizeToken = SizeToken::Step(Size::S40),
        /// Height.
        height: Space = Space::Step(Spacing::S4),
        /// Gap between segments.
        segment_gap: Space = Space::Step(Spacing::S0_5),
        /// Where the bar turns from `success` to `warning`, as a share of its length.
        warning_from: f32 = 0.6,
        /// Where the bar turns from `warning` to `danger`.
        danger_from: f32 = 0.85,
        /// A lit segment's halo — a step; `glow` adapts it.
        glow_radius: Space = Space::Step(Spacing::S2),
        /// The halo's share of its step: today's 8 px, where `sm` is 8 px.
        glow: f32 = 1.0,
        /// The halo's strength.
        glow_intensity: f32 = 0.12,
    }
    /// The measures of the `Icon` widget.
    icon: IconMetrics {
        /// Halo falloff as a fraction of the glyph's own size.
        ///
        /// Derived rather than fixed, because an icon is not a fixed size: a 34px glyph and
        /// a 16px glyph need proportionally different reach, and a constant would make one
        /// of them wrong.
        ///
        /// **Deliberately wider than a surface's rest glow, not equal to it.** Perceived glow
        /// is total emitted light, which scales with the emitting *perimeter* — a glyph's is
        /// roughly a quarter of a button's, so matching the radius (which an earlier version
        /// did, at 0.35 ≈ the button's 12px) left the glyph visibly dimmer and tighter beside
        /// a lit control. The extra reach buys back the area a small emitter cannot.
        glow: f32 = 0.55,
    }
    /// The measures of the `IconButton` widget.
    icon_button: IconButtonMetrics {
        /// Inset of the icon from the button edge when not pinned to a size, one step per size.
        default_padding: BySize<Space> = BySize::each(
            Space::Step(Spacing::S1),
            Space::Step(Spacing::S1),
            Space::Step(Spacing::S2),
            Space::Step(Spacing::S2),
            Space::Step(Spacing::S1),
        ),
        /// A full hover transition. A step of `[motion]`, or a time with its unit.
        hover_duration: Motion = Motion::Step(Speed::Fast),
        /// Hover glow spread + peak intensity (scaled by the theme `glow_size` + hover).
        glow_radius: Space = Space::Step(Spacing::S3),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 10 px, where `md` is 12 px.
        glow: f32 = 10.0 / 12.0,
        glow_intensity: f32 = 0.18,
    }
    /// The measures of the `Item` widget.
    item: ItemMetrics {
        /// Width of the left accent bar shown when active.
        active_bar_width: BorderToken = BorderToken::Step(BorderWidth::Thick),
        /// Active left bar height as a fraction of the row (centered, not full height).
        active_bar_frac: f64 = 0.65,
        /// The active bar's halo, as shares of the theme's glow radius and strength.
        glow: f32 = 0.8,
        bar_glow_strength_scale: f32 = 0.3,
        /// Size of the `ActiveMarker::Check` pip.
        check_size: Space = Space::Step(Spacing::S2_5),
        /// **A row's padding above and below**, in `em` of the row's own font — so a caption-size
        /// row (a dock's title) gets less than a normal one, with no table per size.
        padding_y: Space = Space::Em(0.5),
    }
    /// The measures of the `KeyHint` widget.
    key_hint: KeyHintMetrics {
        /// Horizontal / vertical padding inside the keycap, in fractions of the hint font.
        padding_x_frac: f32 = 0.42,
        padding_y_frac: f32 = 0.22,
        /// Per-glyph advance estimate (fraction of font) for sizing the keycap to its text.
        glyph_advance_frac: f32 = 0.62,
        /// Keycap glow intensity (scaled by the theme `glow_size`) — soft, not blazing.
        keycap_glow: f32 = 0.45,
        /// How far a keycap's chip must sit from the theme `background` in luminance for a
        /// background-coloured letter to still read on it. Below this the letter takes the
        /// contrasting tone instead — see `keycap_glyph_color`.
        keycap_min_glyph_contrast: f32 = 0.15,
        /// Keycap font size as a fraction of the wrapped component's resolved font.
        hint_font_mul: f32 = 1.05,
        /// Inset of a `TopCenter` keycap from the target's top edge.
        top_inset: Space = Space::Step(Spacing::S0_5),
        /// Inset of a `CenterRight` keycap from the target's right edge.
        right_inset: Space = Space::Step(Spacing::S1_5),
        /// Keycap font for a **compact** target, as a multiple of the inherited font — smaller, so
        /// the chip stays proportional to the little button it captions.
        hint_compact_mul: f32 = 0.85,
        /// A target no bigger than this on **both** axes cannot hold a cap without hiding its own
        /// content, so the cap goes beside it. In units of the inherited font, so it follows a font
        /// change.
        hint_compact_max_mul: f32 = 2.4,
        /// The air between a compact target and its caption.
        hint_adjacent_gap: Space = Space::Step(Spacing::S0_5),
        /// The band from a large target's top edge that a `HintPlacement::TopLeft` cap is centred
        /// in, in units of the inherited font — roughly one list row, so a tall card gets its
        /// letter on the top line rather than floating in the middle of the picture.
        hint_band_mul: f32 = 2.8,
        /// Inset from a target's left edge, so the cap sits just inside it rather than on its
        /// border.
        left_inset: Space = Space::Step(Spacing::S0_5),
        /// A keycap's halo — a step; `keycap_glow_share` adapts it.
        keycap_glow_radius: Space = Space::Step(Spacing::S2),
        /// The keycap halo's share of its step, at the window's base font: today's 6 px at the
        /// default 15, where `sm` is 8 px.
        keycap_glow_share: f32 = 6.0 / 8.0,
    }
    /// The measures of the `Label` widget.
    label: LabelMetrics {
        /// Decoration thickness as a fraction of the resolved font — so a rule under 10px text is
        /// hairline and one under a 28px header is proportionate, never thinner than
        /// `decoration_floor`.
        decoration_ratio: f32 = 0.07,
        /// The thinnest a decoration line gets, so it never vanishes.
        decoration_floor: BorderToken = BorderToken::Step(BorderWidth::Thin),
        /// How far **below the text's centre line** the underline sits, in font units — just clear
        /// of the descenders of the embedded face.
        underline_offset_ratio: f32 = 0.42,
        /// How far **above the centre line** the strikethrough sits: a touch high, because a line
        /// through the exact middle of the box reads as low against lowercase text (whose visual
        /// mass sits above the box centre).
        strike_offset_ratio: f32 = 0.06,
    }
    /// The measures of the `LandingSlot` widget.
    landing_slot: LandingSlotMetrics {
        /// The letter's text step: found at a glance.
        letter_size: TextToken = TextToken::Step(TextSize::Xl),
        /// The square a slot's letter sits in, as a share of the font.
        letter_box_em: f32 = 1.6,
        /// The line a target's letter sits on, as a share of the letter.
        letter_line_em: f32 = 1.4,
        /// The edge's least width — a line step; `edge_share` adapts it.
        edge_floor: BorderToken = BorderToken::Step(BorderWidth::Thin),
        /// The least edge's share of its step: today's 1.5 px.
        edge_share: f32 = 1.5,
    }
    /// The measures of the `MarkerGroup` widget.
    marker_group: MarkerGroupMetrics {
        /// Resting visible bar width. Matches `Row`'s active bar.
        bar_width: BorderToken = BorderToken::Step(BorderWidth::Thick),
        /// Thickened bar width on hover (the "grab here" affordance).
        bar_width_hover: BorderToken = BorderToken::Step(BorderWidth::Heavy),
        /// Vertical inset of the bar from the group's top/bottom, so the
        /// rounded bar caps don't touch the edges.
        bar_inset: BorderToken = BorderToken::Step(BorderWidth::Medium),
        /// Base glow falloff radius of the active bar. **Config-driven:**
        /// `cx.rect` scales this by `theme.colors.glow_size` and drops the glow entirely at
        /// `GlowLevel::None` (see `PaintCx::rect`).
        bar_glow_radius: Space = Space::Step(Spacing::S2),
        /// **This widget's own adaptation of the glow** — a share of `bar_glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 8 px, where `hairline` is 1 px.
        bar_glow: f32 = 1.0,
        /// Base glow strength of the active bar, **scaled at paint by `theme.colors.intensity`**
        /// (`Off` ⇒ no glow). Config-driven, not a fixed look.
        bar_glow_intensity: f32 = 0.16,
    }
    /// The measures of the `Overlay` widget.
    overlay: OverlayMetrics {
        /// The air every overlay keeps from the window's edge. A full-window overlay
        /// whose content has to fit reads it: the exposé sizes its cards to the room it has.
        viewport_margin: Space = Space::Step(Spacing::S6),
        /// Where a top-placed panel's top edge sits, as a share of the window's height.
        top_position_frac: f64 = 0.12,
        /// The gap between an anchored panel and its trigger.
        anchor_gap: Space = Space::Step(Spacing::S1),
        /// Multiplier on the theme `shadow.blur` token — an overlay panel is large and
        /// wants a wider, softer halo than the small-surface base token. Raised from 4.0:
        /// the panel read as barely lifted off the page.
        shadow_blur_mult: f32 = 6.0,
        /// Downward shadow offset lifting the panel off the scrim/page. Raised from 12.0
        /// alongside the blur so the panel sits more clearly *above* what's behind it.
        shadow_drop: Space = Space::Step(Spacing::S4),
        /// Fraction of the `Panel` shadow that a
        /// `Hover` surface casts. Blur and offset scale together,
        /// so the shadow keeps its shape and only loses depth.
        hover_shadow_scale: f32 = 0.25,
    }
    /// The measures of the `Pane` widget.
    pane: PaneMetrics {
        /// Rest-glow spread radius — the pane's share of the theme rest halo
        /// (`PaintCx::rest_glow` carries color + intensity).
        glow_radius: Space = Space::Step(Spacing::S3),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 12 px, where `hairline` is 1 px.
        glow: f32 = 1.0,
    }
    /// The measures of a pane's header (folder, program, buttons).
    pane_header: PaneHeaderMetrics {
        /// The air between the pane's frame and the header, above it and at its sides. The pane
        /// itself is only its frame: what it holds keeps its own distance.
        inset: Space = Space::Step(Spacing::S1),
    }
    /// The measures of the `Panel` widget.
    panel: PanelMetrics {
        /// The title's text step: a heading.
        title_size: TextToken = TextToken::Step(TextSize::Base),
        /// Space between the header and the body.
        gap: Space = Space::Step(Spacing::S2),
        /// Breathing room inside the panel. Lighter than `Card`'s 18: a panel usually sits
        /// inside a region that already has its own padding.
        padding: Space = Space::Step(Spacing::S2_5),
    }
    /// The measures of the `Progress` widget.
    progress: ProgressMetrics {
        /// Default track width.
        default_width: SizeToken = SizeToken::Step(Size::S60),
        /// Track height.
        height: Space = Space::Step(Spacing::S2),
        /// The fill easing a full 0→1 sweep. A step of `[motion]`, or a time with its unit.
        anim_duration: Motion = Motion::Step(Speed::Slow),
        /// Fill glow radius.
        glow_radius: Space = Space::Step(Spacing::S3),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 12 px, where `hairline` is 1 px.
        glow: f32 = 1.0,
        /// Fill glow intensity.
        glow_intensity: f32 = 0.12,
    }
    /// The measures of the `RailCell` widget.
    rail_cell: RailCellMetrics {
        /// Default square cell extent.
        default_cell: SizeToken = SizeToken::Step(Size::S10),
        /// Halo falloff for the resting bare glyph, in logical px. Matches `Icon`'s own so
        /// a rail cell and a standalone glowing icon read the same.
        icon_halo_radius: Space = Space::Step(Spacing::S2),
        /// **This widget's own adaptation of the glow** — a share of `icon_halo_radius`, the step
        /// it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 6
        /// px, where `sm` is 8 px.
        icon_halo: f32 = 6.0 / 8.0,
        /// Glow radius/intensity of the active cell (scaled by the theme's `glow_size`).
        active_glow_radius: Space = Space::Step(Spacing::S2),
        /// **This widget's own adaptation of the glow** — a share of `active_glow_radius`, the step
        /// it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 9
        /// px, where `sm` is 8 px.
        active_glow: f32 = 9.0 / 8.0,
        active_glow_intensity: f32 = 0.22,
    }
    /// The measures of the `Row` widget.
    row: RowMetrics {
        /// Inset of the active/hover selection pill from the row edges, so its rounded
        /// corners never contend with a rounded container's corners.
        selection_inset: Space = Space::Step(Spacing::S1),
        /// Peak halo of the attention pulse border, as a share of the theme's glow radius.
        attention_glow: f32 = 1.2,
        /// A filled row's rest halo, as a share of the theme's glow radius.
        glow: f32 = 1.0,
        /// Width of the left accent bar shown when active.
        bar_width: BorderToken = BorderToken::Step(BorderWidth::Thick),
        /// The pill cursor's leading bar (`CursorLook::Pill`): its width, where it starts down the
        /// row and how much of the row it spans, and its corners — a menu entry's look, kept as it
        /// was drawn.
        pill_bar_width: BorderToken = BorderToken::Px(2.5),
        pill_bar_from: f64 = 0.2,
        pill_bar_frac: f64 = 0.6,
        pill_bar_radius: RadiusToken = RadiusToken::Step(Radius::Xs),
        /// How far an idle pill-cursor row's text sits from muted towards its own colour.
        pill_idle_text: f32 = 0.75,
        /// Active left bar height as a fraction of the row (centered, not full height).
        bar_frac: f64 = 0.65,
        /// Size of the `ActiveMarker::Check` pip.
        check_size: Space = Space::Step(Spacing::S2_5),
        /// Left gutter the check pip centers in.
        check_gutter: Space = Space::Step(Spacing::S3_5),
        /// The keyboard selection's halo — a step; `selection_glow` adapts it.
        selection_glow_radius: Space = Space::Step(Spacing::S2),
        /// The selection halo's share of its step: today's 8 px, where `sm` is 8 px.
        selection_glow: f32 = 1.0,
        /// The selection halo's strength.
        selection_glow_intensity: f32 = 0.28,
        /// The active bar's halo — a step; `bar_glow` adapts it.
        bar_glow_radius: Space = Space::Step(Spacing::S2),
        /// The bar halo's share of its step: today's 8 px, where `sm` is 8 px.
        bar_glow: f32 = 1.0,
        /// The bar halo's strength.
        bar_glow_intensity: f32 = 0.16,
        /// The attention pulse's fill opacity at its peak, on the 0–255 scale.
        attention_fill_alpha: f32 = 40.0,
        /// The attention pulse's border opacity at its peak, on the 0–255 scale.
        attention_border_alpha: f32 = 235.0,
        /// The selection outline, as a share of the focus line width.
        selection_border_scale: f32 = 1.5,
        /// The selection outline's least width.
        selection_border_floor: BorderToken = BorderToken::Step(BorderWidth::Medium),
    }
    /// The measures of the `ScrollBar` widget.
    scroll_bar: ScrollBarMetrics {
        /// The bar's own width: the track the thumb runs in.
        width: Space = Space::Step(Spacing::S2),
        /// Visible thumb width.
        thumb_width: BorderToken = BorderToken::Step(BorderWidth::Thick),
        /// Offset from the right edge so the thumb sits just inside the pane border.
        thumb_right_inset: Space = Space::Step(Spacing::Px),
        /// Minimum thumb height so long histories stay grabbable.
        min_thumb: Space = Space::Step(Spacing::S6),
        /// Glow intensity at rest.
        glow_rest_intensity: f32 = 0.015,
        /// Glow intensity while hovered/dragging.
        glow_active_intensity: f32 = 0.035,
        /// The thumb's halo — a step; `glow` adapts it.
        glow_radius: Space = Space::Step(Spacing::S3),
        /// The halo's share of its step: today's 10 px, where `md` is 12 px.
        glow: f32 = 10.0 / 12.0,
    }
    /// The measures of the `ScrollRegion` widget.
    scroll_region: ScrollRegionMetrics {
        /// Visible scrollbar thumb width.
        ///
        /// The *visible* thickness only. The space the region reserves beside its content is the
        /// **grab lane** (`THUMB_HIT_W`), which is wider so a slim bar stays easy to hit — so this
        /// is the number to turn to make the bar look thinner, and `THUMB_HIT_W` the one to turn if
        /// it is claiming too much room. The clearance between bar and content is whatever is left
        /// over (11px today).
        scrollbar_width: BorderToken = BorderToken::Step(BorderWidth::Heavy),
        /// Grab lane width: the visible thumb is `SCROLLBAR_W`, but the
        /// click/hover target is this wide (centered on the right edge) so a thin thumb
        /// is still easy to grab — mirrors `MarkerGroup`'s
        /// `GRIP_W` invisible grab padding around its thin bar. Without it the 8px thumb
        /// misses clicks too often.
        thumb_hit_width: Space = Space::Step(Spacing::S4),
        /// Minimum thumb height so a very long list still has a grabbable thumb.
        min_thumb: Space = Space::Step(Spacing::S6),
        /// Wheel step as a fraction of the viewport height per "line" of delta. The
        /// winit wheel delta is already in lines, so one notch (delta ≈ 1) scrolls ~10%
        /// of the viewport — gentle in a small sidebar, scales up for a tall one. (The
        /// previous build multiplied by a fixed line count × font, which made each notch
        /// jump ~75% of a small viewport and overshoot.)
        wheel_step_frac: f64 = 0.1,
        /// How far one **keyboard page** moves, as a fraction of the viewport.
        ///
        /// Not a whole viewport: a sliver of overlap means the line you were reading is still on
        /// screen after the jump, which is what every pager does and what makes paging through a
        /// list readable.
        page_step_frac: f64 = 0.9,
        /// Rest-glow spread radius for a STYLED region (a scrollable panel) — its
        /// share of the theme rest halo; a frameless region has no surface and no glow.
        surface_glow_radius: Space = Space::Step(Spacing::S3),
        /// **This widget's own adaptation of the glow** — a share of `surface_glow_radius`, the
        /// step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is
        /// today's 12 px, where `hairline` is 1 px.
        surface_glow: f32 = 1.0,
        /// How long a held track press waits before it starts repeating its paging.
        track_repeat_delay: Motion = Motion::Time(Duration::from_millis(350)),
        /// How long between repeated pages while the track press stays held.
        track_repeat_interval: Motion = Motion::Time(Duration::from_millis(100)),
        /// How long the wheel must be quiet before the gesture counts as finished.
        ///
        /// A wheel reports movement and never reports stopping, so "it ended" can only be inferred
        /// from a pause. Browsers settle `scrollend` the same way and land on roughly this long —
        /// long enough that a slow scroll is one gesture, short enough to feel immediate.
        wheel_idle_end: Motion = Motion::Time(Duration::from_millis(120)),
        /// How quickly a smooth region's view settles where it is going: the time in which it
        /// covers most of the way (a time constant, not a fixed length), so a target that keeps
        /// moving is followed without a stop at each move.
        glide: Motion = Motion::Step(Speed::Fast),
        /// How much of the viewport stays on the content when it is scrolled to an end, as a share.
        keep_in_view: f32 = 0.25,
    }
    /// The measures of the `Select` widget.
    select: SelectMetrics {
        /// Inner horizontal padding of the trigger — the inset of its label. The option rows are
        /// margined so their content lands on this same inset, so the label doesn't jump when the
        /// list opens.
        padding_x: BySize<Space> = BySize::each(
            Space::Step(Spacing::S1_5),
            Space::Step(Spacing::S1_5),
            Space::Step(Spacing::S2_5),
            Space::Step(Spacing::S3),
            Space::Step(Spacing::S1),
        ),
        /// Inner vertical padding (trigger).
        padding_y: BySize<Space> = BySize::each(
            Space::Step(Spacing::S1),
            Space::Step(Spacing::S1),
            Space::Step(Spacing::S2),
            Space::Step(Spacing::S2),
            Space::Step(Spacing::S1),
        ),
        /// Fallback option-row height as a multiple of the resolved font, used only before the
        /// first layout pass has measured the rows (they are `Choice` children and hug their own
        /// content).
        row_height_ratio: f64 = 2.0,
        /// Padding around the option list inside the panel.
        panel_padding: Space = Space::Step(Spacing::S1),
        /// Gap between the trigger and the panel.
        panel_gap: Space = Space::Step(Spacing::S1),
        glow_radius: Space = Space::Step(Spacing::S4),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 16 px, where `hairline` is 1 px.
        glow: f32 = 1.0,
        /// Scrollbar track width — the lane the rows leave clear on their right.
        scrollbar_width: BorderToken = BorderToken::Px(4.0),
        /// Horizontal room reserved for the down-chevron (+ gap).
        chevron_width: BySize<SizeToken> = BySize::each(
            SizeToken::Step(Size::S2_5),
            SizeToken::Step(Size::S2_5),
            SizeToken::Step(Size::S5),
            SizeToken::Step(Size::S5),
            SizeToken::Step(Size::S2),
        ),
        /// **The room the rows leave clear on their right** — the trigger's chevron and the open
        /// list's scrollbar lane, together (`calc(chevron_width + scrollbar_width)`): one measure
        /// the rows' padding and the trigger's value slot both read.
        gutter: Space = Space::Calc(Calc::add(
            Term::Theme(crate::measure!(widgets.select.chevron_width)),
            Term::Theme(crate::measure!(widgets.select.scrollbar_width)),
        )),
        /// Trigger width when there are no options to hug (a select is sized by its widest option,
        /// and an empty one would otherwise measure to nothing).
        empty_width: BySize<SizeToken> = BySize::each(
            SizeToken::Step(Size::S14),
            SizeToken::Step(Size::S14),
            SizeToken::Step(Size::S28),
            SizeToken::Step(Size::S28),
            SizeToken::Step(Size::S12),
        ),
        /// The open list's halo, as a share of the theme's glow radius.
        list_glow: f32 = 1.6,
        /// The list halo's strength, as a share of the theme's glow strength.
        list_glow_strength: f32 = 0.1 / 0.55,
        /// The chevron's width — a size step; `chevron_mark_share` adapts it.
        chevron_mark: SizeToken = SizeToken::Step(Size::S6),
        /// The chevron's share of its step: 9 px, where `icon` is 24 px.
        chevron_mark_share: f32 = 9.0 / 24.0,
        /// Each stroke of the chevron — a line step; `chevron_stroke_share` adapts it.
        chevron_stroke: BorderToken = BorderToken::Step(BorderWidth::Thin),
        /// A stroke's share of its step: today's 1.5 px.
        chevron_stroke_share: f32 = 1.5,
        /// How far each stroke sits below the one above, and how far the chevron sits above the
        /// middle.
        chevron_step: BorderToken = BorderToken::Step(BorderWidth::Medium),
    }
    /// The measures of the `Separator` widget.
    separator: SeparatorMetrics {
        /// Line thickness.
        thickness: BorderToken = BorderToken::Step(BorderWidth::Thin),
    }
    /// The measures of the `Spinner` widget.
    spinner: SpinnerMetrics {
        /// Default diameter.
        size: Space = Space::Step(Spacing::S7),
        /// One full revolution of the brightness sweep.
        period: Motion = Motion::Time(Duration::from_millis(900)),
        /// How many dots make the ring.
        dots: usize = 8,
        /// Dot radius as a fraction of the ring radius.
        dot_frac: f64 = 0.16,
        /// Minimum dot alpha (so trailing dots stay faintly visible).
        min_alpha: f32 = 0.18,
        /// A dot's halo — a step; `glow` adapts it.
        glow_radius: Space = Space::Step(Spacing::S2),
        /// The halo's share of its step: today's 6 px, where `sm` is 8 px.
        glow: f32 = 6.0 / 8.0,
        /// The halo's strength at full brightness.
        glow_intensity: f32 = 0.12,
    }
    /// The measures of the `StatusDot` widget.
    status_dot: StatusDotMetrics {
        /// **Dot diameter, as a share of the text it sits with** — 9px at the default 15px font. A
        /// share of the font rather than a pixel count, so the dot follows a font change and a size
        /// variant: a caption-sized row (or an `Avatar` badge) gets a smaller dot instead of one
        /// that covers what it marks.
        size: SizeToken = SizeToken::Em(0.6),
        /// Glow spread radius.
        glow_radius: Space = Space::Step(Spacing::S2),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 8 px, where `hairline` is 1 px.
        glow: f32 = 1.0,
        /// Glow intensity for active states.
        glow_intensity: f32 = 0.18,
        /// How much of the muted colour `DotStatus::Dim` keeps — this widget's own measure, as the
        /// glow numbers above are: a share of the muted colour's own opacity, so it follows the
        /// theme's muted.
        dim_share: f32 = 0.45,
    }
    /// The measures of the `Surface` widget.
    surface: SurfaceMetrics {
        /// How much of the theme's corner radius an outline keeps — this widget's own measure: a
        /// frame round a few small marks reads as a rectangle, where the chips' full radius would
        /// make it a pill.
        outline_radius_share: f32 = 0.5,
    }
    /// The measures of the `Tabs` widget.
    tabs: TabsMetrics {
        /// Gap between tabs.
        tab_gap: BySize<Space> = BySize::each(
            Space::Step(Spacing::S0_5),
            Space::Step(Spacing::S0_5),
            Space::Step(Spacing::S1_5),
            Space::Step(Spacing::S1_5),
            Space::Step(Spacing::S0_5),
        ),
        /// Underline thickness.
        underline_height: BySize<BorderToken> = BySize::each(
            BorderToken::Step(BorderWidth::Thin),
            BorderToken::Step(BorderWidth::Thin),
            BorderToken::Step(BorderWidth::Medium),
            BorderToken::Step(BorderWidth::Medium),
            BorderToken::Step(BorderWidth::Thin),
        ),
        /// Gap between a tab's content and its underline. Reserved as a bottom margin on the tabs,
        /// so the strip measures to "the tallest tab + the underline band" without either the
        /// widget or the caller computing a height.
        underline_gap: BySize<BorderToken> = BySize::each(
            BorderToken::Step(BorderWidth::Thin),
            BorderToken::Step(BorderWidth::Thin),
            BorderToken::Step(BorderWidth::Medium),
            BorderToken::Step(BorderWidth::Medium),
            BorderToken::Step(BorderWidth::Thin),
        ),
        /// The underline sliding between tabs. A step of `[motion]`, or a time with its unit.
        anim_duration: Motion = Motion::Step(Speed::Fast),
        /// Underline glow radius.
        glow_radius: Space = Space::Step(Spacing::S3),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 12 px, where `hairline` is 1 px.
        glow: f32 = 1.0,
        /// Underline glow intensity.
        glow_intensity: f32 = 0.12,
    }
    /// The measures of the `Tag` widget.
    tag: TagMetrics {
        /// Horizontal inner padding — generous, so the chip has breathing room.
        padding_x: Space = Space::Step(Spacing::S3),
        /// Vertical inner padding — tight, to keep the pill slim.
        padding_y: Space = Space::Step(Spacing::S1),
        /// Gap between segments (holds the divider).
        segment_gap: Space = Space::Step(Spacing::S3),
        /// Rest-glow spread radius — the pill's share of the theme rest halo.
        glow_radius: Space = Space::Step(Spacing::S2),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 8 px, where `hairline` is 1 px.
        glow: f32 = 1.0,
        /// Gap between a leading slot and its label, within a segment.
        slot_gap: Space = Space::Step(Spacing::S1_5),
        /// The chip's text step.
        font_size: TextToken = TextToken::Step(TextSize::Xs),
        /// Vertical inset of a segment divider as a fraction of the chip height.
        divider_inset_frac: f64 = 0.18,
    }
    /// The measures of the terminal a pane (or a dock) shows.
    terminal: TerminalMetrics {
        /// The air between the frame the terminal sits in and its text, every side — the
        /// terminal's own: a pane is only its frame. `[appearance.terminal] padding` overrides it.
        padding: Space = Space::Step(Spacing::S1),
    }
    /// The measures of the `Toast` widget.
    toast: ToastMetrics {
        /// The leading icon's size (it sits on the title line).
        icon_size: SizeToken = SizeToken::Step(Size::S4),
        /// Rest-glow spread radius — the card's share of the theme rest halo. A
        /// touch wider than the small controls (12): the toast is a card-sized surface
        /// and a tight halo read visibly weaker beside them (user-reported).
        glow_radius: Space = Space::Step(Spacing::S4),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 14 px, where `lg` is 16 px.
        glow: f32 = 14.0 / 16.0,
        /// Default card width.
        default_width: SizeToken = SizeToken::Step(Size::S80),
        /// Countdown bar thickness. A hairline the card owns, like its bracket frame — thin
        /// enough to read as a timer rather than a second control.
        progress_height: BorderToken = BorderToken::Step(BorderWidth::Thick),
        /// **How many visible steps the countdown bar empties in.** Each step is one timed wake, so
        /// a toast costs this many frames over its whole life instead of one every refresh; at a
        /// hairline's width the steps read as a steady drain.
        countdown_steps: f32 = 24.0,
        /// Gap between stacked toasts.
        default_gap: Space = Space::Step(Spacing::S2_5),
        /// Inset from the viewport edges.
        default_margin: Space = Space::Step(Spacing::S4),
        /// The flash when the toast arrives.
        flash: f32 = 0.4,
    }
    /// The measures of the `Toggle` widget.
    toggle: ToggleMetrics {
        /// Track width, one size per variant.
        track_width: BySize<SizeToken> = BySize::each(
            SizeToken::Step(Size::S5),
            SizeToken::Step(Size::S5),
            SizeToken::Step(Size::S10),
            SizeToken::Step(Size::S11),
            SizeToken::Step(Size::S4),
        ),
        /// Track height, one size per variant; also drives the pill radius.
        track_height: BySize<SizeToken> = BySize::each(
            SizeToken::Step(Size::S3),
            SizeToken::Step(Size::S3),
            SizeToken::Step(Size::S5),
            SizeToken::Step(Size::S6),
            SizeToken::Step(Size::S2_5),
        ),
        /// Gap between the knob and the track edge.
        knob_padding: BySize<Space> = BySize::each(
            Space::Step(Spacing::Px),
            Space::Step(Spacing::Px),
            Space::Step(Spacing::S0_5),
            Space::Step(Spacing::S0_5),
            Space::Step(Spacing::Px),
        ),
        /// A full off↔on slide. A step of `[motion]`, or a time with its unit.
        anim_duration: Motion = Motion::Step(Speed::Fast),
        /// On-state glow spread radius.
        glow_radius: Space = Space::Step(Spacing::S4),
        /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
        /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
        /// 16 px, where `hairline` is 1 px.
        glow: f32 = 1.0,
        /// The knob's own halo, as a share of the toggle's glow (`glow_radius` × `glow`).
        knob_glow: f32 = 0.6,
        /// On-state glow peak intensity.
        glow_intensity: f32 = 0.09,
        /// The press flash.
        flash: f32 = 0.6,
        /// The knob's halo strength, as a share of `glow_intensity`.
        knob_glow_intensity: f32 = 1.5,
    }
}
