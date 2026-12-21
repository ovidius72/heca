//! Validate before acquiring resources, retaining usable data with explicit diagnostics.

use super::{RealizeError, RealizeErrorKind, WidgetRegistry};
use crate::{FormBindings, IntentEmitter};
use heca_grid_ui::Theme;
use heca_view::{PropMap, ViewNode, WidgetId};

/// Typed inputs travel with accepted children. The diagnostic path always
/// refers to the original wire description, even when a sibling is rejected.
#[derive(Clone, Default)]
struct Inputs {
    own: Option<super::describe::Values>,
    by_retained_index: std::collections::BTreeMap<usize, Inputs>,
    tooltip: Option<usize>,
}

pub(super) struct Prepared {
    pub(super) node: ViewNode,
    inputs: Inputs,
}

impl Prepared {
    /// A virtual list keeps its description and sparse typed inputs together.
    pub(super) fn retain(node: &ViewNode, cursor: Option<Cursor<'_>>) -> Self {
        Self {
            node: node.clone(),
            inputs: cursor
                .map(|cursor| cursor.inputs.clone())
                .unwrap_or_default(),
        }
    }

    pub(super) fn root(&self) -> Cursor<'_> {
        Cursor {
            node: &self.node,
            inputs: &self.inputs,
            stripped: false,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Cursor<'a> {
    node: &'a ViewNode,
    inputs: &'a Inputs,
    stripped: bool,
}

impl<'a> Cursor<'a> {
    pub(super) fn values(self) -> Option<super::describe::Values> {
        self.inputs.own.clone()
    }

    /// Keep the prepared inputs attached to the exact content passed to a factory.
    pub(super) fn content(self, node: &'a ViewNode) -> Self {
        Self {
            node,
            stripped: self.inputs.tooltip.is_some(),
            ..self
        }
    }

    pub(super) fn child(self, parent: &ViewNode, index: usize) -> Option<Self> {
        // A custom factory can supply a replacement tree. Its data must be decoded afresh.
        if !std::ptr::eq(self.node, parent) {
            return None;
        }
        let skipped = self.inputs.tooltip.is_some_and(|tip| tip <= index) && self.stripped;
        let retained = index + usize::from(skipped);
        Some(Self {
            node: super::described_child(self.node, index)?,
            stripped: false,
            inputs: self.inputs.by_retained_index.get(&retained)?,
        })
    }
}

impl WidgetRegistry {
    /// Validate the session's stored factory inputs without creating a widget.
    pub fn validate_factory(
        &self,
        factory: &WidgetId,
        args: &PropMap,
        theme: &Theme,
    ) -> Result<(), RealizeError> {
        self.prepare_factory(factory, args, theme).map(drop)
    }

    /// Realize a session-owned factory description using the normal widget bridge.
    pub fn realize_factory(
        &self,
        factory: &WidgetId,
        args: &PropMap,
        theme: &Theme,
        emit: &IntentEmitter,
    ) -> Result<heca_grid_ui::WidgetModel, RealizeError> {
        let node = self.prepare_factory(factory, args, theme)?;
        self.realize_prepared(None, &node, theme, emit, &mut FormBindings::default())
    }

    /// Check a description with the same validators as realization, without building its widgets.
    /// For managed creation, return invalid inputs to the caller instead of applying defaults.
    fn prepare_factory(
        &self,
        factory: &WidgetId,
        args: &PropMap,
        theme: &Theme,
    ) -> Result<Prepared, RealizeError> {
        let (prepared, diagnostics) = self.prepare_tree(factory_node(factory, args), theme)?;
        match diagnostics.into_iter().next() {
            Some(error) => Err(error),
            None => Ok(prepared),
        }
    }

    pub(super) fn prepare(&self, node: &ViewNode, theme: &Theme) -> Result<Prepared, RealizeError> {
        let (prepared, diagnostics) = self.prepare_tree(node.clone(), theme)?;
        for diagnostic in &diagnostics {
            (self.diagnostic)(diagnostic);
        }
        Ok(prepared)
    }

    fn prepare_tree(
        &self,
        mut node: ViewNode,
        theme: &Theme,
    ) -> Result<(Prepared, Vec<RealizeError>), RealizeError> {
        let mut diagnostics = Vec::new();
        let inputs = self.prepare_node(&mut node, theme, &mut Vec::new(), &mut diagnostics)?;
        Ok((Prepared { node, inputs }, diagnostics))
    }

    fn prepare_node(
        &self,
        node: &mut ViewNode,
        theme: &Theme,
        path: &mut Vec<usize>,
        diagnostics: &mut Vec<RealizeError>,
    ) -> Result<Inputs, RealizeError> {
        let mut inputs = Inputs::default();
        let definition = self.get(&node.kind).ok_or_else(|| RealizeError {
            kind: RealizeErrorKind::UnknownWidget(node.kind.clone()),
            path: path.clone(),
        })?;
        let metadata = definition.metadata();
        if !(metadata.minimum_version..=metadata.maximum_version).contains(&node.schema_version) {
            return Err(RealizeError {
                kind: RealizeErrorKind::UnsupportedVersion {
                    widget: node.kind.clone(),
                    requested: node.schema_version,
                    minimum: metadata.minimum_version,
                    maximum: metadata.maximum_version,
                },
                path: path.clone(),
            });
        }
        for name in node.events.keys() {
            if matches!(
                name.as_str(),
                "on_mount" | "on_unmount" | "on_appear" | "on_disappear"
            ) {
                let mut error = RealizeError::invalid_property(
                    node.kind.clone(),
                    format!("events.{name}"),
                    "lifecycle hooks belong to the component; they cannot be bound at placement",
                );
                error.path = path.clone();
                return Err(error);
            }
        }
        // A property every kind takes: a time that does not read is said, never dropped in silence.
        if let Some(Err(detail)) = node
            .props
            .get(crate::vocab::TOOLTIP_DELAY)
            .map(crate::vocab::motion)
        {
            let mut error = RealizeError::invalid_property(
                node.kind.clone(),
                crate::vocab::TOOLTIP_DELAY,
                detail,
            );
            error.path = path.clone();
            node.props.remove(crate::vocab::TOOLTIP_DELAY);
            diagnostics.push(error);
        }
        for validate in &definition.validators {
            loop {
                match validate(node, theme) {
                    Ok(()) => break,
                    Err(mut error) => {
                        error.path = path.clone();
                        // Removing only the rejected input leaves the native builder/adapter's
                        // own default in charge. Retry to diagnose all bad fields on this node.
                        if let RealizeErrorKind::InvalidProperty { property, .. } = &error.kind
                            && node.props.remove(property).is_some()
                        {
                            diagnostics.push(error);
                        } else {
                            return Err(error);
                        }
                    }
                }
            }
        }
        if let Some(description) = &definition.description {
            let begin = diagnostics.len();
            let values = description
                .read(node, theme, diagnostics)
                .map_err(|mut error| {
                    error.path = path.clone();
                    error
                })?;
            for error in &mut diagnostics[begin..] {
                error.path = path.clone();
            }
            inputs.own = Some(values);
        }
        let children = std::mem::take(&mut node.children);
        for (index, mut child) in children.into_iter().enumerate() {
            path.push(index);
            // Even an unusable child must identify a known implementation/version. No
            // registration or compatibility error is hidden by the parent's child contract.
            let child_inputs = self.prepare_node(&mut child, theme, path, diagnostics)?;
            path.pop();
            // A child in the `tooltip` slot is what the node shows on hover, not one of its
            // children: every kind takes one, whatever children it accepts.
            let tooltip = crate::intents::slot_of(&child) == Some(crate::intents::TOOLTIP_SLOT);
            if tooltip
                || metadata.accepts_children
                    && (metadata.child_types.is_empty()
                        || metadata.child_types.contains(&child.kind))
            {
                let retained = node.children.len();
                if tooltip {
                    inputs.tooltip.get_or_insert(retained);
                }
                if child_inputs.own.is_some() || !child_inputs.by_retained_index.is_empty() {
                    inputs.by_retained_index.insert(retained, child_inputs);
                }
                node.children.push(child);
            } else {
                diagnostics.push(RealizeError {
                    kind: RealizeErrorKind::InvalidChild {
                        widget: node.kind.clone(),
                        index,
                        detail: format!(
                            "child '{}' is not accepted by this definition",
                            child.kind
                        ),
                    },
                    path: path.clone(),
                });
            }
        }
        Ok(inputs)
    }
}

// The caller has a factory selected at runtime, so there is no statically selected SDK builder.
fn factory_node(factory: &WidgetId, args: &PropMap) -> ViewNode {
    args.iter()
        .fold(ViewNode::new(factory.clone()), |node, (name, value)| {
            node.prop(name, value.clone())
        })
}
