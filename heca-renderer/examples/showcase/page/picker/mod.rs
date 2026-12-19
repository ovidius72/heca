use super::*;
use heca_grid_ui::{BoundChildren, component::View};

pub(super) trait Preset: Copy + PartialEq + std::fmt::Debug + 'static {
    fn label(self) -> String {
        format!("{self:?}").to_ascii_uppercase()
    }
}

impl Preset for FrameStyle {}
impl Preset for Intensity {}
impl Preset for WidgetSize {}
impl Preset for GlowLevel {
    fn label(self) -> String {
        self.label().into()
    }
}
impl Preset for f32 {
    fn label(self) -> String {
        self.to_string()
    }
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct Picker<T: Preset> {
    name: &'static str,
    value: Signal<T>,
    presets: Rc<[T]>,
}

impl<T: Preset> View for Picker<T> {
    fn render(&self) -> impl Component {
        let value = self.value;
        let presets = self.presets.clone();
        let choices = presets.clone();
        Grid::new()
            .template_column("auto auto")
            .align("center")
            .gap(Spacing::S4)
            .child(
                Label::new(self.name)
                    .content_tone(Tone::Muted)
                    .font_size(heca_grid_ui::style::TextSize::Xs),
            )
            .child(
                Select::from(presets.iter().map(|p| p.label()))
                    .child(BoundChildren::new(
                        move || {
                            let actual = value.get();
                            (!presets.contains(&actual))
                                .then(|| actual.label())
                                .into_iter()
                                .collect()
                        },
                        |name: &String| Choice::labeled(name.clone(), name.clone()),
                    ))
                    .value(move || value.get().label())
                    .on_change(move |label| {
                        // The extra option is the current value already. Only a preset changes it.
                        if let Some(preset) = choices.iter().find(|p| p.label() == label) {
                            value.set(*preset);
                        }
                    }),
            )
    }
}
