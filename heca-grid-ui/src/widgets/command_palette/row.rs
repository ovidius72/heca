//! One result row of the [`CommandPalette`](super::CommandPalette): its icon, title, description,
//! shortcuts and menu button.

use super::more_button::more_button;
use super::view::RowData;
use crate::builders::{LayoutExt, Parent};
use crate::layout::metrics;
use crate::style::{Length, Spacing, WidgetSize};
use crate::widgets::{Ellipsis, Flex, Grid, Icon, Keycap, KeycapVariant, Label};
use heca_reactive::{Signal, SignalGet};

/// What one result row shows — the [`List`] puts it in the row it selects.
pub(super) fn row(
    data: &RowData,
    index: usize,
    selected: Signal<Option<usize>>,
    menu_tip: Signal<String>,
) -> Grid {
    let is_selected = move || selected.get() == Some(index);
    let title = Label::new(data.title)
        .marks(data.title_marks)
        .truncate(Ellipsis::End);
    let first_line: crate::WidgetModel = match &data.trailing {
        Some(make) => crate::WidgetModel::new(
            Grid::new()
                .template_column("1fr auto")
                .align("center")
                .gap(Spacing::S2)
                .child([crate::WidgetModel::new(title), make()]),
        ),
        None => crate::WidgetModel::new(title),
    };
    // The text column may be handed less than its text is wide (the layout pass gives every child
    // a minimum width of zero), so a long title is cut and a description cut or reflowed instead
    // of running into the shortcuts' column.
    let mut text = Flex::column().child(first_line);
    if let Some((description, path)) = &data.description {
        let label = Label::new(description.clone())
            .muted(true)
            .marks(data.description_marks);
        // A path is cut from its start and never reflows; a description reflows while its row is
        // the selected one — that reflow, moving the rows below it, is the selection's visual.
        text = text.child(if *path {
            label.truncate(Ellipsis::Start)
        } else {
            label.truncate(Ellipsis::End).wrap(is_selected)
        });
    }
    if let Some(detail) = &data.detail {
        text = text.child(
            Label::new(detail.clone())
                .muted(true)
                .truncate(Ellipsis::End),
        );
    }
    // **One shortcut per line**, right-aligned: side by side, `^h ^← λh λ←` read as one long
    // chord, and nobody could tell where one binding ended and the next began. A shortcut of
    // several keys stays together on its line.
    let shortcuts = Flex::column()
        .align("end")
        .gap(Spacing::S1)
        .max_width(|| Length::Em(metrics().command_palette.shortcuts_max_em))
        .child(
            data.chords
                .iter()
                .map(|chord| {
                    crate::WidgetModel::new(
                        Flex::row().gap(Spacing::S1).child(
                            chord
                                .iter()
                                .map(|key| {
                                    crate::WidgetModel::new(
                                        Keycap::new(key.clone())
                                            .variant(KeycapVariant::Bordered)
                                            .size(WidgetSize::Small),
                                    )
                                })
                                .collect::<Vec<_>>(),
                        ),
                    )
                })
                .collect::<Vec<_>>(),
        );
    Grid::new()
        .template_column("auto 1fr auto auto")
        .align("start")
        .gap(Spacing::S2)
        .width(Length::FULL)
        .child([
            match data.icon {
                Some(glyph) => crate::WidgetModel::new(Icon::new(glyph)),
                // No icon: the column holds nothing, and the text starts at the row's edge.
                None => crate::WidgetModel::new(Flex::row()),
            },
            crate::WidgetModel::new(text),
            crate::WidgetModel::new(shortcuts),
            match &data.menu {
                // On the selected row — and the row under the pointer is the selected one: the list
                // selects what the pointer moves onto.
                Some(menu) => crate::WidgetModel::new(more_button(menu, is_selected, menu_tip)),
                // No menu: the column holds nothing.
                None => crate::WidgetModel::new(Flex::row()),
            },
        ])
}
