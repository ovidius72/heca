# Theming

A theme is a TOML file of colours and a few sizes and effects. It changes how heca looks, never how
it behaves. This page says where heca finds a theme, how to write one, how to change only part of
one, and what every key means.

The fastest start is [Change only what you want](#change-only-what-you-want--inherit): five lines
are a theme.

## Choosing a theme

In `~/.config/heca/config.toml`:

```toml
theme = "mocha"
```

The value is a **file name** without `.toml`. The `name` written inside the file is only the
theme's label, and heca never looks a theme up by it. A reload (`prefix+Shift+r`) applies a change
without restarting.

Bundled themes: `grid_tron`, `mocha` (dark) and `latte` (light). Their full files are in
[`heca-theme/src/themes/`](../heca-theme/src/themes/), the best examples to copy from.

## Where heca looks

For `theme = "<name>"`, heca reads the first of these that exists:

1. `~/.config/heca/themes/<name>.toml`
2. `themes/<name>.toml` in the system's configuration folder: `~/Library/Application Support/heca/`
   on macOS, `~/.config/heca/` on Linux.
3. the bundled theme `<name>`.

These are the same folders, in the same order, that `config.toml` and `keybindings.toml` are read
from. A file of yours named after a bundled theme (`mocha.toml`) **replaces** it.

## Change only what you want — `inherit`

A theme can start from another one and list only what it changes. Everything it does not list is
the inherited theme's:

```toml
# ~/.config/heca/themes/my-theme.toml — chosen with `theme = "my-theme"`
name = "My theme"
inherit = "mocha"
pane_border = "#ff7edb"
pane_active_border = "#36f9f6"
float_pane_border = "#fede5d"
```

- The inherited theme can be bundled or one of yours, and it may inherit in turn. heca follows the
  chain to its end.
- Keys are laid over the inherited theme one by one, with the same merge that lays your
  `config.toml` over heca's defaults. A group such as `[interaction]` or `shadow` is merged key by
  key too, so `[interaction]` with only `scrim = 140` keeps every other alpha.
- A file that inherits **its own name** (a `mocha.toml` of yours saying `inherit = "mocha"`) builds
  on the bundled theme of that name. That is how to adjust a bundled theme in place.
- A file that inherits needs no other key, not even `name`.

## When a theme cannot be read

If the theme's file does not parse, if `inherit` names a theme that does not exist, or if a chain of
themes comes back on itself (`a` inherits `b`, `b` inherits `a`), heca shows a warning card at
start-up and after each reload. The card says which theme and why, for example *themes inherit in a
circle: a → b → a*. heca then shows the bundled theme of that name, else `grid_tron`, so the window
always has colours.

## Writing a whole theme

Without `inherit`, a theme must set these seven keys. Every other key has a default or is derived
from these:

```toml
name = "My dark blue"
background = "#111827"
foreground = "#e5e7eb"
border = "#374151"
accent = "#38bdf8"
border_radius = 6.0
border_width = 1.0
```

Colours are `"#rrggbb"`, or `"#rrggbbaa"` with transparency.

## Every key

### Palette

| key | what it colours | unset |
| --- | --- | --- |
| `name` | the theme's label | required without `inherit` |
| `background` | the window behind everything | required |
| `surface` | raised cards, pills and panels | a default |
| `foreground` | main text and icons | required |
| `muted` | secondary text and icons | a default |
| `border` | every border in the chrome | required |
| `accent` | highlights, the cursor ring, the active marks | required |
| `glow` | the glow around lit things | a default |
| `danger` / `success` / `warning` | destructive and error / positive / attention | defaults |

### Pane frames

The panes have their own border colours, so a theme can change them without touching `border` and
`accent`, which every other border and highlight uses.

| key | what it colours | unset |
| --- | --- | --- |
| `pane_border` | the frame of a pane without the keyboard | `muted` |
| `pane_active_border` | the frame of the pane with the keyboard | `accent` |
| `float_pane_border` | the frame of every floating pane | a default |
| `float_background` | a floating pane's background | a default |
| `float_focus` | the focused floating pane's mark | a default |

The frame's **style, width, radius and padding** are configuration, not theme:
`[appearance.pane]` in `config.toml` ([Configuration](configuration.md)).

### Selection and "where you were"

Each is derived from `surface` and `accent` when unset, so a theme of your own gets coherent marks
without naming them.

| key | what it colours |
| --- | --- |
| `selected_background` | the panel a selected row sits on (the cursor is a ring, the selection is a fill) |
| `previous_background` | the row the back-and-forth binding (`prefix+i`) returns to |
| `workspace_active_background` | the frame of the workspace you are in |
| `workspace_previous_background` | the frame of the workspace `prefix+Shift+i` returns to |
| `card_previous_background` | the exposé card `prefix+i` returns to. Derived from `foreground`, so it never looks like the accent frame of the current card |

### Chrome backgrounds

| key | what it colours | unset |
| --- | --- | --- |
| `left_sidebar_background` / `right_sidebar_background` | the side docks | `background`, slightly darker |
| `top_bottom_pane_background` | the top bar, the status bar and the pane title bands | `background`, a bit darker again |
| `background_gradient_top` / `background_gradient_bottom` | the gradient behind the panes | `background` / `background` slightly darker |

### Geometry

| key | meaning | unset |
| --- | --- | --- |
| `border_radius` | corner radius: a `[radius]` step (`sm`, `md`…) or px | required |
| `border_width` | edge width: a `[border_widths]` step (`thin`, `medium`…) or px | required |
| `round_radius_share` | a round widget's corner (a toggle's track, a badge): `border_radius` times this, held to half its box | 2 |
| `focus_border_width` / `focus_border_share` | the focus ring: a line step, times the share | `thin` × 1.5 |
| `hint_font_size` | the picker's letters: a `[text]` step or px | `xs` |

Every scale (`[spacing]`, `[container]`, `[radius]`, `[border_widths]`, `[text]`) and every
widget's measures (`[widgets.<widget>]`) are listed, with their defaults, in the
[Design system](design-system.md). That page is generated from the code; this one says how to write
the values.

### Scales and how to write a measure

The scales follow Tailwind's, so the names are the ones a web developer already knows.

| scale | names | what it measures | follows the UI font |
| --- | --- | --- | --- |
| `[spacing]` | `"0"`, `"px"`, `"0.5"`, `"1"` … `"96"` — a quarter of the name in UI fonts (`"4"` = 16 px, `"2.5"` = 10 px at a 16 px UI font; `"px"` = 1 px at every font) | gaps, padding, margins, and sizes up to 384 px (at 16 px) | **yes**: a share of `[font.size] ui` (rem) |
| `[container]` | `3xs` 16rem … `7xl` 80rem (256 … 1280 px at a 16 px UI font) | wide boxes: the palette, dialogs, wide panels | **yes**: a share of `[font.size] ui` (rem) |
| `[text]` | `3xs` 8, `2xs` 10, `xs` 12, `sm` 14, `base` 16, `lg` 18, `xl` 20, `2xl` 24, `3xl` 30, `4xl` 36, `5xl` 48 (at a 16 px UI font) | text | **yes**: a share of `[font.size] ui` |
| `[radius]` | `xs` 2, `sm` 4, `md` 6, `lg` 8, `xl` 12, `2xl` 16, `full` | corners | no |
| `[border_widths]` | `thin` 1, `medium` 2, `thick` 3, `heavy` 5 | edges | no |

How a value is written in a theme:

- **A step is a string**: `padding = "2.5"`, `gap = "4"`, `font_size = "sm"`.
- **Pixels carry their unit** in the spacing scale and in widget spaces: `padding = "10px"`. A bare
  number there (`padding = 10`) is an error that names the key and says to write `"10px"` or a step.
- **A share of the widget's own font** is written in `em`: `padding_y = "0.5em"` is half the font
  that widget is drawn at, so a caption-size row gets less than a normal one by itself (CSS `em`).
  A widget's font is inherited: unless it sets its own size or picks a size variant, it is the font
  of what holds it, so a badge in a small header is a small badge.
- **One line's height** is written in `lh`: `"1lh"` is one line of text at the widget's own font
  (CSS `lh`) — what a control one line tall says as its least height.
- **One character's width** is written in `ch`: `"1ch"` is the width of one character of the
  monospace font at the widget's own font (CSS `ch`) — room for exactly one more letter.
- **The sum or difference of two lengths** is written `calc(a + b)` or `calc(a - b)`, with a space
  each side of the sign, as in CSS: `text_padding_x = "calc(2 + 1ch)"` is step `"2"` plus one
  character. Each term is a step, a length with its unit (`px`, `em`, `ch`) or a theme measure by
  name; a calc holds two terms and no calc inside it.
- **A measure can differ by size variant**: `base_padding = { caption = "1", small = "1",
  normal = "2", large = "2.5", header = "1" }`. A widget reads the one for the size it is drawn at.
- **A step can be retuned** for the whole theme: `[spacing] "3" = "0.625rem"` makes every gap and
  padding that names step `"3"` five eighths of the UI font; `"3" = "10px"` makes it 10 px at every
  font.
- **A size variant picks a step, never a multiplier.** Each control has five sizes (caption, small,
  normal, large, header); the text each one uses is `[widgets.control] text`, by default
  `xs`, `xs`, `sm`, `base`, `xl`.

### A border is inside the box

A border, a bracket or a frame is drawn **inside** the widget it frames and takes room there, as CSS
`box-sizing: border-box` does: a widget's size is its whole box, border included, and what it holds
is laid out inside the border. So with a gap of 0 two framed neighbours touch and never overlap, and
a frame is never cut by its container's edge. An outline — the focus ring, a selection edge — is
drawn outside and takes no room; the glow spills over too. The active pane has the same border width
as the others and is told apart by `pane_active_border` and its glow.

### Effects

| key | meaning | unset |
| --- | --- | --- |
| `glow_size` | `none` · `thin` · `medium` · `large`: the only key that controls glow (whether there is one, its size and its strength) | `none` |
| `intensity` | `off` · `low` · `medium` · `heavy`: only the scanline (CRT) overlay. It does not affect glow | `off` |
| `show_focus_border` | draw the keyboard focus border | `true` |
| `overlay_frame` | frame of dialogs, menus and the palette: `bracketed` (corner marks) · `bordered` · `none` | `bracketed` |
| `focus_ring` | colour of the keyboard focus outline | `accent` shifted toward `foreground` |
| `hint_color` | colour of the picker's letters (`prefix+/` and the pane, column and workspace picks) | `accent` |
| `shadow` | `{ color, alpha, blur }`, the shadow under raised panels | a default |
| `active_glow_radius` / `active_glow_strength` | the halo around the active pane, and its card in the exposé | defaults |
| `overlay_frost_radius` | blur behind a layer that asks for one (the exposé). `0.0` = sharp | a default |
| `icon_secondary_alpha` | opacity of an icon's second tone | a default |
| `active_wash_alpha` | opacity of a dock's active and previous workspace washes. `0.0` = off | `0.0` |
| `card_background_alpha` | opacity of a resting card's tint | a default |

`glow_size` and `intensity` can also be set per user under `[appearance]` in `config.toml`. There
they win over the theme.

### Dragging

| key | what it colours | unset |
| --- | --- | --- |
| `drag_ghost_bg` / `drag_ghost_fg` | the label that follows the pointer | defaults |
| `drag_source_bg` / `drag_source_border` | the thing being dragged, where it was | defaults |
| `drop_target_bg` / `drop_target_border` | where it would land | defaults |
| `drop_insertion` | the insertion line | a default |
| `drag_edge_color` | the line a dragged pane can be dropped on | `accent` |
| `drag_edge_target_color` | that line where the drop would land now | `warning` |
| `drag_edge_width` | that line's thickness, logical px | a default |
| `drag_image_alpha` / `drag_image_scale` | the picture of a dragged widget: opacity, and size against the original | defaults |

### Terminal

Unset, each one is the terminal's own default.

| key | meaning |
| --- | --- |
| `terminal_foreground` / `terminal_background` | default text and background. Keep the background opaque: a terminal's transparency is `[appearance.terminal] transparency` in `config.toml` |
| `terminal_cursor_foreground` / `terminal_cursor_background` / `terminal_cursor_border` | the cursor |
| `terminal_selection_foreground` / `terminal_selection_background` | selected text |
| `terminal_ansi` / `terminal_brights` | the 8 normal and 8 bright colours, as lists of 8 |

### Groups

Each group is a table. Set only the keys you want; the rest keep their defaults (or, with
`inherit`, the inherited theme's).

| group | keys |
| --- | --- |
| `[interaction]` | opacities (`0`–`255`) of interaction states: `toggle_on_fill`, `control_hover_fill`, `control_hover_border`, `control_active_fill`, `control_active_border`, `control_rest_border`, `control_rest_glow`, `row_hover_fill`, `row_active_fill`, `row_active_border`, `row_active_tint`, `row_hover_tint`, `nav_outline`, `nav_wash`, `nav_fill`, `badge_fill`, `tag_fill`, `tag_border`, `toast_tint`, `outline_rest`, `outline_hover`, `selection`, `hilite`, `scrim`, `keycap`, `panel_border`, `panel_row_border`, `panel_row_fill`, `tooltip_border`, `menu_shortcut`, `menu_shortcut_dim`, `thumb_rest`, `thumb_hover`, `unlit` |
| `[motion]` | how long each step of motion is: `fast` (`"100ms"`), `normal` (`"150ms"`), `slow` (`"300ms"`). Every transition on a step follows — see [Times](#times) |
| `[pointer]` | the pointer's timings: `multi_click`, the longest gap between two presses of one double or triple click (`"400ms"`) |
| `[input]` | text fields: `width`, `padding`, `caret_width`, `blink_period` (a time; `"0ms"` is a steady caret), `glow_radius`, `max_lines` |
| `[dialog]` | `max_width_em`, the readable width of a dialog |
| `[flash]` | the flash that marks a change: `enabled`, `duration`, `pause` (times), `pulses`, `frames_per_second`, `border_width_em`, `border_alpha`, `fill_alpha`, `glow_radius_em`, `glow_strength` |
| `sidebar_label_font_size` / `sidebar_button_font_size` | sizes of the sidebar's labels and buttons, as `[text]` steps |
| `[widgets.<widget>]` | each widget's own measures — its paddings, gaps, sizes per size variant and its share of the glow — for example `[widgets.bar] padding_y = "0.5"`, `[widgets.terminal] padding = "1"`, `[widgets.pane_header] inset = "1"`, `[widgets.badge] glow = 0.8`. Every one, with its default, is in the [Design system](design-system.md) |

## Times

Every time in a theme — a transition, a blink, a delay — is a **motion step** or a **time with its
unit**:

```toml
[motion]
fast = "80ms"            # retune a step: every transition on it follows

[widgets.toggle]
anim_duration = "slow"   # a widget on another step
[flash]
duration = "1.5s"        # or a time of its own
```

A bare number is refused with the spelling to use (`fast = 100` says to write `"100ms"`), as a length
without `px` is on a numbered scale: it would be a guess between seconds and milliseconds. A step
cannot be defined as another step.

## Keys that are no longer read

A key heca does not read any more is reported when the theme loads, with the key to write instead.
A misspelt key is reported as unknown. Neither is silently ignored.

| old key | write instead |
| --- | --- |
| `[line]` | `[border_widths]` |
| `float_accent` | `float_pane_border` |
| `sidebar_drag_ghost_bg` / `_fg` / `sidebar_drag_source_bg` / `_border` | `drag_ghost_bg` / `drag_ghost_fg` / `drag_source_bg` / `drag_source_border` |
| `widgets.dock_frame.glow_scale`, `widgets.icon.halo_radius_frac`, `widgets.item.bar_glow_radius_scale`, `widgets.row.rest_glow_scale` | `widgets.dock_frame.glow`, `widgets.icon.glow`, `widgets.item.glow`, `widgets.row.glow` |
| `widgets.row.attention_glow_scale`, `widgets.row.attention_glow`, `widgets.row.attention_fill_alpha`, `widgets.row.attention_border_alpha` | nothing: a row asking for attention flashes like any widget, with the theme's `[flash]` |
| `pane_padding`, `widgets.pane.padding` | `widgets.terminal.padding` (the space around a terminal's text belongs to the terminal, not the pane) |
| word steps in `[spacing]` (`xs`, `sm`, `md`…) and values like `padding = "md"` | the number steps (`"1"`, `"2"`, `"3"`…) |
| `flash.duration_s`, `flash.pause_s` | `flash.duration`, `flash.pause`, as times with their unit (`"2s"`, `"1s"`) |
| `widgets.command_palette.panel_fade_seconds` | `widgets.command_palette.panel_fade`, a motion step (`"fast"`) or a time with its unit |
| a time written as a bare number (`blink_period = 1.0`) | the same key with its unit (`blink_period = "1s"`) |

## What a theme does not hold

- **Fonts.** They depend on what is installed on each machine, so a theme that named one would break
  elsewhere. Fonts are `[font]` in `config.toml` ([Configuration](configuration.md)).
- **Border style, width, radius, padding and gaps of panes and docks.** These are `[appearance]` in
  `config.toml`: `[appearance.pane]` for a pane's frame, `[appearance.workspace]` for the gap between
  columns and the padding round the column area, `[appearance.terminal] padding` for the space round
  a terminal's text, `[appearance.sidebar]` for the docks. A config value wins over the theme's.
- **Border colours in `config.toml`.** `[appearance] border_color` and
  `[appearance.pane] border_color` / `active_border_color` / `floating_border_color` are no longer
  read. A config that still sets them is told which theme key replaced each: `border` /
  `pane_border` / `pane_active_border` / `float_pane_border`.

## Where it lives in the code

If this page and the code disagree, the code is right, and this page should be fixed:

- `heca-theme/src/theme/mod.rs`: every key, its default and what derives it;
- `heca-theme/src/loader.rs`: where heca looks, `inherit` and the problems it reports;
- `heca-theme/src/merge.rs`: the one merge, shared with the configuration;
- `heca-theme/src/themes/*.toml`: the bundled themes.
