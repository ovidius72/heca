use super::*;

type DrawnLine = Vec<(char, Option<usize>)>;

impl Label {
    /// Is this drawn character marked? A character the label added itself (the ellipsis) carries no
    /// source index and is never marked.
    pub(super) fn is_marked(&self, marks: &[usize], source: Option<usize>) -> bool {
        source.is_some_and(|i| marks.contains(&i))
    }

    /// The width of one character at the resolved font: the monospace advance plus the letter
    /// spacing. **The one cell** — the measure, the cut, the wrap, the marks and the decorations
    /// all take it from here, so spacing the letters can never leave the text and its box
    /// disagreeing.
    pub(super) fn cell(&self) -> f64 {
        f64::from(self.base.font * (MONO_ADVANCE_RATIO + self.letter_spacing.em()))
    }

    /// The height of one line at the resolved font — the [`LineHeight`] step.
    pub(super) fn line_h(&self) -> f64 {
        f64::from(self.base.font * self.line_height.ratio())
    }

    /// **The text as it is shown** — after the [`TextTransform`]. Everything that measures, cuts or
    /// draws reads this, never the raw signal, so a transformed label is sized for what it shows.
    pub(super) fn shown_text(&self) -> String {
        self.transform.apply(&self.text.get_untracked())
    }

    /// The weight the label draws with: its own, or the one it inherits (CSS `font-weight`).
    pub(super) fn drawn_weight(&self) -> FontWeight {
        self.base.font_weight
    }

    /// The drawn lines, each character paired with **its index in the source text** — `None` for a
    /// character the label added itself, which is only ever the ellipsis.
    ///
    /// The one place the cut and the reflow are applied, so the glyphs, the runs the decorations
    /// follow and the marks cannot disagree. The index is what lets a mark survive either
    /// transformation: a cut drops the marks whose characters went and shifts the survivors by
    /// construction, and a reflow carries each to the line its character landed on.
    pub(super) fn drawn_indexed(&self) -> Vec<DrawnLine> {
        let text = self.shown_text();
        let cells = mono_cells(self.base.content_rect().size.w, self.cell());
        if self.wrap.get_untracked() {
            return (if self.preserve_whitespace {
                crate::font::wrap_preserved(&text, cells, self.max_lines.get_untracked())
            } else {
                wrap_indexed(&text, cells, self.max_lines.get_untracked())
            })
            .into_iter()
            .map(|line| line.into_iter().map(|(c, i)| (c, Some(i))).collect())
            .collect();
        }
        let whole = |chars: &[char]| -> Vec<(char, Option<usize>)> {
            chars
                .iter()
                .enumerate()
                .map(|(i, &c)| (c, Some(i)))
                .collect()
        };
        let chars: Vec<char> = text.chars().collect();
        let mode = self.truncate;
        if mode == Ellipsis::None {
            return vec![whole(&chars)];
        }
        // A laid-out flex item can legitimately shrink to zero. It must not restore the full
        // text there; the paint walk already skips widgets that have not been laid out.
        if self.base.bounds.size.w <= 0.0 {
            return vec![Vec::new()];
        }
        if chars.len() <= cells {
            return vec![whole(&chars)];
        }
        let cut = match cells {
            0 => Vec::new(),
            1 => vec![('…', None)],
            n => match mode {
                Ellipsis::End => whole(&chars[..n - 1])
                    .into_iter()
                    .chain(std::iter::once(('…', None)))
                    .collect(),
                // Count from the tail: keep the LAST n-1 chars, which is the half a path needs.
                // Their source indices come with them, so a mark still lands on its own character.
                Ellipsis::Start => {
                    let from = chars.len() - (n - 1);
                    std::iter::once(('…', None))
                        .chain((from..chars.len()).map(|i| (chars[i], Some(i))))
                        .collect()
                }
                // Unreachable: returned above.
                Ellipsis::None => whole(&chars),
            },
        };
        vec![cut]
    }

    /// **Whether what is drawn is less than the text** — cut with an ellipsis, or a wrapped label
    /// that ran out of lines. A label with no room at all yet is not "cut": it is not on screen.
    pub(super) fn is_cut(&self) -> bool {
        if self.base.bounds.size.w <= 0.0 {
            return false;
        }
        let lines = self.drawn_indexed();
        if lines.iter().flatten().any(|(_, index)| index.is_none()) {
            return true;
        }
        let last_drawn = lines.iter().flatten().filter_map(|(_, index)| *index).max();
        let wanted = self.shown_text().trim_end().chars().count();
        wanted > 0 && last_drawn.is_none_or(|last| last + 1 < wanted)
    }

    /// The rect of each **text run itself** inside the label's bounds — the decorations' reference,
    /// and the box each line is drawn into.
    ///
    /// The label's box can be wider than its text (a stretched parent), and `align` decides where
    /// each run sits in it, so a decoration must follow the run rather than span the box. Widths
    /// come from the same cell the layout measures with, which is what keeps rule and glyphs in
    /// agreement.
    ///
    /// **One rect per drawn line**, so a wrapped label's underline follows each line instead of one
    /// rule spanning the tallest box. A single-line label returns one rect covering its whole
    /// height — unchanged from before wrapping existed.
    pub(super) fn run_rects(&self, lines: &[DrawnLine]) -> Vec<Rectangle> {
        // The content box: the text goes inside the label's own padding.
        let bounds = self.base.content_rect();
        // A wrapped label's box is N lines tall, so a run is one line; a plain label's run is its
        // whole box, which is what keeps a stretched single-line label centring as it always did.
        let line_h = if self.wrap.get_untracked() {
            self.line_h()
        } else {
            bounds.size.h
        };
        lines
            .iter()
            .enumerate()
            .map(|(i, line)| {
                // The **drawn** text, not the full string: a rule under a truncated label must span
                // the glyphs that are actually there, ellipsis included.
                let chars = line.len() as f64;
                let width = (chars * self.cell()).min(bounds.size.w);
                let x = match self.align {
                    TextAlign::Start => bounds.loc.x,
                    TextAlign::Center => bounds.loc.x + (bounds.size.w - width) / 2.0,
                    TextAlign::End => bounds.loc.x + bounds.size.w - width,
                };
                Rectangle::new(
                    Point::new(x, bounds.loc.y + i as f64 * line_h),
                    Size::new(width, line_h),
                )
            })
            .collect()
    }
}
