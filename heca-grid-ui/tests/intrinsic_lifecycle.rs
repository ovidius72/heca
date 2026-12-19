use heca_grid_ui::component::View;
use heca_grid_ui::prelude::*;
use heca_grid_ui::runtime::{WindowFrame, WindowTree};
use heca_grid_ui::{Base, Size, unmount_child};
use heca_reactive::{Memo, Signal, SignalGet, SignalUpdate, create_memo, signal};
use std::{cell::RefCell, rc::Rc};

type Log = Rc<RefCell<Vec<&'static str>>>;

struct Watcher {
    base: Base,
    count: Signal<i32>,
    enabled: Signal<bool>,
    seen: Rc<RefCell<Vec<(i32, bool)>>>,
}

#[heca_grid_ui::widget]
impl Component for Watcher {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

#[heca_grid_ui::lifecycle]
impl Watcher {
    fn on_mount(&self, cx: &heca_grid_ui::component::MountEffects) {
        let count = self.count;
        let enabled = self.enabled;
        let seen = self.seen.clone();
        let pairs = create_memo(move |_| count.get() / 2);
        cx.effect(
            move || (pairs.get(), enabled.get()),
            heca_reactive::Initial::Skip,
            move |value| seen.borrow_mut().push(value),
        );
    }
}

#[test]
fn standalone_roots_deliver_a_memo_and_signal_selection_only_in_their_own_turn() {
    let count = signal(0);
    let enabled = signal(false);
    let make = || {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let mut window = WindowTree::new(
            Watcher {
                base: Base::new(),
                count,
                enabled,
                seen: seen.clone(),
            },
            Theme::default(),
        );
        window.frame(Size::new(200.0, 100.0), 0.0);
        (window, seen)
    };
    let (mut left, a) = make();
    let (mut right, b) = make();
    count.set(1);
    left.frame(Size::new(200.0, 100.0), 0.0);
    assert!(a.borrow().is_empty());
    count.set(2);
    enabled.set(true);
    right.frame(Size::new(200.0, 100.0), 0.0);
    assert_eq!(&*b.borrow(), &[(1, true)]);
    assert!(a.borrow().is_empty());
    left.handle(&Event::TextInput("x".into()));
    assert_eq!(&*a.borrow(), &[(1, true)]);
}

#[derive(PartialEq)]
#[heca_grid_ui::view]
struct Caption<T: ToString + PartialEq + 'static> {
    value: T,
    log: Log,
}

#[heca_grid_ui::lifecycle]
impl<T: ToString + PartialEq + 'static> Caption<T> {
    fn on_mount(&self) -> Guard {
        self.log.borrow_mut().push("mount");
        Guard(self.log.clone())
    }

    fn on_unmount(&self) {
        self.log.borrow_mut().push("unmount");
    }
}

impl<T: ToString + PartialEq + 'static> View for Caption<T> {
    fn render(&self) -> impl Component {
        Label::new(self.value.to_string())
    }
}

struct Guard(Log);

impl Drop for Guard {
    fn drop(&mut self) {
        self.0.borrow_mut().push("release");
    }
}

#[test]
fn handing_a_generic_view_new_props_replaces_its_child_not_its_subscription() {
    let log = Log::default();
    let mut caption = Caption::<i32>::new(1, log.clone());
    let size = Size::new(240.0, 100.0);
    heca_grid_ui::testing::frame(&mut caption, size);
    Caption::<i32>::new(2, log.clone()).hand_to(&mut caption);
    heca_grid_ui::testing::frame(&mut caption, size);
    assert_eq!(caption.text_summary().as_deref(), Some("2"));
    assert_eq!(&*log.borrow(), &["mount"]);
    drop(caption);
    assert_eq!(&*log.borrow(), &["mount", "unmount", "release"]);
}

type ReleasedReadings = Rc<RefCell<Vec<(Memo<i32>, Option<i32>)>>>;

#[derive(PartialEq)]
#[heca_grid_ui::view]
struct Monitor {
    source: Signal<i32>,
    released: ReleasedReadings,
}

struct LastReading(Memo<i32>, ReleasedReadings, Signal<i32>);

impl Drop for LastReading {
    fn drop(&mut self) {
        assert!(
            self.2.try_get_untracked().is_some(),
            "mount source disposed before guard"
        );
        self.1
            .borrow_mut()
            .push((self.0, self.0.try_get_untracked()));
    }
}

#[heca_grid_ui::lifecycle]
impl Monitor {
    fn on_mount(&self) -> LastReading {
        let source = self.source;
        LastReading(
            create_memo(move |_| source.get()),
            self.released.clone(),
            source,
        )
    }
}

impl View for Monitor {
    fn render(&self) -> impl Component {
        Label::new("Monitor")
    }
}

#[test]
fn removing_one_monitor_releases_its_reader_after_its_guard_even_if_kept_detached() {
    let first = signal(1);
    let second = signal(2);
    let released = Rc::new(RefCell::new(Vec::new()));
    let mut window = WindowTree::new(
        Flex::column()
            .child(Monitor::new(first, released.clone()))
            .child(Monitor::new(second, released.clone())),
        Theme::default(),
    );
    window.frame(Size::new(240.0, 100.0), 0.0);
    first.set(10);
    let detached = unmount_child(window.tree_mut(), 0).expect("the first monitor");
    let readings = || {
        released
            .borrow()
            .iter()
            .map(|(reader, last)| (*last, reader.try_get_untracked()))
            .collect::<Vec<_>>()
    };
    first.set(11);
    assert_eq!(readings(), [(Some(10), None)]);
    second.set(20);
    drop(window);
    assert_eq!(readings(), [(Some(10), None), (Some(20), None)]);
    drop(detached);
}

struct Player<T: 'static> {
    base: Base,
    clip: T,
    log: Log,
}

#[heca_grid_ui::widget]
impl<T: 'static> Component for Player<T> {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

#[heca_grid_ui::lifecycle]
impl<T: 'static> Player<T> {
    fn on_mount(&self) -> Guard {
        self.log.borrow_mut().push("mount");
        Guard(self.log.clone())
    }

    fn on_appear(&self) {
        self.log.borrow_mut().push("play");
    }
    fn on_disappear(&self) {
        self.log.borrow_mut().push("pause");
    }
    fn on_unmount(&self) {
        let _still_intact = &self.clip;
        self.log.borrow_mut().push("unmount");
    }
}

#[test]
fn a_generic_native_widget_owns_its_guard_until_after_its_last_hook() {
    let log = Log::default();
    let hidden = signal(true);
    let player = || Player {
        base: Base::new(),
        clip: String::from("clip"),
        log: log.clone(),
    };
    drop(player());
    assert!(
        log.borrow().is_empty(),
        "a never-mounted value has no hooks to release"
    );
    let mut window = WindowTree::new(
        Flex::column().child(player().width(100.0).height(40.0).hidden(hidden)),
        Theme::default(),
    );
    let size = Size::new(240.0, 100.0);
    window.frame(size, 0.0);
    assert_eq!(&*log.borrow(), &["mount"]);
    for hide in [false, true, false] {
        hidden.set(hide);
        window.frame(size, 0.0);
    }
    let detached = unmount_child(window.tree_mut(), 0).expect("the mounted player");
    let expected = [
        "mount", "play", "pause", "play", "pause", "unmount", "release",
    ];
    assert_eq!(
        &*log.borrow(),
        &expected,
        "removal, not Rust drop, ends the mount"
    );
    drop(detached);
    assert_eq!(&*log.borrow(), &expected);
}

#[test]
fn a_concrete_widget_at_the_window_root_also_tears_down_while_intact() {
    let log = Log::default();
    let player = Player {
        base: Base::new(),
        clip: 42,
        log: log.clone(),
    };
    let mut window = WindowTree::new(player.width(100.0).height(40.0), Theme::default());
    window.frame(Size::new(200.0, 100.0), 0.0);
    drop(window);
    assert_eq!(
        &*log.borrow(),
        &["mount", "play", "pause", "unmount", "release"]
    );
}

#[test]
fn a_new_type_at_the_same_key_unmounts_the_old_view_and_releases_its_guard() {
    use heca_grid_ui::WidgetModel;
    let log = Log::default();
    let mut before = WidgetModel::new(Caption::<i32>::new(1, log.clone()).key("action"));
    heca_grid_ui::testing::frame(before.as_mut(), Size::new(240.0, 100.0));
    let mut after = WidgetModel::new(Button::from("Run").key("action"));
    assert!(!heca_grid_ui::reconcile::carry_keyed(before, &mut after));
    assert_eq!(&*log.borrow(), &["mount", "unmount", "release"]);
}

#[test]
fn keyed_native_hooks_finish_on_the_receiver_that_mounted() {
    let mounted = Log::default();
    let fresh = Log::default();
    let player = |log: Log| {
        heca_grid_ui::WidgetModel::new(
            Player {
                base: Base::new(),
                clip: (),
                log,
            }
            .key("media")
            .hidden(true),
        )
    };
    let mut before = player(mounted.clone());
    heca_grid_ui::LayoutEngine::new().compute(before.as_mut(), Size::new(240., 100.));
    let mut next = player(fresh.clone());
    heca_grid_ui::reconcile::carry_keyed(before, &mut next);
    drop(next);
    assert!(fresh.borrow().is_empty());
    assert_eq!(&*mounted.borrow(), &["mount", "unmount", "release"]);
}

#[derive(PartialEq)]
#[heca_grid_ui::view]
struct ReadingParent {
    value: i32,
    released: ReleasedReadings,
}

impl View for ReadingParent {
    fn render(&self) -> impl Component {
        Monitor::new(signal(self.value), self.released.clone()).key("reader")
    }
}

#[test]
fn keyed_mount_guard_can_read_its_original_source_after_parent_refresh() {
    use heca_grid_ui::WidgetModel;
    let released = ReleasedReadings::default();
    let parent =
        |value| WidgetModel::new(ReadingParent::new(value, released.clone()).key("parent"));
    let mut tree = parent(1);
    for value in 2..6 {
        heca_grid_ui::testing::frame(tree.as_mut(), Size::new(240.0, 100.0));
        let mut next = parent(value);
        heca_grid_ui::reconcile::carry_keyed(tree, &mut next);
        tree = next;
    }
    heca_grid_ui::testing::frame(tree.as_mut(), Size::new(240.0, 100.0));
    assert!(released.borrow().is_empty());
    drop(tree);
    let readings = released.borrow();
    assert_eq!(readings.len(), 1);
    assert_eq!(readings[0].1, Some(1));
}
