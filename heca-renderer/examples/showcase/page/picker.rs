//! **A control's select over fixed choices** — each option is a word naming one value; the select
//! starts on the value the control holds now (so it stays right when the tree is rebuilt), and a
//! pick sets the value it names.

use super::*;

/// A [`Select`] over `choices` (word, value), starting on `current`, calling `set` with the picked
/// value.
pub(super) fn picker<T: Copy + PartialEq + 'static>(
    choices: impl IntoIterator<Item = (&'static str, T)>,
    current: T,
    set: impl Fn(T) + 'static,
) -> Select {
    let choices: Vec<(&'static str, T)> = choices.into_iter().collect();
    let start = choices
        .iter()
        .find(|(_, value)| *value == current)
        .map(|(word, _)| *word)
        .unwrap_or_default();
    Select::from(choices.iter().map(|(word, _)| *word))
        .default_value(start)
        .on_change(move |picked| {
            if let Some((_, value)) = choices.iter().find(|(word, _)| *word == picked) {
                set(*value);
            }
        })
}
