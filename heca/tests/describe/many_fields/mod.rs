use heca::Describe as WireView;
use heca_grid_ui::{Component, Label, builders::LiveValue, component::View};

#[heca_grid_ui::view]
#[derive(PartialEq, WireView)]
pub struct ManyFields {
    title: LiveValue<String>,
    #[optional]
    a: LiveValue<bool>,
    #[optional]
    b: LiveValue<bool>,
    #[optional]
    c: LiveValue<bool>,
    #[optional]
    d: LiveValue<bool>,
    #[optional]
    e: LiveValue<bool>,
    #[optional]
    f: LiveValue<bool>,
    #[optional]
    g: LiveValue<bool>,
    #[optional]
    h: LiveValue<bool>,
    #[optional]
    i: LiveValue<bool>,
    #[optional]
    j: LiveValue<bool>,
    #[optional]
    k: LiveValue<bool>,
    #[optional]
    payload: LiveValue<Payload>,
}

impl View for ManyFields {
    fn render(&self) -> impl Component {
        Label::new(self.title.clone())
    }
}

thread_local! {
    static DECODES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Default, PartialEq, serde::Deserialize)]
#[serde(from = "String")]
pub struct Payload(String);

impl From<String> for Payload {
    fn from(value: String) -> Self {
        DECODES.set(DECODES.get() + 1);
        Self(value)
    }
}

impl Clone for Payload {
    fn clone(&self) -> Self {
        COPIES.set(COPIES.get() + 1);
        Self(self.0.clone())
    }
}

pub fn counts() -> (usize, usize) {
    (DECODES.replace(0), COPIES.replace(0))
}
