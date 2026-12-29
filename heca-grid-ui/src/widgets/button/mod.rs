//! [`Button`] — an interactive surface whose look is driven by a [`ButtonVariant`]
//! and the shared [`WidgetSize`](crate::style::WidgetSize) (GridCN/shadcn model),
//! with an **animated** hover that differs per variant:
//!
//! | Variant | Hover behavior |
//! |---------|----------------|
//! | Primary (default) | solid border + accent fill that **sweeps bottom→top** with a glow |
//! | Secondary | subtle `muted` fill + `muted` border (theme-consistent — never rides on
//! `surface`); both firm toward `foreground` on hover (no extra hover glow) |
//! | Destructive | like default but red, **fades in** (no sweep) |
//! | Outline | dim border → accent, faint fill + glow |
//! | Ghost | no border/bg at rest → **opaque bg + border fade in**, glowing with the fade |
//! | Link | text only → **underline** appears |
//!
//! The hover amount moves through the library's [`Transition`](crate::Transition). Glow and border
//! are toggleable (`.glow(bool)`, `.bordered(bool)`).
//!
//! **Rest glow.** Every bordered variant (Primary / Secondary / Destructive / Outline)
//! carries a faint theme-driven halo **at rest** — intensity from
//! `interaction.control_rest_glow`, tone from the variant (danger for Destructive) —
//! so the control shows the neon identity before any hover/focus and the `glow_size`
//! setting visibly scales it. Ghost/Link are surface-less at rest (nothing to halo);
//! Ghost's fading-in hover surface glows with it. Disabled controls never halo.
//!
//! **Disabled look.** When `disabled`, a button drops its vivid accent/danger chrome to the theme
//! `muted` tone and draws its label in `muted` at a reduced alpha
//! (`widgets.control.disabled_content_alpha`). This reads clearly as inactive on **every** variant
//! — including the transparent Ghost/Link, where a background scrim would be invisible — and is
//! fully theme-driven (no hardcoded colours). Disabled buttons are also inert and unfocusable.

use crate::builders::{LayoutExt, Parent};
use crate::color::Color;
use crate::component::{Base, Component, Edge, PaintCx};
use crate::layout::metrics;
use crate::scene::{Border, Glow};
use crate::style::{Space, SpaceExt as _};
use crate::widgets::Glyph;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::SignalGet;

mod builders;

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.
/// Visual variant of a [`Button`] (GridCN/shadcn set).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum ButtonVariant {
    /// Accent border; fill sweeps in from the bottom on hover.
    #[default]
    Primary,
    /// Muted surface; border firms up on hover (no glow).
    Secondary,
    /// Danger colors; fades in on hover.
    Destructive,
    /// Dim outline that brightens to accent on hover.
    Outline,
    /// No chrome until hover (bg + border fade in).
    Ghost,
    /// Text only; underline appears on hover.
    Link,
}

fn alpha(p: f32) -> u8 {
    (p.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A clickable button. Its look comes from its [`ButtonVariant`]; its **content is composed from
/// child components**, not drawn by the button.
///
/// # Content is children
/// The button paints only its own *chrome* (fill, border, hover sweep, press flash, focus ring —
/// all from the [`Theme`](crate::theme::Theme)) and lets the layout engine place its children,
/// which paint themselves. So a button can hold anything: a label, an icon + a label, or an
/// arbitrary tree.
///
/// ```ignore
/// Button::destructive("Delete").icon(Glyph::Trash)   // sugar → children [Icon, Label]
///
/// Button::new()                                     // arbitrary tree, any depth
///     .variant(ButtonVariant::Destructive)
///     .child(Flex::column().gap(4.0)
///         .child(Flex::row().gap(6.0)
///             .child(Icon::new(Glyph::Trash))
///             .child(Label::new("Delete")))
///         .child(Label::new("Ctrl+D")))
/// ```
///
/// The convenience forms are **sugar that builds those same children at construction time** —
/// there is no separate "simple mode": one child vector, one layout, one paint path. This is what
/// makes the button [`ViewNode`](heca_view::ViewNode)-realizable (the host mapper attaches the
/// node's children here) and extensible by composition rather than by adding hand-drawn extras.
///
/// # Size and color come from the tree, not from arithmetic
/// - **Size**: the button does not compute its width. It hugs its content (`Auto` + padding), so
///   taffy measures whatever it holds — at any depth. The [size variant](LayoutExt::size) cascades
///   to the content automatically (see
///   [`Layout::size_explicit`](crate::style::Layout::size_explicit)).
/// - **Color**: the button publishes one state-derived color per frame via
///   [`PaintCx::with_content_color`](crate::component::PaintCx::with_content_color), and unstyled
///   children ([`Label`](crate::widgets::Label), [`Icon`](crate::widgets::Icon)) pick it up. That
///   is how composed content animates with the hover sweep and fades when disabled, while a child
///   with its own color (e.g. `Badge::danger`) keeps it.
///
/// # One control, one target
/// The button is a single click target and — via
/// [`BaseFields::focus_barrier`](crate::component::BaseFields::focus_barrier) — a single Tab stop,
/// whatever it contains. An interactive child would render but never receive its own clicks or
/// focus.
///
/// **Disabled look.** When `disabled`, the chrome drops to the theme `muted` tone and the content
/// color fades to `muted` at `widgets.control.disabled_content_alpha`, which reads on every variant
/// — including the transparent Ghost/Link, where a background scrim would be invisible.
pub struct Button {
    base: Base,
    variant: ButtonVariant,
    show_glow: bool,
    show_border: bool,
    /// The hover amount, 0.0 (rest) → 1.0 (hovered), moving to each new state. The *state* is
    /// [`Base::hovered`](crate::component::Base::hovered), kept by the pointer router; this is
    /// only how far the visual has moved toward it.
    hover: crate::Animated<f32>,
    /// **Held on** — a toggled *status*, not a transient hover. See [`current`](Self::current).
    active: bool,
    /// **Asked to show only its icon** — see [`icon_only`](Self::icon_only). It shows only its icon
    /// while this is on *and* it has one ([`has_icon`](Self::has_icon)).
    icon_only: heca_reactive::Signal<bool>,
    /// Whether [`icon`](Self::icon) has given it an icon — a button with none keeps its words.
    has_icon: heca_reactive::Signal<bool>,
    /// **The words, kept whether or not they are being shown.** Held here rather than read back out
    /// of the children, because showing only the icon **removes** the label from the tree — see
    /// [`icon_only`](Self::icon_only).
    label: crate::builders::LiveValue<String>,
    /// Whether it was given a variant of its own, which a group's does not replace.
    named_variant: bool,
    /// **The glyph its icon shows**, once [`icon`](Self::icon) has given it one — the icon follows
    /// it, so saying `.icon(..)` again changes the icon rather than adding a second. A container
    /// asks it what a button *is* without taking its content apart —
    /// [`ButtonGroup`](crate::widgets::ButtonGroup) does, to build the row a collapsed button
    /// becomes.
    glyph: Option<heca_reactive::Signal<Glyph>>,
}

/// Content is children: `.child(..)` appends any component (sugar like [`Button::new`] /
/// [`Button::icon`] builds those same children).
impl Parent for Button {}

impl Button {
    /// **What showing only the icon changes**, declared once and followed: the button becomes
    /// square (the horizontal room a `Button` reserves exists for text), and it stops giving way.
    fn icon_only_look(mut self) -> Self {
        let shows = self.shows_icon_only();
        // **Showing only an icon, it says it cannot give way** — CSS `flex-shrink: 0`.
        //
        // A row shares out a shortfall among whatever will take it, and a button carrying words
        // can take some: its [`Label`] ellipses. One down to its icon has nothing left to give, so
        // shrinking it only eats the control itself — the box narrows around a glyph that does
        // not, and what is left is a sliver too thin to click.
        //
        // ⚠️ **It only ever tightens.** A container may have its own reason to hold a *worded*
        // button rigid — [`ButtonGroup`](crate::widgets::ButtonGroup) does — so words coming back
        // never write the relaxed value over that declaration.
        crate::builders::set_layout_value(
            &mut self,
            crate::builders::LayoutField::Rigid,
            shows,
            |layout, rigid| {
                if rigid {
                    layout.flex_shrink = Some(0.0);
                }
            },
        );
        self.padding_x(move || Self::padding_x_for(shows()))
    }

    /// **Whether it is showing only its icon** — asked to, and holding one.
    fn shows_icon_only(&self) -> impl Fn() -> bool + Copy + 'static {
        let (asked, has) = (self.icon_only, self.has_icon);
        move || asked.get() && has.get()
    }

    /// **The left and right padding** — the theme's step plus a character of room for words, the
    /// plain step round an icon shown alone.
    fn padding_x_for(icon_only: bool) -> Space {
        if icon_only {
            Space::Theme(crate::measure!(widgets.button.base_padding))
        } else {
            Space::Theme(crate::measure!(widgets.button.text_padding_x))
        }
    }

    /// Border that eases from semi-opaque (rest) to solid (hover) by `p` — the button's declared
    /// [`Edge::Theme`], built by the one door ([`PaintCx::edge`]), so a width of 0 is no border,
    /// like every other surface.
    fn animated_border(&self, cx: &PaintCx, c: Color, p: f32, rest_border: f32) -> Option<Border> {
        if !self.show_border {
            return None;
        }
        let a = rest_border + (255.0 - rest_border) * p.clamp(0.0, 1.0);
        cx.edge(&self.base, Edge::Theme, c.with_alpha(a.round() as u8))
    }

    /// **The colour the composed content (the children) inherits** — the button's state color.
    ///
    /// The button never draws its content and never touches its children: it publishes one
    /// theme-derived color for this frame, and unstyled children
    /// ([`Label`](crate::widgets::Label) and [`Icon`](crate::widgets::Icon)) inherit it
    /// (see [`PaintCx::with_content_color`]). Because the button repaints every frame while its
    /// hover progress eases, the value changes per frame and the content animates with it — with
    /// no knowledge of hover, and no per-child wiring. A child with its own color keeps it.
    ///
    /// A disabled button fades the content to `muted` — the one universal, theme-driven "inactive"
    /// cue that reads on every variant, including transparent Ghost/Link where a scrim would not.
    fn content_color(variant: ButtonVariant, base: &Base, tones: &Tones) -> Color {
        if tones.disabled {
            return tones
                .muted
                .with_alpha((metrics().control.disabled_content_alpha * 255.0).round() as u8);
        }
        let p = tones.p;
        match variant {
            ButtonVariant::Primary => tones.accent.lerp(tones.on_accent, p),
            ButtonVariant::Destructive => tones.danger.lerp(tones.on_danger, p),
            ButtonVariant::Secondary => tones.foreground,
            ButtonVariant::Outline => tones.muted.lerp(tones.accent, p),
            ButtonVariant::Ghost => tones.muted.lerp(tones.foreground, p),
            // Color stays constant on hover; press flashes the TEXT (no bg).
            ButtonVariant::Link => tones.accent.lerp(
                tones.foreground,
                base.press_amount() * metrics().button.link_flash_mix,
            ),
        }
    }

    /// **The colours this button is drawn in now** — read once from the theme and its state, so
    /// its own paint, the colour its content inherits and what it draws over the content agree.
    fn tones(&self, cx: &PaintCx) -> Tones {
        Self::resolve_tones(self.variant, self.hover, &self.base, cx)
    }

    fn declare_content_ink(&mut self) {
        let (variant, hover) = (self.variant, self.hover);
        self.base.declare_content_style(move |base, cx| {
            let tones = Self::resolve_tones(variant, hover, base, cx);
            crate::component::ContentStyle::new().color(Self::content_color(variant, base, &tones))
        });
    }

    fn resolve_tones(
        variant: ButtonVariant,
        hover: crate::Animated<f32>,
        base: &Base,
        cx: &PaintCx,
    ) -> Tones {
        // **The hue a container published, if it published one** — a button composed inside a
        // severity-toned card follows the card, the way a `Label`'s ink already follows its
        // content colour. `None` unless a container asked, which is everywhere today, so a button
        // on its own is the theme accent exactly as before.
        let accent = cx.accent();
        let tone = cx.published_accent();
        let t = cx.theme();
        // A disabled button never hovers/presses: pin progress to the rest state and strip the
        // vivid accent/danger chrome to `muted` so the whole affordance — border and fill, not
        // just the label — reads as inactive on every variant.
        let disabled = base.disabled.get_untracked();
        let p = if disabled {
            0.0
        } else {
            hover.get().clamp(0.0, 1.0)
        };
        // **Destructive is not re-toned.** Its colour is what the variant *means*, not decoration
        // a parent may restyle — a Delete inside a warning-toned panel is still a Delete. Same
        // reasoning that keeps `Badge::danger` red inside a coloured parent.
        let danger = t.colors.danger;
        // An explicit tone replaces the variant's hue wherever the variant would have used the
        // accent — content, hover wash, held-on frame — without changing which variant this is. A
        // tone the caller set is already in `accent` — `PaintCx::accent` resolved it, the same way
        // it resolves one a container published. Only the variant's own meaning is left to decide
        // here: a dangerous button takes the theme's danger, read at paint, so it follows a reload
        // like every other colour.
        let (accent, danger) = if disabled {
            (t.colors.muted, t.colors.muted)
        } else if variant == ButtonVariant::Destructive {
            (danger, danger)
        } else {
            (accent, danger)
        };
        Tones {
            surface: t.colors.surface,
            accent,
            glow: tone.unwrap_or(t.colors.glow),
            danger,
            foreground: t.colors.foreground,
            muted: t.colors.muted,
            border: t.colors.border,
            radius: base.corner(t),
            // The label on a *filled* button has to contrast with the fill it actually gets, which
            // is the effective hue and not necessarily the theme accent.
            on_accent: t.colors.on(cx.accent()),
            on_danger: t.colors.on(t.colors.danger),
            ia: t.colors.interaction,
            disabled,
            p,
        }
    }

    /// The content box: the bounds minus the horizontal padding — i.e. the strip the children
    /// occupy. Used by the [`Link`](ButtonVariant::Link) underline, which therefore spans the real
    /// content whatever it is, instead of a width faked from a character count.
    fn content_box(&self) -> Rectangle {
        let b = self.base.bounds;
        let pad = self.base.style.layout.pad_left(self.base.font) as f64;
        Rectangle::new(
            Point::new(b.loc.x + pad, b.loc.y),
            Size::new((b.size.w - 2.0 * pad).max(0.0), b.size.h),
        )
    }

    /// A fill rising from the bottom by fraction `p`, with a glow (the
    /// bottom-to-top sweep).
    fn paint_rising_fill(&self, cx: &mut PaintCx, fill: Color, glow: Color, p: f32, radius: f32) {
        let b = self.base.bounds;
        let fh = b.size.h * p as f64;
        let rect = Rectangle::new(
            Point::new(b.loc.x, b.loc.y + b.size.h - fh),
            Size::new(b.size.w, fh),
        );
        let g = self.show_glow.then_some(Glow {
            color: glow,
            radius: (metrics().button.glow_radius.resolve(self.base.font) * metrics().button.glow),
            intensity: metrics().button.glow_intensity,
        });
        cx.rect(rect, fill, None, radius, g);
    }

    /// A thin underline beneath the content, spanning the [content box](Self::content_box).
    fn paint_underline(&self, cx: &mut PaintCx, color: Color) {
        let content = self.content_box();
        let y = content.loc.y + content.size.h / 2.0 + (self.base.font as f64 * 0.5);
        cx.rect(
            Rectangle::new(
                Point::new(content.loc.x, y),
                Size::new(
                    content.size.w,
                    f64::from(
                        metrics().button.underline_width.resolve(self.base.font)
                            * metrics().button.underline_share,
                    ),
                ),
            ),
            color,
            None,
            0.0,
            None,
        );
    }
}

impl Component for Button {
    /// A caller with only a `dyn Component` can press this button — no synthetic keypress, no
    /// focus required, because an addressed call is not an event competing for a target.
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        let tones = self.tones(cx);
        let Tones {
            surface,
            accent,
            glow: glow_c,
            danger,
            foreground,
            muted,
            border: border_c,
            radius,
            ia,
            disabled,
            p,
            ..
        } = tones;
        let b = self.base.bounds;

        // Faint theme-driven REST glow (`PaintCx::rest_glow`) on the bordered
        // variants, so a control carries the neon identity before any hover/focus and
        // the `glow_size` setting visibly scales it at rest. The tone follows
        // the variant (a destructive button halos in `danger`). Ghost/Link are
        // surface-less at rest and Secondary is the deliberately-quiet variant — none
        // of them halo; a disabled control is flat.
        let base_rest = (self.show_glow && !disabled)
            .then(|| {
                cx.rest_glow(
                    metrics().button.rest_glow_radius.resolve(self.base.font)
                        * metrics().button.rest_glow,
                )
            })
            .flatten();
        let rest_i = base_rest.map_or(0.0, |g| g.intensity);
        let rest_glow = |color: Color| base_rest.map(|g| Glow { color, ..g });

        // **Held on**, drawn once beneath whatever the variant draws — so every variant shows the
        // state the same way and a new variant cannot forget it. The tone follows the ambient
        // control tone exactly as `IconButton`'s does, and the border uses `focus_border_width` so
        // a held button stays legible with decorative borders switched off: this is a status cue,
        // not decoration.
        if self.active && !disabled {
            let tone = cx.accent();
            let frame = cx.edge(
                &self.base,
                Edge::Selection,
                tone.with_alpha(ia.control_active_border),
            );
            let g = self.show_glow.then_some(Glow {
                color: glow_c,
                radius: (metrics().button.glow_radius.resolve(self.base.font)
                    * metrics().button.glow),
                intensity: metrics().button.glow_intensity,
            });
            cx.rect(b, tone.with_alpha(ia.control_active_fill), frame, radius, g);
        }

        match self.variant {
            ButtonVariant::Primary => {
                cx.rect(
                    b,
                    surface,
                    self.animated_border(cx, accent, p, ia.control_rest_border as f32),
                    radius,
                    rest_glow(glow_c),
                );
                if p > 0.0 {
                    self.paint_rising_fill(cx, accent, glow_c, p, radius);
                }
            }
            ButtonVariant::Destructive => {
                cx.rect(
                    b,
                    surface,
                    self.animated_border(cx, danger, p, ia.control_rest_border as f32),
                    radius,
                    rest_glow(danger),
                );
                if p > 0.0 {
                    let g = self.show_glow.then_some(Glow {
                        color: danger,
                        radius: (metrics().button.glow_radius.resolve(self.base.font)
                            * metrics().button.glow),
                        intensity: metrics().button.glow_intensity * p,
                    });
                    cx.rect(b, danger.with_alpha(alpha(p)), None, radius, g);
                }
            }
            ButtonVariant::Secondary => {
                // Subtle `muted` fill + `muted` border (both firm toward `foreground` on hover) —
                // a theme-consistent identity. `muted` always contrasts the background and is never
                // equal to `surface`/`border`, unlike the old `surface` fill + `theme.border` border
                // (which vanished on themes where surface≈background or border==surface).
                let bc = muted.lerp(foreground, metrics().button.secondary_border_mix * p);
                cx.rect(
                    b,
                    muted.with_alpha((metrics().button.secondary_fill_alpha * 255.0).round() as u8),
                    self.animated_border(cx, bc, p, ia.control_rest_border as f32),
                    radius,
                    rest_glow(glow_c),
                );
            }
            ButtonVariant::Outline => {
                // Hover: vivid accent border, text → primary (accent), lightest glow.
                // At rest the theme rest-glow carries the halo (tight radius); hover
                // blends both radius and intensity over it as `p` rises.
                let fill = accent.with_alpha(alpha(p * metrics().button.outline_fill_alpha));
                let g = self.show_glow.then_some(Glow {
                    color: glow_c,
                    radius: (metrics().button.rest_glow_radius.resolve(self.base.font)
                        * metrics().button.rest_glow)
                        + ((metrics().button.glow_radius.resolve(self.base.font)
                            * metrics().button.glow)
                            * metrics().button.outline_glow
                            - (metrics().button.rest_glow_radius.resolve(self.base.font)
                                * metrics().button.rest_glow))
                            * p,
                    intensity: (metrics().button.glow_intensity
                        * metrics().button.outline_glow_intensity
                        * p)
                        .max(rest_i),
                });
                let g = g.filter(|g| g.intensity > 0.0);
                cx.rect(
                    b,
                    fill,
                    self.animated_border(
                        cx,
                        muted.lerp(accent, p),
                        p,
                        ia.control_rest_border as f32,
                    ),
                    radius,
                    g,
                );
            }
            ButtonVariant::Ghost => {
                let border = (self.show_border && p > 0.0)
                    .then(|| cx.edge(&self.base, Edge::Theme, border_c.with_alpha(alpha(p))))
                    .flatten();
                // Surface-less at rest (no halo), but the hover surface + border that
                // fade in glow with the fade — like every other hovered control.
                let g = (self.show_glow && !disabled && p > 0.0).then_some(Glow {
                    color: glow_c,
                    radius: (metrics().button.glow_radius.resolve(self.base.font)
                        * metrics().button.glow),
                    intensity: metrics().button.glow_intensity * p,
                });
                cx.rect(b, surface.with_alpha(alpha(p)), border, radius, g);
            }
            // A link draws no surface: its words and the underline over them are all of it.
            ButtonVariant::Link => {}
        }
    }

    /// A link's underline, over its text. No background scrim for the disabled state: it barely
    /// shows on transparent variants (Ghost/Link) and keeps the content's bright hue; the muted
    /// chrome and the faded `muted` content colour (see `content_color`) carry the disabled look on
    /// every variant. Its press flash and focus ring are the framework's, as its variant declares.
    fn paint_over(&self, cx: &mut PaintCx) {
        let Tones { accent, p, .. } = self.tones(cx);
        if matches!(self.variant, ButtonVariant::Link) && p > 0.0 {
            self.paint_underline(cx, accent.with_alpha(alpha(p)));
        }
    }
}

/// The colours a button is drawn in now — see [`Button::tones`].
#[derive(Clone, Copy)]
struct Tones {
    surface: Color,
    accent: Color,
    glow: Color,
    danger: Color,
    foreground: Color,
    muted: Color,
    border: Color,
    radius: f32,
    on_accent: Color,
    on_danger: Color,
    ia: heca_theme::theme::InteractionAlphas,
    disabled: bool,
    /// How far into its hover it is, `0.0`–`1.0`; at rest while disabled.
    p: f32,
}

#[cfg(test)]
mod tests;
