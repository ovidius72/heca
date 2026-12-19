//! Registered display factories.

use super::*;
use heca_grid_ui::LayoutExt as _;

pub(super) fn line(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        heca_grid_ui::Line::new(),
        node,
        theme,
    )))
}

pub(super) fn label(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok({
        // bold / italic / underline / strikethrough / align / font_size all arrive through
        // the generated surface — `Label`'s builders decide which, not a list here.
        heca_grid_ui::WidgetModel::new(with_props(Label::new(text_of(node)), node, theme))
    })
}

pub(super) fn caption(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        heca_grid_ui::Caption::new(text_of(node)),
        node,
        cx.theme(),
    )))
}

pub(super) fn badge(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        Badge::new(text_of(node)),
        node,
        cx.theme(),
    )))
}

pub(super) fn tag(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    // What the first segment says: the plugin's `label`, else its `text`.
    let words = node
        .props
        .get("label")
        .and_then(PropValue::as_text)
        .map_or_else(|| text_of(node), str::to_string);
    // Whether the words may give up width (`segment_shrink`): a short name beside a long path
    // keeps its own. Unsaid, they give way as any segment does.
    let first = heca_grid_ui::TagSegment::new(heca_grid_ui::Label::new(words));
    let first = match node
        .props
        .get("segment_shrink")
        .and_then(PropValue::as_bool)
    {
        Some(shrink) => first.shrink(if shrink { 1.0 } else { 0.0 }),
        None => first,
    };
    let mut tag = Tag::of(first);
    for (index, child) in node.children.iter().enumerate() {
        let content = cx.child(node, index)?;
        tag = if slot_of(child) == Some("leading") {
            tag.leading(content)
        } else {
            tag.segment(content)
        };
    }
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        tag,
        node,
        cx.theme(),
    )))
}

pub(super) fn alert(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        Alert::new(text_of(node)),
        node,
        cx.theme(),
    )))
}

#[derive(Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct DotInputs {
    status: heca_grid_ui::DotStatus,
}

/// **`edge_hint`** — pinned in a `scroll` (`slot: "pinned"`), it counts the rows wanting attention
/// out of sight. It takes no properties: what it shows is the region's.
pub(super) fn edge_hint(
    _node: &ViewNode,
    _cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok(heca_grid_ui::WidgetModel::new(
        heca_grid_ui::widgets::EdgeHint::new(),
    ))
}

pub(super) fn keycap(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        Keycap::new(text_of(node)),
        node,
        cx.theme(),
    )))
}

pub(super) fn status_dot(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let mut dot = StatusDot::new(Default::default());
    let input = cx
        .live_state::<DotInputs>(node, &mut dot)?
        .source
        .read_only();
    Ok(dot.status(move || input.get().status).into())
}

pub(super) fn separator(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        Separator::horizontal(),
        node,
        theme,
    )))
}

pub(super) fn gauge(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        Gauge::new(),
        node,
        theme,
    )))
}

pub(super) fn spinner(
    _node: &ViewNode,
    _cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok(heca_grid_ui::WidgetModel::new(Spinner::new()))
}

pub(super) fn progress(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        ProgressBar::new(),
        node,
        theme,
    )))
}

pub(super) fn avatar(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        heca_grid_ui::widgets::Avatar::new(text_of(node)),
        node,
        cx.theme(),
    )))
}

pub(super) fn nf_glyph(node: &ViewNode) -> Result<NfGlyph, RealizeError> {
    node.props
        .get("glyph")
        .and_then(PropValue::as_text)
        .and_then(<NfGlyph as heca_grid_ui::PropName>::from_prop_name)
        .ok_or_else(|| {
            RealizeError::invalid_property(
                node.kind.clone(),
                "glyph",
                "a Nerd Font icon requires a supported glyph",
            )
        })
}

pub(super) fn nf_icon(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        NfIcon::new(nf_glyph(node)?),
        node,
        cx.theme(),
    )))
}

pub(super) fn icon_glyph(node: &ViewNode) -> Result<Glyph, RealizeError> {
    glyph_prop(node).ok_or_else(|| {
        RealizeError::invalid_property(
            node.kind.clone(),
            "icon",
            "an icon requires a supported glyph",
        )
    })
}

pub(super) fn icon(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let glyph = icon_glyph(node)?;
    Ok(heca_grid_ui::WidgetModel::new(with_props(
        Icon::new(glyph),
        node,
        cx.theme(),
    )))
}

pub(super) fn image(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let theme = cx.theme;
    Ok({
        let mut image = with_props(Image::new(), node, theme);
        for (index, child) in node.children.iter().enumerate() {
            match slot_of(child) {
                Some("loading") => image = image.placeholder(cx.child(node, index)?),
                Some("error") => image = image.fallback(cx.child(node, index)?),
                slot => warn_unknown_slot(node, child, slot, &["loading", "error"]),
            }
        }
        heca_grid_ui::WidgetModel::new(image)
    })
}

/// The described scrollbar's values, by the native builders' names (DOM `scrollHeight`,
/// `clientHeight`, `scrollTop`).
#[derive(Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct ScrollBarState {
    scroll_height: Option<f32>,
    client_height: Option<f32>,
    value: Option<f32>,
    /// Where the offset starts when the plugin does not hold it — read once, when the bar is built.
    default_value: Option<f32>,
}

pub(super) fn scroll_bar(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
    let mut bar = heca_grid_ui::ScrollBar::new();
    let inputs = cx.live_state::<ScrollBarState>(node, &mut bar)?;
    let state = inputs.source.read_only();
    let initial = state.get_untracked();
    let name = name_prop(node);
    let mut bar = if initial.value.is_some() {
        let value = move || state.get().value.unwrap_or_default();
        inputs.field(cx.forms, name, |inputs| {
            f64::from(inputs.source.get_untracked().value.unwrap_or_default()).into()
        });
        bar.value(value)
    } else {
        let local = inputs.local(initial.default_value.unwrap_or_default());
        inputs.field(cx.forms, name, move |_| {
            f64::from(local.get_untracked()).into()
        });
        bar.value(local)
    }
    .scroll_height(move || state.get().scroll_height.unwrap_or_default())
    .client_height(move || state.get().client_height.unwrap_or_default());
    if let Some(send) = send_change(node, cx.emit, |at: f32| PropValue::Float(f64::from(at))) {
        bar = bar.on_change(send);
    }
    Ok(heca_grid_ui::WidgetModel::new(bar))
}
