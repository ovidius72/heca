use heca_grid_ui::prelude::*;
use heca_grid_ui::{
    DrawCommand, Point, Size,
    runtime::{WindowFrame, WindowHost, WindowTree},
};
use heca_reactive::{Signal, SignalUpdate, signal};

struct Controller {
    ui: WindowTree<Flex>,
    measured_height: Signal<String>,
}

impl WindowHost for Controller {
    type Tree = Flex;
    fn ui_root(&mut self) -> &mut WindowTree<Flex> {
        &mut self.ui
    }
    fn projection(&self) -> Option<fn(&mut Self)> {
        Some(|host| {
            host.measured_height
                .set(host.ui.tree().base().bounds.size.h.to_string());
        })
    }
}

#[test]
fn the_first_scene_contains_the_projection_of_this_frames_box() {
    let height = signal(String::new());
    let mut host = Controller {
        ui: WindowTree::new(
            Flex::column()
                .height(Length::FULL)
                .child(Label::new(height)),
            Theme::default(),
        ),
        measured_height: height,
    };
    for h in [100.0, 60.0, 185.0] {
        let scene = host.frame(Size::new(320.0, h), 0.0);
        assert!(
            scene
                .iter()
                .any(|c| matches!(c, DrawCommand::Text(t) if t.text == h.to_string()))
        );
    }
}

#[test]
fn a_press_updates_the_next_scene_without_rebuilding_the_tree() {
    let title = signal(String::from("before"));
    let mut root = WindowTree::new(
        Button::from("change")
            .child(Label::new(title))
            .on_click(move |_| title.set("after".into())),
        Theme::default(),
    );
    let size = Size::new(320.0, 100.0);
    root.frame(size, 0.0);
    let rect = root.tree().base().bounds;
    let at = Point::new(
        rect.loc.x + rect.size.w / 2.0,
        rect.loc.y + rect.size.h / 2.0,
    );
    root.handle(&Event::pointer_pressed(at, PointerButton::Left));
    root.handle(&Event::pointer_released(at, PointerButton::Left));
    let scene = root.frame(size, 0.0);
    assert!(
        scene
            .iter()
            .any(|c| matches!(c, DrawCommand::Text(t) if t.text == "after"))
    );
}
