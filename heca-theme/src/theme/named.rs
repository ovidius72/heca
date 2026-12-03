//! **A theme colour by its name** — what a widget writes when it wants a colour that follows the
//! theme (`Surface::new().background(Fill::theme("surface"))`) and what a description's token
//! (`"fill": "surface"`) resolves through.

use super::Theme;
use crate::Color;

use super::widgets::Measure as _;

/// How one of the theme's own measures is read: its pixels in this theme at this font.
type ReadMeasure = fn(&Theme, f32) -> Option<f32>;

impl Theme {
    /// **The colour this theme gives `name`**, the name being the colour's own field (`"surface"`,
    /// `"accent"`, `"border"`, …) — the **effective** colour: one the theme derives when it leaves
    /// it unset (`top_bottom_pane_background`, `selected_background`, …) answers with what it
    /// derives, the same value its `effective_*` method gives. `None` for a name that is not a
    /// colour of the theme, and for an optional colour with nothing to derive from.
    ///
    /// Read at paint, so it is a plain match rather than a walk over the serialized theme; the test
    /// `every_colour_field_answers_to_its_own_name` fails the day a colour is added to the theme
    /// and not here.
    pub fn color_named(&self, name: &str) -> Option<Color> {
        match name {
            "background" => Some(self.background),
            "surface" => Some(self.surface),
            "foreground" => Some(self.foreground),
            "muted" => Some(self.muted),
            "border" => Some(self.border),
            "accent" => Some(self.accent),
            "glow" => Some(self.glow),
            "selected_background" => Some(self.effective_selected_background()),
            "previous_background" => Some(self.effective_previous_background()),
            "workspace_active_background" => Some(self.effective_workspace_active_background()),
            "workspace_previous_background" => Some(self.effective_workspace_previous_background()),
            "card_previous_background" => Some(self.effective_card_previous_background()),
            "danger" => Some(self.danger),
            "success" => Some(self.success),
            "warning" => Some(self.warning),
            "left_sidebar_background" => Some(self.effective_left_sidebar_background()),
            "right_sidebar_background" => Some(self.effective_right_sidebar_background()),
            "top_bottom_pane_background" => Some(self.effective_top_bottom_pane_background()),
            "background_gradient_top" => Some(self.effective_background_gradient_top()),
            "background_gradient_bottom" => Some(self.effective_background_gradient_bottom()),
            "focus_ring" => Some(self.effective_focus_ring()),
            "hint_color" => Some(self.effective_hint_color()),
            "drag_edge_color" => self.drag_edge_color,
            "drag_edge_target_color" => self.drag_edge_target_color,
            "float_background" => Some(self.float_background),
            "pane_border" => Some(self.effective_pane_border()),
            "pane_active_border" => Some(self.effective_pane_active_border()),
            "float_pane_border" => Some(self.float_pane_border),
            "float_focus" => Some(self.float_focus),
            "drag_ghost_bg" => Some(self.drag_ghost_bg),
            "drag_ghost_fg" => Some(self.drag_ghost_fg),
            "drag_source_bg" => Some(self.drag_source_bg),
            "drag_source_border" => Some(self.drag_source_border),
            "drop_target_bg" => Some(self.drop_target_bg),
            "drop_target_border" => Some(self.drop_target_border),
            "drop_insertion" => Some(self.drop_insertion),
            "terminal_foreground" => self.terminal_foreground,
            "terminal_background" => self.terminal_background,
            "terminal_cursor_foreground" => self.terminal_cursor_foreground,
            "terminal_cursor_background" => self.terminal_cursor_background,
            "terminal_cursor_border" => self.terminal_cursor_border,
            "terminal_selection_foreground" => self.terminal_selection_foreground,
            "terminal_selection_background" => self.terminal_selection_background,
            _ => None,
        }
    }
}

impl Theme {
    /// **The measures of the theme itself, outside `[widgets]` — one table, name to reading.**
    /// [`px_named`](Self::px_named) reads a measure through it and the one token parser keeps a
    /// name only when it is here, so a token written with one of these names travels and returns as
    /// itself, and a new theme measure is one line.
    pub const OWN_MEASURES: &'static [(&'static str, ReadMeasure)] = &[
        ("border_radius", |t, font| t.border_radius.px(font, t)),
        // A small control's corner: a share of the surfaces' corner, so it follows the theme's.
        ("control_radius", |t, font| Some(t.control_radius_at(font))),
        // The round corner: a share of the surfaces' corner, held to half the widget's box.
        ("round_radius", |t, font| Some(t.round_radius_at(font))),
        ("border_width", |t, font| t.border_width.px(font, t)),
        ("focus_border_width", |t, font| {
            Some(t.focus_ring_width(font))
        }),
        ("input.padding", |t, font| t.input.padding.px(font, t)),
        ("sidebar_label_font_size", |t, font| {
            t.sidebar_label_font_size.px(font, t)
        }),
        ("sidebar_button_font_size", |t, font| {
            t.sidebar_button_font_size.px(font, t)
        }),
        ("hint_font_size", |t, font| t.hint_font_size.px(font, t)),
    ];

    /// The name of one of the theme's own measures, as [`OWN_MEASURES`](Self::OWN_MEASURES) holds it.
    pub fn own_measure_name(name: &str) -> Option<&'static str> {
        Self::OWN_MEASURES
            .iter()
            .find(|(own, _)| *own == name)
            .map(|(own, _)| *own)
    }

    /// **The measure `name` at each size variant, at `font_px`** — a widget measure written per
    /// size ([`BySize`](super::BySize)) gives each size its own; every other measure is the same at
    /// all of them. What a widget laid out at a size reads ([`Token::resolve_by_size`]).
    ///
    /// [`Token::resolve_by_size`]: super::Token::resolve_by_size
    pub fn px_named_by_size(&self, name: &str, font_px: f32) -> Option<super::BySize<f32>> {
        match name.strip_prefix("widgets.") {
            Some(field) => self.widgets.measure_named(field)?.px_by_size(font_px, self),
            None => self.px_named(name, font_px).map(super::BySize::all),
        }
    }

    /// **The pixels this theme gives the measure `name`, at `font_px`** — one of its widget
    /// measures, a step resolved at that font (`"widgets.panel.padding"`), one of its own
    /// ([`OWN_MEASURES`](Self::OWN_MEASURES)), or any number [`number_named`](Self::number_named)
    /// answers. What [`Token::theme`](super::Token::theme) reads when it is laid out.
    pub fn px_named(&self, name: &str, font_px: f32) -> Option<f32> {
        if let Some(field) = name.strip_prefix("widgets.") {
            return self.widgets.measure_named(field)?.px(font_px, self);
        }
        if let Some(field) = name.strip_prefix("spacing.") {
            use super::Scale as _;
            return super::Spacing::named(field)
                .map(|step| self.spacing.px(step, self.root_font()));
        }
        match Self::OWN_MEASURES.iter().find(|(own, _)| *own == name) {
            Some((_, read)) => read(self, font_px),
            None => self.number_named(name),
        }
    }

    /// **The number this theme gives `name`** — a share it holds (`"focus_border_share"`,
    /// `"active_glow_strength"`), or one of its groups' (`"input.suggestions_width"`,
    /// `"flash.border_width_em"`), the name being the field's own. What a builder given a theme value by
    /// name (`Length::theme(measure!(input.suggestions_width))`) reads when it is laid out. `None` for a
    /// name that is not a number of the theme.
    ///
    /// Read at layout, so it is a plain match; the test `every_number_answers_to_its_own_name` fails
    /// the day a number is added to the theme and not here.
    pub fn number_named(&self, name: &str) -> Option<f32> {
        Some(match name {
            "focus_border_share" => self.focus_border_share,
            "round_radius_share" => self.round_radius_share,
            "icon_secondary_alpha" => self.icon_secondary_alpha,
            "active_wash_alpha" => self.active_wash_alpha,
            "active_glow_radius" => self.active_glow_radius,
            "drag_image_alpha" => self.drag_image_alpha,
            "drag_edge_width" => self.drag_edge_width,
            "drag_image_scale" => self.drag_image_scale,
            "active_glow_strength" => self.active_glow_strength,
            "card_background_alpha" => self.card_background_alpha,
            "overlay_frost_radius" => self.overlay_frost_radius,
            "shadow.alpha" => self.shadow.alpha,
            "shadow.blur" => self.shadow.blur,
            "dialog.max_width_em" => self.dialog.max_width_em,
            "flash.border_width_em" => self.flash.border_width_em,
            "flash.glow_radius_em" => self.flash.glow_radius_em,
            "flash.glow_strength" => self.flash.glow_strength,
            "input.width" => self.input.width,
            "input.caret_width" => self.input.caret_width,
            "input.glow_radius" => self.input.glow_radius,
            "input.suggestions_width" => self.input.suggestions_width,
            _ => {
                let (table, field) = name.split_once('.')?;
                return match table {
                    "widgets" => self.widgets.number_named(field),
                    "radius" => self.radius.number_named(field),
                    "text" => self.text.number_named(field),
                    "border_widths" => self.border_widths.number_named(field),
                    "container" => self.container.number_named(field),
                    _ => None,
                };
            }
        })
    }

    /// **The opacity this theme gives `name`** — one of its interaction alphas (`"scrim"`,
    /// `"row_hover_fill"`, …), what `Fill::theme(..).alpha(..)` reads when it draws. `None` for a
    /// name that is not one.
    pub fn alpha_named(&self, name: &str) -> Option<u8> {
        match name {
            "toggle_on_fill" => Some(self.interaction.toggle_on_fill),
            "control_hover_fill" => Some(self.interaction.control_hover_fill),
            "control_hover_border" => Some(self.interaction.control_hover_border),
            "control_active_fill" => Some(self.interaction.control_active_fill),
            "control_active_border" => Some(self.interaction.control_active_border),
            "control_rest_border" => Some(self.interaction.control_rest_border),
            "control_rest_glow" => Some(self.interaction.control_rest_glow),
            "row_hover_fill" => Some(self.interaction.row_hover_fill),
            "row_active_fill" => Some(self.interaction.row_active_fill),
            "row_active_border" => Some(self.interaction.row_active_border),
            "row_active_tint" => Some(self.interaction.row_active_tint),
            "row_hover_tint" => Some(self.interaction.row_hover_tint),
            "nav_outline" => Some(self.interaction.nav_outline),
            "nav_wash" => Some(self.interaction.nav_wash),
            "nav_fill" => Some(self.interaction.nav_fill),
            "badge_fill" => Some(self.interaction.badge_fill),
            "tag_fill" => Some(self.interaction.tag_fill),
            "tag_border" => Some(self.interaction.tag_border),
            "toast_tint" => Some(self.interaction.toast_tint),
            "outline_rest" => Some(self.interaction.outline_rest),
            "outline_hover" => Some(self.interaction.outline_hover),
            "selection" => Some(self.interaction.selection),
            "hilite" => Some(self.interaction.hilite),
            "scrim" => Some(self.interaction.scrim),
            "keycap" => Some(self.interaction.keycap),
            "panel_border" => Some(self.interaction.panel_border),
            "panel_row_border" => Some(self.interaction.panel_row_border),
            "panel_row_fill" => Some(self.interaction.panel_row_fill),
            "tooltip_border" => Some(self.interaction.tooltip_border),
            "menu_shortcut" => Some(self.interaction.menu_shortcut),
            "menu_shortcut_dim" => Some(self.interaction.menu_shortcut_dim),
            "thumb_rest" => Some(self.interaction.thumb_rest),
            "thumb_hover" => Some(self.interaction.thumb_hover),
            "unlit" => Some(self.interaction.unlit),
            "flash.border_alpha" => Some(self.flash.border_alpha),
            "flash.fill_alpha" => Some(self.flash.fill_alpha),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Scale;
    use super::*;

    /// A name one of the theme's scales gives a step.
    fn is_step(text: &str) -> bool {
        fn named<S: Scale>(text: &str) -> bool {
            S::named(text).is_some()
        }
        named::<super::super::Spacing>(text)
            || named::<super::super::Radius>(text)
            || named::<super::super::TextSize>(text)
            || named::<super::super::BorderWidth>(text)
            || named::<super::super::Size>(text)
    }

    /// **Every colour of the theme answers to its own field name**, with the colour the theme
    /// holds — found by walking the serialized theme, so a colour added to the theme and not to
    /// [`Theme::color_named`] fails here.
    /// **Every number of the theme answers to its own name** — its field's name, or `group.field`
    /// inside one of its groups — found by walking the serialized theme, so a number added to the
    /// theme and not to [`Theme::number_named`] fails here. The interaction alphas answer to
    /// [`Theme::alpha_named`] instead; a count has no name, because code reads it through its
    /// field.
    #[test]
    fn every_number_answers_to_its_own_name() {
        let theme = Theme::default();
        let toml::Value::Table(fields) = toml::Value::try_from(&theme).expect("a theme serializes")
        else {
            panic!("a theme is a table");
        };
        let mut checked = 0;
        let mut check = |name: String, value: &toml::Value| match value {
            toml::Value::Float(f) => {
                assert_eq!(theme.number_named(&name), Some(*f as f32), "{name}");
                checked += 1;
            }
            // An integer is one of the opacities a group holds, answering to its name — or a count,
            // which code reads through its field and no name.
            toml::Value::Integer(i) => {
                if let Some(alpha) = theme.alpha_named(&name) {
                    assert_eq!(i64::from(alpha), *i, "{name}");
                    checked += 1;
                }
            }
            // A widget's time (`"fast"`, `"350ms"`) is a motion and never a measure: it reads as
            // one and answers no measure name.
            toml::Value::String(text)
                if name.starts_with("widgets.") && text.parse::<crate::Motion>().is_ok() =>
            {
                assert_eq!(
                    theme.px_named(&name, 15.0),
                    None,
                    "{name} is a time, not a measure"
                );
                checked += 1;
            }
            // A measure written as a step (`"sm"`) answers in pixels at a font — any string a
            // scale names, so a measure added to the theme and not to `px_named` fails here.
            // `glow_size` and `intensity` are levels, not measures, whose names are step names.
            toml::Value::String(text)
                if name.starts_with("widgets.")
                    || (is_step(text) && !matches!(name.as_str(), "glow_size" | "intensity")) =>
            {
                assert!(theme.px_named(&name, 15.0).is_some(), "{name}");
                checked += 1;
            }
            _ => {}
        };
        // A group may hold groups (`widgets.badge.glow_radius`): walked to any depth.
        fn walk(
            prefix: &str,
            table: &toml::map::Map<String, toml::Value>,
            check: &mut dyn FnMut(String, &toml::Value),
        ) {
            for (key, value) in table {
                let name = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                match value {
                    // A measure per size variant answers by its name with its `normal` one.
                    toml::Value::Table(group) if group.contains_key("normal") => {
                        check(name, &group["normal"]);
                    }
                    toml::Value::Table(group) if name != "interaction" => walk(&name, group, check),
                    other => check(name, other),
                }
            }
        }
        walk("", &fields, &mut check);
        assert!(
            checked > 200,
            "the walk reached the theme's numbers: {checked}"
        );
    }

    #[test]
    fn every_colour_field_answers_to_its_own_name() {
        let theme = Theme {
            focus_ring: Some(Color::rgb(1, 2, 3)),
            ..Theme::default()
        };
        let toml::Value::Table(fields) = toml::Value::try_from(&theme).expect("a theme serializes")
        else {
            panic!("a theme is a table");
        };
        let mut checked = 0;
        for (name, value) in fields {
            let Some(colour) = value.as_str().and_then(|text| text.parse::<Color>().ok()) else {
                continue;
            };
            assert_eq!(theme.color_named(&name), Some(colour), "{name}");
            checked += 1;
        }
        assert!(checked > 20, "the theme's colours were walked ({checked})");
        assert_eq!(
            theme.color_named("name"),
            None,
            "the theme's name is not a colour"
        );
        assert_eq!(
            theme.color_named("chartreuse"),
            None,
            "not a colour of the theme"
        );
    }

    /// **A colour the theme derives answers with what it derives** when the theme leaves it unset.
    #[test]
    fn an_unset_derived_colour_answers_with_its_effective_value() {
        let theme = Theme {
            top_bottom_pane_background: None,
            selected_background: None,
            ..Theme::default()
        };
        assert_eq!(
            theme.color_named("top_bottom_pane_background"),
            Some(theme.effective_top_bottom_pane_background())
        );
        assert_eq!(
            theme.color_named("selected_background"),
            Some(theme.effective_selected_background())
        );
    }

    /// **Every interaction alpha answers to its own name** — walked from the serialized theme, so an
    /// alpha added to the theme and not to [`Theme::alpha_named`] fails here.
    #[test]
    fn every_interaction_alpha_answers_to_its_own_name() {
        let theme = Theme::default();
        let toml::Value::Table(fields) =
            toml::Value::try_from(theme.interaction).expect("the alphas serialize")
        else {
            panic!("the alphas are a table");
        };
        let mut checked = 0;
        for (name, value) in fields {
            let Some(alpha) = value.as_integer() else {
                continue;
            };
            assert_eq!(theme.alpha_named(&name), Some(alpha as u8), "{name}");
            checked += 1;
        }
        assert!(checked > 20, "the alphas were walked ({checked})");
        assert_eq!(theme.alpha_named("chartreuse"), None);
    }
}
