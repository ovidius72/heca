use heca_grid_ui::Tone;
use heca_grid_ui::builders::{ToneExt, TooltipExt};
use heca_grid_ui::widgets::{Glyph, Icon, Label};
use heca_reactive::{Signal, SignalGet as _};

/// One part of the line: its words follow the `index`th segment, with an icon of its own and, when
/// it has one, a tone. Returned as the pair a [`Tag`](heca_grid_ui::Tag) segment is made of.
pub(super) fn part(
    segments: Signal<Vec<String>>,
    index: usize,
    glyph: Glyph,
    tone: Option<Tone>,
    meaning: &'static str,
) -> (Label, Icon) {
    let label = Label::new(move || segments.get().get(index).cloned().unwrap_or_default());
    // The icon says nothing by itself, so it explains what its part is.
    let icon = Icon::new(glyph).tooltip(meaning);
    match tone {
        Some(tone) => (label.content_tone(tone), icon.content_tone(tone)),
        None => (label, icon),
    }
}
