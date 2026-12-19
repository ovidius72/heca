use super::ChromeHost;
use crate::chrome::{
    ChromeSignals, DragItemRegistry, SharedChromeState, window::scene::build_region_content,
};
use crate::{
    ChromeCtx, ChromeEvent, ChromeIntentEmitter, ContainerContribution, Contribution, MountCx,
    Provider, RegionId, RegionSet, regions,
};
use heca_grid_ui::{
    Length, Size, Theme,
    runtime::{WindowFrame, WindowTree},
};
use std::{cell::RefCell, rc::Rc};

type Log = Rc<RefCell<Vec<&'static str>>>;
struct Rooms {
    log: Log,
    body_log: Log,
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct RoomBody {
    log: Log,
}

#[heca_grid_ui::lifecycle]
impl RoomBody {
    fn on_mount(&self) {
        self.log.borrow_mut().push("mount");
    }
    fn on_unmount(&self) {
        self.log.borrow_mut().push("unmount");
    }
}

impl heca_grid_ui::component::View for RoomBody {
    fn render(&self) -> impl heca_grid_ui::Component {
        use heca_grid_ui::{IdentityExt, builders::HintExt};
        heca_grid_ui::Input::new()
            .key("editor")
            .on_hint(crate::Intent::new("rooms.edit"))
    }
}
struct Guard {
    log: Log,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.log.borrow_mut().push("release");
    }
}

#[crate::provider]
impl Provider for Rooms {
    fn id(&self) -> &str {
        "rooms"
    }
    fn title(&self) -> &str {
        "Rooms"
    }
    fn supported_regions(&self) -> RegionSet {
        RegionSet::sidebars()
    }
    fn build_contribution(&self, _: &ChromeCtx<'_>) -> Contribution {
        let log = self.body_log.clone();
        Contribution::Container(ContainerContribution::new(self, move |_, _| {
            log.borrow_mut().push("build");
            RoomBody::new(log.clone())
        }))
    }
}

#[heca_grid_ui::lifecycle]
impl Rooms {
    fn on_mount(&self, cx: &MountCx) -> (crate::ChromeSubscription, Guard) {
        self.log.borrow_mut().push("mount");
        let log = self.log.clone();
        (
            cx.on("pane.active.changed", move |_| {
                log.borrow_mut().push("heard")
            }),
            Guard {
                log: self.log.clone(),
            },
        )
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

#[test]
fn removing_a_queued_dock_before_placement_never_starts_its_work() {
    let mut host = ChromeHost::new(Default::default());
    let log = Log::default();
    regions("sidebar.left")
        .append(Rooms {
            log: log.clone(),
            body_log: Log::default(),
        })
        .remove("rooms");
    host.mount_pending(&[]);
    assert!(log.borrow().is_empty());
}

#[test]
fn the_provider_outlives_rebuilt_and_moved_content_but_not_its_seat() {
    let log = Log::default();
    let chrome = SharedChromeState::new(Length::Px(260.0), Length::Px(260.0));
    let mut host = ChromeHost::new(chrome.events());
    regions("sidebar.left").append(Rooms {
        log: log.clone(),
        body_log: Log::default(),
    });
    host.mount_pending(&[]);

    let theme = Theme::default();
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = ChromeCtx::for_build(&chrome, &theme, &emit, &catalog);
    let build = |host: &ChromeHost, region| {
        build_region_content(
            host,
            region,
            &ctx,
            &mut ChromeSignals::default(),
            &mut DragItemRegistry::default(),
        )
        .expect("the dock is seated in this region")
    };
    let left = RegionId::LeftSidebar;
    let right = RegionId::RightSidebar;
    let size = Size::new(320.0, 240.0);
    let mut window = WindowTree::new(build(&host, left), theme.clone());
    window.frame(size, 0.0);
    *window.tree_mut() = build(&host, left);
    window.frame(size, 0.0);
    host.move_container("rooms", right)
        .expect("rooms supports either sidebar");
    *window.tree_mut() = build(&host, right);
    window.frame(size, 0.0);
    assert_eq!(&*log.borrow(), &["mount", "appear"]);

    chrome.set_container_collapsed("rooms", true);
    *window.tree_mut() = build(&host, right);
    window.frame(size, 0.0);
    let fire = || {
        chrome
            .events()
            .emit(ChromeEvent::PaneActiveChanged { pane: None })
    };
    fire();
    chrome.set_container_collapsed("rooms", false);
    *window.tree_mut() = build(&host, right);
    window.frame(size, 0.0);
    regions("sidebar.right").remove("rooms");
    host.apply_pending();
    fire();
    window.frame(size, 0.0);
    assert_eq!(
        &*log.borrow(),
        &[
            "mount",
            "appear",
            "disappear",
            "heard",
            "appear",
            "disappear",
            "unmount",
            "release"
        ]
    );
}

#[test]
fn moving_a_dock_keeps_its_live_body_until_actual_removal() {
    use crate::chrome::{ChromeShape, RetainedChrome, window::scene::dock_window};
    use heca_grid_ui::{Event, Flex};

    let body_log = Log::default();
    let chrome = SharedChromeState::new(Length::Px(260.0), Length::Px(260.0));
    let mut host = ChromeHost::new(chrome.events());
    regions("sidebar.left").append(Rooms {
        log: Log::default(),
        body_log: body_log.clone(),
    });
    regions("sidebar.left").append(Rooms {
        log: Log::default(),
        body_log: Log::default(),
    });
    host.mount_pending(&[]);
    let theme = Theme::default();
    let sent = Rc::new(RefCell::new(Vec::new()));
    let observed = sent.clone();
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        move |_, intent| observed.borrow_mut().push(intent),
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = ChromeCtx::for_build(&chrome, &theme, &emit, &catalog);
    let mut drag = DragItemRegistry::default();
    let build = |host: &ChromeHost, drag: &mut DragItemRegistry| dock_window(host, &ctx, drag);
    let size = Size::new(640.0, 320.0);
    let mut window = WindowTree::new(build(&host, &mut drag), theme.clone());
    let bars = crate::chrome::BarHost::new();
    let lines = crate::chrome::PaneRowLines::default();
    let sidebar = heca_config::appearance::SidebarAppearance::default();
    let signature = |host: &ChromeHost| {
        ChromeShape {
            scale_factor: 1.0,
            views: lines.views(&sidebar),
            active_workspace: 0,
            host,
            bars: &bars,
            chrome: &chrome,
            title: "test",
            following: None,
        }
        .signature()
    };
    let mut retained = RetainedChrome {
        sig: signature(&host),
        drag_items: drag,
        emit: emit.clone(),
    };
    window.frame(size, 0.0);
    let seat_id = |tree: &Flex| {
        heca_grid_ui::node_with_key(tree, "rooms")
            .expect("rooms seat")
            .base()
            .focus_id()
    };
    let initial = seat_id(window.tree());
    let editor = heca_grid_ui::node_with_key(window.tree(), "editor")
        .unwrap()
        .base()
        .focus_id();
    assert!(heca_grid_ui::focus_widget_by_id(window.tree_mut(), editor));
    window.handle(&Event::TextInput("draft".into()));
    assert!(retained.drag_items.get("dock-gap:rooms").is_some());
    let moved = Rc::new(RefCell::new(Vec::new()));
    let log = moved.clone();
    heca_grid_ui::WindowContext::install_mount_context(MountCx::new(chrome.events()));
    let _sub = chrome
        .events()
        .subscribe("component.parent.changed", move |event| {
            if let ChromeEvent::Tree(crate::TreeEvent::ParentChanged { component, .. }) = event {
                log.borrow_mut().push(component.id);
            }
        });
    host.reorder("rooms.2", Some("rooms")).unwrap();
    assert!(retained.keep(signature(&host), &mut window, &host));
    window.frame(size, 0.0);
    assert!(
        moved.borrow().is_empty(),
        "reordering siblings kept their direct parent"
    );
    assert!(retained.drag_items.get("dock-gap:rooms").is_none());
    assert!(retained.drag_items.get("dock-gap:rooms.2").is_some());
    host.move_container("rooms", RegionId::RightSidebar)
        .unwrap();
    assert!(retained.keep(signature(&host), &mut window, &host));
    let scene = window.frame(size, 0.0);
    assert_eq!(&*moved.borrow(), &[initial], "only the dock changed parent");
    assert_eq!(heca_grid_ui::keyboard_holder(window.tree()), Some(editor));
    assert!(
        scene.iter().any(
            |cmd| matches!(cmd, heca_grid_ui::DrawCommand::Text(text) if text.text == "draft")
        )
    );
    assert!(retained.drag_items.get("dock-gap:rooms.2").is_none());
    assert_eq!(
        &*body_log.borrow(),
        &["build", "mount"],
        "a move is not a new body"
    );
    assert_eq!(seat_id(window.tree()), initial);
    let dock = heca_grid_ui::node_with_key_mut(window.tree_mut(), "rooms").unwrap();
    let path = heca_grid_ui::path_with_key(dock, "editor").unwrap();
    assert!(heca_grid_ui::fire_hint(dock, &path));
    assert!(sent.borrow().iter().any(|message| matches!(message,
        crate::app::interaction::InteractionIntent::View(intent) if intent.action == "rooms.edit"
        && intent.args.get(crate::providers::SEAT_ARG) == Some(&crate::PropValue::Text("rooms".into())))));
    regions("sidebar.right").remove("rooms");
    host.apply_pending();
    assert!(!retained.keep(signature(&host), &mut window, &host));
    *window.tree_mut() = build(&host, &mut DragItemRegistry::default());
    window.frame(size, 0.0);
    assert_eq!(&*body_log.borrow(), &["build", "mount", "unmount"]);
}
