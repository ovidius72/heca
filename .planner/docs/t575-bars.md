# P045(F006)/T575 — The top and bottom bars hold bar items

Agreed with Antonio 2026-11-23 (names chosen by him: start / center / end; separate bar items from
docks). Extended 2026-11-28: a bar item is an INTERFACE, not a widget heca knows; an item says its
own position and weight (order / flex) and is BUILT WITH a context that reads app state; I030
(workspace name) is delivered by this task. Extended 2026-11-29/30: the bottom bar shows the status
line as chips, the columns as dots and heca's version; the look and spacing were settled by eye with
Antonio (below).

## THE INTERFACE — what a bar item satisfies

An item is anything that can sit in a bar, and the bar knows nothing about what it is. It satisfies:
- a NAME — what config, RPC and the picker address;
- its CONTENT — a widget (`WidgetModel`); the bar only knows it builds something;
- its OWN reading of app state — it is BUILT WITH THE SAME CONTEXT A DOCK GETS: `ChromeCtx`
  (heca/src/providers/mod.rs), whose `state()` returns `StateView` (heca/src/host.rs), plus `on(..)`,
  `theme()`, `emit_intent()`, `action_catalog()` and `action_shortcuts()`. It never sees `&AppState`.
  An item that shows a value binds the store's signal and updates IN PLACE.

What the bar owns, and the item does not: the part it sits in, the row's height, the fill, the air
inside and the clipping. An item that wrote its own height would make the bar stop being a bar.

## WHAT WAS BUILT

1. `BarItem` (heca/src/chrome/bars/item.rs): `id()`, `build(&ChromeCtx) -> WidgetModel`, `order()`,
   `flex()`. Not `Provider`: docks and bar items cannot be mixed (compile-fail doctest on `bars()`).
2. The door, `bars("bar.top").start / center / end / remove / retain` (bars/door.rs), queued and
   applied by `BarHost` (bars/host/) as the window starts and every frame. `order` and `flex` on the
   item or on the item as it is added. No indices anywhere.
3. `BarHost` (state.bars on AppState, beside chrome_host, which stays docks-only): resolves each
   item's bar, part, order and flex in this order — RPC edit, user `[[bar_items]]`, placer, the
   item's own. `location = "none"` hides without taking out. `arrangement()` is hashed into
   `chrome_signature` (it includes the part, so a move between parts of one bar rebuilds the chrome).
4. The shell (chrome/window/scene/bar.rs): a `Surface` column holding, on the bottom bar, a thin
   `Separator` rule along its top edge, then a `Surface` row with a `Grid` `template_column("1fr auto
   1fr")` and a `Flex` row per part. The centre part is centred in the whole bar whatever the sides
   hold. Fixed inner air: `Spacing::Xs` above and below, `Spacing::Sm` at the sides (4 / 8 px at the
   default font), so an item sets none of it. The bar is never squeezed (`shrink(0)`); its height is
   `[appearance] top_bar_height` / `bottom_bar_height` (32 by default). The GPU rect under the top
   bar is gone; the fill is `chrome_bar_color` (theme + `chrome_opacity`), kept as the one derivation.
5. heca's own items (bars/builtin/), added through the same door a plugin uses: `sidebar_left` and
   `sidebar_right` (toggles, keyed by action, tooltip with the live key), `window_title`,
   `workspace_name`, `status` (three iconed segments, tones from the theme: panes, the focused pane
   named as the sidebar names it — custom name, else program, else number — and the mode),
   `column_dots`, `version`. All are chips like the pane header's, with tooltips on the icons.
6. Values the bars show live in the chrome store (state/bars.rs, `BarState`): status segments,
   workspace name, window title and the window it follows, and the columns as a `DotStripState`;
   mirrored once a frame by window/bar_state.rs. `workspace.name.changed` is raised from the one
   place that sets the name. `StateView`: `active_workspace_name()`, `status_segments()`,
   `window_title()`, `window_follow()`, `column_dots()`, `region_visible()`.
7. Config: `[[bar_items]]` (`id`, `location`, `side`, `order`, `flex`) in config.default.toml and
   docs/configuration.md. `[[docks]] location = "bar.top" | "bar.bottom"` and `regions("bar.*")` are
   reported and leave the dock where its program put it.
8. RPC, through WmAction + ActionRegistry like the dock verbs: `bar.add`, `bar.move`, `bar.remove`
   (descriptors with declared args, policy `Global`, one `BarHost::apply_edit` path shared with the
   native calls). Docs: widgets.md "Bars and bar items", extending-heca.md, configuration.md,
   keybindings.md.

## LIBRARY PIECES THIS TASK ADDED (heca-grid-ui, each with tests and docs)

- `WidgetModel::flex(..)` / `.order(..)` and `Component::set_flex(..)`: a built widget, or a node
  already in a tree, is placed with the same words as an unbuilt one. `with_flex`, `pass_box_down`
  and the hand-written flex writes are gone (a transparent wrapper already takes its child's share).
- `DotStatus::Active` (accent, glow) and `DotStatus::Dim` (muted at a share, no glow);
  `Surface::outlined(bool)` (theme border width, half the theme radius).
- `DotStrip` + `DotStripState` + `IntoDotStripValue`: a row of dots with a STILL window over it, in
  dot units (`1.5..3.0` is half the second item and all of the third); the dots move through the
  frame; measures from theme steps; host-only. SDK mirrors for Active / Dim / outlined in heca-view.

## DECIDED WITH ANTONIO, 2026-11-30

- The bar is `Surface` + `Grid 1fr auto 1fr` + a `Flex` per part, NOT a `ChromeRegion` (that is the
  shell of docks: DockFrame, header, grip, rail modes).
- Dots are per COLUMN, not per pane; the frame is the viewport, fixed in the middle, the dots slide.
- The air above the bottom bar's chips is the content area's own: the sidebar shell's padding
  (`[appearance.sidebar] gap`, 12) and the pane layout gap (`LayoutOptions.gaps`) sit around the
  content on all four sides. The bar itself is symmetric inside (4 above, 4 below). Left as is.

## NOT IN THIS TASK

- `bar.list` (read a bar's items back as JSON: id, bar, side, position, effective order and flex,
  shown). A window-side action cannot return data to a script today (`ActionResult` is
  `Result<(), String>`); it needs a way for the window to answer a query over the connection.
  Proposed as a task of P099(F012) (RPC), not created.
- Making the pane gap apply only BETWEEN panes, as CSS grid does (not at the outer edges): a change
  in heca-core's scrolling layout and the sidebar shell, to be proposed on its own.
- `ChromeSignals` is an empty struct kept only because `BuildCx` (public API for heca-pro) carries it.

## STILL OPEN IN THIS TASK

- A layout test that a bar never exceeds its box and its parts do not overlap at narrow widths.
- Antonio's eye check of the top bar.

## RELATED

Closes the bar part of P110(F010)/T567 C35. Delivers I030 (workspace name in the top bar). I001 (a
quick-info line in the bottom bar) and T261 (top-bar menu) become bar items on top of this.
