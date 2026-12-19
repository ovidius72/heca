use heca_grid_ui::prelude::*;
use heca_grid_ui::widgets::Overlay;
use heca_grid_ui::{
    DrawCommand, Point, Size,
    runtime::{WindowFrame, WindowHost, WindowTree},
};
use heca_reactive::{Signal, SignalUpdate, signal};
use std::{cell::RefCell, rc::Rc};

type Log = Rc<RefCell<Vec<&'static str>>>;

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct Preview {
    log: Log,
}

impl heca_grid_ui::component::View for Preview {
    fn render(&self) -> impl Component {
        Label::new("Preview")
    }
}

#[heca_grid_ui::lifecycle]
impl Preview {
    fn on_mount(&self) {
        self.log.borrow_mut().push("mount");
    }
    fn on_appear(&self) {
        self.log.borrow_mut().push("appear");
    }
    fn on_disappear(&self) {
        self.log.borrow_mut().push("disappear");
    }
    fn on_unmount(&self) {
        self.log.borrow_mut().push("unmount");
    }
}

fn watched_label() -> (heca_grid_ui::component::Mounted<Preview>, Log) {
    let log = Log::default();
    (Preview::new(log.clone()), log)
}

#[test]
fn removing_a_hidden_branch_unmounts_the_kept_subtree_immediately() {
    let (preview, log) = watched_label();
    let mut window = WindowTree::new(
        Flex::row().child(Flex::column().hidden(true).child(preview)),
        Theme::default(),
    );
    window.frame(Size::new(240.0, 100.0), 0.0);
    let detached = heca_grid_ui::unmount_child(window.tree_mut(), 0).expect("the mounted subtree");
    assert_eq!(&*log.borrow(), &["mount", "unmount"]);
    drop(detached);
    assert_eq!(&*log.borrow(), &["mount", "unmount"]);
}

#[test]
fn an_overlay_can_hide_and_reappear_without_remounting_its_content() {
    let open = signal(false);
    let (label, log) = watched_label();
    let mut window = WindowTree::new(Overlay::new().open(open).panel(label), Theme::default());
    let size = Size::new(320.0, 100.0);
    window.frame(size, 0.0);
    assert_eq!(&*log.borrow(), &["mount"]);
    for visible in [true, false, true] {
        open.set(visible);
        window.frame(size, 1.0);
        window.frame(size, 1.0);
    }
    assert_eq!(&*log.borrow(), &["mount", "appear", "disappear", "appear"]);
    drop(window);
    assert_eq!(
        &*log.borrow(),
        &[
            "mount",
            "appear",
            "disappear",
            "appear",
            "disappear",
            "unmount"
        ]
    );
}

#[test]
fn a_partly_visible_row_appears_but_a_fully_clipped_row_does_not() {
    let (row, log) = watched_label();
    let region = ScrollRegion::new()
        .smooth_scroll(false)
        .width(160.0)
        .height(60.0)
        .child(Flex::column().height(80.0))
        .child(row.key("preview"))
        .child(Flex::column().height(80.0));
    let mut window = WindowTree::new(region, Theme::default());
    let size = Size::new(300.0, 200.0);
    window.frame(size, 0.0);
    assert_eq!(
        &*log.borrow(),
        &["mount"],
        "inside the window but below the scroll clip"
    );
    let bounds = |window: &WindowTree<ScrollRegion>| {
        heca_grid_ui::node_with_key(window.tree(), "preview")
            .expect("preview row")
            .base()
            .bounds
    };
    let before = bounds(&window);
    let viewport = window.tree().base().bounds;
    let halfway = before.loc.y + before.size.h / 2.0 - (viewport.loc.y + viewport.size.h);
    let offset = window.tree_mut().scroll_to(halfway as f32);
    window.frame(size, 1.0);
    window.frame(size, 1.0);
    let region = window.tree().base().bounds;
    let row = bounds(&window);
    let overlap = region.intersection(row);
    assert!(
        overlap.is_some_and(|r| r.size.h < row.size.h),
        "expected partial visibility: offset {offset}, region {region:?}, row {row:?} (was {before:?})"
    );
    assert_eq!(&*log.borrow(), &["mount", "appear"]);
    window.tree_mut().scroll_to(0.0);
    window.frame(size, 1.0);
    window.frame(size, 1.0);
    drop(window);
    assert_eq!(&*log.borrow(), &["mount", "appear", "disappear", "unmount"]);
}

#[test]
fn the_picture_of_a_selected_option_does_not_make_its_label_appear() {
    let (label, log) = watched_label();
    let select = Select::new()
        .child(Choice::new("preview").child(Flex::row().child(label)))
        .default_value("preview");
    let mut window = WindowTree::new(select, Theme::default());
    let scene = window.frame(Size::new(320.0, 100.0), 0.0);
    assert!(
        scene
            .iter()
            .any(|cmd| matches!(cmd, DrawCommand::Text(t) if t.text == "Preview"))
    );
    drop(window);
    assert_eq!(&*log.borrow(), &["mount", "unmount"]);
}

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

#[test]
fn unchanged_projection_reuses_the_measured_box() {
    let mut host = Controller {
        ui: WindowTree::new(Flex::column().height(Length::FULL), Theme::default()),
        measured_height: signal(String::new()),
    };
    let size = Size::new(320., 200.);
    host.frame(size, 0.);
    host.ui.interact(|tree| heca_grid_ui::settle_focus(tree));
    host.frame(size, 0.);
    assert!(!host.ui.was_measured());
    host.frame(Size::new(320., 300.), 0.);
    assert!(host.ui.was_measured());
}

#[derive(PartialEq)]
#[heca_grid_ui::view]
struct TimerView {}

impl heca_grid_ui::component::View for TimerView {
    fn render(&self) -> impl Component {
        let mut tree = Flex::row();
        tree.base_mut()
            .timer(|| (true, Some(std::time::Duration::from_secs(1))));
        tree
    }
}

#[test]
fn a_timer_mounted_after_the_frame_tick_schedules_its_first_turn() {
    let mut window = WindowTree::new(TimerView::new(), Theme::default());
    let size = Size::new(320., 200.);
    window.frame(size, 0.);
    assert_eq!(window.next_redraw(), Some(0.));
    window.frame(size, 0.);
    assert!(window.next_redraw().is_some_and(|delay| delay > 0.));
}
