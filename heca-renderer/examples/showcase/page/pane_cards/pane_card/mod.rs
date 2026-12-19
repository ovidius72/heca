use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Repository {
    pub(super) branch: &'static str,
    pub(super) changes: &'static [(Glyph, Tone, &'static str)],
}

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct PaneCard {
    name: &'static str,
    icon: Glyph,
    status: DotStatus,
    selected: Signal<Option<&'static str>>,
    #[optional]
    repository: Option<Repository>,
}

impl View for PaneCard {
    fn render(&self) -> impl Component {
        let (name, selected) = (self.name, self.selected);
        Row::new()
            .key(format!("pane:{name}"))
            .draggable()
            .variant(RowVariant::Tinted)
            .current(move || selected.get() == Some(name))
            .on_click(move |_| selected.set(Some(name)))
            .child(
                Grid::new()
                    .template_column("1fr")
                    .gap(Spacing::S1)
                    .grow(1.0)
                    .child(
                        Grid::new()
                            .template_column("auto auto 1fr")
                            .align("center")
                            .gap(Spacing::S2)
                            .child(StatusDot::new(self.status))
                            .child(Icon::new(self.icon))
                            .child(Label::new(name).font_weight(FontWeight::Bold)),
                    )
                    .child(self.repository.map(|repo| {
                        Flex::row()
                            .align("center")
                            .gap(Spacing::S1_5)
                            .size(WidgetSize::Small)
                            .child(Icon::new(Glyph::GitBranch).content_tone(Tone::Warning))
                            .child(Label::new(repo.branch))
                            .child(
                                repo.changes
                                    .iter()
                                    .map(|&(icon, tone, words)| {
                                        Grid::new()
                                            .template_column("auto auto")
                                            .align("center")
                                            .gap(Spacing::S1)
                                            .content_tone(tone)
                                            .child(Icon::new(icon))
                                            .child(Label::new(words))
                                    })
                                    .collect::<Vec<_>>(),
                            )
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_named_drag_source_is_the_row_that_selects_and_flashes() {
        let selected = signal(None);
        let flash = FlashHandle::new();
        let theme = Theme::default();
        let warning = theme.colors.warning.with_alpha(255);
        let mut ui = WindowTree::new(
            PaneCard::new("editor", Glyph::Terminal, DotStatus::Online, selected).flash(flash),
            theme,
        );
        let size = Size::new(340.0, 100.0);
        ui.frame(size, 0.0);
        let row = heca_grid_ui::nav::node_with_key(ui.tree(), "pane:editor")
            .expect("the pane is named for drag and drop")
            .base()
            .bounds;
        let at = Point::new(row.loc.x + row.size.w / 2.0, row.loc.y + row.size.h / 2.0);
        assert_eq!(
            heca_grid_ui::source_at(ui.tree(), at).as_deref(),
            Some("pane:editor")
        );
        ui.handle(&Event::pointer_pressed(at, PointerButton::Left));
        ui.handle(&Event::pointer_released(at, PointerButton::Left));
        assert_eq!(selected.get_untracked(), Some("editor"));
        let highlights_row = |scene: &Scene| {
            scene.iter().any(|cmd| {
                matches!(cmd, DrawCommand::Rect(r) if r.rect == row &&
                    r.border.is_some_and(|b| b.color.a > 0 && b.color.with_alpha(255) == warning))
            })
        };
        assert!(!highlights_row(&ui.frame(size, 0.0)));
        flash.trigger(Tone::Warning);
        assert!(highlights_row(&ui.frame(size, 0.0)));
        flash.clear();
        assert!(!highlights_row(&ui.frame(size, 0.0)));
    }
}
