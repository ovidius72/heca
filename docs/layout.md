# Laying things out

How to arrange widgets in heca: which container to reach for, how to say a size, and the handful of
rules that decide whether an arrangement survives a font change, a resize and a fourth child.

Every value here is written the way a stylesheet writes it, and **one parser reads each kind** —
shared with the wire, so the line you write in Rust is the line a plugin writes in JSON. The enum
variants (`Track::Fr`, `Justify::SpaceBetween`, `Length::Percent`, `Space::Step`) still exist and are
what the strings parse *to*; you should not need to type one.

- [The one rule](#the-one-rule)
- [Grid](#grid)
- [Flex](#flex)
- [Surface](#surface)
- [Children — one or many](#children--one-or-many)
- [Sizes](#sizes)
- [Space — gap, padding, margin](#space--gap-padding-margin)
- [Alignment](#alignment)
- [Shares](#shares)
- [Order](#order)
- [Traps](#traps)

---

## The one rule

> **Anything with more than one PART is a `Grid` with a track template.**

A header and a body. A header, a body and a footer. A toolbar above a list. Two parts or more, and
the arrangement is a template — `auto` for what sizes itself, `1fr` for what takes the rest:

```rust
Grid::new()
    .template_row("auto 1fr auto")   // header · body · footer
    .child([header, body, footer])   // auto-placed, in order
```

Never a stack of `Flex` children with `grow` weights and heights tuned by hand, and **never a parent
that counts its children** to work out which one is which.

**Why.** The template says the whole arrangement in one line a reader can check against the picture.
A flex stack says it in as many tuned numbers as there are children, spread across the file, and each
is right only for the child count it was written for — add a footer and every other term needs
revisiting.

**The counting failure is the one to watch for.** A pane holds `[header, content]`, so the host asks
*"does this pane have two children?"* to decide whether it has a header. Put two things in the body
and the first is mistaken for a header. A template has no such question: a part is in the row it was
placed in, and a missing part is a missing row.

**A part is optional by being absent**, not by a flag — build the template from the parts you have.

Use a [`Flex`](#flex) for a *list of like things* — a row of buttons, a column of rows — where the
children are interchangeable and none has a job the others don't.

---

## Grid

CSS-grid layout: explicit row/column tracks, named areas, per-child placement. Pure layout, no
styling.

### Tracks

Each axis is named, because a bare `template` cannot say which axis it means and a reader should
never have to remember:

```rust
Grid::new()
    .template_row("auto 1fr")            // rows: header sizes itself, body takes the rest
    .template_column("22px 1fr auto")    // columns: icon · title · badge
```

Both take **whichever shape you hold**:

```rust
.template_row("auto 1fr")                    // one stylesheet line
.template_row(["auto", "1fr"])               // a list of strings
.template_row([200, 100])                    // numbers are pixels
.template_row([Track::Auto, Track::Fr(1.0)]) // the variants, if you have them already
```

A track is spelled as CSS spells it:

| spelling | means |
| --- | --- |
| `"auto"` | sized to fit its content |
| `"1fr"`, `"2.5fr"` | a fraction of the leftover free space |
| `"200px"`, `"200"` | fixed logical pixels |
| `"min-content"` / `"min"` | as small as the content allows |
| `"max-content"` / `"max"` | as large as the content wants |
| `"minmax(32px, auto)"` | at least 32 px, and as large as the content past that — a bar's row (`Track::MinMax`) |
| `"repeat(3, 1fr)"` | three equal tracks — expands as CSS expands it |
| `"auto repeat(2, 1fr) auto"` | a repeat among ordinary tracks |

Hyphen and underscore are the same character, so `"min-content"` and `"min_content"` both land.

⚠️ **An unreadable track is `auto`, never a panic** — these arrive from config and from plugins, so a
typo costs its author a track size, not the host. Use `"1fr".parse::<Track>()` when you want to be
told instead.

### Placing children

**Add them and let the grid place them**, exactly as in HTML. Auto-placement fills the tracks in
order and wraps to the next row:

```rust
Grid::new()
    .template_column("1fr 1fr")
    .child([a, b, c, d])       // two columns, so: a b / c d
```

**A child that needs a particular place says so about itself** — CSS's `grid-column` and `grid-row`,
on the item:

```rust
Label::new("title").column(2)             // column 2
header.column("1 / -1")                   // the whole width, however many columns there are
wide.column("1 / span 2")                 // two columns from the first
body.row(2).column("1 / -1")              // second row, full width
sidebar.row_span(2)                       // two rows tall, wherever it lands
```

| spelling | means |
| --- | --- |
| `2` / `"2"` | start at line 2, one track |
| `"1 / -1"` | line 1 to the end — **every track there is** |
| `"1 / span 2"` | two tracks from line 1 |
| `"2 / 4"` | line 2 up to line 4 |

`"1 / -1"` is the one worth knowing: it stays true when a column is added later, where a hard-coded
span does not.

**Named areas**, when the shape repeats or a part spans. The grid names the regions and the child
says which one it belongs in — CSS's `grid-template-areas` and `grid-area`:

```rust
Grid::new()
    .template_column("auto 1fr auto")
    .template_row("auto auto")
    .template_area(["dot title tag", ". sub ."])
    .gap(Spacing::S1)
    .child(Icon::new(Glyph::Terminal).area("dot"))
    .child(Label::new("nvim").area("title"))
    .child(Badge::success("RUN").area("tag"))
    .child(Label::new("~/src").area("sub"));
```

`.` or `_` marks an empty cell, and a name covering several cells is the box around them.

**Both are resolved during layout**, against whichever grid ends up holding the child. So a child
can be built before its parent exists, and changing a template re-places the children without
rebuilding any of them. A child of something that is not a grid simply ignores what it said.

### Every Grid builder

**On the grid** — it holds the template and nothing else:

| builder | takes |
| --- | --- |
| `.template_row(..)` | a track line (`"auto 1fr"`, `"repeat(3, 1fr)"`) or a list |
| `.template_column(..)` | the same, for columns |
| `.template_area(..)` | one area row (`"dot title"`) or a list of them |
| `.child(..)` | one child or many — auto-placed unless the child says otherwise |
| `.gap(..)` | space between tracks — see [Space](#space--gap-padding-margin) |
| `.align(..)` / `.justify_items(..)` | how items sit inside their cells, vertically / horizontally |

**On any child** — every widget has these, because placement is the item's own property:

| builder | means |
| --- | --- |
| `.column(..)` / `.row(..)` | CSS `grid-column` / `grid-row` |
| `.column_span(..)` / `.row_span(..)` | how many tracks it covers; `Span::All` for every one |
| `.area("title")` | CSS `grid-area` — the named region it belongs in |
| `.align_self(..)` / `.justify_self(..)` | where it sits inside its own cell |

A plugin's description says the same words — the SDK's `.area(..)`, `.column(..)`, `.row(..)`,
`.column_span(..)` and `.row_span(..)` — and `realize` applies them through these same builders.

⚠️ There is **no `.cell(child, …)` and no `.row(child)` on the grid.** A parent writing a position
into its child is the inversion this replaced — five positional numbers at the call site, and a
child that could not say anything about where it goes.

---

## Flex

A row or a column of **like things**. Reach for it when the children are interchangeable — a row of
buttons, a column of rows — and for anything else reach for [`Grid`](#grid).

```rust
Flex::row().gap("2").align("center").child(icon).child(Label::new("nvim"))
Flex::column().gap("1").child(rows)
```

- `Flex::row()` / `Flex::column()` — the direction, chosen at construction.
- `.gap(..)`, `.padding(..)`, `.align(..)`, `.justify(..)` — see below.
- `.child(..)` — one child or many; see [Children](#children--one-or-many).

**Baseline alignment is automatic.** A row of text runs puts them on one line even at different font
sizes — a name beside a dimmed `(program)` suffix, a heading beside a count. This looks *through*
widgets with no box of their own (`Visibility`, `KeyHint`, `Tooltip`) to find each run, however
many such a widget holds, and deliberately stops there: a child that is a whole layout is not a word
on the line. A row whose children are columns of cards is arranged by its tracks, not by where some
label inside happens to sit.

---

## Surface

A styled box: background, border, radius, glow. It owns **appearance**, not arrangement — put a
`Flex` or a `Grid` inside it and let that do the laying out.

```rust
Surface::new()
    .background(theme.colors.panel)
    .border(theme.colors.border, 1.0)
    .radius(6.0)
    .padding("2")
    .child(Grid::new().template_row("auto 1fr").child([header, body]))
```

Read every value from the `Theme`. A literal colour will not follow a theme reload.

---

## Children — one or many

**One builder takes either shape**, everywhere children go:

```rust
Flex::column().child(header).child(body)          // one at a time
Flex::column().child([header, body])              // an array
Flex::column().child(rows.collect::<Vec<_>>())    // a Vec
Grid::new().template_column("auto 1fr auto").child([icon, title, badge])
```

There is no plural spelling to discover. A `child` / `children` pair is two names for one idea: the
tests exercise one, the caller reaches for whichever they saw first, and the two drift. The
declarative side matches — `ViewNode::child(..)` takes one node or a list of them.

**Every `.child(..)` adds**, on every parent, a wrapper included; described builders append to the
description the same way. A slot that holds one thing — an overlay's panel, a `Resizable`'s content
— makes one box of what it is given: the child itself when it is one box, else a column holding
them, in order. To set the gap between them, pass your own column with its `.gap(..)`.

### `display` — a box, or none of its own

`.display(..)` (CSS `display`) says how a widget lays out what it holds: `Display::Flex`,
`Display::Grid`, or `Display::Contents`, **no box of its own**. A `Flex` is `Flex` and a `Grid` is
`Grid` unless told otherwise — and what a box lays out as is what its children follow: a `Grid`
told `Display::Flex` shares by its children's `flex` parts; the wrappers that only add behaviour to
what they hold — `FocusScope`, `KeyHint`, `KeyHintGroup`, `Tooltip`, `Visibility`, `Elapsed` — are
`Contents`. Not showing a
widget is not a display: it is `.hidden(..)`.

**A widget with no box of its own is not in the layout.** Each of its children is laid out straight
in its parent, exactly as if written there — a row's gap between them, a grid placing each by its
area — however many such widgets there are. Its rect is the area its children cover: its focus
ring, its hint letter and its tooltip use that. A size, a limit, padding, a border, a margin, a
place or a background written on it does nothing, and neither does a grid area when a grid holds
it; writing one is reported, naming the property. At the root of a window, where there is no parent
to lay its children in, what it holds is laid out as a column filling the window.
Given a box with `.display(Display::Flex)`, it is a box as a `Flex` is: `.width(100)` makes it
100px wide, and a `max_width(350)` wrapper around content with `max_width("75%")` gives the content
263px.

```rust
FocusScope::new().child(row_a).child(row_b)               // two rows of the parent
FocusScope::new().display(Display::Flex).padding("2")     // a box, padded round its rows
    .child(row_a)
    .child(row_b)
```

**A `View` is its root** — as a React component is what it renders. A component placed in a tree
has no box apart from the root its `render()` returns, and what is written where it is placed lands
on that root, property by property: a property written there replaces the root's, one written back
to its default (`.width(Length::Auto)`) included, and every other keeps the root's value; padding on
one side replaces only that side. A `View` whose root is another `View` passes them on, the outer
placement winning. A `View` whose root has no box of its own passes a box property to nothing
— reported, naming the `View`.

---

## Sizes

When an external layout engine supplies the box, bind the coordinates once:
`pane.at_rect(rect.left(), rect.top(), rect.width(), rect.height())`. Each input may be
a fixed length or a live length. In `render()` pass the readers, not their current samples.
The same pane moves and resizes on layout; no effect or mount hook is required.

`width`, `height`, `min_width`, `max_width`, `min_height`, `max_height` all take any spelling:

```rust
.width("200px")     .width(200)        .width(Length::Px(200.0))
.width("50%")       .width(Length::HALF)
.min_width("22em")  .height("2em")     // multiples of the resolved font size
.width("auto")
```

| spelling | means |
| --- | --- |
| `"200px"`, `"200"`, `200` | fixed logical pixels |
| `"50%"` | a fraction of the parent |
| `"22em"` | 22 times the widget's resolved font, including its size variant |
| `"auto"` | the widget decides |

⚠️ **`Percent` is a fraction, `0.0..=1.0`** — half is `Percent(0.5)`, not 50.
⚠️ **Unset already stretches**, as in CSS. `.width(Length::FULL)` on a child that already fills says
nothing; deleting such a call is a judgement about its parent, not a mechanical sweep.

Named fractions: `Length::FULL`, `HALF`, `THIRD`, `QUARTER`.
`Length::LINE` is `"1lh"`: a text line at the widget's own font, not a fraction of its parent.

In a horizontal flex row, an unset minimum lets a child shrink below its content.
An explicit `.min_width("auto")` instead asks Flexbox for its automatic minimum: for a
non-scrolling item this is content-based. `ButtonGroup` uses it when only its menu button remains.

**A size that changes is followed, not rebuilt.** `width`, `height`, `max_width` and `max_height`
also take a `Signal<Length>`, a `Memo<Length>` or a function reading signals; the next layout lays
the box out at the new value, nothing rebuilt — the same as `.hidden(..)` takes a value that changes:

```rust
Flex::column().width(move || Length::Px(panel_width(size.get())))   // follows `size`
```

Given a fixed value afterwards, it stops following.

Font-relative lengths remain authored as `em` across font changes and serialization. The SDK
accepts the same spelling: `heca_view::build::VStack::new().min_width("22em")` (with its `Style`
trait imported); a JSON description uses `"min_width": "22em"`. Dimensions, min/max limits,
flex basis, placement and individual margins all resolve these units centrally during layout.
As in CSS, an explicit minimum wins over a conflicting maximum; use a preferred flex basis when
the box must still shrink below its baseline.

---

## Space — gap, padding, margin

One property, every spelling:

```rust
.gap("2")      .gap(8)      .gap("8px")
.padding("3")  .padding_x("2")  .padding_top("1")
.margin("4")   .margin_y("2")
```

| spelling | means |
| --- | --- |
| `Spacing::S2`, `"2"`, `"0.5"`, `"px"` | a step of the theme's spacing scale (Tailwind's: `"2"` is 8 px) |
| `8`, `"8px"` | fixed logical pixels |
| `"widgets.panel.padding"` | one of the theme's own measures, by name |

**Prefer the step.** A theme retunes every step at once; a pixel count nobody can. Use steps to
group — a tight `"1"` inside a label-and-control couple, a roomier `"3"` between couples. In Rust
name the typed step (`Spacing::S2`): a typo does not compile.

⚠️ **An unreadable spelling is told, never a silent zero**: written in code it stops a debug build
and every test, naming it; from a theme, a config or a description, the reader reports the key.
⚠️ **A gap is added OUTSIDE a percentage.** Siblings whose widths are percentages summing to 100%
overflow by exactly their gaps, so air between percentage-sized siblings belongs in their **padding**
(inside the border box). Between `grow` siblings a gap is exact, because grow divides what is left
after gaps.

### A border is inside the box; an outline is outside it

heca follows the CSS box model with `box-sizing: border-box`, one rule, nothing written at a call
site:

- **A border** (`border`) is drawn **inside** the box and takes layout space: what the widget holds
  is laid out inside it, and a size the author gives — a width, a minimum, a share — is the whole
  box, border included. The content box (`Base::content_rect`) is the box less its border and its
  padding. A pane's frame, a button's, a field's, `.border(..)` and a panel's edge are borders.
- **An outline** (`outline`) is drawn **outside** the box and takes no layout space: the focus ring,
  a selection edge, an attention edge, a drag mark. Space round it is the author's `gap` and
  `padding`; at gap 0 two outlines may meet.

**A gap is only between items; at the edges there is only padding**, both measured from the box's
outer edge. At padding 0 a pane's frame lies against its container's edge, and at gap 0 two panes'
frames touch.

**What a widget draws round its box is declared once, on its `Base`** — its
[`Outline`](widgets.md): the edges it may draw (the theme's border, the selection edge, its own
width, a measure of its own) and the frame style they are drawn in. The edge says which it is
(`Edge::is_border`). Its paint builds every line round its box with `PaintCx::edge(base, edge,
colour)`, which reads the width from that declaration and draws a border inside and an outline
outside; the layout reads the border from the same declaration (`Base::border_width`), and how far
an outline reaches past the box is `Base::outline_reach`. A line round a mark the widget paints
inside its box (a selected row's pill) is `PaintCx::mark`, drawn inside the mark; no widget places
a line inside or outside by hand. An edge a widget did not declare is 0
wide, so it cannot be drawn: the space taken and the line drawn never drift apart, and no widget
writes a width of its own.

```rust
Flex::row()                                   // padding 0, gap 0
    .child([Pane::new().flex(1.0), Pane::new().flex(1.0)])
// each pane's frame is inside its box: the frames touch the row's edges and each other

Flex::row()
    .child([Label::new("title"), Flex::row().flex(1.0), Button::from("Close")])
// the title at the start, the button's box — its border included — against the end
```

The glow, the shadow and the focus ring are given no room: they may overflow.

### A box that fills its parent with a margin says stretch

As in CSS, `width: 100%` with a margin is the whole parent **plus** the margin, and the layout
keeps what the author wrote — it never rewrites a size. A child that fills its parent less its
margins says so the CSS way: across a column or a row, and in a grid cell, it names no width and
stretches (the default); along a row or a column it takes a share (`.flex(1.0)`). The pane header
names no width: in its cell it stretches across, less its distance from the pane's frame.

```rust
Flex::column().child(Flex::row().margin_x(Spacing::S1_5))   // stretches, 6 px in from each side
```

---

## Alignment

`justify` is the main axis, `align` the cross axis — as in CSS. Both take the word a stylesheet
writes:

```rust
Flex::row().justify("space-between").align("center")
```

| `justify` | `align` |
| --- | --- |
| `"start"` `"center"` `"end"` | `"start"` `"center"` `"end"` |
| `"space-between"` `"space-around"` `"space-evenly"` | `"stretch"` `"baseline"` |

`"space-between"` and `"space_between"` both land. An unreadable keyword falls back to the default
rather than panicking.

Also: `.align_self(..)` overrides the parent's `align` for one child; `.justify_items(..)` and
`.justify_self(..)` are the grid's horizontal equivalents inside a cell.

---

## Shares

**A child that should take a part of its parent says so with `.flex(n)`** — CSS `flex: <n>`, said
on the child, exactly where CSS says it.

```rust
Flex::column()
    .child(docker.flex(1.0))       // ┐
    .child(workspaces.flex(3.0))   // ├ 1 : 3 : 1 of the column, whatever each one holds
    .child(notes.flex(1.0))        // ┘
    .child(git.flex(0.0))          //   as tall as its content, and no more
```

| written | means |
|---|---|
| `.flex(1.0)` beside `.flex(3.0)` | a quarter and three quarters — whatever each holds **if it scrolls**; a child that does not scroll never gets less than its content (CSS `min-height: auto`), so its text is never drawn over by the next one. Say `.min_height(0.0)` to let it be squeezed anyway |
| `.flex(0.0)` | as big as its content, no part of the rest (CSS `flex: none`) |
| nothing | its own size — the parent gives it no part |

**It runs along the parent's direction**: height in a column, width in a row. One number either way.

**It belongs to the child, not the parent.** The parent writes no size per child and never counts
them, so a child added later — a plugin's dock appended to a sidebar — brings its own part and the
others keep theirs. A parent-side list of sizes (a template of `"1fr 3fr 1fr"`) is written for a
fixed number of children and is wrong the moment one more arrives.

**A child holding more than its part keeps its part.** It does not grow past it or push its
neighbours out; a scroll area inside it scrolls, anything else clips.

**In a `Grid` it does nothing**, as in CSS. The grid's own tracks size its cells, and a grid child is
placed with `.row` / `.column` / `.row_span` / `.column_span` / `.area` — see [Grid](#grid). None of
those size a child either: they choose which tracks it covers, and the template decides how big the
tracks are.

Declarative, the same word as a property:

```rust
use heca_view::build::*;
VStack::new().child(Label::new("docker")).flex(1.0)      // → { "flex": 1.0 }
```

**On a widget already built** — a `WidgetModel`, what a bar item or a dock hands back — the same two
words work, spelled the same: `item.build(cx).flex(2.0).order(-1)`. Whoever decides where something
sits is often not whoever built it (the user's config, an RPC call, the code that added it), so the
model takes them directly; nobody writes into its style by hand.

### Why not `grow`?

`.grow(n)` is CSS `flex-grow` **alone**, and alone it does something else: it divides only the space
left over after every child took its content. Two children asked for 2:1 but holding different
amounts land at 606/294 in a 900px box, not 600/300, and a column of `grow(1.0)` children collapses to
its content instead of splitting the box.

`.flex(n)` is the three parts that make "n parts" true, applied for you against the real parent:

- **grow by `n`** — the weight;
- **start from zero of the parent** (`flex-basis: 0%`) — so the ratio is of the whole box, not of
  the leftover. In a parent as big as its content there is nothing to divide, and the part starts
  from its content instead (a zero in pixels collapsed it to nothing there);
- **allowed to shrink**, with its minimum size along the parent's direction at zero — so content
  larger than the part cannot hold it open.

Reach for `grow` only when you mean the leftover — a spacer that pushes its siblings to the ends.
Written on the same child, `.flex(n)` wins over `.grow(..)`, in either order: the child takes `n`
parts.

**A growing child whose content scrolls is held by its parent, however it grows.** The layout pass
reads the grow a child is laid out with, so a `grow` child and a `flex` part get the same minimum of
zero when what they hold scrolls. A window grid that grew with `grow` alone once took its sidebar's
whole height and pushed the bottom bar out of the window.

**So is any flex item that is a scroll container, growing or not** — CSS gives
`overflow: hidden` and `overflow: scroll` no automatic minimum (`Overflow::Hidden`,
`Overflow::Scroll`). `Overflow::Clip` is not a scroll container and keeps its content as its
minimum, so text inside it is never squeezed under the line below. A dialog's body is `Hidden`: in
a panel too short for it, it takes what is left and cuts the rest, and the action row stays inside
the panel.

⚠️ **Do not write the three by hand** (`.grow(n).basis(0.0).shrink(1.0)`). In a grid cell a zero
base size is a *definite zero height*, so a hand-written trio drew each dock as its title row and
nothing else. `.flex` knows which parent it is in; the trio does not.

⚠️ **"A share of the widest sibling" is not a flex part** — parts always fill their parent. That is a
**percentage** against a denominator chosen once at the top.

## Order

**A child that must sit somewhere other than where it was added says so with `.order(..)`** — CSS
`order`, said on the child.

```rust
Flex::column()
    .child(notes)                  // 0 — as added
    .child(docker.order(-1))       // before everything that said nothing
    .child(git.order([0, 5]))      // after every plain 0, before any 1
```

| written | means |
|---|---|
| nothing | `0` — laid out in the order it was added |
| `.order(-1)` / `.order(3)` | lower first; ties keep the order they were added |
| `.order([0, 5])` | compared a place at a time: after `0`, before `1` |

**Why a list.** Two siblings you do not own at `0` and `1` leave no whole number between them.
`[0, 5]` fits there without renumbering anyone. A missing place counts as `0`, so `1` and `[1, 0]` are
the same. Up to four places.

**One parser**, like sizes and spaces: `3`, `[0, 5]`, `"0 5"`, `"0, 5"` all read the same, in Rust, in
a plugin's description (`{"order": [0, 5]}`) and in config. An unreadable spelling is `0`, never a
panic.

**Visual only**, as in CSS. It moves where the child is laid out, not where it sits in the tree: paint
order, Tab order and the order the letter picker hands out letters stay the order children were
added.

**In a `Grid`** it orders what the grid places itself. A child that said where it goes (`.row`,
`.column`, `.area`) stays there.

**Menus use the same order.** A context-menu entry says where it sits with
`DropdownItem::order(..)` — the same number-or-list, compared the same way — and a whole block of
entries with `ContextMenuContribution::order`. (It was called `weight`; a description still using
that name reads.)

⚠️ **There is no index anywhere.** Nothing takes "put this at position 2": a sibling inserted before
it would silently move it. The ends (`append` / `prepend` on a region) and `.order` are stable.

---

## Traps

Each of these cost a real defect.

**Counting children to tell them apart.** `children.len() == 2` to decide there is a header. Two
things in the body and the first is mistaken for one. Use a template, a named area, or a `key`.

**Computing pixels in a composition.** The moment a composition multiplies model numbers by a scale
of its own it has taken over the layout engine's job — and then it owns every term: the window, the
overlay margin, the panel padding, the gaps, the row count, each row's height, the scroll centring.
Miss one and everything is wrong by exactly that term. Express it as a percentage of a shared
denominator and `grow` weights, and the engine answers it exactly at every window size.

**A gap outside a percentage.** See [Space](#space--gap-padding-margin).

**Naming a vertical box `Column`.** `Column` already means a column of panes in `heca-core`. Use
`Flex::column()`, or name the component for what it holds.

**Assuming a test covers a shape it never builds.** The map's overflow guard gave every column one
pane, so a column of two beside a column of one — the shape that actually broke — could not appear
in it. When a guard says "never exceeds its box", check which shapes it builds.

---

See also: [`widgets.md`](widgets.md) for the full widget catalog, and [`plugins.md`](plugins.md) for
the same values as a plugin writes them.
