//! Terminal commands shared by its title and its content.
use super::super::{
    input::{TerminalCommand, TerminalInput},
    shared::Shared,
};
use heca_grid_ui::widgets::{ContextMenu, Menu, MenuItem};
use heca_reactive::SignalGet;
use std::rc::Rc;

pub(in super::super) fn menu(shared: Rc<Shared>) -> impl Fn(heca_grid_ui::Point) -> ContextMenu {
    move |_| {
        let presentation = shared.rename.borrow();
        let target = shared.clone();
        let mut rename = MenuItem::new()
            .label(&presentation.label)
            .enabled(shared.id.get().is_some())
            .on_click(move || {
                if let Some(id) = target.id.get()
                    && let Some(seams) = target.intents.borrow().as_ref()
                {
                    (seams.command)(id, TerminalCommand::Rename);
                }
            });
        if let Some(icon) = presentation.icon {
            rename = rename.icon(icon);
        }
        let paste = MenuItem::new()
            .label("Paste")
            .enabled(
                shared.id.get().is_some()
                    && crate::handlers::system_clipboard_text().is_ok_and(|text| !text.is_empty()),
            )
            .on_click({
                let target = shared.clone();
                move || {
                    if let Some(seams) = target.intents.borrow().as_ref()
                        && let Ok(text) = crate::handlers::system_clipboard_text()
                        && !text.is_empty()
                    {
                        (seams.input)(TerminalInput::Paste(text));
                    }
                }
            });
        let managed = shared.declared.borrow().is_none();
        let title = shared.title.get_untracked();
        let menu = if managed {
            Menu::new("Terminal", "Terminal actions").child(paste)
        } else {
            Menu::new(title, &presentation.description)
                .child(paste)
                .child(rename)
        };
        ContextMenu::new("terminal").child(menu)
    }
}
