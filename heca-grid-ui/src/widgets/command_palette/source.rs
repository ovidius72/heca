//! Completing the query from the selected row, and rows that follow the query.
use super::*;

impl CommandPalette {
    /// Replace the query with the selected suggestion, keeping the palette open.
    pub fn complete_selected(&mut self) -> Handled {
        let Some(text) = self
            .results()
            .get(self.selected)
            .and_then(|row| self.commands[row.index].completion.clone())
        else {
            return Handled::No;
        };
        self.query.signal().set(text);
        Handled::Yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn rebinding_a_closing_palette_gives_the_keyboard_back_to_its_opener() {
        use crate::builders::{IdentityExt as _, Parent as _};
        use crate::runtime::{WindowFrame, WindowTree};
        use crate::widgets::{Flex, Input};

        let open = signal(false);
        let page_text = signal(String::new());
        let opener = Input::new().key("opener").value(page_text);
        opener.base().focus(false);
        let root = Flex::column()
            .child(opener)
            .child(CommandPalette::new().key("palette").open(open));
        let mut window = WindowTree::new(root, crate::Theme::default());
        let size = crate::Size::new(800.0, 600.0);
        window.frame(size, 0.0);

        open.set(true);
        window.frame(size, 0.0);
        window.handle(&Event::TextInput("query".into()));
        assert!(page_text.get_untracked().is_empty());

        open.set(false);
        window.interact(|root| {
            let palette = crate::nav::node_with_key_mut(root, "palette")
                .expect("mounted palette")
                .as_any_mut()
                .downcast_mut::<CommandPalette>()
                .expect("command palette");
            *palette = std::mem::take(palette).open(open);
        });
        window.handle(&Event::TextInput("page".into()));

        assert_eq!(page_text.get_untracked(), "page");
    }

    /// The query is marked **where it matched**: in the title, in the description, or both — and a
    /// description is marked only in a mode that matches it.
    #[test]
    fn marks_follow_whichever_text_matched() {
        let build = |describe: bool| {
            let p = CommandPalette::new().mode('#', "session").commands(vec![
                Command::new("billing", || {})
                    .description("~/work/billing")
                    .mode("session"),
                Command::new("api", || {})
                    .description("~/work/billing")
                    .mode("session"),
            ]);
            let p = if describe {
                p.match_description_in("session")
            } else {
                p
            };
            p.query("bill").default_open(true)
        };
        let marks = |p: &CommandPalette, row: usize| {
            (
                p.title_marks[row].get_untracked(),
                p.desc_marks[row]
                    .map(|m| m.get_untracked())
                    .unwrap_or_default(),
            )
        };

        let p = build(true);
        let (title, description) = marks(&p, 0);
        assert!(
            !title.is_empty() && !description.is_empty(),
            "matched on both: both marked"
        );
        let (title, description) = marks(&p, 1);
        assert!(title.is_empty(), "`api` has no `bill`");
        assert_eq!(
            description,
            [7, 8, 9, 10],
            "the folder's own characters, not the title's"
        );

        let p = build(false);
        assert!(
            marks(&p, 0).1.is_empty(),
            "a mode that did not opt in marks no description"
        );
        assert_eq!(p.results().len(), 1, "and finds only by title");
    }

    #[test]
    fn live_rows_follow_query_edits_and_activate_the_new_candidate() {
        let chosen = Rc::new(RefCell::new(String::new()));
        let result = chosen.clone();
        let query = heca_reactive::signal(String::new());
        let mut palette = CommandPalette::new()
            .query(query)
            .commands(move || {
                let result = result.clone();
                let query = query.get();
                vec![Command::new(format!("path/{query}"), move || {
                    *result.borrow_mut() = query.clone()
                })]
            })
            .default_open(true);
        crate::dispatch(&mut palette, &Event::TextInput("new".into()));
        // The next frame: what typing set off has run.
        crate::FrameWalk::tick(&mut palette, crate::testing::FRAME_SECONDS);
        assert_eq!(palette.query_text(), "new");
        assert_eq!(palette.title_text[0].get_untracked(), "path/new");
        crate::dispatch(&mut palette, &Event::Widget(WidgetIntent::Activate));
        assert_eq!(*chosen.borrow(), "new");
    }

    /// **Typing and choosing in one frame** — the row chosen is the one the typed query found: the
    /// palette heard the query change before the key that chooses arrived, with no frame between.
    #[test]
    fn a_choice_typed_in_the_same_frame_runs_the_row_the_query_found() {
        let chosen = Rc::new(RefCell::new(String::new()));
        let result = chosen.clone();
        let query = heca_reactive::signal(String::new());
        let mut palette = CommandPalette::new()
            .query(query)
            .commands(move || {
                let result = result.clone();
                let query = query.get();
                vec![Command::new(format!("path/{query}"), move || {
                    *result.borrow_mut() = query.clone()
                })]
            })
            .default_open(true);
        crate::dispatch(&mut palette, &Event::TextInput("new".into()));
        crate::dispatch(&mut palette, &Event::Widget(WidgetIntent::Activate));
        assert_eq!(*chosen.borrow(), "new");
    }

    #[test]
    fn tab_completes_a_decorated_candidate_without_running_or_closing() {
        use crate::{GridKey, Keymap, Modifiers};
        let chosen = Rc::new(RefCell::new(false));
        let result = chosen.clone();
        let mut palette = CommandPalette::new()
            .commands(vec![
                Command::new("Create folder: project", move || {
                    *result.borrow_mut() = true
                })
                .completion("project/"),
            ])
            .default_open(true);
        crate::dispatch(&mut palette, &Event::TextInput("pro".into()));
        assert_eq!(
            Keymap::with_defaults().dispatch(GridKey::Tab, Modifiers::default(), |event| {
                crate::dispatch(&mut palette, event)
            }),
            Handled::Yes
        );
        assert_eq!(palette.query_text(), "project/");
        assert!(palette.is_open());
        assert!(!*chosen.borrow());
        assert_eq!(
            palette.results().len(),
            1,
            "the trailing slash must not hide the creation row"
        );
        crate::dispatch(&mut palette, &Event::Widget(WidgetIntent::Activate));
        assert!(*chosen.borrow());
    }

    #[test]
    fn completion_does_not_intercept_an_ordinary_palettes_focus_traversal() {
        let mut palette = CommandPalette::new()
            .commands(vec![Command::new("Run", || {})])
            .default_open(true);
        assert_eq!(
            crate::dispatch(&mut palette, &Event::Widget(WidgetIntent::Complete)),
            Handled::No
        );
        assert!(palette.is_open());
    }

    #[test]
    fn generic_component_close_updates_the_palettes_one_open_state() {
        let mut palette = CommandPalette::new().default_open(true);
        Component::close(&mut palette);
        assert!(!palette.is_open());
        assert!(!palette.overlay_active());
    }
}
