use super::*;

/// The rail's selection and pick letters belong to the demo, not to the cells it mounts.
#[derive(Clone, PartialEq)]
pub(crate) struct DemoRail {
    pub selected: Signal<usize>,
    pub hints: [Signal<Option<String>>; Self::LETTERS.len()],
}

impl DemoRail {
    const LETTERS: [char; 5] = ['a', 'b', 'c', 'd', 'e'];

    pub fn new() -> Self {
        Self {
            selected: signal(0),
            hints: Self::LETTERS.map(|_| signal(None)),
        }
    }

    pub fn show_letters(&self, on: bool) {
        for (hint, letter) in self.hints.iter().zip(Self::LETTERS) {
            hint.set(on.then(|| letter.to_string()));
        }
    }

    pub fn select_letter(&self, letter: char) -> bool {
        if let Some(place) = Self::LETTERS.iter().position(|&l| l == letter) {
            self.selected.set(place);
            return true;
        }
        false
    }
}
