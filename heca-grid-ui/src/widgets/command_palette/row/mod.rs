//! One result row of the [`CommandPalette`](super::CommandPalette): its icon, title, description,
//! shortcuts and menu button.

use super::more_button::more_button;
use super::view::RowData;
use crate::builders::{LayoutExt, Parent, PlaceExt as _};
use crate::layout::metrics;
use crate::style::{Length, Spacing, WidgetSize};
use crate::widgets::{Ellipsis, Flex, Grid, Icon, Keycap, KeycapVariant, Label};
use heca_reactive::{Signal, SignalGet};

/// The row's parts, each in its named column — a part a row does not have is absent, and its
/// `auto` column takes no room.
const ICON: &str = "icon";
const TEXT: &str = "text";
const KEYS: &str = "keys";
const MENU: &str = "menu";

/// What one result row shows — the [`List`](crate::widgets::List) puts it in the row it selects.
pub(super) fn row(
    data: &RowData,
    index: usize,
    selected: Signal<Option<usize>>,
    menu_tip: Signal<String>,
) -> Grid {
    let is_selected = move || selected.get() == Some(index);
    // **A part that sits on the title's first line**: one line tall, its content centred in it.
    // The row's columns start at its top, so a description can run on beneath the title; a
    // smaller icon or key cap placed at that top stood above the title's middle, not beside it.
    let on_a_line = || Flex::row().min_height(Length::LINE).align("center");
    let title = Label::new(data.title)
        .marks(data.title_marks)
        .truncate(Ellipsis::End);
    let first_line = match &data.trailing {
        Some(make) => crate::WidgetModel::new(
            Grid::new()
                .template_column("1fr auto")
                .align("center")
                .gap(Spacing::S2)
                .child(title)
                .child(make()),
        ),
        None => crate::WidgetModel::new(title),
    };
    // A path is cut from its start and never reflows; a description reflows while its row is the
    // selected one — that reflow, moving the rows below it, is the selection's visual.
    let description = data.description.as_ref().map(|(description, path)| {
        let label = Label::new(description.clone())
            .muted(true)
            .marks(data.description_marks);
        match path {
            true => label.truncate(Ellipsis::Start),
            false => label.truncate(Ellipsis::End).wrap(is_selected),
        }
    });
    let detail = data.detail.as_ref().map(|detail| {
        Label::new(detail.clone())
            .muted(true)
            .truncate(Ellipsis::End)
    });
    // **One shortcut per line**, right-aligned: side by side, `^h ^← λh λ←` read as one long
    // chord, and nobody could tell where one binding ended and the next began. A shortcut of
    // several keys stays together on its line, centred on it as the title is.
    let shortcuts = data
        .chords
        .iter()
        .map(|chord| {
            on_a_line().gap(Spacing::S1).child(
                chord
                    .iter()
                    .map(|key| {
                        Keycap::new(key.clone())
                            .variant(KeycapVariant::Bordered)
                            .size(WidgetSize::Small)
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Vec<_>>();
    Grid::new()
        .template_column("auto 1fr auto auto")
        .template_area([format!("{ICON} {TEXT} {KEYS} {MENU}")])
        .align("start")
        .gap(Spacing::S2)
        .width(Length::FULL)
        .child(
            data.icon
                .map(|glyph| on_a_line().area(ICON).child(Icon::new(glyph))),
        )
        // The text column may be handed less than its text is wide (the layout pass gives every
        // child a minimum width of zero), so a long title is cut and a description cut or reflowed
        // instead of running into the shortcuts' column.
        .child(
            Flex::column()
                .area(TEXT)
                .child(first_line)
                .child(description)
                .child(detail),
        )
        .child(
            Flex::column()
                .area(KEYS)
                .align("end")
                .gap(Spacing::S1)
                .max_width(|| Length::Em(metrics().command_palette.shortcuts_max_em))
                .child(shortcuts),
        )
        // On the selected row — and the row under the pointer is the selected one: the list
        // selects what the pointer moves onto.
        .child(
            data.menu
                .as_ref()
                .map(|menu| more_button(menu, is_selected, menu_tip).area(MENU)),
        )
}
