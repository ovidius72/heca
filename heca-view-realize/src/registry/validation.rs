//! Validate before acquiring resources, retaining usable data with explicit diagnostics.

use super::{RealizeError, RealizeErrorKind, WidgetRegistry};
use crate::{FormBindings, IntentEmitter};
use heca_grid_ui::Theme;
use heca_view::{PropMap, ViewNode, WidgetId};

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
    ) -> Result<ViewNode, RealizeError> {
        let mut prepared = factory_node(factory, args);
        let mut diagnostics = Vec::new();
        self.prepare_node(&mut prepared, theme, &mut Vec::new(), &mut diagnostics)?;
        match diagnostics.into_iter().next() {
            Some(error) => Err(error),
            None => Ok(prepared),
        }
    }

    pub(super) fn prepare(&self, node: &ViewNode, theme: &Theme) -> Result<ViewNode, RealizeError> {
        let mut prepared = node.clone();
        let mut diagnostics = Vec::new();
        self.prepare_node(&mut prepared, theme, &mut Vec::new(), &mut diagnostics)?;
        for diagnostic in &diagnostics {
            (self.diagnostic)(diagnostic);
        }
        Ok(prepared)
    }

    fn prepare_node(
        &self,
        node: &mut ViewNode,
        theme: &Theme,
        path: &mut Vec<usize>,
        diagnostics: &mut Vec<RealizeError>,
    ) -> Result<(), RealizeError> {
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
        if let Some(Err(detail)) = node.props.get("tooltip_delay").map(crate::vocab::motion) {
            let mut error =
                RealizeError::invalid_property(node.kind.clone(), "tooltip_delay", detail);
            error.path = path.clone();
            node.props.remove("tooltip_delay");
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
        let children = std::mem::take(&mut node.children);
        for (index, mut child) in children.into_iter().enumerate() {
            path.push(index);
            // Even an unusable child must identify a known implementation/version. No
            // registration or compatibility error is hidden by the parent's child contract.
            self.prepare_node(&mut child, theme, path, diagnostics)?;
            path.pop();
            // A child in the `tooltip` slot is what the node shows on hover, not one of its
            // children: every kind takes one, whatever children it accepts.
            if crate::intents::slot_of(&child) == Some(crate::intents::TOOLTIP_SLOT)
                || metadata.accepts_children
                    && (metadata.child_types.is_empty()
                        || metadata.child_types.contains(&child.kind))
            {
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
        Ok(())
    }
}

// The caller has a factory selected at runtime, so there is no statically selected SDK builder.
fn factory_node(factory: &WidgetId, args: &PropMap) -> ViewNode {
    args.iter()
        .fold(ViewNode::new(factory.clone()), |node, (name, value)| {
            node.prop(name, value.clone())
        })
}
