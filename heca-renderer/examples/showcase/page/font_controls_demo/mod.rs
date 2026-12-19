use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct FontControlsDemo {
    font: Signal<f32>,
}

impl heca_grid_ui::component::View for FontControlsDemo {
    fn render(&self) -> impl Component {
        Flex::row()
            .gap(Spacing::S4)
            .align("center")
            .child(Picker::new(
                "FONT",
                self.font,
                [
                    8.0,
                    10.0,
                    12.0,
                    15.0,
                    heca_theme::DEFAULT_UI_FONT,
                    20.0,
                    28.0,
                ],
            ))
            .child(Input::new().default_value("SIZED"))
            .child(Select::from(["ALPHA", "BETA", "GAMMA"]))
            .child(Label::new("Aa"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picker_displays_the_actual_font_even_between_presets() {
        let theme = Theme::default();
        let font = signal(theme.font_size());
        let mut ui = WindowTree::new(FontControlsDemo::new(font), theme);
        for value in [16.0, 17.5, 20.0] {
            font.set(value);
            let scene = ui.frame(Size::new(900.0, 200.0), 0.0);
            assert!(
                scene
                    .iter()
                    .any(|cmd| matches!(cmd, DrawCommand::Text(t) if t.text == value.to_string()))
            );
        }
    }
}
