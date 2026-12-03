//! The button's runtime: how it measures, paints every variant, answers the
//! pointer and keyboard, and eases its hover each frame.

use super::*;
use crate::color::Color;
use crate::component::Edge;
use crate::component::{Component, PaintCx};
use crate::layout::metrics;
use crate::scene::{Border, Glow};
use crate::style::Space;
use crate::style::SpaceExt as _;
use crate::widgets::Label;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::SignalGet;

impl Button {
    /// **The left and right padding** — the theme's step plus a character of room for words, the
    /// plain step round an icon shown alone.
    pub(super) fn padding_x_for(icon_only: bool) -> Space {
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
    /// theme-derived color for this frame, and unstyled children ([`Label`]/[`Icon`](crate::widgets::Icon)) inherit it
    /// (see [`PaintCx::with_content_color`]). Because the button repaints every frame while its
    /// hover progress eases, the value changes per frame and the content animates with it — with
    /// no knowledge of hover, and no per-child wiring. A child with its own color keeps it.
    ///
    /// A disabled button fades the content to `muted` — the one universal, theme-driven "inactive"
    /// cue that reads on every variant, including transparent Ghost/Link where a scrim would not.
    fn content_color(&self, tones: &Tones) -> Color {
        if tones.disabled {
            return tones
                .muted
                .with_alpha((metrics().control.disabled_content_alpha * 255.0).round() as u8);
        }
        let p = tones.p;
        match self.variant {
            ButtonVariant::Primary => tones.accent.lerp(tones.on_accent, p),
            ButtonVariant::Destructive => tones.danger.lerp(tones.on_danger, p),
            ButtonVariant::Secondary => tones.foreground,
            ButtonVariant::Outline => tones.muted.lerp(tones.accent, p),
            ButtonVariant::Ghost => tones.muted.lerp(tones.foreground, p),
            // Color stays constant on hover; press flashes the TEXT (no bg).
            ButtonVariant::Link => tones.accent.lerp(
                tones.foreground,
                self.base.press_amount() * metrics().button.link_flash_mix,
            ),
        }
    }

    /// **The colours this button is drawn in now** — read once from the theme and its state, so
    /// its own paint, the colour its content inherits and what it draws over the content agree.
    fn tones(&self, cx: &PaintCx) -> Tones {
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
        let disabled = self.base.disabled.get_untracked();
        let p = if disabled {
            0.0
        } else {
            self.hover.get().clamp(0.0, 1.0)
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
        } else if self.dangerous {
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
            radius: self.base.corner(t),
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
    /// Its own [`icon_only`](Self::icon_only), reachable through `dyn Component` so a container
    /// short of room can ask without knowing what its children are.
    /// A container styling a row as one group hands its variant down; a button that was given its
    /// own keeps it, which is what lets a quiet toolbar still have a destructive button in it.
    fn set_variant(&mut self, variant: ButtonVariant) {
        // **A named variant is the whole look, frame included, and a container does not take it
        // away.** A destructive button in a quiet row is the only framed one, and that is the
        // style speaking: danger is boxed. Handing it the row's chrome and leaving it only the hue
        // was tried and rejected — the variant is what the button looks like, not a colour a
        // parent may restyle.
        if self.variant == ButtonVariant::default() {
            self.variant = variant;
        }
    }

    fn set_icon_only(&mut self, on: bool) {
        let on = on && self.glyph.is_some();
        if self.icon_only == on {
            return;
        }
        self.icon_only = on;
        self.authored_style_mut().layout.padding_x = Some(Self::padding_x_for(on));
        if on {
            // **Showing only an icon, it says it cannot give way** — CSS `flex-shrink: 0`.
            //
            // A row shares out a shortfall among whatever will take it, and a button carrying
            // words can take some: its [`Label`] ellipses. One down to its icon has nothing left
            // to give, so shrinking it only eats the control itself — the box narrows around a
            // glyph that does not, and what is left is a sliver too thin to click.
            //
            // ⚠️ **It only ever tightens.** A container may have its own reason to hold a
            // *worded* button rigid — [`ButtonGroup`](crate::widgets::ButtonGroup) does — so
            // words coming back never write the relaxed value over that declaration.
            self.authored_style_mut().layout.flex_shrink = Some(0.0);
            // ⚠️ **Taken out of the tree, not hidden inside it.**
            //
            // `display: none` on the label leaves the button's box answered differently by the two
            // passes taffy makes — it reported its full height and was then placed as though it had
            // almost none, so the button (and anything holding it) sat low and hung out of its row.
            // Reproduced with a plain `Flex` holding one icon-only button, which is how it was found
            // A child that is not there has no such disagreement.
            self.base.children.retain(|c| c.text_summary().is_none());
        } else if !self.label.is_empty() {
            self.base.children.push(crate::WidgetModel::new(
                Label::new(self.label.clone()).font_weight(crate::style::FontWeight::Bold),
            ));
        }
        // **Its words, on hover, only while they are not on screen** — a button showing its icon
        // alone says what it does when the pointer rests on it; with its words back it has nothing
        // to add. A tooltip written by hand is left alone either way.
        use crate::widgets::tooltip::Tip;
        let automatic = self.base.tooltip.as_ref().map(Tip::is_automatic);
        match (automatic, on) {
            (None, true) if !self.label.is_empty() => {
                self.base.tooltip = Some(Tip::hidden_words(self.label.clone()))
            }
            (Some(true), false) => self.base.tooltip = None,
            _ => {}
        }
        self.remeasure();
    }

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

    /// The composed content paints itself under the button's state colour — see
    /// [`content_color`](Self::content_color).
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        let color = self.content_color(&self.tones(cx));
        cx.with_content_color(color, children);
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

    fn is_control(&self) -> bool {
        true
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
