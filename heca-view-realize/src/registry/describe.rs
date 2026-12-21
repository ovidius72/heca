//! Boundary used by generated view definitions. The host owns decoding and live input lifetime.
use super::{
    RealizeError, WidgetDefinition, bindings,
    state::{Inputs, WriteInputs},
};
use heca_grid_ui::{
    Theme,
    builders::{IntoLive, LiveValue},
    component::{Mounted, View},
};
use heca_view::{ViewEvent, ViewNode};
use serde::de::DeserializeOwned;
use std::any::Any;
use std::rc::Rc;

/// Input to generated decoders. No signal or registry escapes into view properties.
pub struct Reader<'a> {
    node: &'a ViewNode,
    theme: &'a Theme,
    diagnostics: &'a mut Vec<RealizeError>,
}

impl Reader<'_> {
    pub fn required<T: DeserializeOwned>(&self, name: &str) -> Result<T, RealizeError> {
        let invalid =
            |detail: &str| RealizeError::invalid_property(self.node.kind.clone(), name, detail);
        let value = self
            .node
            .props
            .get(name)
            .ok_or_else(|| invalid("missing required property"))?;
        let json = crate::style::typed_prop_to_json(value, self.theme)
            .ok_or_else(|| invalid("value cannot be represented"))?;
        serde_json::from_value(json).map_err(|error| invalid(&error.to_string()))
    }

    pub fn optional<T: DeserializeOwned + Default>(&mut self, name: &str) -> T {
        if self.node.props.contains_key(name) {
            match self.required(name) {
                Ok(value) => return value,
                Err(error) => self.diagnostics.push(error),
            }
        }
        T::default()
    }
}

pub(super) type Values = Rc<dyn Any>;
type Decode = dyn Fn(&mut Reader<'_>) -> Result<Values, RealizeError>;

/// A decoded declaration belongs to one preparation pass. Only the typed value
/// moves into the mounted view, never the description or a reference to its host.
pub(super) struct Description {
    pub(super) decode: Box<Decode>,
    pub(super) write:
        fn(&dyn heca_grid_ui::Component, &ViewNode, Values) -> Result<(), RealizeError>,
}

impl Description {
    pub(super) fn read(
        &self,
        node: &ViewNode,
        theme: &Theme,
        diagnostics: &mut Vec<RealizeError>,
    ) -> Result<Values, RealizeError> {
        (self.decode)(&mut Reader {
            node,
            theme,
            diagnostics,
        })
    }
}

fn typed<T: 'static>(node: &ViewNode, data: Values) -> Result<Rc<T>, RealizeError> {
    data.downcast().map_err(|_| {
        RealizeError::new(super::RealizeErrorKind::InvalidDefinition {
            widget: node.kind.clone(),
            detail: "prepared properties belong to another view".into(),
        })
    })
}

impl WidgetDefinition {
    /// Runtime support for the Describe derive, not a component authoring builder.
    #[doc(hidden)]
    pub fn __view<T: PartialEq + 'static, V: View>(
        id: &str,
        name: &'static str,
        fields: &[&str],
        decode: fn(&mut Reader<'_>) -> Result<T, RealizeError>,
        view: fn(LiveValue<Rc<T>>) -> V,
    ) -> Self {
        let mut definition = Self::new(id, move |node, cx| {
            let data = match cx.prepared.and_then(|tree| tree.values()) {
                Some(values) => typed::<T>(node, values)?,
                // A deferred factory can supply a new node after the preparation pass.
                None => {
                    let mut diagnostics = Vec::new();
                    let value = decode(&mut Reader {
                        node,
                        theme: cx.theme(),
                        diagnostics: &mut diagnostics,
                    })?;
                    for mut error in diagnostics {
                        error.path = cx.path.clone();
                        (cx.registry.diagnostic)(&error);
                    }
                    Rc::new(value)
                }
            };
            let inputs = Inputs::new(data);
            let mut widget = Mounted::new(view(inputs.source.into_live()));
            inputs.bind(cx, node, &mut widget);
            Ok(widget)
        })
        .names(name, name)
        .events(&[ViewEvent::Press]);
        definition.description = Some(Rc::new(Description {
            decode: Box::new(move |reader| Ok(Rc::new(decode(reader)?))),
            write: |component, node, data| {
                let write = bindings::get::<WriteInputs<Rc<T>>>(component, node)?;
                (write.0)(typed::<T>(node, data)?);
                Ok(())
            },
        }));
        definition
            .metadata
            .properties
            .extend(fields.iter().map(|name| (*name).to_owned()));
        definition
    }
}
