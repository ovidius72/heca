use super::*;
use heca_reactive::SignalWith as _;

impl Input {
    pub(super) fn char_count(&self) -> usize {
        self.text.get_untracked().chars().count()
    }

    /// The caret's full blink, in seconds, in the window's theme; no time at all is a steady caret.
    pub(super) fn chars_vec(&self) -> Vec<char> {
        self.text.get_untracked().chars().collect()
    }

    /// Inner padding, the input style's step for its size variant (matches `remeasure` + paint).
    pub(super) fn pad(&self) -> f64 {
        let step = self
            .base
            .style
            .layout
            .size
            .pick(&self.base.input_style.padding);
        f64::from(self.base.resolve(step))
    }

    /// Remove the selected range (if any) from `chars`, moving the caret to its
    /// start. Returns whether anything was removed. Does not commit.
    pub(super) fn drain_selection(&mut self, chars: &mut Vec<char>) -> bool {
        if let Some((s, e)) = self.selection() {
            let e = e.min(chars.len());
            let s = s.min(e);
            chars.drain(s..e);
            self.cursor.set(s);
            self.anchor.set(None);
            true
        } else {
            false
        }
    }

    /// The caret at the end of the text now shown, nothing selected — where a text handed to the
    /// field leaves it.
    pub(super) fn with_caret_at_end(mut self) -> Self {
        self.place_caret_at_end(self.text.get_untracked());
        self.base.mark_needs_layout();
        self
    }

    pub(super) fn place_caret_at_end(&mut self, text: String) {
        self.cursor.set(text.chars().count());
        self.anchor.set(None);
        self.caret_text = text;
    }

    pub(super) fn follow_text(&mut self, text: String) {
        if text != self.caret_text {
            self.place_caret_at_end(text);
            self.caret.restart();
        }
    }

    /// **The user edited the text**: written where the field may write it (see [`value`]), told
    /// to `on_change`, and the blink restarted.
    ///
    /// [`value`]: super::Input::value
    pub(super) fn commit(&mut self, text: String) {
        self.caret_text.clone_from(&text);
        self.value.user_changed(text);
        // A controlled value can reject an edit without changing the displayed signal at all.
        if self.text.with_untracked(|shown| shown != &self.caret_text) {
            self.place_caret_at_end(self.text.get_untracked());
        }
        self.base.mark_needs_layout();
        self.caret.restart();
    }

    /// Empty the field, wherever the caret is, and report it like any edit. An empty field stays
    /// as it is and reports nothing.
    pub(super) fn clear(&mut self) {
        self.anchor.set(None);
        self.cursor.set(0);
        if !self.text.get_untracked().is_empty() {
            self.commit(String::new());
        }
    }

    pub(super) fn insert_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let mut chars = self.chars_vec();
        self.drain_selection(&mut chars);
        let at = self.cursor.get_untracked().min(chars.len());
        self.cursor.set(at + text.chars().count());
        chars.splice(at..at, text.chars());
        self.commit(chars.into_iter().collect());
    }

    pub(super) fn insert(&mut self, c: char) {
        let mut chars = self.chars_vec();
        self.drain_selection(&mut chars);
        let i = self.cursor.get_untracked().min(chars.len());
        chars.insert(i, c);
        self.cursor.set(i + 1);
        self.commit(chars.into_iter().collect());
    }

    /// Granularity for delete keys: Meta (Cmd) → to start/end, Ctrl/Alt → word,
    /// otherwise a single character.
    pub(super) fn delete_granularity(&self) -> Granularity {
        if crate::event::modifiers().meta {
            Granularity::Line
        } else if crate::event::modifiers().ctrl || crate::event::modifiers().alt {
            Granularity::Word
        } else {
            Granularity::Char
        }
    }

    /// Delete left of the caret at `gran` (char / word / to start).
    pub(super) fn backspace(&mut self, gran: Granularity) {
        let mut chars = self.chars_vec();
        if self.drain_selection(&mut chars) {
            self.commit(chars.into_iter().collect());
            return;
        }
        if self.cursor.get_untracked() == 0 {
            return;
        }
        let start = match gran {
            Granularity::Char => self.cursor.get_untracked() - 1,
            Granularity::Word => prev_word_boundary(&chars, self.cursor.get_untracked()),
            Granularity::Line => self.line_start(),
        };
        chars.drain(start..self.cursor.get_untracked().min(chars.len()));
        self.cursor.set(start);
        self.commit(chars.into_iter().collect());
    }

    /// Delete right of the caret at `gran` (char / word / to end).
    pub(super) fn delete(&mut self, gran: Granularity) {
        let mut chars = self.chars_vec();
        if self.drain_selection(&mut chars) {
            self.commit(chars.into_iter().collect());
            return;
        }
        if self.cursor.get_untracked() >= chars.len() {
            return;
        }
        let end = match gran {
            Granularity::Char => self.cursor.get_untracked() + 1,
            Granularity::Word => next_word_boundary(&chars, self.cursor.get_untracked()),
            Granularity::Line => self.line_end(),
        };
        chars.drain(self.cursor.get_untracked()..end.min(chars.len()));
        self.commit(chars.into_iter().collect());
    }
}
