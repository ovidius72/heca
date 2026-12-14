//! Editable text is a Label; selection and caret are its chrome. ScrollRegion moves all of it.

use super::caret::Caret;
use super::*;
use crate::builders::{PlaceExt, PresenceExt as _, ToneExt as _};
use crate::{Grid, Label, Parent};
use heca_reactive::SignalWith as _;
use std::{cell::RefCell, ops::Range, rc::Rc};

/// **The ordered selected range** `(start, end)` between a selection's fixed end and the caret, if
/// any — the one reading the field and its caret and highlight share.
pub(super) fn selection_between(anchor: Option<usize>, cursor: usize) -> Option<(usize, usize)> {
    match anchor {
        Some(a) if a != cursor => Some((a.min(cursor), a.max(cursor))),
        _ => None,
    }
}

pub(super) struct View {
    pub text: Signal<String>,
    /// The caret, as a char index — the field's own, written where it moves.
    pub cursor: Signal<usize>,
    /// The fixed end of a selection — the field's own.
    pub anchor: Signal<Option<usize>>,
    /// The field's own focus — its base's, followed where it is read.
    pub focused: Signal<bool>,
    /// The blinking caret — on while its value is the cycle's first, `1.0`.
    pub caret: crate::animation::Cycling<f32>,
    pub multiline: bool,
    /// The field's placeholder text — its own label shows it, following it as it changes.
    pub placeholder: Signal<String>,
    /// Keep the placeholder while the empty field is focused.
    pub placeholder_on_focus: Signal<bool>,
    /// How wide the text is laid out — the text part's own laid-out width, which its label wraps
    /// to, so the rows the caret and the selection follow are the rows painted.
    pub width: f64,
    pub font: f32,
    pub caret_width: f32,
    pub offset_x: Signal<f32>,
    pub offset_y: Signal<f32>,
    /// How tall the scrolling part may grow — its lines at the field's font, while the field's own
    /// height is automatic; `Auto` (no limit) when the field was given a height. The scrolling part
    /// follows it ([`text_region`](super::builders)).
    pub region_max_height: crate::style::Length,
}
impl View {
    pub fn new(
        text: Signal<String>,
        placeholder: Signal<String>,
        focused: Signal<bool>,
        placeholder_on_focus: Signal<bool>,
        caret: crate::animation::Cycling<f32>,
    ) -> Self {
        Self {
            text,
            cursor: signal(0),
            anchor: signal(None),
            focused,
            caret,
            multiline: false,
            placeholder,
            placeholder_on_focus,
            width: 0.0,
            offset_x: signal(0.0),
            offset_y: signal(0.0),
            font: crate::Theme::default().font_size(),
            caret_width: heca_theme::InputStyle::default().caret_width,
            region_max_height: crate::style::Length::Auto,
        }
    }
    /// The selected range now — see [`selection_between`].
    pub fn selection(&self) -> Option<(usize, usize)> {
        selection_between(self.anchor.get_untracked(), self.cursor.get_untracked())
    }
    pub fn rows(&self) -> Vec<Range<usize>> {
        let cell = (self.font * MONO_ADVANCE_RATIO) as f64;
        let cells = if self.multiline {
            crate::font::mono_cells(self.width, cell).max(1)
        } else {
            usize::MAX
        };
        crate::font::preserved_ranges(&self.text.get_untracked(), cells)
    }
    pub fn position(&self, index: usize) -> (usize, usize) {
        let rows = self.rows();
        let row = rows.iter().rposition(|r| index >= r.start).unwrap_or(0);
        (
            row,
            index.saturating_sub(rows[row].start).min(rows[row].len()),
        )
    }
    pub fn index_at(&self, point: Point, origin: Point, round: bool) -> usize {
        let rows = self.rows();
        let line = (self.font * MONO_LINE_RATIO) as f64;
        let cell = (self.font * MONO_ADVANCE_RATIO) as f64;
        let row = (((point.y - origin.y + self.offset_y.get_untracked() as f64).max(0.0)
            / line.max(f64::MIN_POSITIVE)) as usize)
            .min(rows.len().saturating_sub(1));
        let column = (point.x - origin.x + self.offset_x.get_untracked() as f64).max(0.0)
            / cell.max(f64::MIN_POSITIVE);
        let column = if round {
            column.round()
        } else {
            column.floor()
        } as usize;
        rows[row].start + column.min(rows[row].len())
    }
}

/// The content's parts, found by name: the text stack (the value and the placeholder over it)
/// and the caret beside it.
pub(super) const TEXT_AREA: &str = "text";
const VALUE_AREA: &str = "value";
const PLACEHOLDER_AREA: &str = "placeholder";
const CARET_AREA: &str = "caret";

pub(super) struct Content {
    base: Base,
    view: Rc<RefCell<View>>,
    wrap: Signal<bool>,
}
impl Content {
    pub fn new(view: Rc<RefCell<View>>) -> Self {
        // **The placeholder shows while the field is empty** — and unfocused, unless it keeps it on
        // focus. Followed: the value and the placeholder trade places, and the words take the
        // muted tone, the moment any of the three changes — nothing decided where it is painted.
        let (text, focused, on_focus) = {
            let view = view.borrow();
            (view.text, view.focused, view.placeholder_on_focus)
        };
        let showing = heca_reactive::create_memo(move |_| {
            text.with(String::is_empty) && (!focused.get() || on_focus.get())
        });
        // Whether the value wraps: a multi-line field's does; written when the field changes mode.
        let wrap = heca_reactive::signal(true);
        let label = Label::new(view.borrow().text)
            .wrap(wrap)
            .preserve_whitespace(true)
            .truncate(crate::Ellipsis::None);
        let base = Base::container();
        let placeholder = Label::new(view.borrow().placeholder);
        let grid = Grid::new()
            .template_row("auto")
            .template_column("1fr")
            .child(
                label
                    .row(1)
                    .column(1)
                    .area(VALUE_AREA)
                    .visible(move || !showing.get()),
            )
            .child(
                placeholder
                    .row(1)
                    .column(1)
                    .area(PLACEHOLDER_AREA)
                    .visible(showing),
            )
            .area(TEXT_AREA);
        let base = base.child([
            crate::WidgetModel::new(grid),
            crate::WidgetModel::new(Caret::new(view.clone()).area(CARET_AREA)),
        ]);
        Self { base, view, wrap }.content_tone(move || showing.get().then_some(crate::Tone::Muted))
    }
}
impl Component for Content {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn remeasure(&mut self) {
        let view = self.view.borrow();
        self.base.style.layout.min_width = Some(Length::Percent(1.0));
        self.base.style.layout.width = if view.multiline {
            Length::Percent(1.0)
        } else {
            Length::Auto
        };
        self.base.style.layout.padding_right = Some(crate::style::Space::Px(view.caret_width));
        if self.wrap.get_untracked() != view.multiline {
            self.wrap.set(view.multiline);
        }
    }
    fn on_layout(&mut self) {
        let mut view = self.view.borrow_mut();
        // The text part's laid-out width — the one its label wraps to — never this box less the
        // caret, worked out again here: half a pixel of rounding between the two wrapped a row
        // one character earlier under the caret and the selection than on screen.
        view.width = self
            .base
            .child_area(TEXT_AREA)
            .map_or(0.0, |text| text.base().content_rect().size.w);
        let (row, column) = view.position(view.cursor.get_untracked());
        let cell = (view.font * MONO_ADVANCE_RATIO) as f64;
        let line = (view.font * MONO_LINE_RATIO) as f64;
        let at = Rectangle::new(
            Point::new(
                self.base.bounds.loc.x + column as f64 * cell,
                self.base.bounds.loc.y + row as f64 * line,
            ),
            Size::new(view.caret_width as f64, line),
        );
        if let Some(caret) = self.base.child_in_area(CARET_AREA) {
            caret.base_mut().bounds = at;
        }
    }
    fn paint(&self, cx: &mut PaintCx) {
        let view = self.view.borrow();
        if let Some((start, end)) = view.selection() {
            let line = (view.font * MONO_LINE_RATIO) as f64;
            let cell = (view.font * MONO_ADVANCE_RATIO) as f64;
            for (index, row) in view.rows().iter().enumerate() {
                let a = start.max(row.start);
                let b = end.min(row.end);
                if a < b {
                    cx.rect(
                        Rectangle::new(
                            Point::new(
                                self.base.bounds.loc.x + (a - row.start) as f64 * cell,
                                self.base.bounds.loc.y + index as f64 * line,
                            ),
                            Size::new((b - a) as f64 * cell, line),
                        ),
                        cx.accent()
                            .with_alpha(cx.theme().colors.interaction.selection),
                        None,
                        0.0,
                        None,
                    );
                }
            }
        }
    }
}
