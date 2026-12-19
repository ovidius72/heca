//! Spacing from the theme, accents, and tooltips.

use heca_view::WidgetId;

use super::*;

/// **A described tree can space itself from the theme, without a pixel**.
///
/// The library has had semantic spacing all along — steps resolved from the inherited font at
/// layout, so padding follows a font or theme change with nothing rewritten. The **described**
/// side had only raw px, so a plugin author had no way *not* to hardcode: the rule this project
/// states everywhere was one a plugin could not keep.
///
/// It asks the steps arrive as steps, not as numbers frozen at authoring time.
#[test]
fn a_described_tree_spaces_itself_from_the_theme() {
    use heca_grid_ui::style::Spacing;
    use heca_view::ViewSpacing;
    use heca_view::build::{self, Style as _};

    let (emit, _fired) = recording_emitter();
    let node: ViewNode = build::Surface::new()
        .padding(ViewSpacing::S3)
        .gap(ViewSpacing::S1)
        .into();
    let w = realize(
        &node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    let layout = &w.base().style.layout;
    use heca_grid_ui::style::Space;
    assert_eq!(
        layout.padding,
        Space::Step(Spacing::S3),
        "padding is a step"
    );
    assert_eq!(layout.gap, Space::Step(Spacing::S1), "and so is the gap");
}

/// **A tree written against the old property names still works.**
///
/// Spacing was two settings — a px `gap` beside a `gap_spacing` step — and is now one that
/// takes either. The described vocabulary IS the layout field list, with no table of allowed
/// names, so a renamed field stops naming anything and would be dropped in silence: a plugin's
/// spacing would quietly vanish rather than fail. The retired spellings are mapped onto the
/// surviving one instead.
#[test]
fn the_retired_spacing_names_still_reach_the_setting_that_replaced_them() {
    use heca_grid_ui::style::{Space, Spacing};

    let node = ViewNode::new(WidgetId::VStack)
        .prop("gap_spacing", PropValue::Text("1".into()))
        .prop("pad_spacing_x", PropValue::Text("3".into()))
        .prop("pad_spacing_y", PropValue::Text("4".into()));

    let w = realize(
        &node,
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    let l = w.base().style.layout;
    assert_eq!(
        l.gap,
        Space::Step(Spacing::S1),
        "gap_spacing still means the gap"
    );
    assert_eq!(l.padding_x, Some(Space::Step(Spacing::S3)));
    assert_eq!(l.padding_y, Some(Space::Step(Spacing::S4)));
}

/// **The surviving name takes either spelling** — which is the whole point of merging them.
#[test]
fn one_described_name_reads_a_number_and_a_step() {
    use heca_grid_ui::style::{Space, Spacing};

    let of = |v: PropValue| {
        let node = ViewNode::new(WidgetId::VStack).prop("gap", v);
        realize(
            &node,
            &Theme::default(),
            &noop_emitter(),
            &mut FormBindings::default(),
        )
        .expect("valid described test widget")
        .base()
        .style
        .layout
        .gap
    };
    assert_eq!(of(PropValue::Int(8)), Space::Px(8.0), "a number is pixels");
    assert_eq!(
        of(PropValue::Text("2".into())),
        Space::Step(Spacing::S2),
        "and a step name is a step — the thing the wire could not say before",
    );
    assert_eq!(
        of(PropValue::Text("nonsense".into())),
        Space::Px(0.0),
        "an unreadable value still costs only itself",
    );
}

/// **A described node overrides the accent for everything inside it.**
///
/// The accent is a style property, so it needs no arm here and no entry in any list — that is
/// the whole point of reading layout and appearance off the style types. This pins that it
/// actually arrives, and that a theme token name is resolved rather than passed through.
#[test]
fn a_described_node_publishes_an_accent_to_its_subtree() {
    let theme = Theme::default();
    let node = ViewNode::new(WidgetId::Surface)
        .prop("accent", PropValue::Color("danger".into()))
        .child(ViewNode::new(WidgetId::Button).text("Delete"));

    let w = realize(&node, &theme, &noop_emitter(), &mut FormBindings::default())
        .expect("valid described test widget");
    assert_eq!(
        w.base().style.visual.accent,
        Some(theme.colors.danger),
        "the token was resolved against the theme the tree was built with",
    );
    assert_eq!(
        w.base().children[0].base().style.visual.accent,
        None,
        "the child says nothing — it inherits at paint, it is not stamped at build",
    );
}

/// **A tooltip declared on ANY kind reaches the node itself**.
///
/// A tooltip is a declaration, not a widget an author places. It stopped being a wrapper
/// natively for a concrete reason — a wrapper puts the rule in every caller's discipline, and
/// makes a tooltip impossible on a widget a typed container holds, because wrapping it changes
/// what it is — so it lives in a slot on every widget's base. The described form is therefore
/// one field on every node, and there is no `Tooltip` kind for a plugin to construct, size and
/// anchor (⭐⭐ RULE ZERO — one door, never two).
///
/// Until this, a plugin drawing its UI as a described tree could not put a tooltip on anything,
/// while heca's own chrome put one on every button in a line. Nothing failed: the shared
/// builder trait has no generated property surface, so neither the prop applier nor
/// [`every_widget_property_is_reachable_from_the_sdk`] can see a universal capability at all —
/// which is why this asks the question directly, for every kind.
#[test]
fn a_tooltip_declared_on_any_kind_lands_on_the_node_itself() {
    let mut missing: Vec<String> = Vec::new();
    for kind in registered_ids() {
        let (emit, _fired) = recording_emitter();
        let node = sample_node(kind.clone())
            .prop("tooltip", PropValue::Text("Close the pane".into()))
            .prop("tooltip_side", PropValue::Text("bottom".into()))
            .prop(
                "tooltip_delay",
                PropValue::from(heca_view::ViewTime::millis(2000)),
            );
        let widget = realize(
            &node,
            &Theme::default(),
            &emit,
            &mut FormBindings::default(),
        )
        .expect("valid described test widget");
        match &widget.base().tooltip {
            None => missing.push(format!("{kind:?} (no tooltip on the realized widget)")),
            Some(tip) => {
                if tip.side != heca_grid_ui::TooltipSide::Bottom {
                    missing.push(format!("{kind:?} (declared side ignored)"));
                }
                if (tip.delay() - 2.0).abs() > f32::EPSILON {
                    missing.push(format!(
                        "{kind:?} (declared delay ignored: {})",
                        tip.delay()
                    ));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "a tooltip declared on these kinds never reached the widget, so a described row \
         cannot say what it is while every native one can: {missing:#?}",
    );
}

/// **A widget as the tooltip, in a described tree: a child in the `tooltip` slot** — on ANY kind,
/// leaves included. It becomes what the node shows on hover (natively `.tooltip(widget)`) and is not
/// one of the node's children; the tooltip's side and delay apply to it like to words.
#[test]
fn a_child_in_the_tooltip_slot_is_what_any_kind_shows_on_hover() {
    let mut wrong: Vec<String> = Vec::new();
    for kind in registered_ids() {
        let (emit, _fired) = recording_emitter();
        let realized = |node: &ViewNode| {
            realize(node, &Theme::default(), &emit, &mut FormBindings::default())
                .expect("valid described test widget")
        };
        let plain = realized(&sample_node(kind.clone()));
        let node = sample_node(kind.clone())
            .prop("tooltip_side", PropValue::Text("bottom".into()))
            .child(
                ViewNode::new("tag")
                    .text("claude")
                    .prop("slot", PropValue::Text("tooltip".into())),
            );
        let widget = realized(&node);
        match &widget.base().tooltip {
            None => wrong.push(format!("{kind:?} (no tooltip)")),
            Some(tip) if tip.side != heca_grid_ui::TooltipSide::Bottom => {
                wrong.push(format!("{kind:?} (side ignored)"))
            }
            Some(_) => {}
        }
        if widget.base().children.len() != plain.base().children.len() {
            wrong.push(format!("{kind:?} (the tooltip became a child)"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// **A quick tooltip is a name, not a number — in a described tree too.** `tooltip_quick` lands
/// on every kind the way `tooltip_delay` does, so a plugin's row can say it the way heca's own
/// does; `Label::new("x").tooltip("full text").tooltip_quick(true)` and the described
/// `tooltip_quick(true)` give the same delay.
#[test]
fn a_quick_tooltip_declared_on_any_kind_takes_the_librarys_quick_delay() {
    let mut wrong: Vec<String> = Vec::new();
    for kind in registered_ids() {
        let (emit, _fired) = recording_emitter();
        let node = sample_node(kind.clone())
            .prop("tooltip", PropValue::Text("Close the pane".into()))
            .prop("tooltip_quick", PropValue::Bool(true));
        let widget = realize(
            &node,
            &Theme::default(),
            &emit,
            &mut FormBindings::default(),
        )
        .expect("valid described test widget");
        match &widget.base().tooltip {
            Some(tip)
                if (tip.delay()
                    - heca_grid_ui::widgets::tooltip::default_delay()
                        * heca_grid_ui::widgets::tooltip::QUICK_SHARE)
                    .abs()
                    < f32::EPSILON => {}
            Some(tip) => wrong.push(format!("{kind:?} (delay {})", tip.delay())),
            None => wrong.push(format!("{kind:?} (no tooltip)")),
        }
    }
    assert!(wrong.is_empty(), "tooltip_quick was ignored on: {wrong:#?}");
}

/// **The SDK's steps are the library's, name for name** — a step a plugin can write is one the
/// widgets read, and a step added to the theme is one a plugin can write.
#[test]
fn the_sdk_names_every_spacing_and_text_step_the_theme_has() {
    use heca_grid_ui::style::{Scale, Spacing, TextSize};
    fn names<S: Scale>() -> Vec<&'static str> {
        S::NAMES.iter().map(|(name, _)| *name).collect()
    }
    let spacing: Vec<_> = heca_view::ViewSpacing::ALL
        .iter()
        .map(|s| s.name())
        .collect();
    let text: Vec<_> = heca_view::ViewTextSize::ALL
        .iter()
        .map(|s| s.name())
        .collect();
    assert_eq!(spacing, names::<Spacing>());
    assert_eq!(text, names::<TextSize>());
}

/// **A described font size is a text step**: it reaches the label as the step, so the label
/// follows the user's UI font.
#[test]
fn a_described_font_size_arrives_as_a_text_step() {
    use heca_view::build::{self, Style as _};
    let (emit, _fired) = recording_emitter();
    let node: ViewNode = build::Label::new("caption")
        .font_size(heca_view::ViewTextSize::Sm)
        .into();
    let w = realize(
        &node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .expect("a described label");
    use heca_grid_ui::style::{TextSize, TextToken};
    assert_eq!(
        w.base().style.visual.text_size,
        Some(TextToken::Step(TextSize::Sm))
    );
}

/// **A tooltip delay that does not read is said, and the default applies** — never a silent
/// nothing, never a guess at its unit.
#[test]
fn an_unreadable_tooltip_delay_is_reported() {
    for written in [
        PropValue::Text("2".into()),
        PropValue::Text("soon".into()),
        PropValue::Int(2),
    ] {
        let node = sample_node(WidgetId::new("label"))
            .prop("tooltip", PropValue::Text("Close the pane".into()))
            .prop("tooltip_delay", written.clone());
        let reported = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let sink = reported.clone();
        let registry = crate::WidgetRegistry::builtins()
            .expect("the built-ins")
            .on_diagnostic(move |error| sink.borrow_mut().push(error.to_string()));
        let (emit, _fired) = recording_emitter();
        let widget = registry
            .realize(
                &node,
                &Theme::default(),
                &emit,
                &mut FormBindings::default(),
            )
            .expect("a valid widget otherwise");
        assert!(
            reported
                .borrow()
                .iter()
                .any(|line| line.contains("tooltip_delay")),
            "{written:?} was not reported: {:?}",
            reported.borrow()
        );
        assert_eq!(
            widget.base().tooltip.as_ref().map(|tip| tip.delay()),
            Some(heca_grid_ui::widgets::tooltip::default_delay()),
            "the default applies"
        );
    }
}

/// **A description's motion steps are the theme's**, name for name — the two lists cannot drift.
#[test]
fn a_descriptions_motion_steps_are_the_themes() {
    let described: Vec<&str> = heca_view::ViewSpeed::ALL
        .iter()
        .map(|(name, _)| *name)
        .collect();
    let theme: Vec<&str> = heca_theme::Speed::ALL
        .iter()
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(described, theme);
    for (name, _) in heca_view::ViewSpeed::ALL {
        assert!(name.parse::<heca_theme::Motion>().is_ok(), "{name}");
    }
}
