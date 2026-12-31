//! Connections, a nested tree, a growing editor and a live message feed.
use super::*;
use heca_grid_ui::scene::ArrowHeads;
use heca_grid_ui::{Line, MapChildren, MessageList, Resizable, TreeLayout};

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ConnectionsAndText {
    visible_lines: usize,
}

impl heca_grid_ui::component::View for ConnectionsAndText {
    fn render(&self) -> impl Component {
        // The entries are the page's own: a list that grows, one wrapped entry per line, each kept as
        // the list grows (by its number — two equal lines are still two entries).
        let lines = signal(vec![(
            0usize,
            "Scroll up to pause following. Return to the bottom to follow new entries.".to_string(),
        )]);
        let append = move |text: String| {
            lines.update(|l| l.push((l.len(), text)));
        };
        let messages = MessageList::new()
            .visible_lines(self.visible_lines)
            .child(lines.keyed(
                |(n, _): &(usize, String)| *n,
                |line| Label::new(move || line.get().1).wrap(true),
            ));
        // The editor's text, shared with it: the button reads it and empties it.
        let text = signal(String::new());
        let editor = Input::new()
            .value(text)
            .multiline(true)
            .width(Length::FULL)
            .placeholder("Enter adds a new line… type @ to mention someone")
            // Suggestions under the caret: `@` opens these names, narrowed as you type.
            .suggest(
                '@',
                ["ada", "bob", "bobby", "carol", "all"]
                    .map(String::from)
                    .to_vec(),
                |name: Signal<String>| Label::new(name),
                |name: &String| format!("@{name} "),
            )
            .on_submit(append);
        let send = Button::from("Append entry").on_click(move |_| {
            let message = text.get_untracked();
            if !message.is_empty() {
                append(message);
                text.set(String::new());
            }
        });
        // A list kept in step with a value: add and remove items, and the rows still there are kept.
        let items = signal(vec!["first".to_string(), "second".to_string()]);
        let added = signal(2usize);
        let add = Button::secondary("Add item").on_click(move |_| {
            added.update(|n| *n += 1);
            items.update(|list| list.push(format!("item {}", added.get_untracked())));
        });
        let remove = Button::secondary("Remove first").on_click(move |_| {
            items.update(|list| {
                if !list.is_empty() {
                    list.remove(0);
                }
            })
        });
        let list = Flex::column()
            .gap("1")
            .child(items.map(|item: &String| Label::new(item.clone())));
        Grid::new()
            .template_column("1fr 1fr")
            .template_row("auto auto auto")
            .gap("4")
            .width(Length::FULL)
            .child(
                Grid::new()
                    .template_row("auto auto")
                    .gap("3")
                    .child(Label::new("Line and arrows"))
                    .child(Line::new().start_y(0.0).end_y(1.0).arrows(ArrowHeads::Both)),
            )
            .child(
                TreeLayout::new(Button::from("Parent"))
                    .branch(Button::secondary("One"))
                    .branch(
                        TreeLayout::new(Button::secondary("Two"))
                            .branch(Button::secondary("Nested")),
                    ),
            )
            .child(
                Grid::new()
                    .template_area(["title", "editor", "actions"])
                    .template_row("auto auto auto")
                    .gap("2")
                    .align_self("start")
                    .child(Label::new("Multi-line Input").area("title"))
                    .child(
                        Resizable::new()
                            .child(editor)
                            .area("editor")
                            .width(Length::FULL),
                    )
                    .child(Flex::row().area("actions").justify("end").child(send)),
            )
            .child(
                Grid::new()
                    .template_row("auto 1fr")
                    .gap("2")
                    .child(Label::new("MessageList"))
                    .child(messages.area("messages")),
            )
            .child(
                Grid::new()
                    .template_row("auto auto auto")
                    .gap("2")
                    .child(Label::new("Children that follow a value"))
                    .child(Flex::row().gap("2").child(add).child(remove))
                    .child(list),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resizing_the_editor_keeps_its_top_and_the_button_gap_fixed() {
        let theme = Theme::default();
        let mut demo = WindowTree::new(
            ConnectionsAndText::new(theme.colors.input.max_lines).width(900.0),
            theme,
        );
        let viewport = Size::new(900.0, 900.0);
        demo.frame(viewport, 0.0);
        let part = |root: &dyn Component, name: &str| {
            heca_grid_ui::area(root, name).expect(name).base().bounds
        };
        let before = part(demo.tree(), "editor");
        let gap = part(demo.tree(), "actions").loc.y - before.loc.y - before.size.h;
        for delta in [80.0, -1000.0, 40.0] {
            let height = part(demo.tree(), "editor").size.h;
            let grip = part(demo.tree(), "grip");
            let from = Point::new(
                grip.loc.x + grip.size.w / 2.0,
                grip.loc.y + grip.size.h / 2.0,
            );
            let to = Point::new(from.x, from.y + delta);
            demo.handle(&Event::pointer_pressed(from, PointerButton::Left));
            demo.handle(&Event::pointer_moved(to));
            demo.frame(viewport, 0.0);
            demo.handle(&Event::pointer_released(to, PointerButton::Left));
            let after = part(demo.tree(), "editor");
            let after_gap = part(demo.tree(), "actions").loc.y - after.loc.y - after.size.h;
            assert!(
                (after.size.h - height) * delta > 0.0,
                "the gesture must actually resize the field"
            );
            assert!(
                (after.loc.y - before.loc.y).abs() <= 1.0,
                "top moved: {before:?} -> {after:?}"
            );
            assert!(
                (after_gap - gap).abs() <= 1.0,
                "button gap changed: {gap} -> {after_gap}"
            );
        }
    }
}
