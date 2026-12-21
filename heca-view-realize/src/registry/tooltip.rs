//! A described tooltip owns its mounted content and its form registrations together.
use super::{FormBindings, RealizeCx, RealizeError, ViewNode, bindings, described_child};
use heca_grid_ui::{Component, widgets::tooltip::Tip};
use std::rc::Rc;

struct Child {
    node: ViewNode,
    tip: Tip,
    forms: Rc<FormBindings>,
    owner: Option<String>,
    emit: crate::IntentEmitter,
}

pub(super) struct Binding {
    child: Option<Rc<Child>>,
    text: bool,
}

impl Binding {
    pub(super) fn new(node: &ViewNode) -> Self {
        Self {
            child: None,
            text: node
                .props
                .get("tooltip")
                .and_then(heca_view::PropValue::as_text)
                .is_some(),
        }
    }

    /// Only a wire declaration can be removed by omitting it in a later description.
    pub(super) fn take_previous(widget: &mut dyn Component) -> Option<Tip> {
        let binding = &bindings::instance(widget)?.tooltip;
        if binding.child.is_some() || binding.text {
            widget.base_mut().tooltip.take()
        } else {
            None
        }
    }

    pub(super) fn install(
        self,
        widget: &mut dyn Component,
        node: &ViewNode,
        forms: &mut FormBindings,
    ) {
        let tip = self
            .child
            .as_ref()
            .map(|child| child.tip.clone())
            .or_else(|| crate::text_tip(node));
        if let Some(instance) = bindings::instance(widget) {
            forms.replace_slot(
                instance.tooltip.child.as_ref().map(|child| &child.forms),
                self.child.as_ref().map(|child| &child.forms),
            );
            instance.tooltip = self;
        }
        if tip.is_some() {
            widget.base_mut().tooltip = tip;
            crate::apply_tip_options(widget, node);
        }
    }
}

impl RealizeCx<'_> {
    pub(super) fn prepare_tip(
        &mut self,
        widget: &mut dyn Component,
        node: &ViewNode,
        index: Option<usize>,
    ) -> Result<Binding, RealizeError> {
        let mut next = Binding::new(node);
        let previous = bindings::instance(widget).map(|instance| &instance.tooltip);
        if let Some(index) = index {
            let declaration = described_child(node, index).expect("tooltip index from this node");
            next.child = Some(match previous.and_then(|binding| binding.child.as_ref()) {
                Some(child)
                    if child.node == *declaration
                        && child.owner.as_deref() == self.owner
                        && Rc::ptr_eq(&child.emit, self.emit) =>
                {
                    child.clone()
                }
                _ => {
                    let mut fields = FormBindings::default();
                    let tip = self.with_forms(&mut fields, |cx| cx.widget_tip(node, index))?;
                    Rc::new(Child {
                        node: declaration.clone(),
                        tip,
                        forms: Rc::new(fields),
                        owner: self.owner.map(str::to_owned),
                        emit: self.emit.clone(),
                    })
                }
            });
        }
        Ok(next)
    }
}
