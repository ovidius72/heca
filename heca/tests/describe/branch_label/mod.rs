use heca_grid_ui::{
    Component, Label, Row,
    builders::{LiveValue, Parent},
    component::View,
};

#[heca_grid_ui::view]
#[derive(PartialEq, heca::Describe)]
pub struct BranchLabel {
    name: LiveValue<String>,
    #[optional]
    active: LiveValue<bool>,
}

impl View for BranchLabel {
    fn render(&self) -> impl Component {
        Row::new()
            .current(self.active.clone())
            .child(Label::new(self.name.clone()))
    }
}
