//! [`Row`](super::Row) at runtime: how it reads its state, answers events and draws itself.

use super::*;

/// **What the row reads to draw itself**, read once per hook from its state and the theme, so the
/// frame, the colour around its content and what it draws over them agree on one reading.
struct RowLook {
    disabled: bool,
    active: bool,
    accent: Color,
    glow: Color,
    foreground: Color,
    muted: Color,
    ctrl_radius: f32,
    ia: heca_theme::theme::InteractionAlphas,
    selected_bg: Color,
    previous_bg: Color,
    b: Rectangle,
}

impl Row {
    fn look(&self, cx: &PaintCx) -> RowLook {
        let t = cx.theme();
        RowLook {
            disabled: self.base.disabled.get_untracked(),
            active: self.active.get_untracked(),
            accent: cx.accent(),
            glow: t.colors.glow,
            foreground: t.colors.foreground,
            muted: t.colors.muted,
            ctrl_radius: t.control_radius(),
            ia: t.colors.interaction,
            selected_bg: t.colors.effective_selected_background(),
            previous_bg: t.colors.effective_previous_background(),
            b: self.base.bounds,
        }
    }
}

impl Component for Row {
    /// **A row is the thing a cursor lands on**, so it answers this: the nav signal it already
    /// holds is what its look is bound to. A grid moving a cursor over rows lights the one it is on
    /// through this, and the caller connects nothing.
    fn set_selected(&self, on: bool) -> bool {
        use heca_reactive::{SignalGet as _, SignalUpdate as _};
        if self.nav.get_untracked() != on {
            self.nav.set(on);
        }
        true
    }

    /// The navigation cursor is "the current one" for this list, so an enclosing scroll region
    /// keeps it in view — the keyboard half of scrolling, without the host wiring it per list.
    ///
    /// **Unless the cursor was put here by the mouse** — see [`reveal_when`](Row::reveal_when).
    fn wants_visible(&self) -> bool {
        let cursor = self.nav.get_untracked() || self.base.focused_by_keyboard();
        cursor && self.reveal.is_none_or(|r| r.get_untracked())
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        let RowLook {
            disabled,
            active,
            accent,
            glow: glow_c,
            foreground,
            ctrl_radius,
            ia,
            selected_bg,
            previous_bg,
            b,
            ..
        } = self.look(cx);

        // Persistent background (e.g. a state tint) under the interactive overlay.
        // A FILLED row (a list/pane card) without an explicit `.glow(..)` falls
        // back to the theme rest glow (`PaintCx::rest_glow`), so cards honor the
        // `glow_size` setting at rest; an unfilled row stays surface-less and flat.
        let s = &self.base.style;
        // A background or radius set by hand wins over the variant's.
        let fill = s
            .visual
            .fill_in(cx.theme())
            .or_else(|| self.variant.fill(cx.theme()));
        let radius = self.base.corner(cx.theme());
        let active_fill = active
            .then(|| self.variant.active_fill(cx.theme()))
            .flatten();
        // An active card takes the selected colour over its whole box, in place of its rest fill.
        let fill = active_fill.or(fill);
        if let (Some(fill), None) = (fill, s.visual.glow) {
            cx.rect(
                b,
                fill,
                cx.style_border(&self.base),
                radius,
                cx.rest_glow(cx.theme().colors.active_glow_radius * metrics().row.glow),
            );
        } else {
            cx.paint_base(&self.base);
        }

        // Selection pill: tinted when active, faint on hover. Inset so its rounded corners never
        // contend with a rounded container's — but never past this row's own padding, or the pill
        // would be shorter than the content it is highlighting (`Base::highlight_rect`).
        let sel = self.base.highlight_rect(f64::from(
            metrics().row.selection_inset.resolve(self.base.font),
        ));
        let sel_radius = ctrl_radius.min((sel.size.h / 2.0) as f32);
        // Without an explicit override, derive the highlight from the row's own fill
        // so state-tinted rows stay in-family. With an explicit `highlight`, use the
        // lighter Item-style accent wash instead of a heavy same-hue tint.
        let highlight_base = self.highlight.or(fill);
        // The theme owns this history highlight, including its opacity. It is independent of
        // hover, and yields to the active state so the current pane keeps its quiet outline.
        if self.previous.get_untracked() && !active {
            cx.rect(
                sel,
                self.previous_tint
                    .or_else(|| self.variant.previous_tint(cx.theme()))
                    .unwrap_or(previous_bg),
                None,
                sel_radius,
                None,
            );
        }
        // A look whose active state fills its box (a `Filled` card) needs no selection pill inside.
        if active && active_fill.is_none() {
            // Selection stays quiet behind content. The stronger glowing navigation ring below
            // still identifies the keyboard cursor when it coincides with the selected row.
            let hue = self.highlight.unwrap_or(selected_bg);
            cx.rect(
                sel,
                hue.with_alpha(ia.row_active_fill),
                cx.mark(
                    &self.base,
                    Edge::Selection,
                    self.highlight
                        .unwrap_or(accent)
                        .with_alpha(ia.row_active_border),
                ),
                sel_radius,
                None,
            );
        } else if self.base.hovered() && self.cursor_look != CursorLook::Pill {
            let c = if let Some(highlight) = self.highlight {
                highlight.with_alpha(ia.row_hover_fill)
            } else {
                highlight_base
                    .map(|h| h.with_alpha(ia.row_hover_tint))
                    .unwrap_or(foreground.with_alpha(ia.row_hover_fill))
            };
            cx.rect(sel, c, None, sel_radius, None);
        }

        // Nav-cursor outline: a **distinct-colored** border marking the j/k/arrow cursor. Drawn
        // ALWAYS when nav — even on the active row — so the cursor stays visible when it coincides
        // with the active pill.
        //
        // A stronger glowing ring, without another fill: navigation remains distinct from the
        // quiet selected outline, including when both point at this row.
        //
        // Drawn ALWAYS when nav — even on the active row — for the same reason. **Except while the
        // row asks for attention**: the flash's border is then the row's border, and a cursor ring
        // inside it drew a second, blue outline under the warning one. It comes back as soon as the
        // flash stops asking.
        if self.nav.get_untracked() && crate::flash::attention(&self.base).is_none() {
            match self.border_width {
                // A menu's chosen entry: the whole row, its edge, and a short bar at the leading edge.
                // A disabled entry cannot be chosen, so it never wears it.
                _ if self.cursor_look == CursorLook::Pill && disabled => {}
                _ if self.cursor_look == CursorLook::Pill => {
                    let edge = cx.edge(
                        &self.base,
                        Edge::Theme,
                        accent.with_alpha(ia.panel_row_border),
                    );
                    cx.rect(
                        b,
                        accent.with_alpha(ia.panel_row_fill),
                        edge,
                        ctrl_radius,
                        None,
                    );
                    // Per-widget border width, intended: this mark's own weight.
                    let bar = Rectangle::new(
                        Point::new(b.loc.x, b.loc.y + b.size.h * metrics().row.pill_bar_from),
                        Size::new(
                            f64::from(metrics().row.pill_bar_width.resolve(self.base.font)),
                            b.size.h * metrics().row.pill_bar_frac,
                        ),
                    );
                    cx.rect(
                        bar,
                        accent,
                        None,
                        metrics().row.pill_bar_radius.resolve(self.base.font),
                        None,
                    );
                }
                // The fill alone marks the cursor, at the theme's stronger `nav_fill`.
                _ if self.cursor_look == CursorLook::Fill => cx.rect(
                    sel,
                    selected_bg.with_alpha(ia.nav_fill),
                    None,
                    sel_radius,
                    None,
                ),
                // The theme's ring, drawn over whatever the row already shows.
                None => cx.rect(
                    sel,
                    accent.with_alpha(0),
                    cx.mark(
                        &self.base,
                        Edge::Measured(ring_width),
                        accent.with_alpha(ia.nav_outline),
                    ),
                    sel_radius,
                    Some(Glow {
                        color: glow_c,
                        // Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.
                        radius: metrics().row.selection_glow_radius.resolve(self.base.font)
                            * metrics().row.selection_glow,
                        intensity: metrics().row.selection_glow_intensity,
                    }),
                ),
                // A flat line of the given width at half the ring's strength, over the selection's
                // fill: the selection is the only thing marked.
                Some(width) => cx.rect(
                    sel,
                    selected_bg.with_alpha(ia.row_active_fill),
                    cx.mark(
                        &self.base,
                        Edge::Token(width),
                        accent.with_alpha(ia.nav_outline / 2),
                    ),
                    sel_radius,
                    None,
                ),
            }
        }

        // Active indicator.
        if active {
            match self.marker {
                ActiveMarker::Bar => {
                    let bar_h = b.size.h * metrics().row.bar_frac;
                    let bar_y = b.loc.y + (b.size.h - bar_h) / 2.0;
                    // The bar (and its glow) follow the highlight hue too.
                    let bar_c = highlight_base.map(|h| h.with_alpha(255)).unwrap_or(accent);
                    let bar_glow = highlight_base.map(|h| h.with_alpha(255)).unwrap_or(glow_c);
                    cx.rect(
                        Rectangle::new(
                            Point::new(b.loc.x, bar_y),
                            Size::new(
                                f64::from(metrics().row.bar_width.resolve(self.base.font)),
                                bar_h,
                            ),
                        ),
                        bar_c,
                        None,
                        (f64::from(metrics().row.bar_width.resolve(self.base.font)) / 2.0) as f32,
                        Some(Glow {
                            color: bar_glow,
                            // Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.
                            radius: metrics().row.bar_glow_radius.resolve(self.base.font)
                                * metrics().row.bar_glow,
                            intensity: metrics().row.bar_glow_intensity,
                        }),
                    );
                }
                ActiveMarker::Check => {
                    let pip_x = b.loc.x
                        + f64::from(metrics().row.check_gutter.resolve(self.base.font)) / 2.0
                        - f64::from(metrics().row.check_size.resolve(self.base.font)) / 2.0;
                    let pip_y = b.loc.y
                        + (b.size.h - f64::from(metrics().row.check_size.resolve(self.base.font)))
                            / 2.0;
                    cx.rect(
                        Rectangle::new(
                            Point::new(pip_x, pip_y),
                            Size::new(
                                f64::from(metrics().row.check_size.resolve(self.base.font)),
                                f64::from(metrics().row.check_size.resolve(self.base.font)),
                            ),
                        ),
                        highlight_base.map(|h| h.with_alpha(255)).unwrap_or(accent),
                        None,
                        (f64::from(metrics().row.check_size.resolve(self.base.font)) / 2.0) as f32,
                        None,
                    );
                }
                ActiveMarker::None => {}
            }
        }
    }

    /// Selection is carried by the frame; content keeps the readable theme foreground. Explicit
    /// child colours and the fills inside brand artwork remain their own.
    ///
    /// A menu's entries read quiet until chosen: the row's own colour (its tone, or the theme's
    /// text) muted towards the theme's, full on the chosen one, dimmest when disabled.
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        let RowLook {
            disabled,
            foreground,
            muted,
            ia,
            ..
        } = self.look(cx);
        let content = match self.cursor_look {
            CursorLook::Pill => {
                let own = cx.content_color().unwrap_or(foreground);
                if disabled {
                    muted.with_alpha(ia.menu_shortcut_dim)
                } else if self.nav.get_untracked() {
                    own
                } else {
                    muted.lerp(own, metrics().row.pill_idle_text)
                }
            }
            _ => foreground,
        };
        cx.with_content_color(content, children);
    }

    fn paint_over(&self, cx: &mut PaintCx) {
        let RowLook { ctrl_radius, b, .. } = self.look(cx);
        // "Needs attention" pulse — a glowing colored border over the row,
        // intensity following the current pulse. Painted last so it reads over
        // the content/selection.
        let attn = self.attention.amount();
        if attn > 0.0 {
            let c = self
                .attention_color
                .unwrap_or_else(|| cx.theme().colors.warning);
            let radius = ctrl_radius.min((b.size.h / 2.0) as f32);
            cx.rect(
                b,
                c.with_alpha((metrics().row.attention_fill_alpha * attn) as u8),
                cx.edge(
                    &self.base,
                    Edge::Selection,
                    c.with_alpha((metrics().row.attention_border_alpha * attn) as u8),
                ),
                radius,
                Some(Glow {
                    color: c,
                    radius: cx.theme().colors.active_glow_radius * metrics().row.attention_glow,
                    intensity: attn,
                }),
            );
        }
    }

    fn is_control(&self) -> bool {
        true
    }

    // syntax-ok: kept until this widget follows its values through the library
    fn advance(&mut self, dt: f32) -> bool {
        // Consume a host attention request (rising edge): fire the pulse + reset
        // the signal so each `true` triggers exactly one sequence.
        if let Some(req) = self.attention_req
            && req.get_untracked()
        {
            self.attention.trigger(ATTENTION_PULSES);
            req.set(false);
        }
        let animating = self.attention.tick(dt);
        // Damage our own rect (which contains our content) so the attention pulse doesn't force a
        // full redraw.
        if animating {
            self.base.mark_needs_paint();
        }
        animating
    }
}
