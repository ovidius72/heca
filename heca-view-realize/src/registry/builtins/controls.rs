//! Registered controls factories.

use super::*;

pub(super) fn button(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    realize_button(node, cx)
}

pub(super) fn landing_slot(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        LandingSlot::new(),
        node,
        theme,
    )))
}

pub(super) fn splitter(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    let emit = cx.emit;
    Ok({
        let mut splitter = with_props(Splitter::vertical(), node, theme);
        if let Some(intent) = node.intent(ViewEvent::Resize) {
            let (intent, emit) = (intent.clone(), emit.clone());
            splitter =
                splitter.on_resize(move |delta| emit(intent.clone().arg("delta", delta.into())));
        }
        heca_grid_ui::WidgetModel::new(splitter)
    })
}

pub(super) fn button_group(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok({
        let mut group = with_props(heca_grid_ui::widgets::ButtonGroup::new(), node, theme);
        for (index, child) in node.children.iter().enumerate() {
            if child.kind == WidgetId::Button {
                group = group.child(cx.typed_child(node, index, button_of)?);
            } else {
                return Err(RealizeError::new(crate::RealizeErrorKind::InvalidChild {
                    widget: node.kind.clone(),
                    index,
                    detail: "button groups require Button children".into(),
                }));
            }
        }
        heca_grid_ui::WidgetModel::new(group)
    })
}

pub(super) fn input(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    let emit = cx.emit;
    Ok({
        let (text, controlled) = described_value(
            node,
            "value",
            |v| v.as_text().map(str::to_string),
            text_of(node),
        );
        let mut input = with_props(Input::new(), node, theme);
        if !controlled {
            input = input.value(text);
        }
        // `text` is what the field shows either way: typed into when the field keeps its own text,
        // the plugin's when the plugin holds it.
        if let Some(name) = name_prop(node) {
            cx.forms.bind(
                name.clone(),
                Box::new(move || PropValue::Text(text.get_untracked())),
            );
            // Also expose the live signal for reactive validation (disabled submit button).
            cx.forms.bind_text_signal(name, text);
        }
        if let Some(send) = send_change(node, emit, PropValue::Text) {
            input = input.on_change(send);
        }
        if let Some(carrier) = intent_carrier(node, ViewEvent::Submit) {
            let emit = emit.clone();
            input = input.on_submit(move |value| {
                emit(carrier.clone().arg("value", PropValue::Text(value)));
            });
        }
        heca_grid_ui::WidgetModel::new(input)
    })
}

pub(super) fn toggle(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    let emit = cx.emit;
    Ok({
        let (on, controlled) = described_value(node, "value", PropValue::as_bool, false);
        let mut t = with_props(Toggle::new(), node, theme);
        if !controlled {
            t = t.value(on);
        }
        if let Some(name) = name_prop(node) {
            cx.forms
                .bind(name, Box::new(move || PropValue::Bool(on.get_untracked())));
        }
        if let Some(send) = send_change(node, emit, PropValue::Bool) {
            t = t.on_change(send);
        }
        heca_grid_ui::WidgetModel::new(t)
    })
}

pub(super) fn checkbox(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    let emit = cx.emit;
    Ok({
        let (checked, controlled) = described_value(node, "value", PropValue::as_bool, false);
        let mut c = with_props(Checkbox::new().label(text_of(node)), node, theme);
        if !controlled {
            c = c.value(checked);
        }
        if let Some(name) = name_prop(node) {
            cx.forms.bind(
                name,
                Box::new(move || PropValue::Bool(checked.get_untracked())),
            );
        }
        if let Some(send) = send_change(node, emit, PropValue::Bool) {
            c = c.on_change(send);
        }
        heca_grid_ui::WidgetModel::new(c)
    })
}

pub(super) fn badge_button(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let emit = cx.emit;
    Ok({
        let mut b = with_props(BadgeButton::new(text_of(node)), node, cx.theme());
        if let Some(carrier) = press_intent(node) {
            let emit = emit.clone();
            b = b.on_click(move |_| emit(carrier.clone()));
        }
        heca_grid_ui::WidgetModel::new(b)
    })
}

pub(super) fn icon_button(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let emit = cx.emit;
    Ok({
        let icon = Icon::new(glyph_prop(node).unwrap_or(Glyph::Circle));
        let mut b = with_props(IconButton::new(icon), node, cx.theme());
        if let Some(carrier) = press_intent(node) {
            let emit = emit.clone();
            b = b.on_click(move |_| emit(carrier.clone()));
        }
        heca_grid_ui::WidgetModel::new(b)
    })
}

pub(super) fn rail_cell(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let emit = cx.emit;
    Ok({
        let icon = Icon::new(glyph_prop(node).unwrap_or(Glyph::Circle));
        let mut cell = with_props(RailCell::new(icon), node, cx.theme());
        if let Some(carrier) = press_intent(node) {
            let emit = emit.clone();
            cell = cell.on_click(move |_| emit(carrier.clone()));
        }
        heca_grid_ui::WidgetModel::new(cell)
    })
}

pub(super) fn choice(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let emit = cx.emit;
    Ok({
        let mut choice = realize_choice(node, cx)?;
        // A standalone `Choice` (outside a Select/Tabs) is activatable on its own. Inside a
        // container the container owns the click, so a `press` there is ignored, not half-wired.
        if let Some(carrier) = press_intent(node) {
            let emit = emit.clone();
            choice = choice.on_click(move |_| emit(carrier.clone()));
        }
        heca_grid_ui::WidgetModel::new(choice)
    })
}

pub(super) fn select(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let select = option_picker(node, cx, Select::new(), Select::value, Select::on_change)?;
    Ok(heca_grid_ui::WidgetModel::new(select))
}

pub(super) fn tabs(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let tabs = option_picker(node, cx, Tabs::new(), Tabs::value, Tabs::on_change)?;
    Ok(heca_grid_ui::WidgetModel::new(tabs))
}

/// What a picker is told when the user picks an option: the option's value.
type OnPick = Box<dyn Fn(String)>;

/// **A described `Select` or `Tabs`** — one arm for both, as the two hold options the same way:
/// its `Choice` children are its options, its value is the chosen option's `value` (the plugin's
/// under `value`, where it starts under `default_value`), a pick sends `change` with that value,
/// and a named one is a form field submitting it.
fn option_picker<W: heca_grid_ui::builders::Parent + heca_grid_ui::SetProp + 'static>(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
    picker: W,
    value: fn(W, heca_reactive::Signal<String>) -> W,
    on_change: fn(W, OnPick) -> W,
) -> Result<W, RealizeError> {
    let picker = picker.child(realize_options(node, cx)?);
    let (chosen, controlled) =
        described_value(node, "value", |v| Some(value_string(v)), String::new());
    let mut picker = with_props(picker, node, cx.theme());
    if !controlled {
        picker = value(picker, chosen);
    }
    if let Some(change) = option_change(node, cx.emit) {
        picker = on_change(picker, Box::new(change));
    }
    if let Some(name) = name_prop(node) {
        let worth = option_value(node);
        cx.forms
            .bind(name, Box::new(move || worth(&chosen.get_untracked())));
    }
    Ok(picker)
}
