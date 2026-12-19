//! [`Label`] — a single run of text bound to a reactive signal.
//!
//! ```ignore
//! Label::new("Members · 4")
//!     .font_weight(FontWeight::SemiBold)
//!     .letter_spacing(LetterSpacing::Wide)
//!     .transform(TextTransform::Uppercase)
//!     .muted(true)
//! ```
//!
//! # How the text is set
//! The text attributes split in three, and the split is the interesting part:
//!
//! - **`font_weight` / `italic` are FONT attributes** — the shaper picks the glyphs. Each
//!   [`FontWeight`] is a real face of the embedded family (Regular, Medium, SemiBold, Bold); italic
//!   is a **synthesized oblique** (a glyph shear), because the embedded family ships no italic face
//!   and asking for a real one would substitute a *proportional* fallback and break the monospace
//!   metrics the whole grid rests on. See [`font`](crate::font).
//! - **`letter_spacing` / `line_height` / `transform` change the SHAPE of the text** — how wide a
//!   character is, how tall a line is, which characters are shown. They feed the one cell, the one
//!   line and the one shown string this label measures, cuts, wraps and paints with, so the box and
//!   the glyphs cannot disagree. Spacing and line height are steps of the font size
//!   ([`LetterSpacing`], [`LineHeight`]), so no caller writes a number.
//! - **`underline` / `strikethrough` are DECORATIONS** — a line is not a glyph, it is a rect. The
//!   label draws them itself, in its own resolved color, like any other chrome. Nothing about them
//!   reaches the shaper, which is why the renderer needed no change to gain them.

use crate::builders::LayoutExt;
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::font::{MONO_ADVANCE_RATIO, mono_cells, wrap_indexed};
use crate::layout::metrics;
use crate::scene::{TextAlign, TextStyle};
use crate::style::{FontWeight, Length, LetterSpacing, LineHeight, TextTransform};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalWith, signal};

mod lines;

/// **What a label does when its text does not fit its box.**
///
/// Two ways to cut, because the two kinds of text read from opposite ends: a **label** is
/// identified by its beginning (`Move focus to the column…`), a **path** by its end
/// (`…/projects/heca/src`). Cutting a path at the tail throws away the only part anyone reads.
///
/// And [`None`](Ellipsis::None), which is the *opt-out*: keep the natural width and overflow. It
/// used to be the default, and nobody chose it — it was what the field held before truncation
/// existed. The result was that every author who might ever be squeezed had to know to ask for
/// cutting, and the ones who did not shipped text drawn across its neighbours.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, heca_grid_ui_macros::PropName)]
pub enum Ellipsis {
    /// Keep the head, cut the tail: `Move focus to the col…`. **The default**, because most text is
    /// identified by how it starts.
    #[default]
    End,
    /// Keep the tail, cut the head: `…/heca/src`. What a path wants.
    Start,
    /// **Do not cut**: keep the natural width and paint outside the box if it does not fit. For the
    /// rare case where the text is what should size its container — and it is then *asked for*,
    /// rather than being what you get by forgetting.
    None,
}

/// A text label. Its content is a [`Signal`], so updating it marks the label
/// dirty and triggers a repaint.
///
/// **Color is inherited when unset.** With no explicit [`color`](Label::color), the label paints
/// in the [content color](crate::component::PaintCx::with_content_color) published by an enclosing
/// control — which is how a `Label` composed inside a [`Button`](super::Button) tracks that
/// button's hover/disabled state without either widget knowing about the other. With no inherited
/// color either, it falls back to the theme foreground.
pub struct Label {
    base: Base,
    text: Signal<String>,
    align: TextAlign,
    color: Option<crate::style::Fill>,
    /// The air after every letter — widens the cell everything is measured and cut in.
    letter_spacing: LetterSpacing,
    /// How tall one line is — a one-line label's height, and a wrapping label's line pitch.
    line_height: LineHeight,
    /// The case the text is shown in. The text itself (and
    /// [`text_summary`](Component::text_summary))
    /// stays as written.
    transform: TextTransform,
    /// Slanted (a synthesized oblique — see the module docs). A [`Signal`]: a parent can drive it
    /// from state without rebuilding the tree.
    italic: Signal<bool>,
    /// A rule under the text — drawn by this widget, not shaped.
    underline: Signal<bool>,
    /// A rule through the text — drawn by this widget, not shaped.
    strikethrough: Signal<bool>,
    /// What this label does when its text does not fit — [`Ellipsis::End`] unless the caller says
    /// otherwise. **Not an `Option`**: [`Ellipsis::None`] *is* "do not cut", so there is one way to
    /// say it rather than two that can disagree.
    truncate: Ellipsis,
    /// Reflow the text onto as many lines as its width needs. Wins over
    /// [`truncate`](Self::truncate) when both are set.
    ///
    /// A [`Signal`]: an enclosing widget drives it from
    /// state. A list that reflows only its *selected* row flips this as the cursor moves, and it
    /// changes the label's **measure**, so the next layout pass re-measures it — which is exactly
    /// what makes the rows below shift.
    wrap: Signal<bool>,
    preserve_whitespace: bool,
    /// The most lines a **wrapping** label may take; text that needs more ends its last line with
    /// `…`. `None` (the default) is "as many as it needs". A [`Signal`] for the same reason
    /// [`wrap`](Self::wrap) is: it changes the measure, so a host can drive it from state.
    max_lines: Signal<Option<usize>>,
    /// Character indices **in the source text** to draw as marks — a fuzzy match's hits. Empty (the
    /// default) means one text run, exactly as before marks existed.
    ///
    /// A [`Signal`]: an enclosing widget drives it from state. A search surface re-marks its rows
    /// on every keystroke, and rebuilding a hundred labels per character to change a colour is not
    /// a rebuild anyone can afford.
    marks: Signal<Vec<usize>>,
    /// The mark colour. Unset ⇒ the theme accent.
    mark_color: Option<Color>,
    /// Draw in the theme's muted colour — secondary text (a description under a title).
    muted: bool,
}

#[heca_grid_ui_macros::props]
impl Label {
    /// **What it says** — a fixed text, or one that changes: a `Signal<String>` (shared: writing it
    /// changes the label), a `Memo<String>`, or a function reading signals. One builder for both,
    /// as [`hidden`](crate::builders::PresenceExt::hidden) takes a `bool` or a live one.
    ///
    /// ```ignore
    /// Label::new(title)                                       // follows `title`
    /// Label::new(move || format!("{} rows", n.get()))         // derived
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn text(self, text: impl crate::builders::IntoLive<String>) -> Self {
        text.into_live().bind(&self.text, &self.base);
        self
    }

    /// **A label showing `text`** — fixed (`"Save"`, a `String`) or one that changes (a
    /// `Signal<String>`, a `Memo<String>`, a function reading signals), the same values
    /// [`text`](Self::text) takes. DOM `textContent`, SwiftUI `Text(verbatim:)`.
    ///
    /// ```ignore
    /// Label::new("Save")
    /// Label::new(move || member.get().name)   // a row that follows its item
    /// ```
    pub fn new(text: impl crate::builders::IntoLive<String>) -> Self {
        Self::saying_nothing().text(text)
    }

    /// A label with no text yet — what [`new`](Self::new) gives its text to.
    fn saying_nothing() -> Self {
        let base = Base::new();
        let text = signal(String::new());
        let mut label = Self {
            base: base.accessible_text(text),
            text,
            align: TextAlign::Start,
            color: None,
            letter_spacing: LetterSpacing::Normal,
            line_height: LineHeight::Normal,
            transform: TextTransform::None,
            italic: signal(false),
            underline: signal(false),
            strikethrough: signal(false),
            truncate: Ellipsis::End,
            wrap: signal(false),
            preserve_whitespace: false,
            max_lines: signal(None),
            marks: signal(Vec::new()),
            mark_color: None,
            muted: false,
        };
        // What it says decides its size: a new text is measured and drawn by the library.
        label.base.relayout_on(move || text.with(|_| ()));
        label
    }

    /// **Which end is lost** when the text does not fit — or [`Ellipsis::None`] to keep the natural
    /// width and overflow instead.
    ///
    /// Cutting is the default, so this is here to choose the *end*: a path wants
    /// [`Start`](Ellipsis::Start), everything else reads from its head.
    ///
    /// It used to do two more things — set `flex_shrink = 1` and force `min_width = 0` — because
    /// the cut is only reachable if the layout can hand the label less than its natural width, and
    /// nothing shrank by default while a label's "how narrow can you get?" answer was its longest
    /// word. Both are gone: shrinking is the default now, and the label answers that question
    /// honestly as **one character**. Forcing the floor to zero was the sledgehammer, and it cost a
    /// `Card` its title — a label whose floor is nothing resolves to nothing and draws no text at
    /// all.
    ///
    /// The cut uses the **same** monospace cell the measure does ([`MONO_ADVANCE_RATIO`]), so the
    /// text ends exactly where the box does, and it is recomputed from the current bounds at every
    /// paint — a resize re-cuts with no rebuild.
    #[heca_grid_ui_macros::prop]
    pub fn truncate(mut self, mode: Ellipsis) -> Self {
        self.truncate = mode;
        self
    }

    /// Reflow the text onto as many lines as it needs, breaking on **word** boundaries.
    ///
    /// The hard half is that this changes the *measure*, not just the paint. Truncation cuts
    /// against a box the engine has already decided; a wrapped label's **height is a function of
    /// its resolved width**, which no fixed size can express. So a wrapping label reports no height
    /// of its own and is measured through taffy's measure path instead
    /// ([`Component::measure_text`]) — the first widget
    /// in this crate to need it.
    ///
    /// Like [`truncate`](Self::truncate) it declares itself shrinkable (`flex_shrink = 1`,
    /// `min_width = 0`): a label that cannot be handed less than its natural width never wraps,
    /// because there is never less width to wrap into. It still *asks* for its full single-line
    /// width — taffy's max-content answer — so a wrapping label in a roomy parent looks exactly
    /// like a plain one.
    ///
    /// Mutually exclusive with `truncate`: a label either cuts or reflows, and the last of the two
    /// setters called wins.
    ///
    /// A `bool`, or a value that changes (a `Signal<bool>`, a function reading signals) which the
    /// label follows in place — a list reflows only its selected row with
    /// `.wrap(move || selected.get() == Some(index))`.
    ///
    /// CSS `text-wrap: wrap` (`nowrap` when off).
    #[heca_grid_ui_macros::prop]
    pub fn wrap(mut self, wrap: impl crate::builders::IntoLive<bool>) -> Self {
        wrap.into_live().layout_in(self.wrap, &mut self.base);
        // Shrinkable either way: a label that cannot be handed less than its natural width neither
        // wraps nor cuts, because there is never less width to work in.
        self.shrink(1.0).min_width(Length::Px(0.0))
    }

    /// Preserve spaces and explicit newlines when wrapping (default false).
    /// Useful for source excerpts and editable text. The layout and paint share the same wrapper.
    #[heca_grid_ui_macros::prop]
    pub fn preserve_whitespace(mut self, preserve: bool) -> Self {
        self.preserve_whitespace = preserve;
        self
    }

    /// Cap a wrapping label at `n` lines. Text that needs more ends its last line with `…`, so the
    /// reader knows there is more, and the label stops growing.
    ///
    /// Only meaningful with [`wrap`](Self::wrap); a cutting label is one line already. The measure
    /// and the paint both take the cap from the one wrap function, so the box is sized for exactly
    /// the lines that are drawn. `n` is at least 1; `None` is no cap. Fixed, or a value that
    /// changes (a `Signal<usize>`, a `Signal<Option<usize>>`, a function reading signals), followed
    /// in place: a new cap re-measures it — one cap can drive several labels (a card's title and
    /// body).
    #[heca_grid_ui_macros::prop]
    pub fn max_lines(mut self, n: impl crate::builders::IntoLive<Option<usize>>) -> Self {
        n.into_live()
            .map(|n| n.map(|n| n.max(1)))
            .layout_in(self.max_lines, &mut self.base);
        self
    }

    /// Draw these **source character indices** as marks — accented and bold — leaving the rest of
    /// the text in the label's own colour. A fuzzy match's hits, drawn by the widget that owns the
    /// text instead of over-painted by whoever did the matching.
    ///
    /// The indices are into the **source** string, and stay correct through a cut or a reflow: a
    /// truncated label drops the marks whose characters went and shifts the survivors, and a
    /// wrapped one carries them to the line the character landed on. An index past the end of the
    /// text is ignored — a caller's indices and a signal-driven text can disagree for a frame.
    ///
    /// Empty (the default) means the label paints exactly one text run, as it always has.
    ///
    /// Fixed (`[0, 1, 6]`, a `Vec`) or live (a `Signal<Vec<usize>>`, a function reading signals),
    /// followed in place — a search list re-marks its rows on every keystroke with nothing rebuilt.
    ///
    /// HTML `<mark>` around each marked letter.
    #[heca_grid_ui_macros::host_only("a list of indices, not a scalar")]
    pub fn marks(mut self, indices: impl crate::builders::IntoLive<Vec<usize>>) -> Self {
        indices.into_live().paint_in(self.marks, &mut self.base);
        self
    }

    /// Draw in the theme's **muted** colour — secondary text, like a description under a title.
    ///
    /// Separate from [`color`](Self::color) because the theme is only resolved at paint: a caller
    /// building a tree cannot name the muted colour, and hardcoding one would not follow a theme
    /// change. Ignored when an explicit colour is set.
    #[heca_grid_ui_macros::prop]
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    /// The colour marked characters are drawn in. Unset ⇒ the theme accent.
    #[heca_grid_ui_macros::prop]
    pub fn mark_color(mut self, color: Color) -> Self {
        self.mark_color = Some(color);
        self
    }

    /// **Where the text sits across its box** — CSS `text-align`. Not the layout's
    /// [`align`](crate::builders::LayoutExt::align), which places a widget's children.
    #[heca_grid_ui_macros::prop]
    pub fn text_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Explicit text color — a colour, or a theme colour by name at a theme opacity, which follows
    /// the theme (`Fill::theme("muted").alpha("menu_shortcut")`). Unset ⇒ the enclosing control's
    /// [content color](crate::component::PaintCx::with_content_color), else the theme foreground.
    /// Setting it opts the label **out** of that inheritance; `None` leaves it as it was, so a
    /// colour a caller only sometimes has is passed straight through.
    #[heca_grid_ui_macros::prop]
    pub fn color(mut self, color: impl crate::builders::IntoOption<crate::style::Fill>) -> Self {
        if let Some(color) = color.into_option() {
            self.color = Some(color);
        }
        self
    }

    /// **How heavy the glyphs are** — CSS `font-weight`: [`Regular`](FontWeight::Regular) (the
    /// default), [`Medium`](FontWeight::Medium), [`SemiBold`](FontWeight::SemiBold) or
    /// [`Bold`](FontWeight::Bold). Each is a real face of the embedded family; a font the user
    /// configures gives its nearest installed weight. Unset, it is the weight of what holds it —
    /// CSS inherits `font-weight`, so a row that reads bold while current makes its text bold.
    #[heca_grid_ui_macros::prop]
    pub fn font_weight(
        mut self,
        weight: impl crate::builders::IntoLive<crate::style::FontWeight>,
    ) -> Self {
        self.base.declare_font_weight(weight.into_live());
        self
    }

    /// **The air after every letter** — CSS `letter-spacing`, as a step of the font size:
    /// [`Tight`](LetterSpacing::Tight), [`Normal`](LetterSpacing::Normal) (the default),
    /// [`Wide`](LetterSpacing::Wide) or [`Wider`](LetterSpacing::Wider). A small uppercase heading
    /// reads best `Wide`. The label is measured, cut and wrapped with the spacing included.
    #[heca_grid_ui_macros::prop]
    pub fn letter_spacing(mut self, spacing: LetterSpacing) -> Self {
        self.letter_spacing = spacing;
        self
    }

    /// **How tall one line is** — CSS `line-height`, as a step of the font size:
    /// [`Tight`](LineHeight::Tight), [`Normal`](LineHeight::Normal) (the default),
    /// [`Relaxed`](LineHeight::Relaxed) or [`Loose`](LineHeight::Loose). The text sits in the
    /// middle of its line; a wrapping label stacks its lines this far apart.
    #[heca_grid_ui_macros::prop]
    pub fn line_height(mut self, height: LineHeight) -> Self {
        self.line_height = height;
        self
    }

    /// **The case the text is shown in** — CSS `text-transform`: [`None`](TextTransform::None) (the
    /// default), [`Uppercase`](TextTransform::Uppercase), [`Lowercase`](TextTransform::Lowercase)
    /// or [`Capitalize`](TextTransform::Capitalize). Only what is drawn changes: the text, the
    /// accessible name and the tooltip of a cut label keep the casing it was written in.
    #[heca_grid_ui_macros::prop]
    pub fn transform(mut self, transform: TextTransform) -> Self {
        self.transform = transform;
        self
    }

    /// Render the label slanted — a **synthesized oblique**, not a separate face (see the module
    /// docs): the glyphs are sheared, so the advances (and the monospace grid) are untouched.
    ///
    /// CSS `font-style: italic`; SwiftUI `.italic()`.
    #[heca_grid_ui_macros::prop]
    pub fn italic(mut self, italic: impl crate::builders::IntoLive<bool>) -> Self {
        italic.into_live().layout_in(self.italic, &mut self.base);
        self
    }

    /// Draw a rule **under** the text. A decoration, not a font attribute: the label paints it as a
    /// rect in its own resolved color, so it tints with the label (including a parent's inherited
    /// content color).
    ///
    /// CSS `text-decoration: underline`; SwiftUI `.underline()`.
    #[heca_grid_ui_macros::prop]
    pub fn underline(mut self, underline: impl crate::builders::IntoLive<bool>) -> Self {
        underline
            .into_live()
            .paint_in(self.underline, &mut self.base);
        self
    }

    /// Draw a rule **through** the text (a struck-out / completed item).
    ///
    /// CSS `text-decoration: line-through`; SwiftUI `.strikethrough()`.
    #[heca_grid_ui_macros::prop]
    pub fn strikethrough(mut self, strikethrough: impl crate::builders::IntoLive<bool>) -> Self {
        strikethrough
            .into_live()
            .paint_in(self.strikethrough, &mut self.base);
        self
    }

    /// **The font size** — a text step (`TextSize::Sm`), a theme measure, or pixels; see
    /// [`StyleExt::font_size`](crate::builders::StyleExt::font_size). `None` leaves it as it
    /// was: the surface's own size.
    #[heca_grid_ui_macros::prop]
    pub fn font_size(
        mut self,
        size: impl crate::builders::IntoOption<crate::style::TextToken>,
    ) -> Self {
        if let Some(size) = size.into_option() {
            crate::builders::set_font_size(&mut self, size);
        }
        self
    }
}

/// **A line cap as a label holds it** — at least one line, or none at all. What
/// [`Label::max_lines`] and a toast's shared cap follow.
pub(crate) fn line_cap(
    n: impl crate::builders::IntoLive<usize>,
) -> crate::builders::LiveValue<Option<usize>> {
    n.into_live().map(|n| Some(n.max(1)))
}

impl Component for Label {
    /// **A label is what shows words**, so it answers this: the text is a signal, and writing it
    /// updates in place. This is what lets a host change what a retained tree says — a pane's
    /// foreground program, its git branch — without throwing the tree away and rebuilding it.
    fn set_text(&self, text: String) -> bool {
        use heca_reactive::SignalUpdate as _;
        self.text.set(text);
        true
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// **A label that had to cut its text offers the whole of it on hover** — with nothing written
    /// by the caller: the tooltip appears while the text does not fit and goes when it fits again.
    /// A tooltip written by hand on the label is left alone, and one written by hand on a widget
    /// holding it wins (the paint walk keeps this one quiet under it).
    fn on_layout(&mut self) {
        let cut = self.is_cut();
        crate::widgets::tooltip::Tip::update_label(&mut self.base.tooltip, cut, self.text);
    }

    /// Monospace measure from the resolved font
    /// ([`BaseFields::font`](crate::component::BaseFields::font)), the letter spacing, the line
    /// height and the shown (transformed) text.
    fn remeasure(&mut self) {
        let line = self.line_h() as f32;
        let (width, height) = if self.wrap.get_untracked() {
            // **Deliberately no size.** A wrapped label's height is a function of the width it is
            // resolved to, which this method runs too early to know — writing the one-line height
            // here would have taffy believe it, and the extra lines would paint outside the box.
            // `measure_text` answers instead, once the width exists.
            (Length::Auto, Length::Auto)
        } else if self.truncate != Ellipsis::None || self.preserve_whitespace {
            // **No definite width either.** A fixed natural width cannot be taken away on the cross
            // axis of a column, so a cutting label put in one simply overflowed its container and
            // never cut at all. `auto` + the measure path lets the box it is given decide, which is
            // the whole contract of truncation; the height is still exactly one line.
            (Length::Auto, Length::Px(line))
        } else {
            let chars = self.shown_text().chars().count() as f64;
            (Length::Px((chars * self.cell()) as f32), Length::Px(line))
        };
        self.base.style.layout.set_measured_size(width, height);
    }

    /// A wrapping label is the one widget measured from its resolved width (see
    /// [`wrap`](Label::wrap)); every other case is sized by `remeasure` above.
    fn measure_text(&self) -> Option<crate::layout::TextMeasure> {
        let wrap = self.wrap.get_untracked();
        (wrap || self.truncate != Ellipsis::None || self.preserve_whitespace).then(|| {
            crate::layout::TextMeasure {
                text: self.shown_text(),
                cell: self.cell() as f32,
                line: self.line_h() as f32,
                wrap,
                preserve_whitespace: self.preserve_whitespace,
                max_lines: self.max_lines.get_untracked(),
            }
        })
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        cx.paint_base(&self.base);
        // Own color → the enclosing control's inherited content color → the theme foreground.
        // The middle step is what makes a composed label track its parent's state (a Button's
        // hover sweep / disabled fade) with no wiring between the two widgets.
        let color = self
            .color
            .and_then(|fill| fill.resolve(cx.theme()))
            .or_else(|| self.muted.then(|| cx.theme().colors.muted))
            .or_else(|| cx.content_color())
            .unwrap_or_else(|| cx.theme().colors.foreground);
        let style = TextStyle::REGULAR
            .weight(self.drawn_weight())
            .italic(self.italic.get_untracked())
            .letter_spacing(self.letter_spacing.em());
        let lines = self.drawn_indexed();
        // The content box: the text goes inside the label's own padding.
        let bounds = self.base.content_rect();
        let runs = self.run_rects(&lines);
        let mark_color = self.mark_color.unwrap_or_else(|| cx.accent());
        let marks = self.marks.get_untracked();
        let wrapping = self.wrap.get_untracked();
        // A plain label draws into its whole box, exactly as before — the alignment and vertical
        // centring the renderer applies are unchanged. A wrapped one draws each line into its own
        // one-line slice, stacked from the top of the box.
        for (i, line) in lines.iter().enumerate() {
            let box_ = if wrapping {
                Rectangle::new(
                    Point::new(bounds.loc.x, bounds.loc.y + i as f64 * self.line_h()),
                    Size::new(bounds.size.w, self.line_h()),
                )
            } else {
                bounds
            };
            // **One run for the text, always.** The line is drawn whole, in the label's own
            // colour, and marked characters are then over-drawn in the mark colour on top.
            //
            // Splitting the line into runs at the mark boundaries was tried and is wrong: the
            // shaper drops a run's *leading* whitespace, so every run after the first landed a cell
            // early and the spaces walked — `Toggle Left Sidebar` drew as `ToggleLe ftSidebar`.
            // Scene-level tests could not see it, because the runs they assert were correct and the
            // loss happened in shaping.
            let text: String = line.iter().map(|(c, _)| *c).collect();
            cx.text(box_, &text, color, self.base.font, self.align, style);
            if marks.is_empty() {
                continue;
            }
            // Per character, not per run: a marked run starting with a space would lose it the same
            // way, and a single glyph cannot drift from its own position.
            let origin = runs.get(i).map_or(box_.loc.x, |r| r.loc.x);
            let cell = self.cell();
            for (col, (ch, source)) in line.iter().enumerate() {
                if !self.is_marked(&marks, *source) || ch.is_whitespace() {
                    continue;
                }
                let rect = Rectangle::new(
                    Point::new(origin + col as f64 * cell, box_.loc.y),
                    Size::new(cell, box_.size.h),
                );
                cx.text(
                    rect,
                    &ch.to_string(),
                    mark_color,
                    self.base.font,
                    TextAlign::Start,
                    style.weight(FontWeight::Bold),
                );
            }
        }

        // Decorations. Drawn here, in the same resolved color as the glyphs, over the *runs* (not
        // the box — a run is where the text actually is; see `run_rects`), one per drawn line. An
        // empty label has a zero-width run and so draws nothing.
        let underline = self.underline.get_untracked();
        let strikethrough = self.strikethrough.get_untracked();
        if !(underline || strikethrough) {
            return;
        }
        let font = self.base.font;
        let thickness = (font * metrics().label.decoration_ratio).max(
            crate::style::SpaceExt::resolve(metrics().label.decoration_floor, font),
        ) as f64;
        for run in runs {
            if run.size.w <= 0.0 {
                continue;
            }
            let mid_y = run.loc.y + run.size.h / 2.0;
            let mut rule = |y: f64| {
                cx.rect(
                    Rectangle::new(Point::new(run.loc.x, y), Size::new(run.size.w, thickness)),
                    color,
                    None,
                    0.0,
                    None,
                );
            };
            if underline {
                rule(mid_y + (font * metrics().label.underline_offset_ratio) as f64);
            }
            if strikethrough {
                rule(mid_y - (font * metrics().label.strike_offset_ratio) as f64 - thickness / 2.0);
            }
        }
    }
}

#[cfg(test)]
mod tests;
