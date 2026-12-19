use crate::{Initial, MountCx};
use heca_grid_ui::{
    Component, Event, Input, Size, Theme, WindowContext,
    builders::LiveValue,
    component::View,
    runtime::{WindowFrame, WindowTree},
};
use heca_reactive::{SignalUpdate, signal};
use std::{cell::RefCell, rc::Rc};

type Log = Rc<RefCell<Vec<String>>>;

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct Preview {
    file: LiveValue<String>,
    other: LiveValue<String>,
    log: Log,
}

#[heca_grid_ui::lifecycle]
impl Preview {
    fn on_mount(&self, cx: &MountCx) {
        self.log.borrow_mut().push("mount".into());
        let log = self.log.clone();
        cx.effect(&self.file, Initial::Run, move |path| {
            log.borrow_mut().push(path)
        });
        let log = self.log.clone();
        cx.effect(&self.other, Initial::Skip, move |path| {
            log.borrow_mut().push(format!("other:{path}"))
        });
    }

    fn on_unmount(&self) {
        self.log.borrow_mut().push("unmount".into());
    }
}

impl View for Preview {
    fn render(&self) -> impl Component {
        Input::new()
    }
}

#[test]
fn handing_a_new_source_to_a_mounted_field_retargets_only_that_field() {
    WindowContext::install_mount_context(MountCx::new(Default::default()));
    let a = signal("a".to_owned());
    let b = signal("b".to_owned());
    let log = Log::default();
    let view = |file| Preview::new(file, a, log.clone());
    let mut window = WindowTree::new(view(a), Theme::default());
    let size = Size::new(280.0, 100.0);
    window.frame(size, 0.0);
    assert_eq!(&*log.borrow(), &["mount", "a"]);
    a.set("obsolete".into());
    view(b).hand_to(window.tree_mut());
    a.set("only-other".into());
    b.set("latest".into());
    window.handle(&Event::TextInput("x".into()));
    let mut changes = log.borrow()[2..].to_vec();
    changes.sort();
    assert_eq!(changes, ["latest", "other:only-other"]);
    window.frame(size, 0.0);
    b.set("cancelled".into());
    drop(window);
    a.set("gone".into());
    let mut next = WindowTree::new(Input::new(), Theme::default());
    next.frame(size, 0.0);
    assert_eq!(log.borrow().last().unwrap(), "unmount");
    assert_eq!(log.borrow().len(), 5);
}

#[test]
fn each_window_delivers_its_own_effects_even_while_hidden_and_removal_cancels_pending_work() {
    use heca_grid_ui::{
        Flex,
        builders::{Parent, PresenceExt},
    };
    let source = signal(String::from("first"));
    let size = Size::new(280.0, 100.0);
    let make = || {
        WindowContext::install_mount_context(MountCx::new(Default::default()));
        let context = WindowContext::capture();
        let log = Log::default();
        let hidden = signal(false);
        let mut window = WindowTree::new(
            Flex::column()
                .hidden(hidden)
                .child(Preview::new(source, "fixed", log.clone())),
            Theme::default(),
        );
        window.frame(size, 0.0);
        (context, log, window, hidden)
    };
    let (a, log_a, mut left, hidden) = make();
    let (b, log_b, mut right, _) = make();
    hidden.set(true);
    source.set("second".into());
    right.frame(size, 0.0);
    assert_eq!(&*log_a.borrow(), &["mount", "first"]);
    assert_eq!(&*log_b.borrow(), &["mount", "first", "second"]);
    a.enter();
    left.frame(size, 0.0);
    assert_eq!(&*log_a.borrow(), &["mount", "first", "second"]);
    source.set("discarded on left".into());
    let _detached = heca_grid_ui::unmount_child(left.tree_mut(), 0).unwrap();
    left.frame(size, 0.0);
    assert_eq!(&*log_a.borrow(), &["mount", "first", "second", "unmount"]);
    b.enter();
    right.frame(size, 0.0);
    assert_eq!(log_b.borrow().last().unwrap(), "discarded on left");
}

#[test]
fn an_equal_value_and_a_handoff_reversed_before_render_do_not_fire_the_effect() {
    WindowContext::install_mount_context(MountCx::new(Default::default()));
    let a = signal(String::from("same"));
    let b = signal(String::from("same"));
    let log = Log::default();
    let make = |file| Preview::new(file, "fixed", log.clone());
    let size = Size::new(280.0, 100.0);
    let mut window = WindowTree::new(make(a), Theme::default());
    window.frame(size, 0.0);
    make(b).hand_to(window.tree_mut());
    make(a).hand_to(window.tree_mut());
    b.set("abandoned".into());
    a.set("intermediate".into());
    a.set("same".into());
    window.frame(size, 0.0);
    assert_eq!(&*log.borrow(), &["mount", "same"]);
    a.set("still attached".into());
    window.frame(size, 0.0);
    assert_eq!(&*log.borrow(), &["mount", "same", "still attached"]);
}

#[test]
fn moving_the_owner_keeps_its_pending_delivery_and_does_not_run_initial_again() {
    use heca_grid_ui::{Flex, builders::Parent};
    WindowContext::install_mount_context(MountCx::new(Default::default()));
    let file = signal(String::from("first"));
    let log = Log::default();
    let left = Flex::column().child(Preview::new(file, "fixed", log.clone()));
    let mut window = WindowTree::new(Flex::row().child([left, Flex::column()]), Theme::default());
    let size = Size::new(280.0, 100.0);
    window.frame(size, 0.0);
    file.set("in transit".into());
    let parents = &mut window.tree_mut().base_mut().children;
    let preview = parents[0].base_mut().children.pop().expect("preview");
    parents[1].base_mut().children.push(preview);
    window.frame(size, 0.0);
    file.set("after move".into());
    window.handle(&Event::TextInput("x".into()));
    drop(window);
    assert_eq!(
        &*log.borrow(),
        &["mount", "first", "in transit", "after move", "unmount"]
    );
}

#[test]
fn a_seated_provider_can_react_without_a_visible_body_and_stops_when_removed() {
    use crate::{ChromeCtx, ContainerContribution, Contribution, Provider, RegionSet};
    use heca_reactive::Signal;
    struct Dock(Signal<String>, Log);
    #[crate::provider]
    impl Provider for Dock {
        fn id(&self) -> &str {
            "trace"
        }
        fn title(&self) -> &str {
            "Trace"
        }
        fn supported_regions(&self) -> RegionSet {
            RegionSet::sidebars()
        }
        fn build_contribution(&self, _: &ChromeCtx<'_>) -> Contribution {
            Contribution::Container(ContainerContribution::new(self, |_, _| Input::new()))
        }
    }
    #[heca_grid_ui::lifecycle]
    impl Dock {
        fn on_mount(&self, cx: &MountCx) {
            let seen = self.1.clone();
            cx.effect(self.0, Initial::Skip, move |v| seen.borrow_mut().push(v));
        }
    }
    let bus = crate::chrome::ChromeEventBus::default();
    WindowContext::install_mount_context(MountCx::new(bus.clone()));
    let mut host = crate::chrome::ChromeHost::new(bus);
    let seen = Log::default();
    let value = signal(String::new());
    crate::regions("sidebar.left").append(Dock(value, seen.clone()));
    host.mount_pending(&[]);
    let mut window = WindowTree::new(Input::new(), Theme::default());
    value.set("while seated".into());
    window.frame(Size::new(200.0, 100.0), 0.0);
    value.set("after removal".into());
    crate::regions("sidebar.left").remove("trace");
    host.apply_pending();
    window.handle(&Event::TextInput("x".into()));
    assert_eq!(&*seen.borrow(), &["while seated"]);
}
