//! **Arrangement**: how a container lays out itself and its children.

use crate::component::Component;
use crate::style::{Align, Direction, Display, Justify, StyleField};

/// Arrangement builders: how a container lays out itself and its children.
/// **Anything that is a widget, read** — a widget, a widget held as `dyn Component` or in a
/// [`WidgetModel`](crate::WidgetModel). What [`paint_widget`](crate::paint_widget) and
/// [`paint_child`](crate::paint_child) take, so a call reads `paint_widget(&x, cx)` whatever `x`
/// holds (and `paint_widget(x, cx)` when `x` is already a reference, as for any `&T`).
pub trait AsWidget {
    /// The widget.
    fn widget(&self) -> &dyn Component;
}

impl<C: Component> AsWidget for C {
    fn widget(&self) -> &dyn Component {
        self
    }
}

impl AsWidget for dyn Component {
    fn widget(&self) -> &dyn Component {
        self
    }
}

impl AsWidget for crate::WidgetModel {
    fn widget(&self) -> &dyn Component {
        &**self
    }
}

/// **What a layout builder writes to** — the widget itself, or the widget a
/// [`WidgetModel`](crate::WidgetModel) holds — so a composite can give a child it was handed
/// (`pinned(child)`, `Resizable::new().child(content)`) its place with the same builders, rather
/// than by writing the child's style.
pub trait LayoutTarget {
    /// The widget the builders arrange.
    fn layout_target(&mut self) -> &mut dyn Component;
}

impl<C: Component + Sized> LayoutTarget for C {
    fn layout_target(&mut self) -> &mut dyn Component {
        self
    }
}

impl LayoutTarget for crate::WidgetModel {
    fn layout_target(&mut self) -> &mut dyn Component {
        &mut **self
    }
}

/// **The style a builder writes `fields` of** — the one door every builder writes a property
/// through, so what its author wrote is known whatever value it was given
/// ([`authored`](crate::style::authored)).
pub(crate) fn authored<'a>(
    target: &'a mut (impl LayoutTarget + ?Sized),
    fields: &[StyleField],
) -> &'a mut crate::style::Style {
    crate::style::authored_mut(target.layout_target(), fields)
}

pub trait LayoutExt: LayoutTarget + Sized {
    /// **How it lays out what it holds** — CSS `display`: [`Display::Flex`], [`Display::Grid`], or
    /// [`Display::Contents`], no box of its own, what it holds laid out in its parent. A widget
    /// that says nothing keeps its own: a wrapper is `Contents`, and is given a box with
    /// `Flex` or `Grid`.
    ///
    /// ```ignore
    /// FocusScope::new().display(Display::Flex).width(100).child(list)
    /// ```
    #[heca_grid_ui_macros::prop]
    fn display(mut self, display: Display) -> Self {
        authored(&mut self, &[StyleField::Display]).layout.display = Some(display);
        self
    }

    /// Size variant — scales the widget's font and intrinsic padding together
    /// (`Small`/`Normal`/`Big`). Available on every widget; controls honor it in
    /// their `remeasure`, and text simply inherits the scaled font.
    ///
    /// The variant **cascades to composed content**: children that don't set their own inherit
    /// it during layout, so `Button::from("Save").icon(Glyph::Check).size(WidgetSize::Small)`
    /// shrinks the button *and* its `Icon`/`Label`. Setting it here marks it explicit
    /// ([`Layout::size_explicit`](crate::style::Layout::size_explicit)), which both pins this
    /// widget's variant and makes **it** the one its own children inherit.
    ///
    /// It takes a changing value too — a `Signal`, a `Memo` or a function — and follows it from the
    /// next layout, nothing rebuilt; a value of `None` means "the parent's". Like a CSS class that
    /// changes, the widget and what it holds are laid out again at the new size.
    ///
    /// ```ignore
    /// Flex::row().size(move || compact.get().then_some(WidgetSize::Small)).child(actions)
    /// ```
    fn size(
        mut self,
        size: impl crate::builders::IntoLive<Option<crate::style::WidgetSize>>,
    ) -> Self {
        crate::builders::set_size_variant(self.layout_target(), size);
        self
    }
    /// Preferred width / height. Automatic dimensions follow it; two fixed dimensions win.
    /// Non-finite or non-positive values remove the preference.
    fn aspect_ratio(mut self, ratio: f32) -> Self {
        authored(&mut self, &[StyleField::AspectRatio])
            .layout
            .aspect_ratio = (ratio.is_finite() && ratio > 0.0).then_some(ratio);
        self
    }
    /// **Never narrower than tall** — a box holding a short content (a count, an initial) is as
    /// wide as it is tall, a circle when its corners are round; a longer one grows wider, a pill.
    /// The height is its content's plus its own vertical padding and border, so the floor follows
    /// the font and the size.
    ///
    /// The CSS idiom it replaces is `min-width: calc(1lh + 2 * <padding-y>)`, written for each
    /// badge by hand:
    ///
    /// ```ignore
    /// Badge::neutral("3")                     // a circle
    /// Flex::row().min_width_to_height().child(Label::new("12"))
    /// ```
    ///
    /// The height is read from the content's own definite height (a label's line, an icon's box);
    /// a child sized only by the space it is given sets no floor.
    fn min_width_to_height(mut self) -> Self {
        authored(&mut self, &[StyleField::MinWidthToHeight])
            .layout
            .min_width_to_height = true;
        self
    }
    /// Main-axis direction.
    #[heca_grid_ui_macros::prop]
    fn direction(mut self, d: impl Into<Direction>) -> Self {
        authored(&mut self, &[StyleField::Direction])
            .layout
            .direction = d.into();
        self
    }
    /// **Space between children** — a number of pixels, or a step of the theme's rhythm.
    ///
    /// ```ignore
    /// Flex::row().gap(8)             // eight pixels
    /// Flex::row().gap(Spacing::S2)   // a step, scaling with the font
    /// Flex::row().gap("2")          // the same step, said as a description would
    /// ```
    ///
    /// **Prefer the step.** It is resolved from the inherited font at layout, so it moves with the
    /// font, the size variant and UI zoom; a pixel gap is tuned for one font size and wrong at
    /// every other. Use a number when you can say why it should not move.
    ///
    /// It was two builders — this and `gap_spacing` — which is two paths over one property. The
    /// docs said prefer the token and the token was used 8 times against this one's 112, because
    /// advice loses to whichever name is shorter.
    ///
    /// **The value may change** — a `Signal<Space>`, a `Memo<Space>` or a function reading values
    /// is followed from the next layout, as a size is: CSS `gap`.
    fn gap(mut self, v: impl crate::builders::IntoLive<crate::style::Space>) -> Self {
        crate::builders::set_space(self.layout_target(), crate::builders::SpaceField::Gap, v);
        self
    }
    /// Outer margin on all sides — a number of pixels or a step, like [`gap`](Self::gap).
    fn margin(mut self, m: impl Into<crate::style::Space>) -> Self {
        authored(&mut self, &[StyleField::Margin]).layout.margin = m.into();
        self
    }
    /// Outer margin split per axis: `x` left+right, `y` top+bottom.
    fn margin_xy(mut self, x: f32, y: f32) -> Self {
        let s = &mut authored(
            &mut self,
            &[
                StyleField::MarginLeft,
                StyleField::MarginRight,
                StyleField::MarginTop,
                StyleField::MarginBottom,
            ],
        )
        .layout;
        s.margin_left = Some(x.into());
        s.margin_right = Some(x.into());
        s.margin_top = Some(y.into());
        s.margin_bottom = Some(y.into());
        self
    }
    /// Horizontal outer margin (left+right) only.
    fn margin_x(mut self, v: impl Into<crate::style::Space>) -> Self {
        authored(&mut self, &[StyleField::MarginX]).layout.margin_x = Some(v.into());
        self
    }
    /// Vertical outer margin (top+bottom) only — a rule breathing away from what it separates.
    fn margin_y(mut self, v: impl Into<crate::style::Space>) -> Self {
        authored(&mut self, &[StyleField::MarginY]).layout.margin_y = Some(v.into());
        self
    }
    /// **Place this widget at a rect of its parent**, instead of letting it flow with its siblings.
    ///
    /// The host often knows *where* something goes while the widget still owns *what it looks
    /// like*: a floating pane drawn over the strip it belongs to, a chip pinned to a pane's corner,
    /// a badge over a cell. The temptation is to measure it yourself and call `cx.rect` + `cx.text`
    /// — don't. Name the rect and the engine places it.
    ///
    /// ```no_run
    /// # use heca_grid_ui::prelude::*;
    /// # use heca_grid_ui::style::Length::Percent;
    /// # let (x, y, w, h, strip_w, screen_h) = (200.0, 100.0, 400.0, 300.0, 1600.0, 900.0);
    /// # let card = Label::new("float");
    /// // A floating pane at its own fraction of the workspace behind it.
    /// let placed = card.at_rect(Percent(x / strip_w), Percent(y / screen_h), Percent(w / strip_w), Percent(h / screen_h));
    /// ```
    ///
    /// Two things follow, and both are the point:
    ///
    /// - **It is out of the flow.** The box takes no space from its siblings and is not moved by
    ///   them, so it draws *over* what it is placed on rather than pushing it aside. Later children
    ///   paint above earlier ones, so declare it after what it covers.
    /// - **A percentage resolves per axis** — `left`/`width` against the parent's width, `top`/
    ///   `height` against its height. This is the difference from
    ///   [`margin_left`](Self::margin_left) / [`margin_top`](Self::margin_top), where CSS resolves
    ///   a percentage on **both** axes against the width; a fractional `top` written as a margin
    ///   silently produces a number, just the wrong one, on any parent that is not square
    ///   (`layout::tests::a_percentage_margin_resolves_against_the_parents_width_on_both_axes`).
    ///
    /// The rect **overrides** [`width`](Self::width) / [`height`](Self::height): it names both, and
    /// a leftover size beside it would draw a different rect than the one asked for. **Except
    /// where it says `Auto`** — an axis left auto has said *where*, not *how big*, so the widget's
    /// own size stands there. That is what lets a caller place something without also resizing it.
    ///
    /// **When it is the right tool, and not a hand position.** It is for a place only the data
    /// knows — a link's cell in a terminal grid, a pane's slot in a column the user resized, a card
    /// in an exposé strip — said once, declaratively, and laid out by the engine like CSS
    /// `position: absolute`. A place that follows from the boxes around it (beside, below, in a
    /// corner) is a container's job, never this.
    ///
    /// Each coordinate may also follow a length signal, memo or reader. The four coordinates
    /// form one placement; setting another rect (or calling [`fill_parent`](Self::fill_parent))
    /// stops following the previous one.
    fn at_rect<L, T, W, H>(
        mut self,
        left: impl Into<super::RectLength<L>>,
        top: impl Into<super::RectLength<T>>,
        width: impl Into<super::RectLength<W>>,
        height: impl Into<super::RectLength<H>>,
    ) -> Self {
        super::placement::set_rect(
            self.layout_target(),
            [left.into().0, top.into().0, width.into().0, height.into().0],
        );
        self
    }
    /// **Cover the whole parent** — placed at its top-left content corner, as wide and tall as it,
    /// out of the flow. A layer over the content: `ScrollRegion::pinned` gives its child this.
    ///
    /// ```ignore
    /// Flex::column().child([content, Scrim::new().fill_parent()])
    /// ```
    fn fill_parent(self) -> Self {
        let rect = crate::style::Placement::FILL;
        self.at_rect(rect.left, rect.top, rect.width, rect.height)
    }
    /// Left outer margin only.
    fn margin_left(mut self, v: impl Into<crate::style::Length>) -> Self {
        authored(&mut self, &[StyleField::MarginLeft])
            .layout
            .margin_left = Some(v.into());
        self
    }
    /// Right outer margin only.
    fn margin_right(mut self, v: impl Into<crate::style::Length>) -> Self {
        authored(&mut self, &[StyleField::MarginRight])
            .layout
            .margin_right = Some(v.into());
        self
    }
    /// Top outer margin only.
    fn margin_top(mut self, v: impl Into<crate::style::Length>) -> Self {
        authored(&mut self, &[StyleField::MarginTop])
            .layout
            .margin_top = Some(v.into());
        self
    }
    /// Bottom outer margin only.
    fn margin_bottom(mut self, v: impl Into<crate::style::Length>) -> Self {
        authored(&mut self, &[StyleField::MarginBottom])
            .layout
            .margin_bottom = Some(v.into());
        self
    }
    /// Main-axis distribution — a keyword (`Justify::End`, `"end"`), or one that changes (a
    /// `Signal`, a function reading signals), followed in place.
    fn justify(mut self, j: impl crate::builders::IntoLive<Justify>) -> Self {
        crate::builders::set_layout_value(
            self.layout_target(),
            crate::builders::LayoutField::Justify,
            j,
            |layout, j| layout.justify = j,
        );
        self
    }
    /// Cross-axis alignment of this component's **children** — a keyword (`Align::Center`,
    /// `"center"`), or one that changes, followed in place.
    fn align(mut self, a: impl crate::builders::IntoLive<Align>) -> Self {
        crate::builders::set_layout_value(
            self.layout_target(),
            crate::builders::LayoutField::Align,
            a,
            |layout, a| layout.align = a,
        );
        self
    }
    /// Cross-axis alignment of **this** component inside its parent (CSS `align-self`),
    /// overriding the parent's [`align`](Self::align) for it alone. Use
    /// [`Align::Start`] to keep an `Auto`-sized widget hugging its content instead of
    /// stretching to fill the parent.
    fn align_self(mut self, a: impl Into<Align>) -> Self {
        authored(&mut self, &[StyleField::AlignSelf])
            .layout
            .align_self = Some(a.into());
        self
    }
    /// **Grid only** — how this grid's items sit **horizontally inside their cells**
    /// (CSS `justify-items`). Default: `Stretch` (an item fills its cell).
    ///
    /// Not to be confused with [`justify`](Self::justify): on a grid that is `justify-content`,
    /// which distributes the whole *track set* inside the container and leaves the items where
    /// they are. The vertical counterpart is [`align`](Self::align).
    fn justify_items(mut self, a: impl Into<Align>) -> Self {
        authored(&mut self, &[StyleField::JustifyItems])
            .layout
            .justify_items = Some(a.into());
        self
    }
    /// **Grid only** — horizontal placement of **this** item inside its own cell (CSS
    /// `justify-self`), overriding the grid's [`justify_items`](Self::justify_items) for it alone.
    fn justify_self(mut self, a: impl Into<Align>) -> Self {
        authored(&mut self, &[StyleField::JustifySelf])
            .layout
            .justify_self = Some(a.into());
        self
    }
    /// **Inner padding on all sides** — pixels or a step, exactly as [`gap`](LayoutExt::gap), and
    /// like it a value that may change: a `Signal<Space>`, a `Memo` or a function reading values is
    /// followed from the next layout (CSS `padding`).
    ///
    /// ```ignore
    /// Flex::column().padding(move || if rail.get() { Spacing::S1 } else { Spacing::S2 })
    /// ```
    fn padding(mut self, p: impl crate::builders::IntoLive<crate::style::Space>) -> Self {
        // The shorthand, as in CSS: every side takes it, so what an axis or a side said before is
        // gone; one said after it still wins.
        use crate::builders::SpaceField;
        for side in [
            SpaceField::PaddingX,
            SpaceField::PaddingY,
            SpaceField::PaddingLeft,
            SpaceField::PaddingRight,
        ] {
            crate::builders::unfollow_space(self.layout_target(), side);
        }
        let layout = &mut authored(
            &mut self,
            &[
                StyleField::PaddingX,
                StyleField::PaddingY,
                StyleField::PaddingLeft,
                StyleField::PaddingRight,
                StyleField::PaddingTop,
                StyleField::PaddingBottom,
            ],
        )
        .layout;
        layout.padding_x = None;
        layout.padding_y = None;
        layout.padding_left = None;
        layout.padding_right = None;
        layout.padding_top = None;
        layout.padding_bottom = None;
        crate::builders::set_space(
            self.layout_target(),
            crate::builders::SpaceField::Padding,
            p,
        );
        self
    }
    /// **Inner padding per axis**: `x` left+right, `y` top+bottom. Pixels or a step, each.
    fn padding_xy(
        mut self,
        x: impl Into<crate::style::Space>,
        y: impl Into<crate::style::Space>,
    ) -> Self {
        {
            let l = &mut authored(&mut self, &[StyleField::PaddingX, StyleField::PaddingY]).layout;
            l.padding_x = Some(x.into());
            l.padding_y = Some(y.into());
        }
        self
    }

    /// **Inner padding left+right** — pixels or a step, or one that changes (a `Signal`, a
    /// function reading signals), followed in place.
    ///
    /// ```ignore
    /// Flex::row().padding_x(Spacing::S2)                              // fixed
    /// Flex::row().padding_x(move || Space::from(indent.get()))        // follows `indent`
    /// ```
    fn padding_x(mut self, p: impl crate::builders::IntoLive<crate::style::Space>) -> Self {
        crate::builders::set_space(
            self.layout_target(),
            crate::builders::SpaceField::PaddingX,
            p,
        );
        self
    }

    /// **Inner padding top+bottom** — see [`padding_x`](LayoutExt::padding_x).
    fn padding_y(mut self, p: impl crate::builders::IntoLive<crate::style::Space>) -> Self {
        crate::builders::set_space(
            self.layout_target(),
            crate::builders::SpaceField::PaddingY,
            p,
        );
        self
    }

    /// Inner padding on one side, overriding the axis and the uniform value.
    ///
    /// Reserving space along a single edge is not the same as padding the axis: the opposite side
    /// should not move because this one needed room. A `ScrollRegion` keeping its content clear of
    /// its scrollbar is the case that asked for it.
    ///
    /// A space, or one that changes (a `Signal`, a function reading signals), followed in place.
    fn padding_left(mut self, p: impl crate::builders::IntoLive<crate::style::Space>) -> Self {
        crate::builders::set_space(
            self.layout_target(),
            crate::builders::SpaceField::PaddingLeft,
            p,
        );
        self
    }
    /// Inner padding on the right only — see [`padding_left`](Self::padding_left).
    fn padding_right(mut self, p: impl crate::builders::IntoLive<crate::style::Space>) -> Self {
        crate::builders::set_space(
            self.layout_target(),
            crate::builders::SpaceField::PaddingRight,
            p,
        );
        self
    }
    /// Inner padding on the top only — see [`padding_left`](Self::padding_left).
    fn padding_top(mut self, p: impl Into<crate::style::Space>) -> Self {
        authored(&mut self, &[StyleField::PaddingTop])
            .layout
            .padding_top = Some(p.into());
        self
    }
    /// Inner padding on the bottom only — see [`padding_left`](Self::padding_left).
    fn padding_bottom(mut self, p: impl Into<crate::style::Space>) -> Self {
        authored(&mut self, &[StyleField::PaddingBottom])
            .layout
            .padding_bottom = Some(p.into());
        self
    }
    /// Width along the main/cross axis, in any of the spellings a size is written in:
    /// `.width(Size::S6)` / `.width("6")` a step of size, `.width("200px")` / `.width(200)` px
    /// (`"200"` is an error: in a string a bare number is a step), `.width("50%")` a fraction of
    /// the parent, `.width("auto")` content-sized, `.width(Length::HALF)` the same fraction without
    /// a number to mistype. See [`Length`](crate::style::Length) for the whole vocabulary.
    ///
    /// **Setting neither width nor height already fills the parent** across the cross axis, exactly
    /// as CSS `align-items: stretch` does — so `.width(Length::FULL)` on a child that fills says
    /// nothing, and is better left off.
    fn width(mut self, value: impl crate::builders::IntoLive<crate::style::Length>) -> Self {
        crate::builders::set_size(
            self.layout_target(),
            crate::builders::SizeField::Width,
            value,
        );
        self
    }
    /// Height along the main/cross axis — the same spellings as [`width`](LayoutExt::width),
    /// fixed or following a value.
    fn height(mut self, value: impl crate::builders::IntoLive<crate::style::Length>) -> Self {
        crate::builders::set_size(
            self.layout_target(),
            crate::builders::SizeField::Height,
            value,
        );
        self
    }
    /// **What it does with what it holds past its box, on both axes** (CSS `overflow`): `Clip`
    /// cuts it and lets the children size as usual (a chip whose segments shrink); `Hidden` cuts it
    /// and lets code move it; `Scroll` cuts it and lets the user move it (a viewport). See
    /// [`Overflow`](crate::Overflow).
    ///
    /// ```ignore
    /// Flex::row().overflow(Overflow::Clip).child(segment)
    /// ```
    fn overflow(self, overflow: crate::Overflow) -> Self {
        self.overflow_x(overflow).overflow_y(overflow)
    }

    /// **What it does with what it holds past its box across** (CSS `overflow-x`); the other axis
    /// keeps what it says. A strip cut at its ends and open above and below:
    ///
    /// ```ignore
    /// Flex::row().overflow_x(Overflow::Hidden).child(dots)
    /// ```
    fn overflow_x(mut self, overflow: impl crate::builders::IntoLive<crate::Overflow>) -> Self {
        crate::builders::set_layout_value(
            self.layout_target(),
            crate::builders::LayoutField::OverflowX,
            overflow,
            |layout, overflow| layout.overflow_x = overflow,
        );
        self
    }

    /// **What it does with what it holds past its box down** (CSS `overflow-y`); the other axis
    /// keeps what it says.
    ///
    /// ```ignore
    /// Flex::column().overflow_y(Overflow::Scroll).child(rows)
    /// ```
    fn overflow_y(mut self, overflow: impl crate::builders::IntoLive<crate::Overflow>) -> Self {
        crate::builders::set_layout_value(
            self.layout_target(),
            crate::builders::LayoutField::OverflowY,
            overflow,
            |layout, overflow| layout.overflow_y = overflow,
        );
        self
    }

    /// **Let children that do not fit start a new line** (CSS `flex-wrap: wrap`).
    ///
    /// Off by default: most rows are a slot, a label and a slot, where a second line would be
    /// nonsense. Turn it on for a row of *peers* — a set of action buttons, a tag list — where
    /// the alternative when the box gets narrow is squeezing every one of them to an ellipsis.
    fn wrap(mut self, wrap: bool) -> Self {
        authored(&mut self, &[StyleField::Wrap]).layout.wrap = wrap;
        self
    }

    /// Permission to **shrink** below the natural size (CSS `flex-shrink`). A share
    /// ([`flex`](LayoutExt::flex)) already has it.
    fn shrink(mut self, s: f32) -> Self {
        authored(&mut self, &[StyleField::FlexShrink])
            .layout
            .flex_shrink = Some(s);
        self
    }

    /// Floor for the height — a row that must stay legible however many share the space.
    /// Same spellings as [`width`](LayoutExt::width), fixed or following a value.
    fn min_height(mut self, value: impl crate::builders::IntoLive<crate::style::Length>) -> Self {
        crate::builders::set_size(
            self.layout_target(),
            crate::builders::SizeField::MinHeight,
            value,
        );
        self
    }

    /// Floor for the width. Same spellings as [`width`](LayoutExt::width), fixed or following a
    /// value — a list whose narrowest width is the theme's.
    fn min_width(mut self, value: impl crate::builders::IntoLive<crate::style::Length>) -> Self {
        crate::builders::set_size(
            self.layout_target(),
            crate::builders::SizeField::MinWidth,
            value,
        );
        self
    }

    /// Ceiling for the height — a box that may not grow past it however tall its content is.
    /// Same spellings as [`width`](LayoutExt::width).
    fn max_height(mut self, value: impl crate::builders::IntoLive<crate::style::Length>) -> Self {
        crate::builders::set_size(
            self.layout_target(),
            crate::builders::SizeField::MaxHeight,
            value,
        );
        self
    }

    /// Ceiling for the width, the counterpart to [`min_width`](LayoutExt::min_width).
    ///
    /// A panel sized to its content wants both: a floor so a one-word menu is not a sliver, and a
    /// ceiling so one long row does not stretch it across the screen. Past the ceiling the content
    /// is the child's problem — a [`Label`](crate::widgets::Label) with
    /// [`truncate`](crate::widgets::Label::truncate) cuts, anything else overflows.
    fn max_width(mut self, value: impl crate::builders::IntoLive<crate::style::Length>) -> Self {
        crate::builders::set_size(
            self.layout_target(),
            crate::builders::SizeField::MaxWidth,
            value,
        );
        self
    }

    /// **Take what is left, starting from the content** — CSS `flex-grow` alone: the child is as
    /// big as its content, then takes `g` of the space the siblings leave (a spacer pushing them to
    /// the ends, a label filling the rest of a row). For `n` parts of the whole, whatever each
    /// holds, use [`flex`](LayoutExt::flex). Like a part, a growing child whose content scrolls is
    /// held by its parent: its content never opens it past the room it was given.
    fn grow(mut self, g: f32) -> Self {
        authored(&mut self, &[StyleField::FlexGrow])
            .layout
            .flex_grow = g;
        self
    }

    /// **CSS `flex: <n>` — take `n` parts of the room the parent has to give.**
    ///
    /// Said by the **child**, about itself, exactly where CSS says it. The parent does not count
    /// its children or write a size per child, so a child added later — a plugin's dock appended to
    /// a sidebar — brings its own size and the rest keep theirs.
    ///
    /// ```ignore
    /// Flex::column()
    ///     .child(docker.flex(1.0))       // ┐
    ///     .child(workspaces.flex(3.0))   // ├ 1 : 3 : 1 of the column, whatever each one holds
    ///     .child(notes.flex(1.0))        // ┘
    ///     .child(git.flex(0.0));         //   as tall as its content, and no more
    /// ```
    ///
    /// - **`n > 0`** — `n` parts of what the parent has, along its direction (height in a column,
    ///   width in a row). `1` beside `3` is a quarter and three quarters. In a parent that is as
    ///   big as its content there is nothing to divide, so a part starts from its own content and
    ///   takes what is left (CSS `flex: <n> 1 0%`). A child whose content
    ///   scrolls or is clipped keeps its part however much it holds; any other child never gets
    ///   less than its content (CSS `min-height: auto`) — one that must keep its part whatever it
    ///   holds says `.min_height(Length::ZERO)` too, as in CSS.
    /// - **`0`** — as big as its content (CSS `flex: none`).
    /// - **in a [`Grid`](crate::widgets::Grid)** — nothing. The grid's own tracks size its cells,
    ///   as in CSS. Place a grid child with `.row` / `.column` / `.area` instead.
    ///
    /// **Why not [`grow`](LayoutExt::grow)?** `grow` is CSS `flex-grow` alone: it divides only the
    /// space left after every child took its content, so two children asked for 2:1 but holding
    /// different amounts land at 606/294 in 900px. `flex` is grow **plus** a zero start and
    /// permission to shrink — CSS `flex: <n> 1 0%` — which is what "n parts" means.
    ///
    /// Declarative form: the `flex` property, `{"flex": 3}`. Stored in
    /// [`Layout::flex`](crate::style::Layout::flex), applied during layout against the real parent.
    fn flex(mut self, parts: f32) -> Self {
        self.layout_target().set_flex(parts);
        self
    }

    /// **CSS `order` — where this child is laid out among its siblings.** Lower first; siblings
    /// that tie, or say nothing (`0`), keep the order they were added in.
    ///
    /// ```ignore
    /// Flex::column()
    ///     .child(notes)                  // 0, as added
    ///     .child(docker.order(-1))       // before everything that said nothing
    ///     .child(git.order([0, 5]))      // after every plain 0, before any 1
    /// ```
    ///
    /// A number or a list, through one parser (`3`, `[0, 5]`, `"0 5"`). A list compares a place at
    /// a time, so `[0, 5]` slots between two siblings at `0` and `1` that you do not own — which a
    /// whole number cannot. See [`Order`](crate::order::Order).
    ///
    /// **Visual only**, as in CSS: it moves where the child is laid out, not where it is in the
    /// tree, so paint order, Tab order and the order the picker hands out letters are unchanged. In
    /// a [`Grid`](crate::widgets::Grid) it orders what the grid places itself; a child placed with
    /// `.row` / `.column` / `.area` stays where it said.
    ///
    /// Declarative form: the `order` property — `{"order": 3}` or `{"order": [0, 5]}`.
    fn order(mut self, order: impl Into<crate::order::Order>) -> Self {
        authored(&mut self, &[StyleField::Order])
            .layout
            .set_order(order.into());
        self
    }

    /// **What this item starts from before it grows or shrinks** (CSS `flex-basis`) — pixels, a
    /// percentage, or `"auto"`.
    ///
    /// **A share of its container is `.grow(w).basis(0.0).shrink(1.0)`** — CSS `flex: 1 1 0`.
    /// Reach for this rather than `.height(0.0)`: a zero *height* says the box is zero, which is a
    /// different answer to anything measuring the container's content.
    fn basis(mut self, b: impl Into<crate::style::Length>) -> Self {
        authored(&mut self, &[StyleField::FlexBasis])
            .layout
            .flex_basis = Some(b.into());
        self
    }
    /// Disable the widget: dimmed, non-interactive, skipped by focus traversal.
    ///
    /// A `bool`, or a value that changes (a `Signal<bool>`, a `Memo`, a function reading signals),
    /// followed in place — a submit button off while its field is empty:
    ///
    /// ```ignore
    /// Button::from("Save").disabled(move || name.get().trim().is_empty())
    /// ```
    ///
    /// HTML `disabled`.
    fn disabled(mut self, disabled: impl super::IntoLive<bool>) -> Self {
        // Off looks different: whoever writes the value, the widget is drawn again.
        let target = self.layout_target();
        let state = target.base().disabled;
        disabled.into_live().paint_in(state, target.base_mut());
        self
    }
    /// Explicit Tab-order index (like HTML `tabindex`): indexed widgets are
    /// visited first in ascending order, then unindexed ones in tree position.
    fn tab_index(mut self, index: i32) -> Self {
        self.layout_target().base_mut().tab_index = Some(index);
        self
    }
}

/// **Every widget takes the layout builders**: nothing opts in. A child handed over as a
/// [`WidgetModel`](crate::WidgetModel) takes them too: `child.fill_parent()`, `content.shrink(1.0)`.
impl<T: LayoutTarget + Sized> LayoutExt for T {}
