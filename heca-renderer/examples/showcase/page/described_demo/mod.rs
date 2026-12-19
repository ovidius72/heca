//! Compare a described panel with its native twin.
use super::*;
mod description;
mod native_twin;
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct DescribedDemo {
    theme: Rc<Theme>,
}
impl heca_grid_ui::component::View for DescribedDemo {
    fn render(&self) -> impl Component {
        // What a click means is the host's business — `realize` only hands back the node's own intent.
        let emit: IntentEmitter = Rc::new(|intent: Intent| {
            println!(
                "[showcase] described intent: {} {:?}",
                intent.action, intent.args
            );
        });
        let mut forms = FormBindings::default();
        let described = realize(&Self::description(), &self.theme, &emit, &mut forms)
            .expect("the compiled showcase fixture must match the library registry");

        Flex::row()
            .gap(Spacing::S6)
            .align("start")
            .child(described)
            .child(native_twin::NativeTwin::new())
    }
}
