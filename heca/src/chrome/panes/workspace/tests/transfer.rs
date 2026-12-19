use super::*;
use crate::chrome::panes::pane::FloatLook;
use heca_grid_ui::{
    DrawCommand, Event, Input, Theme, WidgetModel,
    component::View,
    runtime::{WindowFrame, WindowTree},
    scene::HostDraw,
};
use std::cell::RefCell;

type Log = Rc<RefCell<Vec<&'static str>>>;

#[heca_grid_ui::view]
#[derive(PartialEq)]
struct Draft {
    log: Log,
}

#[heca_grid_ui::lifecycle]
impl Draft {
    fn on_mount(&self) {
        self.log.borrow_mut().push("mount");
    }
    fn on_unmount(&self) {
        self.log.borrow_mut().push("unmount");
    }
}

impl View for Draft {
    fn render(&self) -> impl Component {
        Input::new().key("draft")
    }
}

#[test]
fn a_local_draft_keeps_its_text_focus_and_lifetime_but_not_its_old_float_decoration() {
    let mut model = two_columns();
    let cx = crate::MountCx::new(crate::chrome::ChromeEventBus::default());
    let moved = Rc::new(RefCell::new(Vec::new()));
    let seen = moved.clone();
    let _moves = cx.on("component.parent.changed", move |event| {
        if let crate::ChromeEvent::Tree(crate::TreeEvent::ParentChanged { component, .. }) = event {
            seen.borrow_mut().push(component.id);
        }
    });
    heca_grid_ui::WindowContext::install_mount_context(cx);
    let log = Log::default();
    let mounts = log.clone();
    model.panes.insert(
        PaneId(20),
        PaneEntry::new(move |_| WidgetModel::new(Draft::new(mounts.clone()))),
    );
    let (surface, root) = workspace(seams());
    let mut window = WindowTree::new(root, Theme::default());
    let size = Size::new(800.0, 600.0);
    surface.publish(&model, window.tree_mut().base_mut());
    window.frame(size, 0.0);
    let pane_id = heca_grid_ui::node_with_key(window.tree(), "pane:20")
        .unwrap()
        .base()
        .focus_id();
    let id = heca_grid_ui::node_with_key(window.tree(), "draft")
        .unwrap()
        .base()
        .focus_id();
    let path = heca_grid_ui::path_with_key(window.tree(), "pane:20").unwrap();
    assert!(heca_grid_ui::fire_hint(window.tree_mut(), &path));
    assert_eq!(heca_grid_ui::keyboard_holder(window.tree()), Some(id));
    window.handle(&Event::TextInput("unsaved".into()));

    let fill = heca_grid_ui::Color::rgb(120, 25, 55);
    let floating_border = heca_grid_ui::Color::rgb(16, 200, 74);
    for look in [
        FloatLook::Solid(fill),
        FloatLook::Frosted(heca_grid_ui::Spacing::S2.into()),
    ] {
        let mut column = model.columns.pop().unwrap();
        let mut pane = column.panes.pop().unwrap();
        let tiled_border = pane.border_color;
        pane.border_color = floating_border;
        pane.float = Some(look);
        model.floats.push(pane);
        for floating in [true, false] {
            if !floating {
                let mut pane = model.floats.pop().unwrap();
                pane.float = None;
                pane.border_color = tiled_border;
                column.panes.push(pane);
                model.columns.push(column.clone());
            }
            surface.publish(&model, window.tree_mut().base_mut());
            let scene = window.frame(size, 0.0);
            let pane = heca_grid_ui::node_with_key(window.tree(), "pane:20").unwrap();
            assert_eq!(
                (pane.is_drag_source(), pane.is_drop_target()),
                (!floating, !floating)
            );
            let frame = painted(pane);
            assert_eq!(
                frame
                    .iter()
                    .any(|c| matches!(c, DrawCommand::Rect(r) if r.fill == fill)),
                floating && matches!(look, FloatLook::Solid(_))
            );
            assert_eq!(frame.iter().any(|c| matches!(c, DrawCommand::Host(h) if matches!(h.draw, HostDraw::Backdrop { .. }))),
                floating && matches!(look, FloatLook::Frosted(_)));
            let border = if floating {
                floating_border
            } else {
                tiled_border
            };
            assert!(frame.iter().any(
                |c| matches!(c, DrawCommand::Rect(r) if r.border.is_some_and(|b| b.color == border))
            ));
            assert!(
                scene
                    .iter()
                    .any(|c| matches!(c, DrawCommand::Text(t) if t.text == "unsaved"))
            );
            assert_eq!(heca_grid_ui::keyboard_holder(window.tree()), Some(id));
            assert_eq!(&*log.borrow(), &["mount"]);
        }
    }
    model.columns.pop();
    model.panes.remove(&PaneId(20));
    surface.publish(&model, window.tree_mut().base_mut());
    window.frame(size, 0.0);
    assert_eq!(&*log.borrow(), &["mount", "unmount"]);
    assert_eq!(
        &*moved.borrow(),
        &[pane_id; 4],
        "only the pane changed parent on each move"
    );
}

#[test]
fn a_retained_column_picks_its_new_active_pane_without_replacing_its_siblings() {
    let mut model = two_columns();
    let picked = Rc::new(RefCell::new(None));
    let heard = picked.clone();
    heca_grid_ui::intent::install_intent_sink(move |intent| *heard.borrow_mut() = Some(intent));
    let (surface, root) = workspace(seams());
    let mut window = WindowTree::new(root, Theme::default());
    let size = Size::new(800.0, 600.0);
    surface.publish(&model, window.tree_mut().base_mut());
    window.frame(size, 0.0);
    let which = |root: &Flex| {
        heca_grid_ui::node_with_key(root, "col:1")
            .unwrap()
            .base()
            .focus_id()
    };
    let first = which(window.tree());
    model.columns[0].focus_pane = Some(PaneId(11));
    surface.publish(&model, window.tree_mut().base_mut());
    window.frame(size, 0.0);
    assert_eq!(which(window.tree()), first);
    let path = heca_grid_ui::path_with_key(window.tree(), "col:1").unwrap();
    assert!(heca_grid_ui::fire_hint(window.tree_mut(), &path));
    assert_eq!(
        *picked.borrow(),
        Some(crate::chrome::panes::pane::shell::focus_pane(PaneId(11)))
    );
}
