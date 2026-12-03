# Design system

Every token and every measure heca draws with, in one place: the scales, the measures the whole
window shares, and each widget's own measures. Other pages link here; none repeats these lists.

## The rule

**Widget code names a step, never a number.** A padding is `Spacing::S3`, a corner `Radius::Sm`, a
label `TextSize::Sm`, a widget's own measure `metrics().badge.padding_x` or
`Space::theme(measure!(widgets.panel.padding))`. A number written in a widget is a measure nobody can
retune; the syntax check (`scripts/syntax-check.py`) refuses one.

## The standards

- **Space and size follow Tailwind's spacing scale, in rem** (`0`, `px`, `0.5`, `1` … `96`: a
  quarter of the name in UI fonts, 4 px for `1` at the default 16 px): a larger UI font, or a zoom,
  spaces everything at once and keeps its proportions, and a widget's own font never changes a
  gap. `px` is one pixel at every font. Padding, margin, gap and sizes up to 384 px (at 16 px) use
  this one scale; a wider box uses Tailwind's container widths, in rem too (`3xs` 16rem …
  `7xl` 80rem).
- **Radius follows Tailwind's scale** (2, 4, 6, 8, 12, 16 px and a pill).
- **Text follows Tailwind's ratios to the base UI font** (0.5, 0.625, 0.75, 0.875, 1, 1.125, 1.25, 1.5, 1.875, 2.25, 3). Text,
  space and size follow the user's font, `[font.size] ui` in `config.toml`, with the app's zoom.
- **The default UI font is 16 px**, so the text steps land on whole pixels: 8, 10, 12, 14, 16, 18, 20, 24, 30, 36, 48.
- **A line width is fixed pixels**, so a hairline stays one crisp pixel.

## How to change a value

- **In a theme**: each scale is a table (`[spacing]`, `[container]`, `[radius]`,
  `[border_widths]`, `[text]`), and each widget's measures are `[widgets.<widget>]`. See
  [Theming](theming.md) for where a theme lives and `inherit` to change only part of one.

  ```toml
  [spacing]
  "3" = "0.625rem"          # every step-3 gap, padding and size, still following the font
  "4" = "14px"              # or pixels, which no longer follow it

  [widgets.button]
  base_padding = "2"        # one widget's measure, as a step
  min_width = "40px"        # or pixels, with their unit
  glow = 1.0                # a share, an opacity or a duration is a plain number
  ```

  **A space or a size in a theme file is a string**: a bare Tailwind number is a step (`"4"`, 16 px)
  and pixels carry their unit (`"4px"`). A bare number (`padding = 4`) is an error that says how to
  write either — it could mean both. `config.toml` fields stay plain numbers in pixels; a plugin's
  description sends a number as pixels too.

- **In `config.toml`**, where a field exists, the user's value wins over the theme. The lookup order
  is the surface's own key, then `[appearance]`, then the theme:

  | measure | lookup order |
  | --- | --- |
  | edge width | `[appearance.pane] border_width` / `[appearance.sidebar] border_width` → `[appearance] border_width` → theme `border_width` |
  | corner radius | `[appearance.pane] border_radius` / `[appearance.sidebar] border_radius` → `[appearance] border_radius` → theme `border_radius` |
  | focus ring | `[appearance] focus_border_width` → theme `focus_border_width` × `focus_border_share` |
  | terminal padding | `[appearance.terminal] padding` → theme `widgets.terminal.padding` (a pane has none of its own) |
  | picker letters | `[appearance] hint_font_size` → theme `hint_font_size` |
  | glow | `[appearance] glow_size` → theme `glow_size` |

## The scales

### Spacing — `[spacing]`

Tailwind's spacing scale, in rem: a quarter of the UI font per step. One scale for padding, margin,
gap and every size up to 24 UI fonts (384 px at the default 16). The table shows each step in pixels
at the default UI font; at another font, or zoomed, every step scales with it — `px` alone stays
one pixel. `Spacing::S2_5` in code (`S` and the number, `_` for the point; `Spacing::Px` for `px`),
`"2.5"` in a theme file or a description (a string: see [How to change a value](#how-to-change-a-value)); a size names the same step, `Size::S6`.

| step | in code | at a 16 px UI font | for |
| --- | --- | --- | --- |
| `0` | `Spacing::S0` | 0 px | no space |
| `px` | `Spacing::Px` | 1 px | lines that belong to one block |
| `0.5` | `Spacing::S0_5` | 2 px | — |
| `1` | `Spacing::S1` | 4 px | the smallest gap between separate things |
| `1.5` | `Spacing::S1_5` | 6 px | — |
| `2` | `Spacing::S2` | 8 px | between the parts of one control |
| `2.5` | `Spacing::S2_5` | 10 px | — |
| `3` | `Spacing::S3` | 12 px | a control's padding; between controls |
| `3.5` | `Spacing::S3_5` | 14 px | — |
| `4` | `Spacing::S4` | 16 px | between groups |
| `5` | `Spacing::S5` | 20 px | around a panel's content |
| `6` | `Spacing::S6` | 24 px | between sections; an icon |
| `7` | `Spacing::S7` | 28 px | — |
| `8` | `Spacing::S8` | 32 px | a wide margin |
| `9` | `Spacing::S9` | 36 px | — |
| `10` | `Spacing::S10` | 40 px | a page's margin |
| `11` | `Spacing::S11` | 44 px | a toggle's track |
| `12` | `Spacing::S12` | 48 px | a collapsed sidebar's rail |
| `14` | `Spacing::S14` | 56 px | — |
| `16` | `Spacing::S16` | 64 px | — |
| `20` | `Spacing::S20` | 80 px | — |
| `24` | `Spacing::S24` | 96 px | — |
| `28` | `Spacing::S28` | 112 px | — |
| `32` | `Spacing::S32` | 128 px | — |
| `36` | `Spacing::S36` | 144 px | — |
| `40` | `Spacing::S40` | 160 px | a narrow column: a menu, a gauge |
| `44` | `Spacing::S44` | 176 px | — |
| `48` | `Spacing::S48` | 192 px | — |
| `52` | `Spacing::S52` | 208 px | — |
| `56` | `Spacing::S56` | 224 px | — |
| `60` | `Spacing::S60` | 240 px | a column: a progress bar, an open sidebar |
| `64` | `Spacing::S64` | 256 px | — |
| `72` | `Spacing::S72` | 288 px | — |
| `80` | `Spacing::S80` | 320 px | — |
| `96` | `Spacing::S96` | 384 px | a wide column: an alert, a menu at its widest |

A theme retunes a step in rem, which keeps following the font, or in pixels, which do not:
`[spacing] "3" = "0.625rem"`, `[spacing] "4" = "14px"`. A bare number is an error that says to
write either.

**Old names.** The steps were once words: `none` `hairline` `xs` `sm` `md` `lg` `xl` `2xl` `3xl`
`4xl` `5xl`, now `0` `px` `1` `2` `3` `4` `5` `6` `8` `10` `12`. They are no longer read: a theme
that still writes one is told at load which key or value is wrong and what the steps are.

### Container — `[container]`

In rem, Tailwind's container scale (`max-w-xl` is `36rem`): the widths of boxes wider than the
spacing scale reaches (`96`, 24rem). Each step is a share of the window's base UI font, as the
spacing steps are, so a panel grows with the UI font as the text inside it does; at the UI font
of 14 the command palette's three widths are 504, 588 and 896 px. `Container::<Step>` in code,
`Size::Container(..)` where a size is taken. A theme retunes a step with its share of the UI font:
`[container] xl = 38` (38rem).

| step | in code | default (rem, px at 16) | for |
| --- | --- | --- | --- |
| `3xs` | `Container::Xs3` | 16rem, 256 px | — |
| `2xs` | `Container::Xs2` | 18rem, 288 px | — |
| `xs` | `Container::Xs` | 20rem, 320 px | — |
| `sm` | `Container::Sm` | 24rem, 384 px | — |
| `md` | `Container::Md` | 28rem, 448 px | — |
| `lg` | `Container::Lg` | 32rem, 512 px | — |
| `xl` | `Container::Xl` | 36rem, 576 px | the command palette at its smallest |
| `2xl` | `Container::Xl2` | 42rem, 672 px | the command palette at its default size |
| `3xl` | `Container::Xl3` | 48rem, 768 px | — |
| `4xl` | `Container::Xl4` | 56rem, 896 px | — |
| `5xl` | `Container::Xl5` | 64rem, 1024 px | the command palette at its largest |
| `6xl` | `Container::Xl6` | 72rem, 1152 px | — |
| `7xl` | `Container::Xl7` | 80rem, 1280 px | — |

### Radius — `[radius]`

Fixed pixels, Tailwind's scale. `Radius::<Step>` in code.

| step | default | for |
| --- | --- | --- |
| `xs` | 2 px | a hint of rounding: a check mark's box |
| `sm` | 4 px | a small corner: grid_tron's surfaces |
| `md` | 6 px | the usual corner: mocha's and latte's surfaces |
| `lg` | 8 px | a large corner |
| `xl` | 12 px | a card's corner |
| `2xl` | 16 px | a sheet's corner |
| `full` | half the box | a pill, whatever the box |

A control's corner is half the theme's `border_radius` (`control_radius`). A round widget — a
toggle's track, a badge — takes the theme's `border_radius` times `round_radius_share` (twice by
default, `round_radius`), held to half its box: a capsule on a rounded theme, square on a square
one. The true pill, whatever the theme, is the step `full`.

### Line width — `[border_widths]`

Fixed pixels, CSS's `border-width` keywords. `BorderWidth::<Step>` in code.

| step | default | for |
| --- | --- | --- |
| `thin` | 1 px | one crisp line |
| `medium` | 2 px | a line that has to read as a mark: an underline, a band |
| `thick` | 3 px | a bar: the active row's edge, a scroll thumb |
| `heavy` | 5 px | a bar under the pointer; a scroll bar |

A line drawn at a width between two steps is a step times the widget's own share (the button's
underline is `thin` × 1.5).

### Focus ring

The keyboard focus outline and the selection highlight, independent of the edge width so they stay
visible at `border_width = 0`.

| key | default | for |
| --- | --- | --- |
| `focus_border_width` | `thin` | the ring's line step |
| `focus_border_share` | 1.5 | the ring is the step times this: 1.5 px |

### Text — `[text]`

Shares of the base UI font, Tailwind's names and ratios plus two small steps below `xs`: text
follows `[font.size] ui`. A text step reads the
window's base font, not the font of the widget it is in, so a label in a small widget is as big as
every other label. `TextSize::<Step>` in code, `.font_size(TextSize::Sm)` on any widget.

| step | default | at 16 px | for |
| --- | --- | --- | --- |
| `3xs` | 0.5 | 8 px | a symbol only, never words: 8 px is below the platforms' legibility floor (11 px) |
| `2xs` | 0.625 | 10 px | a badge's count |
| `xs` | 0.75 | 12 px | a hint's letter, a small button's label |
| `sm` | 0.875 | 14 px | secondary text: a sidebar label, a caption, a check box's text |
| `base` | 1 | 16 px | the base font |
| `lg` | 1.125 | 18 px | a title over its content |
| `xl` | 1.25 | 20 px | a heading |
| `2xl` | 1.5 | 24 px | a letter that has to be found at a glance |
| `3xl` | 1.875 | 30 px | a figure that is the whole point of its tile: a big number |
| `4xl` | 2.25 | 36 px | a display heading |
| `5xl` | 3 | 48 px | the largest display text |

### Glow

`glow_size` (theme, or `[appearance] glow_size`) is the one switch for every glow: `none` · `thin`
(half) · `medium` · `large` (twice the radius). Each widget's halo is a spacing step
(`widgets.<widget>.glow_radius`, or a named variant of it) times the widget's own share
(`widgets.<widget>.glow`), so one widget's glow changes without touching another's.

## Measures the whole window shares

| key | default | what it controls | config |
| --- | --- | --- | --- |
| `border_radius` | grid_tron `sm`, mocha and latte `md` | the corner of panes, docks and controls | `[appearance] border_radius` |
| `border_width` | grid_tron `medium`, mocha and latte `thin` | the edge of panes and docks | `[appearance] border_width` |
| `focus_border_width` | `thin` | the focus ring's line step | `[appearance] focus_border_width` |
| `focus_border_share` | 1.5 | the focus ring's share of its step | — |
| `round_radius_share` | 2 | a round widget's corner, as a share of `border_radius` (held to half its box) | — |
| `hint_font_size` | `xs` (12 px at 16) | the picker's letters | `[appearance] hint_font_size` |
| `sidebar_label_font_size` | `sm` (14 px at 16) | a sidebar's labels | — |
| `sidebar_button_font_size` | `xs` (12 px at 16) | a sidebar's buttons | — |
| `[input] padding` | caption `"1"` · small `"1"` · normal `"2"` · large `"3"` · header `"1"` | a text field's inner padding, per size | — |

## Size variants

A control's size (`.size(WidgetSize::Small)`) picks a different step of the scale, never a
fraction of one. A measure that changes with the size is written once per variant, or once for all of them:

```toml
[widgets.button]
base_padding = "3"                                        # every size
base_padding = { small = "1", normal = "2", large = "3" } # a size left out takes `normal`
```

Widget code reads the one for its own size with `self.base.sized(&metrics().button.base_padding)`.

## Each widget's measures

`[widgets.<widget>]` in a theme, `metrics().<widget>.<key>` in the widget's code, and
`"widgets.<widget>.<key>"` where a builder takes a theme value by name. A space or a size is a
step in a string (`"2.5"`), a share of the widget's own font in `em` (`"0.5em"`, CSS `em`) or pixels
with their unit (`"10px"`); a line width or a radius is a step name or pixels; a plain number is a
share, an opacity or a duration.

<!-- widgets:begin — written by scripts/design-system.py; do not edit by hand -->

### `widgets.alert`

The measures of the `Alert` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `padding` | `"3.5"` (14 px) | space step | Inner padding. |
| `bar_width` | `thick` (3 px) | line width | Width of the colored left accent bar. |
| `body_size` | `sm` (14 px at 16) | text step | The body's text step, under the title (which uses the alert's font). |
| `gap` | `"1.5"` (6 px) | space step | Gap between title and body. |
| `default_width` | `"96"` (384 px) | size | Default alert width. |
| `glow_radius` | `"3"` (12 px) | space step | Rest-glow spread radius — the alert's share of the theme rest halo. |
| `glow` | 0.833 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 10 px, where `md` is 12 px. |
| `text_mix` | 0.2 | number | The body text, as a mix from the foreground toward `muted`. |

### `widgets.badge`

The measures of the `Badge` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `padding_x` | `"0.5em"` (a share of the widget's own font) | space step | Horizontal padding inside the pill, in `em` of the text it holds — the text takes the font of what holds the pill, so the pill grows with it. |
| `padding_y` | `"0.125em"` (a share of the widget's own font) | space step | Vertical padding inside the pill, in `em` of its text. |
| `glow_radius` | `"3"` (12 px) | space step | Glow spread radius. |
| `glow` | 0.833 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 10 px, where `md` is 12 px. |
| `glow_intensity` | 0.07 | number | Glow intensity. |
| `text_mix` | 0.25 | number | The label, as a mix from the badge colour toward the foreground. |

### `widgets.badge_button`

The measures of the `BadgeButton` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `padding_x` | `"0.5em"` (a share of the widget's own font) | space step | Horizontal padding inside the pill, in `em` of the text it holds — the text takes the font of what holds the pill, so the pill grows with it. |
| `padding_y` | `"0.125em"` (a share of the widget's own font) | space step | Vertical padding inside the pill, in `em` of its text. |
| `glow_radius` | `"3"` (12 px) | space step | Glow spread radius. |
| `glow` | 0.833 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 10 px, where `md` is 12 px. |
| `glow_intensity` | 0.07 | number | Resting glow intensity. |
| `hover_glow_intensity` | 0.11 | number | Hover glow intensity. |
| `text_mix` | 0.25 | number | The label, as a mix from the badge colour toward the foreground. |
| `hover_text_mix` | 0.15 | number | The label under the pointer, as the same mix. |
| `pulse_border_mix` | 0.15 | number | How far the pulse lifts the border toward the lift colour, at its peak. |
| `pulse_fill_mix` | 0.08 | number | How far the pulse lifts the fill, at its peak. |
| `pulse_text_mix` | 0.1 | number | How far the pulse lifts the label, at its peak. |

### `widgets.bar`

The measures of the window's top and bottom bars — the bar's own air, so an item sets none of it: the same distance from the top as from the bottom, whatever it is.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `padding_y` | `"0.5"` (2 px) | space step | Above and below the bar's content: with a chip's frame round it, a bar at a 15 px UI font is its default 32 px. |
| `padding_x` | `"2"` (8 px) | space step | At the bar's sides. |
| `gap` | `"2"` (8 px) | space step | Between the items of one side. |

### `widgets.button`

The measures of the `Button` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `hover_duration` | `"fast"` (100 ms) | motion | A full hover transition. A step of `[motion]`, or a time with its unit. |
| `glow_radius` | `"4"` (16 px) | space step | Hover glow spread radius — how far the halo reaches (bigger = wider). Matches the other controls' hover halos (Select/Toggle 16, Checkbox 14); the previous 30 made a hovered button visibly out of family (user-reported). |
| `glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 16 px, where `hairline` is 1 px. |
| `glow_intensity` | 0.12 | number | Hover glow peak intensity — how bright (smaller = thinner/fainter). |
| `rest_glow_radius` | `"3"` (12 px) | space step | REST glow spread radius — deliberately much tighter than the hover halo so a resting button reads like every other control (Input/Select ≈ 12), not like a hovered one. |
| `rest_glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `rest_glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 12 px, where `hairline` is 1 px. |
| `outline_glow` | 0.8 | number | An outline button's hover halo, as a share of its hover glow (`glow_radius` × `glow`). |
| `secondary_fill_alpha` | 0.141 | number | Opacity of the `Secondary` variant's **fill** — a faint `muted` tint. `muted` (a foreground-family colour that always contrasts the surface and never equals it) instead of `surface` gives Secondary a consistent "subtly filled" look on every theme: `surface` sits near `background` on some themes (the fill vanishes) and can even equal `border` on others (the border vanishes). |
| `base_padding` | caption `"1"` (4 px) · small `"1"` (4 px) · normal `"2"` (8 px) · large `"2.5"` (10 px) · header `"1"` (4 px) | space step per size | The button's padding, one step per size: a compact button takes a smaller step. All of it round a button showing only its icon. |
| `text_padding_x` | caption `Space::Calc(Calc::add(Term::Step(Spacing::S1)` · small `Term::Ch(1.0)))` · normal `Space::Calc(Calc::add(Term::Step(Spacing::S1)` · large `Term::Ch(1.0)))` · header `Space::Calc(Calc::add(Term::Step(Spacing::S2)` | space step per size | **The left and right padding of a button showing words** — its step plus one character (`calc(<step> + 1ch)`): the room is there for text, so an icon-only button has none. |
| `gap` | `"0.5em"` (a share of the widget's own font) | space step | Gap between composed content items (icon ↔ label …), in `em` of the button's own font, so the cluster breathes proportionally at every size instead of at a fixed px.  `0.5em` = **half a character's height**: the text advance is `MONO_ADVANCE_RATIO` (`0.6`) of the font size, so this is a hair under one character width — the same optical spacing a space would give between an icon and the word after it, without the pair drifting apart. |
| `secondary_border_mix` | 0.4 | number | A secondary button's border under the pointer, as a mix from `muted` toward the foreground. |
| `outline_fill_alpha` | 0.1 | number | An outline button's fill under the pointer, as an opacity share of the accent. |
| `outline_glow_intensity` | 0.6 | number | An outline button's hover halo strength, as a share of `glow_intensity`. |
| `link_flash_mix` | 0.7 | number | A link's text on press, as a mix from the accent toward the foreground. |
| `filled_flash` | 0.95 | number | The press flash over a filled button (primary, destructive) — stronger, to read over the fill. |
| `flash` | 0.6 | number | The press flash over any other button. |
| `underline_width` | `thin` (1 px) | line width | A link's underline — a line step; `underline_share` adapts it. |
| `underline_share` | 1.5 | number | The underline's share of its step: today's 1.5 px. |

### `widgets.button_group`

The measures of the `ButtonGroup` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `sticky_margin` | `"3"` (12 px) | space step | Extra room a button must have before the group takes it back — hysteresis, so the two thresholds cannot meet and dragging across one width cannot strobe. |

### `widgets.card`

The measures of the `Card` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `title_size` | `xs` (12 px at 16) | text step | The title's text step: a small header. |
| `padding` | `"4"` (16 px) | space step | The air inside the card. |
| `gap` | `"2.5"` (10 px) | space step | The air between the title and each part of the body. |

### `widgets.checkbox`

The measures of the `Checkbox` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `box_size` | caption `"2.5"` (10 px) · small `"2.5"` (10 px) · normal `"5"` (20 px) · large `"5"` (20 px) · header `"2"` (8 px) | size per size | The box's side, one size per variant. |
| `inner_frac` | 0.55 | number | Checked indicator size as a fraction of the box at full-on. |
| `inner_radius` | `xs` (2 px) | radius | Indicator corner radius. |
| `label_gap` | caption `"1"` (4 px) · small `"1"` (4 px) · normal `"2"` (8 px) · large `"2"` (8 px) · header `"1"` (4 px) | space step per size | Gap between the box and its label. |
| `label_font_size` | caption `2xs` (10 px at 16) · small `xs` (12 px at 16) · normal `xs` (12 px at 16) · large `sm` (14 px at 16) · header `lg` (18 px at 16) | text step per size | The label's text step, one per size variant — a step below the control's own, as the check box's words are secondary to its box. |
| `anim_duration` | `"fast"` (100 ms) | motion | A full check/uncheck pop. A step of `[motion]`, or a time with its unit. |
| `glow_radius` | `"4"` (16 px) | space step | Checked-state glow spread radius. |
| `glow` | 0.875 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 14 px, where `lg` is 16 px. |
| `glow_intensity` | 0.09 | number | Checked-state glow peak intensity. |
| `flash` | 0.6 | number | The press flash. |

### `widgets.choice`

The measures of the `Choice` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `base_padding` | caption `"1"` (4 px) · small `"1"` (4 px) · normal `"2"` (8 px) · large `"2"` (8 px) · header `"1"` (4 px) | space step per size | An option's inner padding, one step per size: an option in a compact `Select` is tighter than one in a roomy tab strip without either caller computing pixels. |
| `gap` | `"0.5em"` (a share of the widget's own font) | space step | Gap between composed content items (icon ↔ label …), in `em` of the option's own font — the same half-character rhythm `Button` uses, so an icon+label option and an icon+label button read identically. |

### `widgets.chrome_region`

The measures of the `ChromeRegion` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `default_expanded` | `"60"` (240 px) | size | Default expanded extent along the collapsing (cross) axis — sidebar width / bar height. Configurable via `ChromeRegion::expanded_size`. |
| `default_rail` | `"12"` (48 px) | size | Default collapsed icon-rail extent. Configurable via `ChromeRegion::rail_size`. |

### `widgets.command_palette`

The measures of the `CommandPalette` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `selection_border_width` | `thin` (1 px) | line width | **The selected result's outline** — a flat one-pixel line over the selection's fill, as a pane's frame. |
| `shortcuts_max_em` | 20 | number | **How wide a row's shortcuts may grow, in `em`** — a long chord on its line gives way before the title loses its room. |
| `panel_fade` | `"fast"` (100 ms) | motion | **How long the panel takes to dissolve in and out** — quick, so it is there as you type. |
| `panel_height_share` | 0.52 | number | **The panel's greatest height, as a share of the room the overlay gives it** — with its top at the overlay's top placement, it ends at about 60% of the window's height, whatever the size says about rows; past that the list scrolls. |
| `width_sm` | container `xl` (36rem, 576 px at 16) | size | The panel's width at the small size. |
| `width_md` | container `2xl` (42rem, 672 px at 16) | size | The panel's width at the default size. |
| `width_lg` | container `5xl` (64rem, 1024 px at 16) | size | The panel's width at the large size. |

### `widgets.context_menu`

The measures of the `ContextMenu` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `padding` | `"1"` (4 px) | space step | Panel inner padding (around the list). |
| `row_padding_y` | `"1.5"` (6 px) | space step | Vertical / horizontal padding inside each row. |
| `row_padding_x` | `"3"` (12 px) | space step | — |
| `icon_gap` | `"2.5"` (10 px) | space step | Gap between an icon and the label in a **sugar** row. |
| `shortcut_gap` | `"7"` (28 px) | space step | Minimum gap between a row's content and its right-aligned shortcut. |
| `min_width` | `"40"` (160 px) | size | Content-width clamp for the panel. |
| `max_width` | `"96"` (384 px) | size | — |
| `anchor_inset` | `"0.5"` (2 px) | space step | Inset of the anchor from the cursor so the menu doesn't sit directly under it. |
| `keycap_inset` | `"2"` (8 px) | space step | Inset of the quick-pick keycap from the row's right edge. The chip is a `Keycap` at the caption size, so the menu never re-derives the chip metrics. |
| `icon_size` | `"4"` (16 px) | size | A sugar row's icon — a touch larger than the words beside it. |
| `glow` | 1.2 | number | The menu's halo, as a share of the theme's glow radius. |
| `glow_strength` | 0.545 | number | The menu halo's strength, as a share of the theme's glow strength. |

### `widgets.control`

What every control's size variant takes — the text step of its font, one per variant, so a smaller control takes a smaller step and never a multiple of the base font.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `text` | caption `xs` (12 px at 16) · small `xs` (12 px at 16) · normal `sm` (14 px at 16) · large `base` (16 px at 16) · header `xl` (20 px at 16) | text step per size | The text step each size variant sets its font to, as a share of the window's base UI font: caption and small `xs`, normal `sm`, large `base`, header `xl`. |
| `flash` | 0.5 | number | The press flash over a control, as an opacity share of the foreground — what a control that declares no strength of its own shows when it is used. |
| `disabled_content_alpha` | 0.38 | number | Opacity of a **disabled** control's content — a button's label, a checkbox's label. It is drawn in the theme `muted` tone at this reduced alpha so the disabled state reads on every control, including a transparent Ghost/Link button whose *enabled* rest label is already `muted` (only the lowered alpha tells them apart). |

### `widgets.dock_frame`

The measures of the `DockFrame` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `glow` | 1.2 | number | The frame's rest halo, as a share of the theme's glow radius (`active_glow_radius`). |
| `rail_icon_size` | `"5"` (20 px) | size | Size of the centered glyph shown in `RegionMode::CollapsedRail`. |
| `nav_glow_radius` | `"2"` (8 px) | space step | The keyboard cursor's halo — a step; `nav_glow` adapts it. |
| `nav_glow` | 1 | number | The cursor halo's share of `nav_glow_radius`: today's 8 px, where `sm` is 8 px. |
| `nav_glow_intensity` | 0.25 | number | The cursor halo's strength. |
| `nav_border_scale` | 2 | number | The keyboard cursor's outline, as a share of the theme's selection edge — heavier than a selected row's edge, so the cursor reads apart from the selection. |
| `nav_border_floor` | `medium` (2 px) | line width | The keyboard cursor's least outline width — a line step; `nav_border_share` adapts it. |
| `nav_border_share` | 1.25 | number | The least outline's share of its step: today's 2.5 px. |

### `widgets.dot_strip`

The measures of the `DotStrip` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `dot_em` | 0.8 | number | A dot's diameter, as a share of the font — a little more than a `StatusDot`'s, since a strip's dots are the whole of what it says. |
| `capacity` | 9 | number | How many dots fit across the widget. A strip longer than that shows its middle and cuts the ends, which are the items furthest from what is in view. |

### `widgets.drag`

The measures of the marks a drag draws: the chip under the cursor, the insertion line, the wash and outline over a target, and the double frame of a swap.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `ghost_font_share` | 0.55 | number | The chip's text, as a share of the chip's height… |
| `ghost_font_min` | 10 px | text step | …never smaller than this… |
| `ghost_font_max` | 15 px | text step | …and never larger than this. |
| `ghost_fill_alpha` | 217 | number | The chip's accent fill, as an alpha. |
| `ghost_inner_alpha` | 180 | number | The swap chip's inner frame, in the background colour, as an alpha. |
| `mark_width` | 1.5 px | line width | The outline of the chip and of a target something lands onto. |
| `onto_wash_alpha` | 45 | number | The accent wash over a target something lands onto, as an alpha. |
| `line_width` | `medium` (2 px) | line width | The insertion line before or after a target. |
| `line_radius` | `"px"` (1 px) | space step | The insertion line's corner radius. |
| `swap_wash_alpha` | 28 | number | The accent wash over a target being swapped, as an alpha. |
| `swap_outer_share` | 2 | number | The swap's outer frame, as a share of the theme's border width… |
| `swap_outer_floor` | 2.5 px | line width | …never thinner than this. |
| `swap_inset` | 3 px | space step | How far in the swap's second frame is drawn, in the chip and over a target. |
| `swap_inner_width` | `thin` (1 px) | line width | The swap's second frame. |
| `swap_inner_alpha` | 120 | number | The swap's second frame over a target, as an alpha. |

### `widgets.gauge`

The measures of the `Gauge` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `default_width` | `"40"` (160 px) | size | Default width. |
| `height` | `"4"` (16 px) | space step | Height. |
| `segment_gap` | `"0.5"` (2 px) | space step | Gap between segments. |
| `warning_from` | 0.6 | number | Where the bar turns from `success` to `warning`, as a share of its length. |
| `danger_from` | 0.85 | number | Where the bar turns from `warning` to `danger`. |
| `glow_radius` | `"2"` (8 px) | space step | A lit segment's halo — a step; `glow` adapts it. |
| `glow` | 1 | number | The halo's share of its step: today's 8 px, where `sm` is 8 px. |
| `glow_intensity` | 0.12 | number | The halo's strength. |

### `widgets.icon`

The measures of the `Icon` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `glow` | 0.55 | number | Halo falloff as a fraction of the glyph's own size.  Derived rather than fixed, because an icon is not a fixed size: a 34px glyph and a 16px glyph need proportionally different reach, and a constant would make one of them wrong.  **Deliberately wider than a surface's rest glow, not equal to it.** Perceived glow is total emitted light, which scales with the emitting *perimeter* — a glyph's is roughly a quarter of a button's, so matching the radius (which an earlier version did, at 0.35 ≈ the button's 12px) left the glyph visibly dimmer and tighter beside a lit control. The extra reach buys back the area a small emitter cannot. |

### `widgets.icon_button`

The measures of the `IconButton` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `default_padding` | caption `"1"` (4 px) · small `"1"` (4 px) · normal `"2"` (8 px) · large `"2"` (8 px) · header `"1"` (4 px) | space step per size | Inset of the icon from the button edge when not pinned to a size, one step per size. |
| `hover_duration` | `"fast"` (100 ms) | motion | A full hover transition. A step of `[motion]`, or a time with its unit. |
| `glow_radius` | `"3"` (12 px) | space step | Hover glow spread + peak intensity (scaled by the theme `glow_size` + hover). |
| `glow` | 0.833 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 10 px, where `md` is 12 px. |
| `glow_intensity` | 0.18 | number | — |

### `widgets.item`

The measures of the `Item` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `active_bar_width` | `thick` (3 px) | line width | Width of the left accent bar shown when active. |
| `active_bar_frac` | 0.65 | number | Active left bar height as a fraction of the row (centered, not full height). |
| `glow` | 0.8 | number | The active bar's halo, as shares of the theme's glow radius and strength. |
| `bar_glow_strength_scale` | 0.3 | number | — |
| `check_size` | `"2.5"` (10 px) | space step | Size of the `ActiveMarker::Check` pip. |
| `padding_y` | `"0.5em"` (a share of the widget's own font) | space step | **A row's padding above and below**, in `em` of the row's own font — so a caption-size row (a dock's title) gets less than a normal one, with no table per size. |

### `widgets.key_hint`

The measures of the `KeyHint` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `padding_x_frac` | 0.42 | number | Horizontal / vertical padding inside the keycap, in fractions of the hint font. |
| `padding_y_frac` | 0.22 | number | — |
| `glyph_advance_frac` | 0.62 | number | Per-glyph advance estimate (fraction of font) for sizing the keycap to its text. |
| `keycap_glow` | 0.45 | number | Keycap glow intensity (scaled by the theme `glow_size`) — soft, not blazing. |
| `keycap_min_glyph_contrast` | 0.15 | number | How far a keycap's chip must sit from the theme `background` in luminance for a background-coloured letter to still read on it. Below this the letter takes the contrasting tone instead — see `keycap_glyph_color`. |
| `hint_font_mul` | 1.05 | number | Keycap font size as a fraction of the wrapped component's resolved font. |
| `top_inset` | `"0.5"` (2 px) | space step | Inset of a `TopCenter` keycap from the target's top edge. |
| `right_inset` | `"1.5"` (6 px) | space step | Inset of a `CenterRight` keycap from the target's right edge. |
| `hint_compact_mul` | 0.85 | number | Keycap font for a **compact** target, as a multiple of the inherited font — smaller, so the chip stays proportional to the little button it captions. |
| `hint_compact_max_mul` | 2.4 | number | A target no bigger than this on **both** axes cannot hold a cap without hiding its own content, so the cap goes beside it. In units of the inherited font, so it follows a font change. |
| `hint_adjacent_gap` | `"0.5"` (2 px) | space step | The air between a compact target and its caption. |
| `hint_band_mul` | 2.8 | number | The band from a large target's top edge that a `HintPlacement::TopLeft` cap is centred in, in units of the inherited font — roughly one list row, so a tall card gets its letter on the top line rather than floating in the middle of the picture. |
| `left_inset` | `"0.5"` (2 px) | space step | Inset from a target's left edge, so the cap sits just inside it rather than on its border. |
| `keycap_glow_radius` | `"2"` (8 px) | space step | A keycap's halo — a step; `keycap_glow_share` adapts it. |
| `keycap_glow_share` | 0.75 | number | The keycap halo's share of its step, at the window's base font: today's 6 px at the default 15, where `sm` is 8 px. |

### `widgets.label`

The measures of the `Label` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `decoration_ratio` | 0.07 | number | Decoration thickness as a fraction of the resolved font — so a rule under 10px text is hairline and one under a 28px header is proportionate, never thinner than `decoration_floor`. |
| `decoration_floor` | `thin` (1 px) | line width | The thinnest a decoration line gets, so it never vanishes. |
| `underline_offset_ratio` | 0.42 | number | How far **below the text's centre line** the underline sits, in font units — just clear of the descenders of the embedded face. |
| `strike_offset_ratio` | 0.06 | number | How far **above the centre line** the strikethrough sits: a touch high, because a line through the exact middle of the box reads as low against lowercase text (whose visual mass sits above the box centre). |

### `widgets.landing_slot`

The measures of the `LandingSlot` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `letter_size` | `xl` (20 px at 16) | text step | The letter's text step: found at a glance. |
| `letter_box_em` | 1.6 | number | The square a slot's letter sits in, as a share of the font. |
| `letter_line_em` | 1.4 | number | The line a target's letter sits on, as a share of the letter. |
| `edge_floor` | `thin` (1 px) | line width | The edge's least width — a line step; `edge_share` adapts it. |
| `edge_share` | 1.5 | number | The least edge's share of its step: today's 1.5 px. |

### `widgets.marker_group`

The measures of the `MarkerGroup` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `bar_width` | `thick` (3 px) | line width | Resting visible bar width. Matches `Row`'s active bar. |
| `bar_width_hover` | `heavy` (5 px) | line width | Thickened bar width on hover (the "grab here" affordance). |
| `bar_inset` | `medium` (2 px) | line width | Vertical inset of the bar from the group's top/bottom, so the rounded bar caps don't touch the edges. |
| `bar_glow_radius` | `"2"` (8 px) | space step | Base glow falloff radius of the active bar. **Config-driven:** `cx.rect` scales this by `theme.colors.glow_size` and drops the glow entirely at `GlowLevel::None` (see `PaintCx::rect`). |
| `bar_glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `bar_glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 8 px, where `hairline` is 1 px. |
| `bar_glow_intensity` | 0.16 | number | Base glow strength of the active bar, **scaled at paint by `theme.colors.intensity`** (`Off` ⇒ no glow). Config-driven, not a fixed look. |

### `widgets.overlay`

The measures of the `Overlay` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `viewport_margin` | `"6"` (24 px) | space step | The air every overlay keeps from the window's edge. A full-window overlay whose content has to fit reads it: the exposé sizes its cards to the room it has. |
| `top_position_frac` | 0.12 | number | Where a top-placed panel's top edge sits, as a share of the window's height. |
| `anchor_gap` | `"1"` (4 px) | space step | The gap between an anchored panel and its trigger. |
| `shadow_blur_mult` | 6 | number | Multiplier on the theme `shadow.blur` token — an overlay panel is large and wants a wider, softer halo than the small-surface base token. Raised from 4.0: the panel read as barely lifted off the page. |
| `shadow_drop` | `"4"` (16 px) | space step | Downward shadow offset lifting the panel off the scrim/page. Raised from 12.0 alongside the blur so the panel sits more clearly *above* what's behind it. |
| `hover_shadow_scale` | 0.25 | number | Fraction of the `Panel` shadow that a `Hover` surface casts. Blur and offset scale together, so the shadow keeps its shape and only loses depth. |

### `widgets.pane`

The measures of the `Pane` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `glow_radius` | `"3"` (12 px) | space step | Rest-glow spread radius — the pane's share of the theme rest halo (`PaintCx::rest_glow` carries color + intensity). |
| `glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 12 px, where `hairline` is 1 px. |

### `widgets.pane_header`

The measures of a pane's header (folder, program, buttons).

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `inset` | `"1"` (4 px) | space step | The air between the pane's frame and the header, above it and at its sides. The pane itself is only its frame: what it holds keeps its own distance. |

### `widgets.panel`

The measures of the `Panel` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `title_size` | `base` (16 px at 16) | text step | The title's text step: a heading. |
| `gap` | `"2"` (8 px) | space step | Space between the header and the body. |
| `padding` | `"2.5"` (10 px) | space step | Breathing room inside the panel. Lighter than `Card`'s 18: a panel usually sits inside a region that already has its own padding. |

### `widgets.progress`

The measures of the `Progress` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `default_width` | `"60"` (240 px) | size | Default track width. |
| `height` | `"2"` (8 px) | space step | Track height. |
| `anim_duration` | `"slow"` (300 ms) | motion | The fill easing a full 0→1 sweep. A step of `[motion]`, or a time with its unit. |
| `glow_radius` | `"3"` (12 px) | space step | Fill glow radius. |
| `glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 12 px, where `hairline` is 1 px. |
| `glow_intensity` | 0.12 | number | Fill glow intensity. |

### `widgets.rail_cell`

The measures of the `RailCell` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `default_cell` | `"10"` (40 px) | size | Default square cell extent. |
| `icon_halo_radius` | `"2"` (8 px) | space step | Halo falloff for the resting bare glyph, in logical px. Matches `Icon`'s own so a rail cell and a standalone glowing icon read the same. |
| `icon_halo` | 0.75 | number | **This widget's own adaptation of the glow** — a share of `icon_halo_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 6 px, where `sm` is 8 px. |
| `active_glow_radius` | `"2"` (8 px) | space step | Glow radius/intensity of the active cell (scaled by the theme's `glow_size`). |
| `active_glow` | 1.125 | number | **This widget's own adaptation of the glow** — a share of `active_glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 9 px, where `sm` is 8 px. |
| `active_glow_intensity` | 0.22 | number | — |

### `widgets.row`

The measures of the `Row` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `selection_inset` | `"1"` (4 px) | space step | Inset of the active/hover selection pill from the row edges, so its rounded corners never contend with a rounded container's corners. |
| `attention_glow` | 1.2 | number | Peak halo of the attention pulse border, as a share of the theme's glow radius. |
| `glow` | 1 | number | A filled row's rest halo, as a share of the theme's glow radius. |
| `bar_width` | `thick` (3 px) | line width | Width of the left accent bar shown when active. |
| `pill_bar_width` | 2.5 px | line width | The pill cursor's leading bar (`CursorLook::Pill`): its width, where it starts down the row and how much of the row it spans, and its corners — a menu entry's look, kept as it was drawn. |
| `pill_bar_from` | 0.2 | number | — |
| `pill_bar_frac` | 0.6 | number | — |
| `pill_bar_radius` | `xs` (2 px) | radius | — |
| `pill_idle_text` | 0.75 | number | How far an idle pill-cursor row's text sits from muted towards its own colour. |
| `bar_frac` | 0.65 | number | Active left bar height as a fraction of the row (centered, not full height). |
| `check_size` | `"2.5"` (10 px) | space step | Size of the `ActiveMarker::Check` pip. |
| `check_gutter` | `"3.5"` (14 px) | space step | Left gutter the check pip centers in. |
| `selection_glow_radius` | `"2"` (8 px) | space step | The keyboard selection's halo — a step; `selection_glow` adapts it. |
| `selection_glow` | 1 | number | The selection halo's share of its step: today's 8 px, where `sm` is 8 px. |
| `selection_glow_intensity` | 0.28 | number | The selection halo's strength. |
| `bar_glow_radius` | `"2"` (8 px) | space step | The active bar's halo — a step; `bar_glow` adapts it. |
| `bar_glow` | 1 | number | The bar halo's share of its step: today's 8 px, where `sm` is 8 px. |
| `bar_glow_intensity` | 0.16 | number | The bar halo's strength. |
| `attention_fill_alpha` | 40 | number | The attention pulse's fill opacity at its peak, on the 0–255 scale. |
| `attention_border_alpha` | 235 | number | The attention pulse's border opacity at its peak, on the 0–255 scale. |
| `selection_border_scale` | 1.5 | number | The selection outline, as a share of the focus line width. |
| `selection_border_floor` | `medium` (2 px) | line width | The selection outline's least width. |

### `widgets.scroll_bar`

The measures of the `ScrollBar` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `width` | `"2"` (8 px) | space step | The bar's own width: the track the thumb runs in. |
| `thumb_width` | `thick` (3 px) | line width | Visible thumb width. |
| `thumb_right_inset` | `"px"` (1 px) | space step | Offset from the right edge so the thumb sits just inside the pane border. |
| `min_thumb` | `"6"` (24 px) | space step | Minimum thumb height so long histories stay grabbable. |
| `glow_rest_intensity` | 0.015 | number | Glow intensity at rest. |
| `glow_active_intensity` | 0.035 | number | Glow intensity while hovered/dragging. |
| `glow_radius` | `"3"` (12 px) | space step | The thumb's halo — a step; `glow` adapts it. |
| `glow` | 0.833 | number | The halo's share of its step: today's 10 px, where `md` is 12 px. |

### `widgets.scroll_region`

The measures of the `ScrollRegion` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `scrollbar_width` | `heavy` (5 px) | line width | Visible scrollbar thumb width.  The *visible* thickness only. The space the region reserves beside its content is the **grab lane** (`THUMB_HIT_W`), which is wider so a slim bar stays easy to hit — so this is the number to turn to make the bar look thinner, and `THUMB_HIT_W` the one to turn if it is claiming too much room. The clearance between bar and content is whatever is left over (11px today). |
| `thumb_hit_width` | `"4"` (16 px) | space step | Grab lane width: the visible thumb is `SCROLLBAR_W`, but the click/hover target is this wide (centered on the right edge) so a thin thumb is still easy to grab — mirrors `MarkerGroup`'s `GRIP_W` invisible grab padding around its thin bar. Without it the 8px thumb misses clicks too often. |
| `min_thumb` | `"6"` (24 px) | space step | Minimum thumb height so a very long list still has a grabbable thumb. |
| `wheel_step_frac` | 0.1 | number | Wheel step as a fraction of the viewport height per "line" of delta. The winit wheel delta is already in lines, so one notch (delta ≈ 1) scrolls ~10% of the viewport — gentle in a small sidebar, scales up for a tall one. (The previous build multiplied by a fixed line count × font, which made each notch jump ~75% of a small viewport and overshoot.) |
| `page_step_frac` | 0.9 | number | How far one **keyboard page** moves, as a fraction of the viewport.  Not a whole viewport: a sliver of overlap means the line you were reading is still on screen after the jump, which is what every pager does and what makes paging through a list readable. |
| `surface_glow_radius` | `"3"` (12 px) | space step | Rest-glow spread radius for a STYLED region (a scrollable panel) — its share of the theme rest halo; a frameless region has no surface and no glow. |
| `surface_glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `surface_glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 12 px, where `hairline` is 1 px. |
| `track_repeat_delay` | `"350ms"` | motion | How long a held track press waits before it starts repeating its paging. |
| `track_repeat_interval` | `"100ms"` | motion | How long between repeated pages while the track press stays held. |
| `wheel_idle_end` | `"120ms"` | motion | How long the wheel must be quiet before the gesture counts as finished.  A wheel reports movement and never reports stopping, so "it ended" can only be inferred from a pause. Browsers settle `scrollend` the same way and land on roughly this long — long enough that a slow scroll is one gesture, short enough to feel immediate. |
| `glide` | `"fast"` (100 ms) | motion | How quickly a smooth region's view settles where it is going: the time in which it covers most of the way (a time constant, not a fixed length), so a target that keeps moving is followed without a stop at each move. |
| `keep_in_view` | 0.25 | number | How much of the viewport stays on the content when it is scrolled to an end, as a share. |

### `widgets.select`

The measures of the `Select` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `padding_x` | caption `"1.5"` (6 px) · small `"1.5"` (6 px) · normal `"2.5"` (10 px) · large `"3"` (12 px) · header `"1"` (4 px) | space step per size | Inner horizontal padding of the trigger — the inset of its label. The option rows are margined so their content lands on this same inset, so the label doesn't jump when the list opens. |
| `padding_y` | caption `"1"` (4 px) · small `"1"` (4 px) · normal `"2"` (8 px) · large `"2"` (8 px) · header `"1"` (4 px) | space step per size | Inner vertical padding (trigger). |
| `row_height_ratio` | 2 | number | Fallback option-row height as a multiple of the resolved font, used only before the first layout pass has measured the rows (they are `Choice` children and hug their own content). |
| `panel_padding` | `"1"` (4 px) | space step | Padding around the option list inside the panel. |
| `panel_gap` | `"1"` (4 px) | space step | Gap between the trigger and the panel. |
| `glow_radius` | `"4"` (16 px) | space step | — |
| `glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 16 px, where `hairline` is 1 px. |
| `scrollbar_width` | 4 px | line width | Scrollbar track width — the lane the rows leave clear on their right. |
| `chevron_width` | caption `"2.5"` (10 px) · small `"2.5"` (10 px) · normal `"5"` (20 px) · large `"5"` (20 px) · header `"2"` (8 px) | size per size | Horizontal room reserved for the down-chevron (+ gap). |
| `gutter` | `Space::Calc(Calc::add( Term::Theme(crate::measure!(widgets.select.chevron_width)), Term::Theme(crate::measure!(widgets.select.scrollbar_width)), ))` | space step | **The room the rows leave clear on their right** — the trigger's chevron and the open list's scrollbar lane, together (`calc(chevron_width + scrollbar_width)`): one measure the rows' padding and the trigger's value slot both read. |
| `empty_width` | caption `"14"` (56 px) · small `"14"` (56 px) · normal `"28"` (112 px) · large `"28"` (112 px) · header `"12"` (48 px) | size per size | Trigger width when there are no options to hug (a select is sized by its widest option, and an empty one would otherwise measure to nothing). |
| `list_glow` | 1.6 | number | The open list's halo, as a share of the theme's glow radius. |
| `list_glow_strength` | 0.182 | number | The list halo's strength, as a share of the theme's glow strength. |
| `chevron_mark` | `"6"` (24 px) | size | The chevron's width — a size step; `chevron_mark_share` adapts it. |
| `chevron_mark_share` | 0.375 | number | The chevron's share of its step: 9 px, where `icon` is 24 px. |
| `chevron_stroke` | `thin` (1 px) | line width | Each stroke of the chevron — a line step; `chevron_stroke_share` adapts it. |
| `chevron_stroke_share` | 1.5 | number | A stroke's share of its step: today's 1.5 px. |
| `chevron_step` | `medium` (2 px) | line width | How far each stroke sits below the one above, and how far the chevron sits above the middle. |

### `widgets.separator`

The measures of the `Separator` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `thickness` | `thin` (1 px) | line width | Line thickness. |

### `widgets.spinner`

The measures of the `Spinner` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `size` | `"7"` (28 px) | space step | Default diameter. |
| `period` | `"900ms"` | motion | One full revolution of the brightness sweep. |
| `dots` | 8 | count | How many dots make the ring. |
| `dot_frac` | 0.16 | number | Dot radius as a fraction of the ring radius. |
| `min_alpha` | 0.18 | number | Minimum dot alpha (so trailing dots stay faintly visible). |
| `glow_radius` | `"2"` (8 px) | space step | A dot's halo — a step; `glow` adapts it. |
| `glow` | 0.75 | number | The halo's share of its step: today's 6 px, where `sm` is 8 px. |
| `glow_intensity` | 0.12 | number | The halo's strength at full brightness. |

### `widgets.status_dot`

The measures of the `StatusDot` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `size` | `"0.6em"` (a share of the widget's own font) | size | **Dot diameter, as a share of the text it sits with** — 9px at the default 15px font. A share of the font rather than a pixel count, so the dot follows a font change and a size variant: a caption-sized row (or an `Avatar` badge) gets a smaller dot instead of one that covers what it marks. |
| `glow_radius` | `"2"` (8 px) | space step | Glow spread radius. |
| `glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 8 px, where `hairline` is 1 px. |
| `glow_intensity` | 0.18 | number | Glow intensity for active states. |
| `dim_share` | 0.45 | number | How much of the muted colour `DotStatus::Dim` keeps — this widget's own measure, as the glow numbers above are: a share of the muted colour's own opacity, so it follows the theme's muted. |

### `widgets.surface`

The measures of the `Surface` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `outline_radius_share` | 0.5 | number | How much of the theme's corner radius an outline keeps — this widget's own measure: a frame round a few small marks reads as a rectangle, where the chips' full radius would make it a pill. |

### `widgets.tabs`

The measures of the `Tabs` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `tab_gap` | caption `"0.5"` (2 px) · small `"0.5"` (2 px) · normal `"1.5"` (6 px) · large `"1.5"` (6 px) · header `"0.5"` (2 px) | space step per size | Gap between tabs. |
| `underline_height` | caption `thin` (1 px) · small `thin` (1 px) · normal `medium` (2 px) · large `medium` (2 px) · header `thin` (1 px) | line width per size | Underline thickness. |
| `underline_gap` | caption `thin` (1 px) · small `thin` (1 px) · normal `medium` (2 px) · large `medium` (2 px) · header `thin` (1 px) | line width per size | Gap between a tab's content and its underline. Reserved as a bottom margin on the tabs, so the strip measures to "the tallest tab + the underline band" without either the widget or the caller computing a height. |
| `anim_duration` | `"fast"` (100 ms) | motion | The underline sliding between tabs. A step of `[motion]`, or a time with its unit. |
| `glow_radius` | `"3"` (12 px) | space step | Underline glow radius. |
| `glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 12 px, where `hairline` is 1 px. |
| `glow_intensity` | 0.12 | number | Underline glow intensity. |

### `widgets.tag`

The measures of the `Tag` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `padding_x` | `"3"` (12 px) | space step | Horizontal inner padding — generous, so the chip has breathing room. |
| `padding_y` | `"1"` (4 px) | space step | Vertical inner padding — tight, to keep the pill slim. |
| `segment_gap` | `"3"` (12 px) | space step | Gap between segments (holds the divider). |
| `glow_radius` | `"2"` (8 px) | space step | Rest-glow spread radius — the pill's share of the theme rest halo. |
| `glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 8 px, where `hairline` is 1 px. |
| `slot_gap` | `"1.5"` (6 px) | space step | Gap between a leading slot and its label, within a segment. |
| `font_size` | `xs` (12 px at 16) | text step | The chip's text step. |
| `divider_inset_frac` | 0.18 | number | Vertical inset of a segment divider as a fraction of the chip height. |

### `widgets.terminal`

The measures of the terminal a pane (or a dock) shows.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `padding` | `"1"` (4 px) | space step | The air between the frame the terminal sits in and its text, every side — the terminal's own: a pane is only its frame. `[appearance.terminal] padding` overrides it. |

### `widgets.toast`

The measures of the `Toast` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `icon_size` | `"4"` (16 px) | size | The leading icon's size (it sits on the title line). |
| `glow_radius` | `"4"` (16 px) | space step | Rest-glow spread radius — the card's share of the theme rest halo. A touch wider than the small controls (12): the toast is a card-sized surface and a tight halo read visibly weaker beside them (user-reported). |
| `glow` | 0.875 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 14 px, where `lg` is 16 px. |
| `default_width` | `"80"` (320 px) | size | Default card width. |
| `progress_height` | `thick` (3 px) | line width | Countdown bar thickness. A hairline the card owns, like its bracket frame — thin enough to read as a timer rather than a second control. |
| `countdown_steps` | 24 | number | **How many visible steps the countdown bar empties in.** Each step is one timed wake, so a toast costs this many frames over its whole life instead of one every refresh; at a hairline's width the steps read as a steady drain. |
| `default_gap` | `"2.5"` (10 px) | space step | Gap between stacked toasts. |
| `default_margin` | `"4"` (16 px) | space step | Inset from the viewport edges. |
| `flash` | 0.4 | number | The flash when the toast arrives. |

### `widgets.toggle`

The measures of the `Toggle` widget.

| key | default | kind | what it controls |
| --- | --- | --- | --- |
| `track_width` | caption `"5"` (20 px) · small `"5"` (20 px) · normal `"10"` (40 px) · large `"11"` (44 px) · header `"4"` (16 px) | size per size | Track width, one size per variant. |
| `track_height` | caption `"3"` (12 px) · small `"3"` (12 px) · normal `"5"` (20 px) · large `"6"` (24 px) · header `"2.5"` (10 px) | size per size | Track height, one size per variant; also drives the pill radius. |
| `knob_padding` | caption `"px"` (1 px) · small `"px"` (1 px) · normal `"0.5"` (2 px) · large `"0.5"` (2 px) · header `"px"` (1 px) | space step per size | Gap between the knob and the track edge. |
| `anim_duration` | `"fast"` (100 ms) | motion | A full off↔on slide. A step of `[motion]`, or a time with its unit. |
| `glow_radius` | `"4"` (16 px) | space step | On-state glow spread radius. |
| `glow` | 1 | number | **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's 16 px, where `hairline` is 1 px. |
| `knob_glow` | 0.6 | number | The knob's own halo, as a share of the toggle's glow (`glow_radius` × `glow`). |
| `glow_intensity` | 0.09 | number | On-state glow peak intensity. |
| `flash` | 0.6 | number | The press flash. |
| `knob_glow_intensity` | 1.5 | number | The knob's halo strength, as a share of `glow_intensity`. |

<!-- widgets:end -->
