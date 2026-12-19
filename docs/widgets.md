# heca-grid-ui — Widget Reference

The canonical API reference for the **`heca-grid-ui`** component library: every
foundation type and widget, its properties / methods / events, and runnable
usage examples. (For the Tron/GridCN visual *vision* and component wishlist see
docs/widgets.md — see docs/widgets.md; this file documents what is **actually
implemented**.)

`heca-grid-ui` is **GPU-free**: a component tree emits a `Scene` (a display
list of `DrawCommand`s) which `heca-renderer` rasterizes. It is **signal-driven**
(fine-grained reactivity from the `heca-reactive` crate) and **composable**
(every widget embeds a `Base` and implements the `Component` trait).

---

## Table of contents

- [Mental model](#mental-model)
- [Getting started](#getting-started) — depend, build a tree, lay out, paint, render, wire events
- [Foundations](#foundations) — `Base`, `Component`, **[the event model](#the-event-model--the-framework-resolves-the-pointer-and-walks-the-tree)**, builder traits (incl. **[what every widget gets](#what-every-widget-gets)**), `Style`, [Font sizing](#font-sizing), `Theme`/`GlowLevel`/`Intensity`, **[the glow model](#the-glow-model--who-owns-what)**, **[the focus model](#the-focus-model--ring-visibility)**, `Color`, signals, events, `Scene`/`PaintCx`, `Flash`, **[Animations](#animations--how-a-surface-arrives-and-leaves)**, **[Search](#search--matching-ranking-by-use-and-query-history)**
- [Widgets](#widgets)
  - Layout: [`Flex`](#flex), [`Surface`](#surface), [`Card`](#card), [`Pane`](#pane), [`Grid`](#grid), [`TreeLayout`](#treelayout), [`MessageList`](#messagelist), [`Resizable`](#resizable), [`Line`](#line), [`ScrollRegion`](#scrollregion), [`List`](#list), [`ScrollBar`](#scrollbar)
  - Text: [`Label`](#label), [`Caption`](#caption), [`Elapsed`](#elapsed)
  - Interactive: [`Button`](#button), [`ButtonGroup`](#buttongroup), [`IconButton`](#iconbutton), [`Toggle`](#toggle), [`Checkbox`](#checkbox), [`Input`](#input), [`Tabs`](#tabs), [`Select`](#select), [`Choice`](#choice), [`Row`](#row), [`BadgeButton`](#badgebutton)
  - Display: [`Badge`](#badge), [`StatusDot`](#statusdot), [`Avatar`](#avatar), [`Separator`](#separator), [`Spinner`](#spinner), [`Alert`](#alert), [`Toast`](#toast), [`ProgressBar`](#progressbar), [`Gauge`](#gauge), [`Icon`](#icon), [`Image` / `Svg`](#image), [`Tag`](#tag), [`Keycap`](#keycap)
  - Chrome (sidebars/docks): [`ItemGroup`](#itemgroup), [`MarkerGroup`](#markergroup), [`DockFrame`](#dockframe), [`ChromeRegion`](#chromeregion), [`RailCell`](#railcell), [`KeyHint`](#keyhint), [`KeyHintGroup`](#keyhintgroup), [`FocusScope`](#focusscope), [`Keyed`](#keyed), [Props](#props--new-facts-for-a-widget-that-is-already-there), [Cursor](#cursor--what-the-pointer-looks-like-over-a-widget)
  - Overlays: [Opening and closing a surface — `.open`](#opening-and-closing-a-surface--open), [`Overlay`](#overlay) (the base layer), [`Tooltip`](#tooltip), [`Dialog`](#dialog), [`CommandPalette`](#commandpalette), [`ToastStack`](#toaststack)
  - Menus: [`MenuItem` / `Menu` / `ContextMenu`](#menus--menuitem-menu-contextmenu) — declared on the widget they belong to
  - Glyphs: [`Icon`](#icon) (Phosphor pictograms), [`NfIcon`](#nficon) (Nerd Font — the keyboard set)
- [Providers and regions](#providers-and-regions) — add, remove and order docks; placement identity; native/plugin availability
- [Declarative UI model (`ViewNode`)](#declarative-ui-model-viewnode) — props/events by kind, slots, options-as-children, and **[the action an `Intent` names](#the-other-half-of-an-intent--the-action-it-names)** + [registering a custom action](#registering-a-custom-name-keyed-action)
- [Patterns](#patterns) — change events, reactive binding, focus, disabled, [placing a widget at an app-chosen rect](#placing-a-widget-at-an-app-chosen-rect), custom widgets

---

> **Laying things out — [`layout.md`](layout.md).** Which container to reach for, how to say a size,
> a space and an alignment, and the traps that cost real defects. Read it before arranging anything
> with more than one part.

## ⭐ THE SYNTAX — every widget and component is written like this

Declarative and nested, in one expression: the shape of Flutter and SwiftUI, with DOM-shaped events.

```rust
Component::new()
    .prop_a(..)                                    // its own typed properties, as builders
    .prop_b(..)
    .child(
        Grid::new()
            .template_row("auto 1fr")              // the arrangement is a track template
            .child([header, body]),                // children in order, composed to any depth
    )
    .on_click(|ev| ev.dispatch(Intent::new("an_action")))   // behaviour lives on the widget
```

**Never:** find a child by its position (`children[0]`), write a style, a bound or a position by
hand, rebuild a widget to change one of its properties, or put a number in the code. If what you
need cannot be written in this shape, the library is missing a builder — propose it (⭐⭐ RULE
ZERO); never work around it. Real examples: [`docs/layout.md` § The one rule](layout.md),
[`docs/widgets.md` → Grid](#grid).

**A widget finds its parts by name.** A part the widget builds itself names itself with
`.area("name")`. A part a caller hands it (a dialog's actions, a frame's header actions) goes in a
**slot**, HTML's `slot` attribute: the widget declares the slot once on the part that holds it
(`content_area` / `named_content_area` / `single_content_area` / `content_before`) and the caller fills it with
`.child_in_slot(name, part)`. The part keeps its own `key` and `area`, so a part its author named is
still found by that name. A host seating a surface writes its seat (`Base::surface_seat`). Code that walks a
path the tree recorded (the keyboard's holder, the node under the pointer) follows it with
`node_at` / `nodes_on_path`, one step at a time with `child_on_path`. The syntax check refuses any
other index into `children`.

## Mental model

```
Application          Window runtime                      Renderer
───────────          ──────────────                      ────────
Root::render(app) →  mount the view for each window
                     measure and paint its tree → Scene → GPU
```

- A **`Component`** owns a **`Base`** (style, computed `bounds`, visibility/disabled/focus
  signals, children). A widget can draw its own chrome; the runtime draws its children.
- **Layout** is `taffy` Flexbox at component-internal altitude — it lays widgets *inside*
  a panel; it never positions windows/panes.
- **Reactivity**: a `Signal<T>` is a `Copy` handle; `.get()` subscribes, `.set()` marks
  dirty. Each observing window coalesces changes into a repaint.
- The library **never** touches `wgpu`/`winit`. The host owns the window/event loop and
  feeds the emitted `Scene` to `heca-renderer`.

---

## Getting started

### 1. Depend on it

`heca-grid-ui` is a workspace crate. In a consumer crate's `Cargo.toml`:

```toml
[dependencies]
heca = { path = "../heca" }                   # the native application entry
heca-grid-ui = { path = "../heca-grid-ui" }   # widgets and View
heca-reactive = { path = "../heca-reactive" } # live values
```

Pull the common API in via the prelude, and live values from `heca-reactive`:

```rust
use heca_grid_ui::prelude::*;   // widgets, builders, Theme, Color, events, TextAlign, Length…
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};   // live values
```

The prelude re-exports: all widgets; the builder traits (`LayoutExt`, `StyleExt`,
`Parent`); `Color`; `Component`/`Event`/`GridKey`/`Handled`/`Modifiers`; `FocusManager`;
`TextAlign`; `Align`/`Direction`/`Justify`/`Length`;
`GlowLevel`/`Intensity`/`Theme`.

### 2. Build a retained tree

```rust
Card::new("UPLINK").child(Label::new("ONLINE"))
```

### 3. Mount the application

```rust
use heca_grid_ui::component::{Component, View};
use heca_grid_ui::Label;

#[heca_grid_ui::view(root)]
#[derive(PartialEq)]
struct App { greeting: String }

impl View for App {
    fn render(&self) -> impl Component { Label::new(self.greeting.clone()) }
}

fn main() { heca::Root::new("Hello").render(App::new("Welcome".to_owned())); }
```

`Root::render(app)` launches the native program. `View::render(&self)` describes the children of
one mounted instance. Neither the application nor a plugin drives frames. A plugin describes its
tree as `ViewNode` and the host mounts it. Only a native backend uses `heca_grid_ui::runtime`:
`WindowTree` receives input and time and `WindowFrame::frame` returns the complete `Scene`.
See the [native example](../heca/examples/root_view/main.rs) and the [UI model](ui-model.md).

**Layout comes first, and nothing is painted before it has a box.** A widget's layout node is
written as the engine walks, so one the walk has never reached has no bounds — and its default ones
sit at the window's origin with no size. The paint pass skips such a widget entirely rather than
drawing it there. You get this without asking for it, in both directions:

- **The runtime measures before painting.** Headless tests get the same order with
  `heca_grid_ui::testing::scene(&mut tree, size, &theme)`.
- **A widget added to a tree *while* that tree is being laid out** — a container putting a child
  back once the room returns, say — is simply not drawn until the next layout reaches it. Without
  the rule it appeared in the top-left corner of the window for one frame, which during a drag is a
  continuous flicker.

### 4. Handle input on the widget

```rust
Button::primary("Refresh").on_press(heca::Intent::new("refresh"))
```

The application registers the `refresh` action, not an input loop. The runtime routes
pointer events to the hit widget and keys to the focused widget; events bubble through
their ancestors. See [the event model](#the-event-model--the-framework-resolves-the-pointer-and-walks-the-tree).

---

## Foundations

> ### ⭐ What a widget says: `text_summary()` — the one way, for every widget
>
> To know what any widget says — a button's words, a row's title, the option a `Select` shows —
> ask it `Component::text_summary()`. It is the widget's **accessible name**: the DOM's accessible
> name, Flutter's `Semantics` label, SwiftUI's `accessibilityLabel`. Every widget answers it the
> same way (the first child that has text, unless the widget renders text it owns), so a container
> reads a child it cannot see into with no wiring.
>
> ```rust
> let words = button.text_summary();   // Some("Save") — a Button, a Row, a Choice, any widget
> ```
>
> Its twin for icons is `Component::glyph_summary()` — the glyph a widget carries (an `Icon` answers
> with its own, any other widget with its first child's). A collapsed `ButtonGroup` builds each menu
> row from the two.
>
> **Never** add a reader of your own to a widget (`label()`, `words()`, `glyph()`, …): it is a
> second way to ask the same question, and the two drift. A widget that shows text it owns (not
> through a `Label` child) overrides `text_summary` — nothing else. And the caller who **built** a
> widget never reads it back at all: it already holds the value it passed (`Button::from(title)` —
> read `title`), as in React, Flutter and SwiftUI.

### `Base`

Embedded by every widget; holds shared state. Access via `component.base()` /
`component.base_mut()`.

| Field | Type | Meaning |
|-------|------|---------|
| `style` | `Style` | Layout + visual style (see [`Style`](#style--layout-enums)). |
| `node` | `Option<taffy::NodeId>` | Layout-tree node (set during `compute`). |
| `bounds` | `Rectangle` | Absolute logical-pixel rect, filled in after layout. |
| `visible` | `Signal<bool>` | Whether the component renders. |
| `disabled` | `Signal<bool>` | Dimmed + inert + skipped by focus. Set via `LayoutExt::disabled`. |
| `focused` | `Signal<bool>` | Holds keyboard focus. |
| `focusable` | `bool` | Whether the widget **opts into** keyboard focus (default `false`). Interactive widgets set it `true` — in the constructor (always-focusable controls) or when a control gets its first click handler (e.g. a `Row`'s `.on_click`). The `Component::focusable()` default is `focusable && !disabled`, so widgets no longer re-implement that check; only genuinely dynamic ones (an overlay focusable only while open) override the method. |
| `focus_barrier` | `bool` | Whether this widget is the **only** focus target in its subtree — focus traversal visits it but never descends into its children (default `false`). Set by controls that **compose** their content (`Button`, `Row`): a control is one click target, so it must be one Tab stop, whatever it holds. Without it a focusable child (a `Toggle` used as decoration) would take its own Tab stop while being click-dead, since the control consumes the press in its own `event`. Orthogonal to `style.hidden`, which drops a subtree from layout *and* focus. |
| `focus_visible` | `Signal<bool>` | Keyboard-vs-mouse focus flag (set by `FocusManager`: `advance` → `true`, click-focus → `false`). **The framework draws a widget's focus ring only when `Base::shows_focus_ring()`** (= `focused && focus_visible` — CSS `:focus-visible` semantics; see [What a widget shows of its state](#what-a-widget-shows-of-its-state)), so a mouse click focuses a widget (Enter/Space work, the caret shows) **without** drawing the ring; only keyboard navigation rings. The ring is also removable app-wide via `[appearance] show_focus_border = false` (theme token `show_focus_border`). |
| `tab_index` | `Option<i32>` | Explicit Tab order (HTML-like). Set via `LayoutExt::tab_index`. |
| `children` | `Vec<WidgetModel>` | Child components. `heca_grid_ui::unmount_child(root, index)` closes and removes a direct child, returning its modal focus before removal, including programmatic/RPC closes. Out-of-range indices return `None`. |
| `font` | `f32` | **Resolved** font size in logical px, written by the layout pass (see [Font sizing](#font-sizing)). Widgets read **this** for text + measurement, not `style.font_size`. |

### `Component` trait

| Method | Default | Purpose |
|--------|---------|---------|
| `base(&self) -> &Base` | — | Required. |
| `base_mut(&mut self) -> &mut Base` | — | Required. |
| `focusable(&self) -> bool` | `base.focusable && !disabled` | Set `base.focusable = true` on an interactive widget instead of overriding this; override only for dynamic focusability (focusable only while open). |
| `overlay_active(&self) -> bool` | `false` | `true` while the widget owns an open overlay (e.g. a `Select` dropdown), so the host routes input to it first. |
| `overlay_occludes(&self, pos: Point) -> bool` | `false` | Whether the widget's **overlay surface geometrically covers** `pos`. Distinct from `overlay_active` (input grab): a non-grabbing toast card still occludes the points it covers; a **modal** ([`Dialog`](#dialog) scrim, open [`CommandPalette`](#commandpalette)) occludes the whole viewport; an open [`Select`](#select) occludes its panel rect. A host checks it (via the free fn `heca_grid_ui::overlay_occluded_at(root, pos)`, which scans a tree) before synthesizing a page-level action from raw input — e.g. right-click → context menu must not fire under an overlay. `ContextMenu` deliberately keeps the default so a second right-click re-anchors it. |
| `text_summary(&self) -> Option<String>` | first child that has one | The **accessible name** of the widget's content: the plain text of a composed subtree. `Label` supplies it; a `Choice` holding an `Icon` + `Label("HIGH")` summarizes to `"HIGH"`. It exists because a control sometimes needs the *text* of content whose type it cannot see (children are `impl Component`) — it is the widget's **name**, never its value: a [`Select`](#select)'s or a [`Tabs`](#tabs)' value is which option is chosen — the caller's `.value(..)`, as the DOM's `select.value`. Override it in a widget that renders text it owns. |
| `glyph_summary(&self) -> Option<Glyph>` | first child that has one | The **glyph** the widget carries, the way `text_summary` is its words: an `Icon` answers with its own; a `Button` with an icon with that one. Override it in a widget that draws a glyph it owns. |
| `paint(&self, cx: &mut PaintCx)` | base chrome | Draw this widget only. The runtime paints the children. |
| `on_event_capture(&mut self, ev) -> Handled` | `No` | Handle an event **before** this widget's children see it. `Yes` stops the walk. See [the event model](#the-event-model--the-framework-resolves-the-pointer-and-walks-the-tree). |
| `on_event(&mut self, ev) -> Handled` | `No` | Handle an event the children **declined**. Registered [`EventExt`](#what-every-widget-gets) handlers run just before it, so an author's handler can take the event from the widget's own behaviour. |
| `hit_bounds(&self) -> Option<Rectangle>` | `Some(bounds)` | The rect this widget occupies **for input**, or `None` when it takes none at all. Overridden by a widget that draws a floating panel (a menu, a palette) or that is inert right now (a closed [`Overlay`](#overlay), whose subtree is still laid out). |
| `after_subtree(&mut self, ev, handled)` | no-op | Called **after this widget's subtree has seen `ev`**, consumed or not — for a container that reports what its own rows did ([`ItemGroup`](#itemgroup), [`DockFrame`](#dockframe)). Observation only: it cannot consume the event or revive a consumed one. |
| `remeasure(&mut self)` | no-op | Recompute size from the resolved font (`Base::font`). The layout pass calls it on every node after resolving the font (see [Font sizing](#font-sizing)). Font-sized widgets override it. |
| `on_layout(&mut self)` | no-op | Called post-order once this node's (and its descendants') bounds are freshly computed. Override to **place** children the engine could not put where they are drawn — a [`ScrollRegion`](#scrollregion) re-bakes its scroll offset, a [`Select`](#select) re-places its option rows into the overlay panel. Bounds are natural again on entry, so the widget re-derives its shift from scratch instead of compounding it. |
| `on_placed(&mut self)` | no-op | **Everything is in its final place on screen.** Called once per layout, after the whole tree is laid out, parent before children. A layout has two steps: every widget is placed inside its parent (`on_layout` runs here), then a parent may still move all its children at once — a [`ScrollRegion`](#scrollregion) shifts its content by how far it is scrolled. So `on_layout` knows where a widget is inside its parent; `on_placed` knows where it is on screen. Almost no widget needs it: a `Label`, a `Button`, a `Flex` never look at it. It is for something that sits at an exact point of the screen — a panel under a field's caret, flipped above when the window has no room — which, placed in `on_layout`, was moved a second time by the scrolled page around it. To put a panel next to something, use an anchored [`Overlay`](#overlay): it uses this itself, so you write nothing. Do not change sizes here — layout is over. Used today by `Overlay` (anchored panels) and `Input` (where the caret is, for its suggestion list). |
| `on_focus(&mut self, visible: bool)` | set `focused`/`focus_visible` | Gained focus. |
| `on_blur(&mut self)` | clear them | Lost focus. |
| `advance(&mut self, dt: f32) -> bool` | nothing | The widget's **own** step for one frame — never its children's, never its presence. `true` while something of its own is still moving. Being emptied (T583): a value a widget follows is declared with `Base::relayout_on` / `repaint_on`, an animation is the library's. |
| `own_redraw(&self) -> Option<f32>` | `None` | Seconds until the widget **itself** next changes on its own (a caret's blink, a clock's minute) — never its children's. |

**The walk is the library's: [`FrameWalk`](#component-trait).** `tick(dt)` and `next_redraw()` are implemented once for every `Component` (`heca_grid_ui::FrameWalk`, reached only by the code that runs a window and by tests that stand in for it — never in the prelude, because a widget author never calls it), so no widget can write its own: the walk advances the widget's presence, every child, then the widget's own `advance`, and asks every widget's `own_redraw`. A widget that once replaced the walk to follow a value of its own forgot to pass the frame on, and everything it held stopped moving — the compiler now refuses `fn tick` in an `impl Component`.

### The event model — the framework resolves the pointer and walks the tree

**Dragging past the edge.** A widget that keeps the pointer while a button is held hears
`EdgeScroll` every frame the pointer is outside it — how a selection keeps growing past the edge
of what holds it, with the mouse still. The terminal does exactly this, inside itself: whoever
places a `Terminal` writes nothing, and a selection dragged above it scrolls its history.

```rust
Surface::new()
    .on(EventKind::PointerDown, |ev| ev.capture_pointer())          // hold the pointer, keep the press free
    .on_edge_scroll(|ev| scroll_by(ev.pointer().and_then(|p| p.delta_pixels)))
```

The host runs `heca_grid_ui::edge_scroll(root, dt, EdgeScroll { distance, speed })` once a frame
with the user's settings; a widget never measures where the pointer is.

A plugin binds the same event by its described name, `edge_scroll`, and its intent is sent every
frame the drag is held past the edge: `{ "events": { "edge_scroll": { "action": "mylist.scroll" } } }`.

| Piece | What it is |
|---|---|
| `ev.capture_pointer()` | In a `PointerDown` handler: keep the pointer until the button is up — every move, the release and `EdgeScroll` come to this widget wherever the pointer goes — **without** taking the press, so a window gesture (a divider, the move modifier) can still claim it. The browser's `setPointerCapture`. A widget that consumes the press captures anyway. |
| `.on_edge_scroll(f)` | Hears `Event::EdgeScroll` every frame a held drag is outside the widget, with the mouse still. `ev.pointer().delta_pixels` is how far to scroll **this frame**, in logical pixels: negative `y` above (back), positive below, the same for `x`; it grows with how far outside the pointer is, up to `edge_scroll_speed` px/s at `edge_scroll_distance` px away. `pos` is where the pointer is, so a selection can stretch to the edge it moves towards. The line deltas are zero: convert the pixels to your own unit, keeping what is left over for the next frame. |
| `heca_grid_ui::edge_scroll(root, dt, EdgeScroll { distance, speed })` | The host's one call per frame; returns whether something is still scrolling, so the host keeps asking for frames. heca passes `[settings] edge_scroll_distance` / `edge_scroll_speed`, gated by `auto_scroll_edge`. |
| `heca_grid_ui::pointer_held(root)` | Whether a widget holds the pointer. A host asks it before cancelling gestures when the pointer leaves the window: the system keeps sending a held drag's moves and release from outside, so a selection dragged below the window keeps growing. |

Native only: these are handlers (closures), which a description cannot carry (R4 in
[`plugins.md`](plugins.md)). A described tree gets the behaviour from the widgets that own it — a
described `Terminal` selects past its edge with nothing written.

**A widget never routes events to its children, and never works out what an event meant.** Both are
`heca_grid_ui`'s, once, for every widget:

```
Event::Raw(RawPointer)                     ← the ONLY pointer event a host builds
       │
       ├─ hit_test ──────────► the target under the pointer, and the ancestors above it
       ├─ hover diff ────────► PointerEnter / PointerLeave
       ├─ focus on press ────► the deepest focusable under it gets the keyboard (Focus / Blur)
       ├─ press+release ─────► PointerDown / PointerUp / Click / DoubleClick / RightClick / …
       ├─ drag threshold ────► DragStart / Drag / DragEnter / DragOver / DragLeave / Drop / DragEnd
       └─ delivery:
              on_event_capture   root → … → target      (Yes stops here)
              handlers, on_event  target → … → root      (Yes stops here)

Event::Key / TextInput / Widget            ← the keyboard, which has no position
       │
       └─ the target is THE FOCUS OWNER, and delivery is the same walk:
              on_event_capture   root → … → focus owner
              handlers, on_event  focus owner → … → root
```

Two halves of the vocabulary, and the line between them is the whole design:

| | |
|---|---|
| **Raw** | `Event::Raw(RawPointer)` — a device fact: moved, pressed, released, wheel, cancelled. A host builds these and **a widget never sees one**. |
| **Resolved** | `Click`, `RightClick`, `PointerEnter`, `Scroll`, `Drop`, `Focus`, … — what happened, already hit-tested and already paired. This is what a widget handles. |

#### What a widget author has to know

Nothing. Position a widget and the events arrive, hit-tested:

```rust
impl Component for MyControl {
    /// The press is mine, and my composed content must not take it first.
    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        match ev {
            Event::PointerDown(_) => Handled::Yes,   // …and this captures the pointer
            _ => Handled::No,
        }
    }

    /// What a click on me does is not written here: whoever uses the widget says it with
    /// `.on_click(|ev| ..)`. No `bounds.contains(pos)` anywhere: the router already asked that,
    /// including which widget is on top and what is clipped away.
}
```

**Why it is the framework's.** It used to be every widget's: each one received every pointer event
wherever the pointer was, and each re-derived the same four facts by hand. Six widgets carried a
private copy of `bounds.contains(pos)` to know whether they were hovered; `Input` kept its own clock
to count clicks; a scrollbar thumb tracked its own grab so a move outside its bounds still reached
it; and **no widget could receive a right-click at all**, because a press carried no button — so the
app rebuilt "what did you click" from a position and a registry of row identities, and the whole
chain fell silent the day one row forgot to declare its key. N copies of a rule is a missing API.

#### The vocabulary

| Event | When |
|---|---|
| `PointerDown(PointerEvent)` | a button went down on this widget. **Consuming it captures the pointer** (below). |
| `PointerUp(PointerEvent)` | the button came up, ending that gesture. |
| `PointerMove(PointerEvent)` | the pointer moved over this widget — or anywhere, while it holds capture. |
| `Event::pointer_rechecked(pos)` / raw `Recheck` | the tree changed under a stationary pointer. Refreshes hover enter/leave and tooltip state without sending `PointerMove` or driving a captured gesture. |
| `PointerEnter` / `PointerLeave` | the pointer came over / left this widget. Sent to the whole ancestor chain, like CSS `:hover`. Never consumable — leaving is not something a neighbour can veto. |
| `Click` / `DoubleClick` / `TripleClick` | press and release on the same widget. **Every click is a `Click`**; a run *adds* `DoubleClick` (then `TripleClick`) on top, so a control that only understands single clicks still fires on the second. |
| `RightClick` / `MiddleClick` | the same, with that button. A right-click **never** also fires a `Click`. |
| `PointerDownOutside` | a press landed somewhere that is not this widget or a descendant — the whole of "click away to close", with no geometry of the popup's own. |
| `Scroll(PointerEvent)` | the wheel turned over this widget; deltas are in `delta_x`/`delta_y`. A region that cannot scroll the axis asked for declines and it bubbles outward — which is what makes nested scroll areas work with nothing declared. |
| `DragStart` / `Drag` / `DragEnd` | a drag from this widget: it declared a [`draggable`](#drag-and-drop) id and the pointer passed the 8 px threshold while held. `DragEnd` always arrives, dropped or not. |
| `DragEnter` / `DragOver` / `DragLeave` / `Drop` | a drag over this **drop target**; `DragEvent::side` (`Before`/`Onto`/`After`) follows the pointer, so an insertion marker tracks it for free. |
| `DragInFlight` / `DragSettled` | a drag **this drop target accepts** (its `accepts` takes what is carried) began / ended — told to the target wherever it is, shown or not, and to nothing that bubbles. A target that exists only for a drag appears on the first and goes on the second. |
| `Key { key, pressed }` | a key, delivered to the **focus owner** and then up its ancestors (see [the keyboard](#the-keyboard--delivery-follows-focus)). |
| `TextInput(String)` | text the user **committed** — typed, pasted, or composed by an IME. Distinct from `Key`: `Shift+2` is `Char('2')` there and `"@"` here. A field types from this and from nothing else. |
| `FilesDropped { paths, pos }` | files dropped on the window and where, in logical pixels — delivered like a click, to the widget under `pos`, then up its ancestors. Listen with `.on(EventKind::FilesDropped, \|cx\| …)`; a terminal pastes the paths, quoted for the shell. (heca asks the system where the pointer is at the drop: winit 0.30 does not say.) |
| `ModifiersChanged` | broadcast; observers return `Handled::No`. |
| `Widget(WidgetIntent)` | a semantic, configurable intent resolved from `[keys.widgets]`. |
| `Hint(HintEvent)` | a picker's letter resolved to a widget. The picked widget's own `on_hint` runs in the **target phase only**; what bubbles is this event, so a container can watch — and take — picks from its children. Carries the picked widget's `key` and `bounds`. |
| `Focus` / `Blur` | this widget gained or lost keyboard focus — the moment to select-all, commit an edit, or close a popup. |

`PointerEvent` carries `pos`, `button`, `modifiers`, `click_count` and the wheel deltas — one
payload for the whole vocabulary. **The position is already hit-tested**: a widget receiving one is
the target or an ancestor of it.

#### Hit-testing, in three rules

- **children before the parent**, last-added first — what is drawn on top is what is hit;
- **an overlay wins over child order**: a dropdown panel drawn above a row that comes *after* it in
  the list still takes the click, because the panel says it occludes that point;
- **a clipping widget's children are unreachable outside it** — content scrolled out of sight stops
  being clickable, which is what a widget's `.overflow(Overflow::Clip | Hidden | Scroll)` means
  (`Base::cuts_children`).

A widget's own rect is tested **after** its children, and descent does not require the parent to
contain the point: a [`Select`](#select)'s option list is a child placed outside the trigger it
belongs to, and it is still the thing under the cursor.

A widget whose input surface is not its layout box says so with **`hit_bounds() -> Option<Rectangle>`**
— a [`ContextMenu`](#menus--menuitem-menu-contextmenu) or [`CommandPalette`](#commandpalette) reports the panel it draws;
a closed [`Overlay`](#overlay) returns `None`, which takes its whole subtree out of the pointer's
reach while leaving it laid out. It is the input twin of `damage_bounds`, for the same reason: what
a widget draws, what it damages and where it can be clicked are three questions.

> These two are still here, and are meant to go: a floating widget should *place* itself
> (bake its offset into its own bounds) rather than describe a second rect. The first attempt at
> that overwrote `base.bounds` in `on_layout`, which fights every other reader of bounds — paint,
> damage, placement — and produced ghosting and stray hit targets. Doing it properly means the
> floating panels become **real placed children**, which is not built yet.

#### Capture

**A widget that consumes a `PointerDown` captures the pointer**: every move, and the release, come
to it wherever the cursor goes, until the button is up. That is what a scrollbar thumb, a slider and
a rubber-band selection need, and it is why gating a release on position welds a thumb to the
cursor. The click that press turns into is delivered to the capture holder too, which is what makes
"one control, one click target" a framework rule rather than something each control arranges by
swallowing events from its own content.

#### `Handled` — the answer every widget gives, and what it costs

`Handled::Yes` is the only lever a widget has over the walk, and it does more than it looks like.

**If you know the DOM:** `Yes` from `on_event_capture` is `stopPropagation()` in a capture listener
(nothing below sees it); `Yes` from `on_event` is the same in a bubble listener (no ancestor sees
it). But the DOM splits "nobody else handles this" from "and the built-in behaviour must not run";
here there is **one** answer and `Yes` means both — closer to jQuery's `return false`. A `Base`
handler says it by name: `cx.stop_propagation()`.

**A third meaning the DOM has no equivalent for: the host reads it.** `dispatch` returns the
accumulated answer, and heca uses it to decide whether the input *also* belongs to what sits behind
the tree — the terminal. `No` on a wheel is what lets the pane scroll instead of the sidebar; `No`
on a right press is what lets the context menu open. `Yes` is not private: it tells the application
the input is spent.

> **Claim what you act on, and nothing else.** An overlay once returned `Yes` for every key it was
> offered, including ones it ignored. `q` — catalogued, and bound to `close_overlay` in the `layer` floor —
> did nothing at all while a layer was up, because the layer swallowed it before the host could
> resolve it.

**`Yes` on a `PointerDown` stops the press, and only the press** — the control's composed content
never sees it, so it starts no press of its own. Everything after it is a DOM event as a browser
sends it:

1. **the moves and the release** come back to where the press began, wherever the cursor goes (the
   DOM's `setPointerCapture`, without asking for it), and rise through the widgets around it;
2. **the click, the double and triple click** are aimed at the deepest widget under the cursor and
   rise, as a click on a `<span>` inside a `<button>` does — and the **first control that uses one
   takes it** (it listens to that kind and is usable): a control around it listening to the same
   kind is not run for it, while containers that are not controls hear it all the way up.

That is what lets a row hold its own buttons and fields: the button inside a clickable row uses its
click and the row does not, a field keeps its double click to select a word, and a click in the
field is the row's while it still puts the keyboard in the field.

A control does not write the stop by hand: the router reads `is_one_click_target(widget)` — a
control that takes its whole press and is a Tab stop — and stops the press, **for the primary button
only**. Nine widgets wrote the claim themselves once and all nine claimed *every* button — which is how a right-click on a list row reached nothing while
the same click on empty space opened a menu.

| Situation | Answer |
|---|---|
| I acted on this event | `Yes` |
| I looked and it is not mine | `No` — including from capture, which just means "I looked, carry on" |
| I observed it and others should still get it (a modifier broadcast, a hover cue) | `No` |
| I am a container and my child should decide | `No` — you forward nothing; the framework already walked there |

**Events whose answer is ignored:** `PointerEnter`/`PointerLeave` (leaving is an announcement — a
widget must not be able to veto its neighbour's), `PointerDownOutside` (the press belongs to
whatever it landed on), and `after_subtree`.

#### Choosing a hook

**Capture** for something you take *away* from your subtree: a press that must not reach composed
content, a swallow, or state that must be current before anything below is hit-tested. Capture
returning `Handled::No` is normal — it means "I looked, carry on".

**Bubble** (`on_event`) for what you do with what nobody below wanted. This is also where a widget's
own behaviour belongs, so an [`EventExt`](#what-every-widget-gets) handler registered on
it gets first refusal.

**`after_subtree(ev, handled)`** for a container that **watches what its own subtree did**, whether
or not something in there consumed the event: an [`ItemGroup`](#itemgroup) reports a toggle when the
header row inside it flips `expanded`, and the header consuming that click is the normal case.
Before it existed, those containers took over the whole child walk to get the same observation —
which made every event kind depend on that container forwarding it correctly, forever.

**There are no exceptions left.** `Select`, `Dialog`, `Overlay`, `CommandPalette`, `ContextMenu` and
`FocusScope` each used to declare `routes_own_subtree` and walk their own children for the events
that have no position to route by. That predicate is **gone**: keys route by focus,
which is the same statement said in the vocabulary the rest of the framework already used, so there
is nothing left for those widgets to gate. **No container forwards any event any more.**
`tests/pointer_delivery.rs` mounts a probe inside each container and fails if a pointer kind goes
missing; `tests/pointer_routing/` holds the resolution itself to the rules above.

### The keyboard — delivery follows focus

`Event::Key`, `Event::TextInput` and `Event::Widget` carry no position, so the framework routes them
by the only other thing that says where input is aimed: **`Base::focused`**.

- **The target is the deepest focused widget.** Capture runs from the root down its ancestor chain,
  then handlers and `on_event` run back up — the same target-and-bubble walk the pointer uses.
- **A key or typed text bubbles up from the focused widget, and never goes down into its
  children** — the DOM's rule: the browser does not hand a key to the children of
  `document.activeElement` either. This is what stops the first row in a list eating an Enter meant
  for the row the cursor is on; seven widgets used to patch that by hand, six of them by forgetting
  to.
- **A `Widget` intent enters the focused region.** An intent is not a key — it is what a key
  *resolved to*, a capability named out loud (`ScrollPageDown`, `Dismiss`). It is addressed to the
  focused region, so that subtree is walked and whichever widget owns the capability answers, and a
  host sends one intent without knowing where any of them sits.
- **Nothing focused, nothing delivered.** A keyboard event with no owner belongs to no widget.

A surface that wants keys must **hold focus**, which it already had to do to draw a focus ring:

| widget | how it says the keyboard is here |
|---|---|
| `Input`, `Button`, `Row`, `Choice`, `Tabs`, `Terminal` | ordinary focus — a **click** (the router focuses the deepest focusable under the press, in every tree, with nothing declared) or Tab |
| `Overlay`, `ContextMenu`, `CommandPalette` | **follow** their open signal into `Base::focused` (`Base::follow_focus_modal`): open *is* focused, and closing gives the keyboard back to whoever held it |
| `Select` | opening the list focuses it |
| `Dialog` | its own `FocusManager` focuses a field or button, so text reaches the field and the dialog hears what the field declined on the way back up |
| `FocusScope` | holds nothing itself; draws its ring while the keyboard is **anywhere inside it** (`contains_keyboard`, CSS `:focus-within`). A host moves the keyboard into a named region with `focus_scope` (and out with `release_scope`), and `replace_child` rebuilds a subtree without moving it — host-only, because they take a name or a place |
| `CardGrid` | focusable in its constructor — it moves a cursor with the keyboard |

**`focused` means one thing: the widget the keyboard is aimed at** — `document.activeElement`, **one
per tree**. It is written in one place, `Base::focus(visible)` / `Base::blur()`; a surface whose focus
a host decides calls `base.follow_focus(signal)` (a region: a dock) or `follow_focus_modal(signal)`
(a surface that opens over the page) and keeps its **own** flag, catching up with the signal once a
frame and whenever a key is about to be delivered. It never *is* the host's signal: that made "this
is open" and "the keyboard is here" one value, and a click that blurred the widget would have closed
it. `heca/tests/focus_door.rs` fails on any other writer.

**A widget cannot blur another — it holds no tree — so it *claims*, and `settle` makes it true.** The
router settles before it delivers a key or a press, and a host calls `settle_focus(root)` once a
frame. The rules are the browser's:

- a claim takes the keyboard and **the previous holder lets go**;
- a **region** whose signal turns true takes it *unless something inside already has it* (a dock
  told it holds the keyboard does not steal it from the terminal you just clicked in), and when it
  lets go it remembers what inside held the keyboard, so taking it again goes back there;
- a **modal** remembers who held the keyboard when it opened and **gives it back when it closes** —
  if the keyboard was still its own to give.

`FocusManager` keeps no position of its own, so a click, a surface opening and Tab never disagree
about where the keyboard is. A host asks the tree where it is (`keyboard_owner`: the path, the named
region it is in, whether a surface above the page holds it) instead of keeping a second record.

**A press focuses the deepest focusable under it.** Nothing to declare: place a focusable widget
anywhere and clicking it gives it the keyboard (no ring — it was the mouse), the way clicking an
`<input>` does. A press on nothing focusable changes nothing; a press inside the widget that already
holds the keyboard changes nothing and is not told it gained focus again; otherwise the widget that
held it lets go. There is no `.focus_on_press()` and no trapped variant.

Three predicates paid for this before: `takes_raw_keys` ("I take keys without being focused"),
`takes_text_input` ("I may claim typed text") and `routes_own_subtree`. All three were questions a
widget had to answer *about itself* so the framework could route correctly — and each had a wrong
answer that failed silently. `ContextMenu` answered "I take raw keys" and ended its match with
`_ => Handled::Yes`, which ate `Event::TextInput`; because a host offers text before it resolves the
key, **every quick-pick letter in every menu did nothing** while the suite stayed green.

> **Surfaces:** build one kind of pointer event — `Event::Raw(RawPointer)` — with the **button**
> and the **modifiers** on it, and send it to every tree you mount. Send
> `Event::pointer_cancelled()` when the pointer leaves the window, or hover survives the cursor
> going elsewhere. For the keyboard, hand the whole press to **`Keymap::deliver_press(&KeyPress, deliver)`**
> and write none of the order yourself: it sends the committed text, then the key, then the intents
> the key resolves to. heca's app and its showcase each wrote that sequence out privately, and the
> showcase's copy had no text step at all — so the identical `CommandPalette` typed in one surface
> and was deaf in the other, with nothing wrong to look at in either. **A component author never
> meets any of this**: they mount a widget in a surface and type into it.

### Following the cursor

A widget can say it is the current one, and **every `ScrollRegion` it is ever placed inside brings it
into view** — no `ensure_visible` call at any host:

```rust
// in MyRow's constructor: the navigation cursor is "the current one" for this list
let base = Base::new().reveal_while(nav);
```

The default is keyboard focus, which is what browsers do. [`Row`](#row),
[`MarkerGroup`](#markergroup), [`DockFrame`](#dockframe) and `Choice` add their nav cursor
(`Base::reveal_while`), which is what makes the app's keyboard-driven sidebar scroll to follow; a
field's caret adds the field's focus. `.reveal_when(by_keyboard)`, on every widget, stops the
follow while the mouse moved the cursor (below).

It follows the selection **without fighting the wheel**: the region remembers the target's *natural*
(unscrolled) position, which changes when the selection moves and stays put when you scroll by hand.
So it comes to the cursor once, then leaves you alone until the cursor moves. A viewport resize
keeps the cursor visible while following is active.

The region remembers all outstanding reveal requests. Releasing a field's focus therefore does
not reactivate an unchanged navigation marker elsewhere in the tree. After explicit scrolling,
layout reflow and viewport resize do not pull the view back; a new navigation target or typing
resumes following. Resize still clamps the offset to the available content.

#### The reveal follows the keyboard, never the pointer

**Pointing at something never scrolls it.** A reveal exists to bring into view what the user cannot
see — the keyboard's case, where the cursor can move off-screen. What the mouse is on is visible by
definition, and scrolling it moves it out from under the mouse that asked.

#### `CardGrid` — described

A picker surface — a map, a chooser, a palette of tiles — is a `CardGrid`. **Each child is one card:
any kind, any subtree.** There is no card type to conform to.

```rust
ViewNode::new(WidgetId::CardGrid)
    .on("activate", Intent::new("docker.open"))     // the chosen card's key arrives as `key`
    .on("move", Intent::new("docker.preview"))      // optional: every cursor move
    .on("dismiss", Intent::new("docker.close"))     // optional: Escape
    .child(
        ViewNode::new(WidgetId::Surface)
            .key("nginx")                            // optional — see the `key` rule above
            .child(ViewNode::new(WidgetId::Icon).prop("icon", "container"))
            .child(ViewNode::new(WidgetId::Label).text("nginx")),
    )
```

Arrow keys move the cursor, hovering moves it, Enter activates, Escape dismisses — none of it
declared. **Each child is its own column, laid out left to right**, so ←/→ walk the cards in the
order you see them; a grid of several rows is built natively, with one `row(..)` call per row.

The card's own `key` is what activation hands back, so a plugin gets its own vocabulary (`"nginx"`,
never an index). **A card that declares none is named by what it reads as** — the same
accessible-name algorithm the rest of the library uses (`Component::text_summary`), so an
`Icon` + `Label("nginx")` card comes back as `"nginx"` with nothing wired. Two cards that read the
same are still two cards, indexed exactly as anonymous widgets are elsewhere: `nginx`, `nginx[1]`.
Declare a `key` when the name must outlive a change of wording — a derived name moves when the
text does.

⚠️ **The lit card is not something a description wires.** Natively a caller hands the grid each
card's own state signal (`GridCell::new(key, card.nav_state())`), which a description cannot express
— it has no way to name another node's signal. The realizer builds **both** the card and the cell,
so it makes that connection itself. That is why a `CardGrid` can be described: no description
ever has to name a signal. (A described `ScrollBar` names none either — its offset crosses as the
`value`, see [Controlled and uncontrolled values](#controlled-and-uncontrolled-values).)

**A dock's cursor is lit the same way, by key.** `select_key_in_scope(root, scope, key)` finds the
region named `scope` and, inside it only, selects the node whose `key` is `key` and clears every
other keyed node (`None` clears them all) — a `Row`, a `MarkerGroup` or a `DockFrame` answers;
anything else ignores it. heca calls it every frame for each dock that moves a cursor, with the
cursor it keeps for that dock, so a row in a dock — heca's or an extension's — declares only its
`.key(..)`:

```rust
// An extension's dock row: the cursor outline needs nothing more than the key.
Row::new().key(room.id.clone()).child(Label::new(&room.title))
```

A list whose cursor only the keyboard moves needs nothing. One whose cursor **also follows the
mouse** says `.reveal_when(by_keyboard)` once, on itself — true while the keyboard moved the cursor,
false while the mouse did — and **everything inside inherits it**, whoever built the rows (as CSS
inherits `color`). [`CardGrid`](#cardgrid--described) and `Select` say it themselves, so their cards
and options need nothing:

```rust
Flex::column().reveal_when(by_keyboard).child(rows)   // one line for the whole list
```

Without it the three correct behaviours compose into a wrong one: hover moves the cursor → the
cursor card asks to be visible → the region centres it → the card slides out from under the pointer,
possibly onto another card, which slides again.

<!-- props:CardGrid — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | An empty grid. |
| `.row(columns, layout)` | Add a row of cards, laid out left to right by `layout`. |
| `.row_cursor(lit)` | Bind a signal lit while the cursor is anywhere in the row just added. |
| `.selected(key)` | Start the cursor on the card with this key, if it is present. |

<!-- /props:CardGrid -->

### Builder traits

Widgets opt into builder methods by implementing the marker trait (zero boilerplate). All
return `Self` for chaining.

**`LayoutExt`** (arrangement — most widgets):

| Method | Effect |
|--------|--------|
| `.direction(Direction)` | Main axis — `Row`, `Column`, or `RowReverse` / `ColumnReverse` (CSS `row-reverse` / `column-reverse`): laid out from the end, while the children's order — Tab order, reading order — stays the written one. Also read from a keyword: `"row-reverse"`. |
| `.gap(..)` | **Space between children** — a number (pixels) **or** a step of the theme's spacing scale: `.gap(8)`, `.gap(Spacing::S2)`, `.gap("2")`, `.gap("8px")`. In a string a bare number is a step and pixels carry their unit. **Prefer the step**: a theme retunes it, while a pixel gap is a space nobody can retune. |
| `.justify(Justify)` | Main-axis distribution (`Start`/`Center`/`End`/`SpaceBetween`/`SpaceAround`). Also a value that changes (`move \|\| ..`), followed in place. |
| `.align(Align)` | Cross-axis alignment of the **children** (`Start`/`Center`/`End`/`Stretch`). Also a value that changes, followed in place. In a `Row` that is vertical; in a `Column`, horizontal; in a [`Grid`](#grid), it is how items sit **vertically inside their cells**. |
| `.align_self(Align)` | Cross-axis alignment of **this** widget in its parent (CSS `align-self`), overriding the parent's `.align()` for it alone. `Align::Start` keeps an `Auto`-sized widget **hugging its content** instead of stretching to fill the parent — which is what the default `Stretch` would otherwise do (see [`Select`](#select), sized to its widest option). |
| `.justify_items(Align)` | **Grid only** — how the items sit **horizontally inside their cells** (CSS `justify-items`). Not the same as `.justify()`, which on a grid distributes the whole *track set*. |
| `.justify_self(Align)` | **Grid only** — horizontal placement of **this** item in its own cell, overriding the grid's `.justify_items()`. |
| `.padding(..)` | Inner padding, all sides — a number or a step, as [`gap`](#builder-traits). |
| `.padding_x(..)` / `.padding_y(..)` | One axis — left+right, top+bottom. Either kind, or one that changes (`move \|\| Space::from(indent.get())`), followed in place. A `.padding(..)` written after it wins and stops the following. |
| `.padding_xy(x, y)` | Both axes at once. Either kind, each. |
| `.padding_left/right/top/bottom(f32)` | **One side**, overriding the axis and the uniform value (side → axis → uniform, the same cascade as the per-side margins). Use it to reserve space along a single edge without moving the opposite one — a [`ScrollRegion`](#scrollregion) keeping content clear of its scrollbar is the case that asked for it. Also settable from a description, for free: the declarative property surface *is* `Layout`'s own fields. |
| `.width(..)` / `.height(..)` / `.min_*` / `.max_*` | **Any spelling a size is written in** — see the table below. **Set neither width nor height and the widget fills its parent across the cross axis**, exactly as CSS `align-items: stretch` does, so a panel with no width in a 600px column is 600px wide and `.width(Length::FULL)` on a child that already fills says nothing; leave it off. |
| `.aspect_ratio(f32)` | Preferred **width / height**, shared by every widget. Used when a dimension is automatic; two explicit dimensions win. Invalid or non-positive values remove the preference. Images use their natural ratio when this is unset. |
| `.flex(f32)` | **CSS `flex: <n>` — take `n` parts of the room the parent has to give**, whatever this widget holds. `1.0` beside `3.0` is a quarter and three quarters; `0.0` is as big as its content. Runs along the parent's direction (height in a column, width in a row). Does nothing in a [`Grid`](#grid), whose tracks size its cells. Said by the child, so a child added later brings its own part. **The one to reach for** when children should split a box — full reference: [`layout.md` → Shares](layout.md#shares). Declarative: the `flex` property. |
| `.order(..)` | **CSS `order` — where this child is laid out among its siblings.** Lower first; ties, and siblings that say nothing (`0`), keep the order they were added. A number or a list: `.order(-1)`, `.order([0, 5])` to land between siblings at `0` and `1` you do not own. Visual only — paint, Tab and the picker keep the tree's order. In a `Grid`, a child placed with `.row`/`.column`/`.area` stays put. Full reference: [`layout.md` → Order](layout.md#order). Declarative: the `order` property. |
| `.grow(f32)` | CSS `flex-grow` **alone** — a share of what is **left over** after every child took its content. Children holding different amounts never land in their ratio (2:1 comes out 606/294 in 900px), so for "n parts" use `.flex(n)`. Keep `grow` for a spacer that pushes its siblings apart. "A share of the widest sibling" is neither: it is a **percentage against one denominator**. |
| `.disabled(bool)` | Dim + make inert + drop from focus order. |
| `.tab_index(i32)` | Explicit Tab order; indexed widgets visited first, ascending. |

#### Writing a size — one vocabulary, native and described alike

Every sizing builder takes `impl Into<Length>`, so a size is written the way it is said. **Name a
step**: a theme retunes it; a number of pixels nobody can retune.

```rust
.width(Size::S6)         .width("6")       // step 6 of the spacing scale: 24 px
.width(Size::Container(Container::Xl))     // a container step, "xl": 576 px
.width("200px")                            // pixels, written with their unit
.width(200)              .width(200.0)     // pixels — a number, not a string
.width("50%")                              // a fraction of the parent
.min_width("22em")                        // multiples of the resolved font
.width("auto")                             // sized by content and flex rules
.width(Length::HALF)                       // FULL / HALF / THIRD / QUARTER
// …and nothing at all                     // already fills the parent
```

| written | means |
|---|---|
| `Size::S6` / `"6"` / `"xl"` | a step of size — the spacing scale up to 384 px, a container width beyond — read from the theme at every layout |
| `"200px"` / `200` / `200.0` | logical pixels |
| `"200"` | **an error that names the steps**: in a string a bare number is a step, and there is no step 200 — the same rule a space follows (`.gap("8")` is step 8). Write `"200px"` for pixels |
| `"50%"` | a fraction of the parent |
| `"22em"` | multiples of the widget's resolved font, including its size variant |
| `"auto"` | sized by content and flex rules |
| `Length::FULL` / `HALF` / `THIRD` / `QUARTER` | the same fractions, with no number to mistype |
| *nothing* | fills the parent across the cross axis — CSS `align-items: stretch` |

Every size builder — `width`, `height`, `min_width`, `min_height`, `max_width`, `max_height` —
takes these spellings **or a value that changes** (a `Signal<Length>`, a `Memo`, a function
reading signals), followed by the next layout: `.min_width(narrowest)`.

**There is exactly one parser** (`Length: FromStr`), and `Deserialize` calls it — so a call site,
a plugin's description, an RPC message and `config.toml` can never come to disagree about what
`"50%"` means. Held by `the_wire_and_a_call_site_read_a_size_through_the_same_parser`.

`em` is resolved again on every layout, so font and size changes do not freeze a pixel value into
the authored style. It works on dimensions, min/max limits, flex basis, placement and individual
margins. Both native and SDK authoring use the same spelling:

```rust
use heca_grid_ui::builders::LayoutExt;
let native = heca_grid_ui::widgets::Flex::column().min_width("22em");

use heca_view::build::{Style, VStack};
let described = VStack::new().min_width("22em");
```

The serialized property is `"min_width": "22em"`. Minimum and maximum retain CSS precedence:
an explicit minimum wins if it exceeds the maximum. A shrinkable preferred baseline belongs in
`basis`, rather than an absolute minimum.

⚠️ **`"50"` is fifty pixels, not half** — exactly as in CSS. The `%` is what makes it a fraction.

⚠️ **`Length::Percent` takes a fraction, `0.0..=1.0`, not a 0–100 percentage.** Half is
`Percent(0.5)`; `Percent(50.0)` is fifty times the parent and nothing warns you. The fraction is
taffy's convention underneath and `"50%"` is the human spelling, so `Percent(0.5)` serializes to
`"50%"` and parses back from it. **Prefer `"50%"` or `Length::HALF` at a call site** and let the
variant stay inside the library, where the convention is consistent.

⚠️ **A string nobody can read becomes `Auto`, it does not panic** — the same rule the grid's track
vocabulary follows, because these spellings arrive from a plugin and from config as well as from
Rust: a typo costs its author a differently-sized box rather than taking the host down. Use
`"…".parse::<Length>()` when you want to be told instead.

<a id="writing-a-space"></a>
#### Writing a space — one vocabulary, native and described alike

Every spacing builder takes `impl Into<Space>`, so a space is written the way it is said:

```rust
.gap(Spacing::S2)                          // a step of the spacing scale, typed: prefer this
.gap("2")                                  // the same step, as a described tree writes it (8 px)
.gap("8px")                                // pixels carry their unit in a string
.gap(8)                  .gap(8.0)         // pixels as a number — flagged by the syntax check in widget code
```

The builders, all of which take either kind:

| Builder | Sets |
|---|---|
| `.gap(..)` | Space **between** children. |
| `.padding(..)` | Space **inside** the box, every side. |
| `.padding_x(..)` / `.padding_y(..)` / `.padding_xy(x, y)` | Inside, per axis. |
| `.padding_left/right/top/bottom(..)` | Inside, one side — overrides its axis and the uniform value. |
| `.margin(..)` | Space **outside** the box, every side. |
| `.margin_x(..)` / `.margin_y(..)` | Outside, per axis. |

| written | means |
|---|---|
| `8` / `8.0` / `"8px"` | logical pixels. A string without `px` is always a step: `"8"` is step 8 (32 px), never 8 px |
| `"2"` / `Spacing::S2` | a step of Tailwind's spacing scale — `0` / `px` / `0.5` / `1` / `1.5` / `2` / `2.5` … `96` ([Design system](design-system.md)) |

**Name the step.** A step is the theme's: a theme that wants a denser or an airier look changes the
step and every gap and padding follows. A number written in a widget is a space nobody can retune.
Every step and its default is in the [Design system](design-system.md).

`px` is one pixel — the air between lines that belong to **one block**, such as the lines of text
in a card. It is too thin to separate two bordered controls, so a [`ButtonGroup`](#buttongroup)
keeps `"1"` (4 px) between its buttons' frames: a destructive button's outline does not sit
against its neighbour.

Use the steps to **group**, which is what they are for: a tight `Spacing::S1` inside a
label-and-control couple, a roomier `Spacing::S3` between couples. That is a form layout with no
arithmetic and no new widget. A spelling that is no step is told, never a silent zero.

**There is exactly one parser** (`Space: FromStr`), and `Deserialize` calls it — so a call site, a
plugin's description, an RPC message and `config.toml` can never come to disagree about what
`"2"` means. The same arrangement `Length` has, for the same reason.

**Pixels are produced in exactly one place** — `Space::resolve(font)`, reached from the four
padding-cascade accessors and from `to_taffy(font)`, which is why those take a font. Nothing else
can: a step is meaningless without knowing the font it is a fraction of.

⚠️ **A step is rounded to a whole pixel, and that is what makes air look even.** `Xs` is a quarter
of the font, so it lands on halves at most sizes — and the two sides of a boundary between siblings
then round in opposite directions. Percentage-sized siblings put their air in padding rather than a
gap (a gap is added *outside* a percentage and overflows it), so every boundary in such a row is
made of two paddings: half a pixel each side produced gaps of 6, 7 and 8 where all of them should
have been 7. Measured across fourteen equal columns of the exposé.

⚠️ **The authored value survives layout.** Resolving a step does not consume it, so a font, theme
or zoom change re-resolves from the step rather than from a number baked in on the first pass. The
old code copied the resolved pixels back over the authored field, which is exactly the bug that
made spacing stop following the font. Held by `resolving_a_step_does_not_consume_it`.

⚠️ **A string nobody can read becomes no space at all, it does not panic** — the same rule
`Length` and the grid's track vocabulary follow, because these spellings arrive from a plugin and
from config as well as from Rust. Use `"…".parse::<Space>()` when you want to be told instead.

**It used to be two builders per property** — a px `.gap(8.0)` beside a `.gap_spacing(Spacing::S2)`,
and `.padding(6.0)` beside `.pad_all` / `.pad_x` / `.pad_y`. Two paths over one property, inside the
library itself, and the counts showed what that costs: `.gap` was used 112 times against
`.gap_spacing`'s 8, while the docs said *prefer the token*. Advice loses to whichever name is
shorter and more obvious. One builder is what makes the advice land.

Described trees say it the same way — see [Spaces on the wire](#spaces-on-the-wire).

**`StyleExt`** (visual decoration — *surfaces only*: `Surface`, `Card`, `Button`):

| Method | Effect |
|--------|--------|
| `.background(Color)` | Fill. |
| `.border(Color, width: f32)` | Outline. |
| `.glow(Color)` | Neon outer glow (default falloff). |
| `.glow_with(Color, radius: f32, intensity: f32)` | Glow with explicit falloff. |
| `.radius(impl Into<RadiusToken>)` | Its corner (CSS `border-radius`): a step (`Radius::Md`, `"md"`), the pill (`Radius::Full`, `"full"` — half its box), a theme measure (`RadiusToken::CONTROL`, `"control_radius"`; `measure!(border_radius)`, `"border_radius"`) or pixels. Resolved at paint by `Base::corner`; the framework cuts, flashes, dims and rings the widget with it. |
| `.font_size(TextSize::Sm)` | The text size, as a text step of the base UI font (or pixels, to pin one). See [Font sizing](#font-sizing). |

> Layout-only `Flex` deliberately does **not** implement `StyleExt` — wrap content in a
> `Surface`/`Card` to give it a background.

<a id="accent"></a>
#### Overriding the accent — for a widget and everything inside it

`.accent(Color)` — on **any** widget, from `ToneExt`.

```rust
Surface::new().accent(theme.colors.danger)   // this card is a danger card
    .child(Button::from("Delete"))            // …and this follows, without being told
```

**The theme is always first.** Set nothing and every widget reads the theme's accent, which is what
almost everything should do. The order is:

| | |
|---|---|
| 1 | the widget's **own** `.accent(..)` |
| 2 | the nearest **ancestor** that set one |
| 3 | the **theme** |

So it is an override on top of the theme, exactly like `background`, `border` and `glow` — not a
second source of colour. Read back with `PaintCx::accent()`, which applies that whole order;
applied to the subtree by `paint_child`, so no widget opts in and none can forget.

**What it reaches**: a control's own chrome — focus rings, hover and press fills, selected washes,
scrollbar thumbs, a caret. Everything that would otherwise be the theme accent.

⚠️ **It does not redefine a declared meaning.** `Badge::accent`, `Alert::info`, `ToastSeverity::Info`
and a destructive `Button` keep the colour their variant *names* — what the author said the thing
IS, which a container does not get to restyle. A `Delete` inside a warning-toned panel is still a
`Delete`.

⚠️ **`accent` is spelled twice on `Badge` and `BadgeButton`, meaning different things.**
`Badge::accent("3")` *constructs* the accent-coloured variant; `.accent(colour)` *overrides* the
hue. A meaning and a value — told apart by their arguments, and by this note.

⚠️ **A literal colour does not follow a theme reload**, the trade every colour override makes. Pass
a colour read from the theme as you build, and rewrite it when the theme changes — which is what a
pane does every frame.

**Why it exists.** A subtree needing its own accent used to get one by being painted under a *copy
of the theme* with the accent swapped. That forces a separate paint call per subtree, which is what
stopped any container from painting its own children — the reason a column could not own the panes
inside it. Inherited instead, painting is one walk for everything.

Not to be confused with `.hint_tone(Tone)`, which declares what a **keycap means**
(`accent`/`muted`/`warning`/`success`/`danger`) and lets the theme pick its colour, or
`.hint_color(Color)`, which sets a keycap's colour outright.

<a id="content-tone"></a>
#### The colour of the text inside — `content_tone`

`.content_tone(Tone)` — on **any** widget, from `ToneExt`. CSS's inherited `color`, named by
meaning (`Tone::Accent`/`Muted`/`Warning`/`Success`/`Danger`) because a widget has no theme until
paint:

```rust
Flex::column().content_tone(Tone::Danger)
    .child(Label::new("This cannot be undone."))   // …danger-coloured, without being told
```

Every text or glyph inside without a colour of its own (`Label`, `Icon`) follows it; one with its
own `.color(..)` keeps it, and a control that colours its own content (a `Button`, a selected
`Choice`) keeps its own. Applied to the subtree by `paint_child`, beside the accent, so nothing
opts in. `Dialog::danger(true)` is built on it.

For changing state, `.content_tone(..)` also takes a value that changes — a
`Signal<Option<Tone>>`, a `Memo` or a function reading signals — and follows it without rebuilding
the subtree. `None` restores the surrounding colour. The current
theme resolves the tone on each paint, including after a theme reload.

<a id="what-every-widget-gets"></a>
**What every widget gets** — one builder trait per subject, each implemented for every
`Component`, so nothing opts in and the prelude brings them all:

| Trait | What it says about a widget |
|---|---|
| `EventExt` | what happens to it — `on_click`, `on_key_down`, `on(kind, f)`, `on_drop`, `on_action`, … |
| `DragExt` | what it does in a drag — `draggable`, `draggable_as`, `drag_chip`, `drop_target`, `accepts`, `accepts_beside`. `draggable_as`, `accepts` and `accepts_beside` take an `Option` too (`IntoName` / `IntoNames`): `None` leaves the widget as it was, so a row that is only sometimes dragged or dropped on needs no branch. `on_drop` takes a closure only — a closure behind an `Option` could not infer its parameter — and needs none: a widget that is not a drop target never hears a drop. |
| `MenuExt` | the menu a right-click opens — `context_menu` |
| `TooltipExt` | the tooltip under the pointer — `tooltip`, `tooltip_side`, `tooltip_delay`, … |
| `HintExt` | the letter it wears while a pick is open — `hintable`, `on_hint`, `hint_placement`, … |
| `IdentityExt` | who it is — `key`, `scope_key`, `on_props` |
| `PresenceExt` | whether and how it is there — `hidden`, `visible`, `lock`, `cursor`, … |
| `ToneExt` | the hue it reads in — `accent`, `content_tone` |

The traits that only fit some widgets stay separate, enforced by the type system: `StyleExt` is
surfaces only, `Parent` is containers only.

**One spelling, one argument, every kind.** A handler takes an `&mut EventCx` carrying the event
**and** the one lever over the walk, and `.on(kind, f)` is that same function with the kind as a
parameter — not a different API:

```rust
let row = Row::new()
    .child(Label::new("pane-1"))
    .on_click(|e| { e.stop_propagation(); select(); })  // mine
    .on_right_click(|e| open_menu_at(e.pos()))          // watched, not claimed
    .on_key(|e| { let _ = e.event(); });                // keys, same shape
```

`EventCx` answers `event()`, `pointer()`, `drag()`, `pos()`, `modifiers()` — and
`stop_propagation()`.

> **Nothing is consumed for you** (the DOM's rule). The named builders
> used to consume the event whether or not you wanted it, so anything that needed to *watch* a click
> without claiming it had to drop to the differently-shaped `.on(kind, |cx| …)`, which was the only
> form able to say `stop_propagation`. Two spellings over one input; now there is one. **A handler
> that used to rely on the implicit claim must now say `e.stop_propagation()`.**

| Method | Effect |
|--------|--------|
| `.on_click(f)` / `.on_double_click(f)` / `.on_triple_click(f)` | A left click on this widget (or a descendant that did not take it). |
| `.on_right_click(f)` / `.on_middle_click(f)` | The same for those buttons. This is the whole of "a widget can have its own menu": it hears the click, on itself, with the position. |
| `.on_pointer_down(f)` / `.on_pointer_up(f)` / `.on_pointer_move(f)` | The raw halves of a gesture. Stopping propagation on a `pointer_down` **captures the pointer** until the release. |
| `.on_pointer_enter(f)` / `.on_pointer_leave(f)` | Hover transitions. Several widgets on one path enter together, so claiming one is almost always wrong. |
| `.on_scroll(f)` | The wheel over this widget. Stop propagation to keep it from also scrolling whatever contains this widget. |
| `.on_edge_scroll(f)` | **A drag this widget holds is past its edge** — every frame, even with the mouse still. `ev.pointer().delta_pixels` is how far to scroll this frame (negative above/left, positive below/right), faster the further outside, up to `[settings] edge_scroll_speed` at `edge_scroll_distance` away. The widget converts the pixels into its own unit. Needs the widget to hold the pointer: a consumed press, or `ev.capture_pointer()`. |
| `ev.capture_pointer()` | Called in a `PointerDown` handler: **keep the pointer until the button is up without taking the press** (the browser's `setPointerCapture`). Every move, the release and `EdgeScroll` come to this widget wherever the pointer goes, and the press still reaches the window's own gestures. |
| `.on_pointer_down_outside(f)` | A press landed somewhere else — how a popup closes itself. |
| `.on_hint(f)` | **What a pick does to this widget, when that differs from acting on it** — the override, on every widget. Fires in the **target phase only**; listen with `.on(EventKind::Hint, …)` to watch picks from your children instead. Takes an `Option` too: `None` declares nothing, so `.on_hint(pick)` needs no branch when a row only sometimes has a pick. |
| `.on_key(f)` / `.on_text_input(f)` | A key, or committed text, that reached this widget — it holds the keyboard, or contains what does. Intercepting a shortcut or a quick-pick letter is the same one line as intercepting a click. |
| `.on_focus_gained(f)` / `.on_focus_lost(f)` | Keyboard focus arrived or left. (Named this way because `Component::on_focus` is the widget's own hook for the same moment.) |
| `.on_drag_start(f)` / `.on_drag(f)` / `.on_drag_end(f)` | The drag this widget is the source of. |
| `.on_drag_enter(f)` / `.on_drag_over(f)` / `.on_drag_leave(f)` / `.on_drop(f)` | A drag over this drop target; `DragEvent::side` says where in it — before or after in **list order**, whichever way the list runs. |
| `.value(kind, f)` | The general form the rest are sugar over. |
| `ev.click_part("area")` | Called in a click handler: **click this widget's part in that grid area too** — the DOM's `label.control.click()`. A checkbox row clicks its box when its label is clicked; the part is focused and clicked through the library (its flash, its listener). Nothing happens when a control on the way already used the click, and a forwarded click that comes back is refused with a message. A missing part is a defect, said in debug builds and logged in release. |

**Lifecycle hooks do not belong in this event table.** A parent can attach a click handler
to a child, but it cannot attach a mount, unmount, appear or disappear handler. Declare hooks in
`#[heca_grid_ui::lifecycle] impl MyType { … }` on the type that owns the behaviour; the runtime
invokes them. A reader created in `on_mount` survives hiding, but stops when its instance
leaves the tree. To act on a live value, declare `cx.effect(&self.file, Initial::Run, handler)`
in the owner's `on_mount`; use `Initial::Skip` for changes only. This is not a `ViewNode`
event. See [Lifecycle](lifecycle.md#reacting-to-a-value-while-mounted) for timing and examples.

Moving a mounted widget under another parent is a
[named window event](lifecycle.md#a-move-keeps-the-component), not a widget listener builder.
In its own `on_mount`, a window component can subscribe with `cx.on("component.parent.changed", handler)`.

**`is_one_click_target(widget)`** — the **primary press lands on it, not on the content it
composes**, and the router applies it during capture. Read, never written: a control
(declared in its constructor, `Base::new().control(true)`) that takes its whole press
(`Base::whole_press`, `false` for a `Toast`, whose own buttons take theirs) and is a Tab stop is one. A `Button` is a stop from the
start (`Base::tab_stop(true)`), so it owns its press as a `<button>` does; a `Row`, `Choice`,
`Toggle`, `IconButton`, `BadgeButton`, `RailCell` or checkbox box becomes one when a click is wired,
and a row with nothing wired lets its children take their press. It claims the **left** button only — every other button carries on to whatever answers it, which is what lets
a right-click on a row reach a menu instead of dying on the row.

**Handlers run in the bubble phase**, after this widget's descendants have had the event and
**before** the widget's own `on_event` — so a handler sees what its children declined, and
`stop_propagation()` keeps the event from the containers around it.

**One click path.** No widget has an action of its own: a `Button`, a `Row` do what
their `.on_click(|ev| ..)` handlers say. Mouse, keyboard, letter and code reach those same handlers:

- **the mouse** clicks;
- **the keyboard** presses through the `activate` action: `[keys.widgets] activate` binds it
  (Enter and Space as shipped — the keys are config, never code), and `activate` presses the
  **control** that holds the keyboard, the way a browser's Enter presses a focused `<button>` and
  not a `<div>`. A container that is not a control — the seat round a dock — leaves `activate`
  alone, so a dock holding the keyboard gets Enter and Space as its own keys
  (`activate_selected`, `peek_selected` in its `[[keys.surface]]` entry);
- **a `prefix+/` letter** picks the widget;
- **code** presses with `heca_grid_ui::click(root, path)`, the DOM's `el.click()`.

#### `on_press(Intent)` — "pressing this does that action"

The one-line form for a control whose press is a named action:

```rust
Button::from("Restart").on_press(Intent::new("docker.restart").arg("id", id))
```

It is a click handler that dispatches the intent **and** the widget's `prefix+/` letter carrying
the same intent, so a picker can hide the letter when the action would be refused. Write it
instead of `.on_click(move |ev| ev.dispatch(intent.clone()))` plus a separate `.on_hint(..)`.

- **Where the intent goes:** to the listener of the container that holds the widget
  (`EventExt::on_dispatch`). heca seats each dock and each layer in one, so the intent arrives
  seated on that dock or surface and judged as a gesture there — the author passes no mount and no
  emitter. The same holds for **every** place a widget can send from: its handlers, its own event
  code, its capture code on the way in (a grid choosing the card under its cursor on `Activate`)
  and what it reports after its subtree — so a send from any of them reaches the same container.
- **The keyboard comes free:** Enter and Space press it through `activate` when it holds the
  keyboard; nothing to declare.
- **Its own shortcut, if it needs one,** is a key bound to the action's name in a keys file (an
  extension ships its defaults with `extension(..).defaults(config, keys)`), never a key in code.
  An action with no default key is still reachable from the palette, a menu and RPC, and the user
  can bind it.
- **A description** writes the same with `.on_press(intent)` on its node (`ViewEvent::Press`).

#### `intent::send(Intent)` — an action from a callback handed a value

Some widgets hand their callback a value instead of the event: a `CardGrid` the card chosen, a
`ToastStack` the toast's id, a `ScrollBar` its position. Such a callback names its action with
`heca_grid_ui::intent::send`:

```rust
stack.on_dismiss(|id| send(Intent::new("notification_dismiss_one").arg("id", PropValue::Int(id as i64))))
```

A fold needs no callback: `DockFrame` and `ItemGroup` write the new state into the caller's
`.open(signal)` and send their `.on_toggle(Intent)` with `expanded` added.

It goes where `on_press` and `ev.dispatch` go — the listener of the dock or layer the widget sits
in, so the action arrives seated and judged as a gesture there — because the framework runs every
widget's handlers, event code and `after_subtree` as that widget. No emitter is passed in.

**Every use of a widget follows one set of rules** — a click of any button, a double or triple
click (`EventKind::uses_widget`):
- a disabled widget is not used;
- **each use is made by one control**: the innermost control that listens to that kind uses it and
  shows it was pressed — the framework lights its press flash ([What a widget shows of its
  state](#what-a-widget-shows-of-its-state)); the controls around it that listen to the same
  kind do not (closing a notification does not also open it, a row does not flash for the button
  inside it). A control that does not listen to that kind lets it through: a button with only
  `on_click` leaves a right click to the row around it;
- the event still rises: containers that are not controls hear it — a dock focuses itself on any
  click inside it — and `stop_propagation` stops it for everyone;
- a control becomes one keyboard stop and one click target only for main-button uses (click,
  double, triple), so a row listening to right clicks never takes the left press of its buttons.

Pointer enter and leave, focus, keys and drags are not uses: everyone listening hears them, and
keys rise from the focused widget as always.

**`Parent`** (containers):

| Method | Effect |
|--------|--------|
| `.child(impl IntoChildren)` | Append a widget, an optional widget, an opaque subtree, or an array/`Vec` of either. `None` adds no placeholder. Chain calls for different types. |

> **One builder per slot.** Native components and opaque `WidgetModel` trees use the same
> child builder. Conversion happens inside `IntoComponent` / `IntoChildren`; callers do not
> allocate, cast or call those conversions. `realize` accepts a typed SDK builder or a `ViewNode`
> and returns `Result<WidgetModel, RealizeError>`. The owned model retains the native component's
> node and behavior, with private allocation. Named slots such as `Dialog::body`, `Dialog::action`,
> `DockFrame::header`, `Overlay::panel` and `KeyHint::new` accept the same owned trees.


<a id="hintable-and-being-pickable"></a>
**Being pickable** (part of `HintExt`):

| Method | Effect |
|--------|--------|
| `.hintable(bool)` | Keep this widget **out of the picker**, however actionable it is. Default `true`. |

**Being pickable is not opt-in**. A widget you can act on — a click, a double click,
a key — is offered a letter by `prefix+/` and by any enclosing [`KeyHintGroup`](#keyhintgroup) with
nothing declared, and picking it does what clicking it does. So the only thing left to say is
"not me":

```rust
Button::from("×").hintable(false)   // a close button on every row would eat a letter each
```

`.hintable(true)` is the default and does nothing on a widget nobody can act on — there would be
nothing for the letter to run.

**And a widget nobody can see gets no letter.** A target scrolled out of a clipping ancestor — a
sidebar row past the fold — is dropped by the candidacy walk, through the same
`Base::cuts_children` (a widget's `Overflow::Clip`, `Hidden` or `Scroll`) that paint and input already honour. Nothing to write:
put a widget in a `ScrollRegion` and its letters follow the fold. **A row you can half see keeps
its letter**, and the keycap is drawn whole rather than cut, so you can still read what to press.

| what you write | what happens |
|---|---|
| nothing | actionable, or holds the keyboard (a field, a checkbox, a terminal) → gets a letter; picking it does what pressing it does — it takes the keyboard, then its click runs |
| `.on_hint(…)` | gets a letter; picking it does **this** instead (heca's sidebar row: a click leaves the sidebar, a pick stays). On **every** widget — it was a `KeyHint` builder before |
| `.hintable(false)` | never gets a letter, however actionable it is — **from any picker** |
| `.hint_scope(["close"])` | gets a letter only from a picker that asked for `"close"`, and **drops out of the ordinary one**. See [Two verbs over one tree](#two-verbs-over-one-tree) |
| `.hint_tone(Tone::Muted)` | **what the letter means**, coloured by the theme. A fold or a close is `Muted`; a place to go is `Accent`. Use this, not `hint_color`, inside a widget — it has no theme at build time |

> **Every picker asks this same question** — the global `prefix+/` and a surface's own
> [`KeyHintGroup`](#keyhintgroup) alike. They had drifted twice. First about *what a target is*: the
> group lettered only nodes with an explicit `on_hint`, so "being pickable is not opt-in" held on one
> path and not the other, and a plugin that put a panel of ordinary buttons behind its own verb got
> no letters with nothing to say why. Then about every rule learned afterwards, because the
> *predicate* was shared and the **walk** was still a private copy. It is one walk now, with the
> picker's scope passed in.

⚠️ **Do not wrap a widget in a [`KeyHint`](#keyhint) to make it pickable.** Everything above —
`on_hint`, `hintable`, `hint_placement`, `hint_tone` — is on **every** widget, so a row says its own
pick:

```rust
Row::new().child(Label::new("editor")).on_hint(|| choose(id))   // ✅ one target
KeyHint::new(Row::new().child(Label::new("editor"))).on_hint(…) // ❌ two
```

The wrapper declares a pick, so it is a target; the widget inside is actionable, so it is a target
too. **Two targets where you wrote one thing**, and a picker letters both — two keycaps on one row.
`KeyHint` is only for a region that is *not* a widget you can put a builder on.

Full reference — which of `on_hint` / `hintable` / `KeyHint` / `KeyHintGroup` to reach for, and the
symptoms when the wrong one is used: [`hint-architecture.md` § 5a](hint-architecture.md).

**"Actionable" is `Base::activatable`**, set wherever an action is wired: once in `EventExt::on`
for the generic listeners (`Click`, `DoubleClick`, `Key` — so `on_click`, `on_press`,
`on_double_click`, `on_key_down`, `on_key_up`). A **control** (`Base::new().control(true)`: `Button`,
`IconButton`, `BadgeButton`, `Toast`, `Choice`, `RailCell`, `Row`, `Toggle`, the checkbox's box) that gets a click
handler also becomes one keyboard stop and one click target, decided there once. Right-click and
middle-click are deliberately excluded: a right-click opens a context menu rather than doing the
thing, so it should not spend one of the 52 letters.

**Letters are scarce.** One picker hands out 52, one keystroke each — `.hintable(false)` is how a
dense surface keeps them for the targets that matter.

**`hintable(false)` and `hint_scope` are not the same tool.** `hintable(false)` means *nobody* — it
hides the widget from every picker, including a plugin's own. `hint_scope` means *not this one*: the
target still has a picker, just not the ordinary one. Reach for the scope when the thing is pickable
in some context — a ⊠ under a "close" verb, a column under "move a pane here" — and for
`hintable(false)` only when a letter on it would be waste whoever asked.

> **Declarative form:** `hintable` is an ordinary boolean prop on the node, read for every kind — see [Identity props](#identity-props--key-and-hintable-on-every-kind).

**Identity** (part of `IdentityExt`):

| Method | Effect |
|--------|--------|
| `.key(impl IntoName)` | The identity of **this item**, when it is one of a collection you are iterating. A name (`&str`, `String`, `Cow<str>`, `Box<str>`, `char`) or an `Option` of one — `None` leaves the widget unnamed, with no branch at the call site. |

> **`key` replaced `nav_key`** — do not reintroduce the old name. `scope_key` is **still here**:
> folding it into `key` turned out to change behaviour — see the note at the end of
> [Nesting](#nesting-is-structure-not-a-second-concept) — and it is tracked in the planner.

#### The rule: two cases, and only two

| what you are building | what you write |
|---|---|
| anything at all — a button, an icon, a card, a label | **nothing** |
| an item in a collection you are iterating | **`.key(…)`** — the item's own id, from your data |

```rust
IconButton::new(Glyph::ChevronDown).on_click(move |_| expand(id))   // nothing

for pane in &column.panes {
    Row::new().variant(RowVariant::List).child(Label::new(&pane.name)).key(pane.id)                             // its own id
}
```

That is the whole surface. No role to declare, no region to name, nothing to remember on an ordinary
widget.

**Why the old names went.** `nav_key` and `scope_key` described *how the framework used the string*
rather than what it was, so a developer adding a widget had no reason to guess either existed. A
plugin author should not have to carry a strange, confusing name they will forget to add.

#### `key` is React's `key`, and means the same thing

When you render a collection, each child carries the identity of *the thing it represents*, so the
framework can tell "this row again" from "a different row" after a rebuild. Exactly what is needed
here, for the same reason: a chrome tree is rebuilt for reasons that have nothing to do with
navigation — a pane's git status changing is enough — and a cursor, a letter or a right-click target
that resets every rebuild is not one.

**You never count.** `key` is never a position and never a counter; it comes from the data you are
already iterating. A key like `pane:7` should never mean "count the panes you are adding". If you are reaching for a counter the key is wrong — an index
is exactly the thing that changes when the list changes, which is what identity is for.

**Where it is required:** in a collection, and nowhere else — the same rule React uses, and the same
place a developer already expects to think about it.

#### Nesting is structure, not a second concept

The sidebar is a **tree**: a workspace row holds column rows, which hold pane rows. Every level is
both *a row the cursor stops on* and *a container of the next level*.

```rust
DockFrame::new(&ws.name).key(ws.id)                 // a row, and a container
    .child(MarkerGroup::new().key(col.id)           // a row, and a container
        .child(Row::new().variant(RowVariant::List).child(Label::new(&pane.name)).key(pane.id))) // a leaf row
```

One property at every level. Nesting is expressed by the tree, exactly as in React's nested lists.

**This is why `scope_key` was meant to disappear.** It answered *"which region did this press land
in"* — a second declaration for the same point in the tree, and the reason two fields existed. With a
key at every level it looks **derived**: the region is the **nearest keyed ancestor**, declared by
nobody and unable to fall out of step with the row it encloses.

> ⚠️ **It has not disappeared, and the reason is worth keeping.** `mouse.rs` states a deliberate
> rule — *"clicking a container's padding is not a request to move the cursor"* — and merging the
> two fields makes `key_at` answer a padding click with the **container's own** key, moving the
> cursor to something that is not a row. The obvious repair ("a keyed node with keyed children is a
> region") fails too: the sidebar is a tree, so a workspace row contains column rows while being a
> perfectly good cursor target itself. `Base::scope_key` therefore stays for now, with its own task.

> The old `scope_key` documentation argued the two must stay separate, because folding them would
> make a region turn up in `collect_keys` as a steppable row. That held while identity and role
> were the same declaration. Once every node is keyed, "region" is a question you *ask* of the tree
> rather than something a widget asserts.

#### `key` is OPTIONAL — never require one, and never gate on one

**A widget never has to be named.** If you are building something that needs to know *which* widget
— a drag, a picker, a grid's cursor, a menu — take the declared `key` when there is one and the
**derived identity** when there is not. One function, read by every side, so the two can never
disagree (`drag::resolve::drag_identity` is the worked example).

```rust
// ✅ works on any widget, named or not
let id = drag_identity(node);

// ❌ silently does nothing on every widget nobody had reason to name
let Some(id) = node.base().key.clone() else { return };
```

**Two capabilities have shipped broken this way.** `.draggable()` read `key` directly, so dragging
did nothing on unnamed widgets — with no error, and forcing an author to learn an internal rule
before anything worked. A described card grid keyed off its cards' declared keys, so an unnamed card
was never reported.

**The tell:** you are adding `.key("…")` at a call site so that something *else* works, or reading a
key and treating `None` as "nothing to do". Both mean the identity rule belongs one level down, in
the thing that needs it — not in every caller's head.

#### Everything else gets an identity anyway

A widget that declares no `key` still needs one, or a hint letter cannot stay with it between
openings of the picker. It is derived, in three levels — each used only when the one above is
ambiguous:

1. **its name, within the nearest keyed ancestor** — `pane:7 / ×`
2. **name + index among identically-named siblings in that scope** — `topbar / ×[1]`
3. nothing else; that is the floor

The name comes from `Component::text_summary()`, which already computes one *"from the contents, like
the web's accessible-name algorithm"*.

⚠️ **Derive from content, never from position.** `Flex/Row[2]/Button[0]` looks automatic and drifts on
every tree change — which is the bug this exists for: expanding a pane moved a button's hint letter
from `k` to `j`. Content-based identity does not move. The level-2 index counts only
identically-named siblings *in one scope*, so it shifts when a `×` is added beside other `×`s and
never because something changed elsewhere.

**Known limit:** a derived identity changes if the label changes. Fine for a remembered letter; not
fine for anything durable, which is what an explicit `key` is for.

#### Forcing a `key` — a warning, not a type

Considered and rejected: a typestate builder where an item in a collection does not compile without a
key. It puts the rule in the compiler, but it is noise on every widget, and a plugin sending JSON
never meets the Rust compiler. What is built instead, again as React does — three reports, none of
them a failure:

| | walk | what it looks at | who reads it |
|---|---|---|---|
| a **warning** | `nav::ambiguous_identities(&dyn Component)` | a live widget tree | us, while building chrome (debug builds) |
| a **test** | the same walk, over heca's own sidebar | our rows | CI, so our rows stay keyed |
| an **error** | `heca_view::unkeyed_collection_items(&ViewNode)` | a description, before it is realized | a **plugin author** |

**A collection is two or more siblings of the same container**, and each half says that in the
vocabulary it has: over widgets, two or more that derive the **same name**; over a description, two
or more of the same **`WidgetId`**, which is real type information and needs nothing inferred. So
an `[Icon, Label]` control never trips either one, and three rows always trip both.

**Only what you can act on is reported** — `Base::activatable` natively, a bound `press` in a
description. Identity is what a cursor, a right-click, a drag and a remembered hint letter are kept
*on*, and all four need something to act on: two labels inside one row are that row's **content**,
and the row above them is what carries the key. Without that clause the widget walk reports every
transparent wrapper in the tree, because a [`KeyHint`](#keyhint) around a keyed row inherits the
row's name through `text_summary` while carrying no key of its own.

Both walks are **pure functions returning findings** — the library holds the data, the app owns the
failure behaviour, the same split the [search](#persistence-is-the-hosts) history uses. heca reports
each distinct finding **once**: a chrome tree is rebuilt for reasons that have nothing to do with
identity, and a description is realized again on every theme reload, so a diagnostic repeating with
them is one nobody reads. The description half is therefore checked **at the bridge, per
description** rather than inside `realize`.

Demanding a name from everyone up front is how you get `"btn1"`, which is worse than no name.

#### Naming

**`key`, not `id`.** `id` suggests global uniqueness across a document, the way HTML means it. This is
scoped to its collection — two lists may both have a `key("1")` — which is precisely React's meaning.

**No `Hintable…` prefix on anything.** The identity serves the cursor, the right-click, drag *and* the
picker; naming it after one of four readers would be wrong, and `HintableRow` would suggest a second
kind of `Row` rather than a property of the one that exists.

#### One declaration, four readers

The host derives the keyboard **cursor**, the **right-click target**, the **drag identity** and the
**hint picker's** stable letters from this single string — instead of a closed enum of row kinds that
only the app could extend, which is what made a plugin row impossible to point at.

| Free function | What it answers |
|---|---|
| `collect_keys(&dyn Component) -> Vec<(String, Rectangle)>` | Every keyed item with its laid-out bounds, in **document order** — the order the user sees, which is what "next row" means. Hidden subtrees are skipped, so a collapsed group's rows are not steppable. |
| `key_at(&dyn Component, Point) -> Option<String>` | The **topmost, deepest** item under a point — what a right-click is aimed at. Same walk as `drag::source_at`, deliberately: a right-click and a drag must agree about what they are pointing at. |
| `scope_at(&dyn Component, Point) -> Option<String>` | The **nearest keyed ancestor** of that point — which region the press landed in. |
| `identity_of(&dyn Component, &[usize]) -> Option<String>` | One widget's full identity, keyed or derived — the string a remembered hint letter is filed under. |

**Innermost wins**, the same rule as the deepest row: a keyed node nested inside another resolves to
the inner one, so nesting composes instead of needing a flag. And it is **independent of
consumption** — a press a widget consumes (a scrollbar thumb, a button) still resolves to the region
containing it, because "which panel did the user click in" is not the same question as "did anything
handle the click". That is what makes *click a panel to focus it* work everywhere with nothing
declared per panel.

The string is **opaque to the library** — nothing here parses it — and must survive a tree rebuild.

> **Declarative form:** `key` is an ordinary prop on the node, and `realize` reads it **once for
> every kind** — alongside style and the `hint` event, never in a per-widget arm, because a
> collection can be built from any kind and so the identity of an item belongs to no widget in
> particular. It lands in the same `Base::key` slot a native `.key(..)` writes, which is what makes
> a described row and a native row indistinguishable to the cursor, the right-click, the drag and
> the picker.
>
> ```rust
> for pane in panes {
>     Row::new().key(pane.id).on_press(Intent::new("focus_pane").arg("pane_id", PropValue::Int(pane.id as i64)))
> }
> ```
>
> ```rust
> // …or, without the typed builder:
> ViewNode::new(WidgetId::Row)
>     .prop("key", PropValue::Text(format!("pane:{}", pane.id)))
>     .on_press(Intent::new("focus_pane"));
> ```

### `Style` & layout enums

`Style` is **two peer halves** — `style.layout` and `style.visual`. The split is the plugin
boundary, and it is one the library already lived by: every widget must read colours, fonts and
radii from the `Theme` and hardcode nothing, so "caller-owned" vs "theme-owned" was already a real
distinction here. The declarative boundary just falls on the same line.

**`Style.layout` — arrangement + the semantic `size` variant.** The half a declarative
[`ViewNode`](#declarative-ui-model-viewnode) may set: `direction`, `justify`, `align` (default
`Stretch`), `align_self` (`Option<Align>`, default `None` ⇒ follow the parent), `gap`, `margin`
(+ per-axis and per-side overrides), `padding` (+ per-axis and per-side overrides),
`width`/`height` (`Length`), min/max sizes, `flex_grow`, `flex_shrink`, `hidden`, `grid_cell`,
`size`. Every space is a `Space` — a number of pixels **or** a step of the theme's rhythm, in one
field. `to_taffy(font)` lives here, because these are the fields it reads, and it takes the font
because that is the only thing that can turn a step into pixels.

**Two rules the layout pass applies for you, so no widget has to.** A child of a container that is
*not* a scroll viewport gets, unless it said otherwise:

- **`max_width: 100%` — nothing is wider than what holds it.** A widget carrying a design width
  (`Alert` 360, `Toast` 320, `Input` 240) is capped against the box it was given instead of painting
  through its parent's border.
- **`min_width: 0` — giving way is not optional once the row is out of room.** Flexbox otherwise
  floors every item at its own content width, so a row whose children *are* willing to shrink still
  cannot fit them and lays the overflow past its own edge — which is how a leading icon, a caret or
  a drag handle pushed a title clean outside its frame at narrow widths.

A widget that must keep its size still says so — an explicit `min_width`, or `flex_shrink(0.0)` —
and both rules leave it alone. Inside a **viewport** (anything that clips its children) neither
applies: there, exceeding the box is the feature, and the floor is what keeps a 600px column 600px
wide in a 100px scroll region.

#### Two things a container publishes to what it holds — content colour, and control tone

A container cannot style its children: they arrive as `impl Component`, so it does not know their
types, and the `Theme` is only reachable at paint. So instead of assigning, it **publishes one
value per frame and the children pull it**. There are two such channels, and they are deliberately
separate:

| | publishes | who pulls it | resolves as |
|---|---|---|---|
| **content colour** | `ContentStyle::new().color(c)` | bare text and glyphs — an unstyled `Label`, an `Icon` | own explicit colour → published colour → a theme token (usually `foreground`) |
| **control tone** | `ContentStyle::new().accent(c)` | **controls**, for their own chrome — a `Button`, an `IconButton` | own `.accent(..)` → published tone → `theme.accent` |

**Why not one channel.** Content colour is what a glyph is *painted in*; a control's tone is the
hue it derives a whole state machine from — its border, its hover sweep, its press flash, its focus
ring. Six widgets already publish a content colour today, and widening that one channel to also
mean "and re-tint every control inside me" would have changed all six at once. A separate channel
is retro-compatible **by construction**: nothing publishes a tone unless it says so.

The case it was built for is a [`Toast`](#toast): a danger card wants its buttons in the danger
hue, without the caller passing a colour to each one and without the card painting their faces
itself. The card publishes its severity; the controls tone themselves; each keeps its own hover,
press and focus ring, because they are real controls rather than something the card drew.

```rust
use heca_grid_ui::{Button, Flex, Label, Parent, ToneExt, component::ContentStyle};

Flex::row()
    .content_style(|_, cx| {
        let tone = cx.theme().colors.success;
        ContentStyle::new().color(tone).accent(tone)
    })
    .child(Label::new("Connected"))
    .child(Button::from("Disconnect"));
```

A widget can also declare `.glow(Some(halo))` on that style, **before** global scaling,
or `.glow(None)` to suppress an enclosing halo. Omit a channel to inherit it. The paint
walk restores all three before drawing siblings. Each widget still reads its own accent
mix, glow radius and intensity; the drawing primitive applies `glow_size` exactly once.
The resolver reads state at paint, not on a timer. For a changing semantic text tone,
use `.content_tone(signal)` to request repaint when the value changes. A described control
uses the native widget's declaration; it does not serialize a paint callback.

A control with an intrinsic semantic hue ignores both — a `Destructive` button stays danger-toned
inside a success card, the same way `Badge::danger` keeps its colour inside a tinted parent.

**`Style.visual` — appearance.** `fill`, `border`, `glow`, `radius`, `font_size`, `text_size`.
A description may **never** set these: it carries semantic intent (a variant, a `size`, a colour
*name*) and the host resolves the pixels from the `Theme`
(`chrome-and-ui.md` §2.6.1 rule C).

Why two types rather than a naming convention: `Layout` is serializable and `Visual` is not, so a
field added to `Visual` is unreachable from a description **by default** and a field added to
`Layout` is reachable **by default**. Neither needs an attribute, a list, or anyone remembering —
and there is no single line whose deletion would quietly open colours up to plugins.

`size` sits in `layout`, not `visual`, because it is semantic (`Small`/`Normal`/`Big`) rather than
a pixel value, and the layout pass both reads it and cascades it to children. A description says a
text size as a step name (`"font_size": "sm"`), which arrives as `visual.text_size`.

Enums: `Direction{Row,Column}`, `Justify{Start,Center,End,SpaceBetween,SpaceAround}`,
`Align{Start,Center,End,Stretch}`, `Length{Auto,Px(f32)}`.

> `visual.font_size` defaults to `0.0` = **inherit the parent's font**; `visual.text_size`
> defaults to none. See [Font sizing](#font-sizing). **Builder calls are unchanged** —
> `.gap(..)`, `.fill(..)`, `.font_size(..)` all work exactly as before; only the field path behind
> them moved, and `LayoutExt`/`StyleExt` write to the correct half for you.

### Font sizing

Font size is **inherited, as in CSS**, and resolved centrally during layout — there is no
per-widget font wiring, and no widget copies its font onto what it holds.

- **The rule**, for each node: its own font size when it sets one; else the font of the
  [size variant](#size-variants) it chose itself (`.size(..)` is its own declaration); else its
  parent's resolved font. The root starts at the default variant's font. So a label inside a badge,
  a button or a caption row takes their font with nobody handing it over:

  ```rust
  DockFrame::new("Workspaces")
      .title_size(WidgetSize::Caption)
      .header_actions(Badge::neutral(count))     // the badge's text is the caption title's
  ```

- `.font_size(TextSize::Sm)` names a **text step**: a share of the window's **base UI font**
  (Tailwind's ratios plus two small steps — `3xs` 0.5, `2xs` 0.625, `xs` 0.75, `sm` 0.875,
  `base` 1, `lg` 1.125, `xl` 1.25, `2xl` 1.5, `3xl` 1.875, `4xl` 2.25, `5xl` 3). A step reads the
  base font, not the parent's (CSS `rem`), so every `sm` label is the same size wherever it is. A
  theme value by name works too: `.font_size(TextToken::theme(measure!(widgets.card.title_size)))`.
- A widget whose text has its own step sets it **on itself**, never on its child label: a `Tag`,
  a `Checkbox` declare their text step and their labels and icons inherit it.
- Padding in `em` (a badge's) is a share of the node's own resolved font, so a badge that inherits
  a larger font is a larger pill.
- `LayoutEngine::new().theme(&theme)` supplies the base. The layout pass writes the resolved font
  to **`Base::font`**, then calls **`Component::remeasure()`**. Widgets read `Base::font` (not
  `style.font_size`) when painting text.

Result: laying out with `theme.with_font_size(f)` reflows the entire tree live — no tree rebuild,
no per-widget `.font_size(...)` calls. Text, spaces and sizes follow the UI font (rem); radii and
lines are fixed pixels ([Design system](design-system.md)).

### Size variants

`WidgetSize` is the **discrete size step** a control picks with `LayoutExt::size` — it picks the
widget's text size **and** a grid step for each of its measures that changes with the size (its
padding, its box), so the whole affordance grows or shrinks as one. The caller picks a *variant*,
never pixels; the widget owns the resulting geometry. A measure that changes with the size is
written once per variant in the theme (`base_padding = { small = "1", normal = "2", large = "3" }`)
and read with `self.base.sized(&metrics().button.base_padding)`.

| Variant | text step | Use |
|---------|-------------|-----|
| `Caption` | `xs` | **Supporting text** — a line of metadata under a name (a folder, a branch and its counts), with its glyphs. Say it on the row: `Flex::row().size(WidgetSize::Caption)`; an `Icon` with no px takes the row's font. In a described tree: `"size": "caption"`. |
| `Small` | `xs` | Compact controls (sidebar, dense toolbars). |
| `Normal` *(default)* | `sm` | The compact baseline for most controls. |
| `Large` | `base` | Roomy controls at the full base font — the historical un-sized look. |
| `Header` | `xl` | Emphasized header / info-bar action buttons: glyph out-sizes the body text while a snug padding keeps the button cluster tight. |

**The variant cascades into composed content.** Like the base font, `WidgetSize` is **inherited down
the tree** by the layout pass: a child that never called `.size(..)` adopts its parent's variant, so
`Button::from("Save").icon(Glyph::Check).size(WidgetSize::Small)` shrinks the button *and* its `Icon`
and `Label`, at any depth. A child that *did* set one keeps it (and passes **that** to its own
children). `Style::size_explicit` records the difference — a raw `style.size = …` assignment is not
"explicit" and will be overwritten by the inherited value; use `LayoutExt::size` (or
`Style::set_size` for widgets whose own `size(..)` means something else, like `Icon`'s glyph pixels).

**The variant can follow a value.** `.size(..)` takes a `WidgetSize`, or one that changes — a
`Signal`, a `Memo` or a function — and the widget and everything it holds are laid out at the new
variant from the next layout, nothing rebuilt. A value of `None` gives the widget back its parent's.
The DOM counterpart is a class that changes (`class="small"` → `class="caption"`): the style
follows, the element stays.

```rust
Flex::row()
    .size(move || compact.get().then_some(WidgetSize::Caption))   // None: the parent's
    .child([title, count])
```

`DockFrame::title_size` is built on it: the whole title row follows the frame's title size, so a
count in `header_actions` is as small as the title beside it, with no size at the call site.

Each variant's text is a step of the text scale, `[widgets.control] text` in the theme (by default
`xs`, `xs`, `sm`, `base`, `xl`), read at the inherited base font in one place in the layout — never
a multiplier; each measure's own step comes from its per-size entry in the theme. `Header`'s padding is
deliberately *below* `Small` so an emphasized icon stays large without turning the cluster
into a row of chunky boxes — this is what the in-pane header action buttons use. Set it per
widget with `.size(WidgetSize::Header)`; **never** hand-compute the icon/cell size in the
caller.

### `Theme`, `GlowLevel` & `Intensity`

Token struct consumed by `PaintCx`. The bundled themes are **`grid_tron`** (cyan, dark — the
default), **`mocha`** and **`latte`**, loaded by name with `heca_theme::load_theme(name)`; it falls
back through `~/.config/heca/themes/{name}.toml` → bundled → `grid_tron`, so it never fails.
`Theme::grid_tron()` is the one preset built in code. Tokens: `background`, `surface`,
`foreground`, `muted`, `border`, `accent`, `glow`, `danger`, `success`, `warning`,
`font_family`, `font_size`, `radius`, `border_width`, `focus_border_width`, `focus_ring`,
`hint_color`, `glow_size` (`GlowLevel`), `intensity`, `show_focus_border`, `icon_secondary_alpha`,
`active_wash_alpha`, `card_background_alpha`.

| Token | Type | Drives |
|-------|------|--------|
| `radius` | `f32` | Base corner radius. Boxes use it directly; small controls use `control_radius()` (= `radius × 0.5`); pills (Badge/Toggle/ProgressBar) round at `radius × 2` clamped to their capsule. `0` ⇒ square. |
| `border_width` | `f32` | Decorative border stroke width for every box/pill widget **and** the `Pane`/`bracket_frame` reticle. `0` ⇒ no border anywhere. (App config: global `[appearance] border_width`.) |
| `focus_border_width` | `BorderToken` | Width of the **affordance** outlines — the keyboard focus indicator (`focus_ring`) and selected-item highlight: this line step times `focus_border_share`. Independent of `border_width`, so focus/selection stay visible even with borders off. Default `thin` × 1.5 = 1.5 px. (App config: `[appearance] focus_border_width`.) |
| `focus_ring` | `Option<Color>` | Color of the keyboard **focus outline** drawn by `PaintCx::focus_ring` (every widget). Unset ⇒ derived per-tone by `effective_focus_ring()` / `focus_ring_tone()`: the tone (accent, or `danger` for a destructive button) shifted toward `foreground`, which brightens the ring on dark themes and darkens it on light themes so it stays distinct from the widget's own border. Set it to pin the default/accent focus color; the `danger` ring always derives. |
| `hint_color` | `Option<Color>` | Colour of the **picker's letters** — every keycap `prefix+/` and the pane / column / workspace picks stamp over their targets. Unset ⇒ the `accent`, via `effective_hint_color()`. **One colour for the whole app**, like `hint_font_size` is one size: a letter is chrome drawn *over* a target, never part of it, so it must not take the colour of whatever it lands on. A host may still tint one *kind* of target apart — workspace picks use `warning` — with [`HintExt::hint_color`](#what-every-widget-gets), which overrides this per widget. |
| `show_focus_border` | `bool` | Focus-ring **kill switch** (default `true`); every ring draw is gated on it. Overridable per-config via `[appearance] show_focus_border`. Rings additionally show only on **keyboard** focus (`Base::shows_focus_ring()`), never on click. |
| `glow_size` | `GlowLevel` | The **sole** owner of glow — scales every glow's halo radius **and strength**. `None` removes glow entirely. |
| `intensity` | `Intensity` | The **CRT scanline overlay** only (no longer touches glow). |
| `interaction.control_rest_glow` | `u8` | **Rest-state glow intensity** of control surfaces (×255; `30` ≈ 0.12; `0` = flat rest look). Button (Primary/Destructive/Outline), Input, Toggle track, Checkbox box, and the Select trigger halo faintly **at rest** with it — so a control shows the neon identity before hover/focus and `glow_size` visibly scales it at rest. Scaled by `glow_size` like every glow; disabled controls never halo. |
| `font_size` | `f32` | Base font every widget inherits (see [Font sizing](#font-sizing)). |
| `active_wash_alpha` | `f32` (0..1) | Opacity of the accent **wash** `DockFrame::active(true)` paints over an active frame (e.g. the active workspace). |
| `card_background_alpha` | `f32` (0..1) | Opacity of a sidebar/list card's resting background tint (e.g. each pane card). |

Helper: **`theme.control_radius()`** → `radius × 0.5` (corners for small controls).

> **Never hard-code font family/size, radius, border width or glow** — read them from the
> theme so a global change scales every widget proportionally.

- **`[spacing]` — the theme's rhythm** (`SpacingScale`): how much air each step of space is, on
  Tailwind's spacing scale in rem — a quarter of the UI font per step: `"1"` 4, `"2"` 8, `"2.5"` 10,
  `"3"` 12 … `"96"` 384 at a 16 px UI font, and `"px"` one pixel at every font. The UI font is the
  theme's root font (`Theme::root_font`, `GuiTheme::font_size()`), set where the theme meets
  `[font.size] ui` and the zoom; `Token::resolve_in` reads it for every text, space and size step,
  so no caller passes it. Widgets name a step (`Spacing::S2`); a theme that wants a denser or an
  airier look changes these and every gap and padding follows. Every scale and every widget
  measure is listed in the [Design system](design-system.md).

  ```toml
  [spacing]
  "3" = "0.625rem"   # follows the font
  "4" = "14px"       # stays 14 px
  ```
- **Numbers by name** — `theme.number_named("input.suggestions_width")`: every number of the theme
  answers to its field's name (`group.field` inside a group), as colours do to `color_named` and
  opacities to `alpha_named` — the name a theme file and a description write. Code names a measure
  by its field, `Length::theme(measure!(input.suggestions_width))`, and a count or a number through
  its field, `Count::theme(|t| t.input.suggestions)` (see
  [A theme value — `Length::theme(measure!(..))`, `Count::theme(..)`](#a-theme-value--lengththememeasure-counttheme)).
- **`GlowLevel{None, Thin, Medium, Large}`** — glow halo size. `.radius_scale()` (0 / 0.5 /
  1.0 / 2.0), `.strength_scale()` (0 / 0.5 / 1.0 / 1.6), `.parse(&str)` (for config.toml),
  `GlowLevel::ALL`, `.label()`. `None` ⇒ no glow.
- **`Intensity{Off, Low, Medium, Heavy}`** — CRT scanline strength. `.scanline_opacity()`
  (Off=0 → Heavy=0.20), `.next()` (cycles). *Glow and intensity are independent* — glow is
  owned by `glow_size`, so changing intensity affects only the scanline overlay.

### The glow model — who owns what

One sentence: **the theme owns the glow COLOR, the `glow_size` setting owns how much glow there
is, and one token gives every surface a faint halo at rest.**

| Layer | Owner | What it controls |
|---|---|---|
| **Color** | theme `glow` token (per-widget **tone** overrides: a Destructive button halos in `danger`, a Toast/Alert/Tag in its severity/own color) | the halo hue |
| **Amount** | `glow_size` setting (`[appearance] glow_size` override → theme; `none\|thin\|medium\|large`) | presence + halo radius (`radius_scale`) + strength (`strength_scale`) of **every** glow, applied at the single `PaintCx` chokepoint (`scaled_glow`, inside `.rect(..)`) — nothing bypasses it |
| **Rest presence** | `interaction.control_rest_glow` token (×255 intensity; `0` = flat rest look) via **`PaintCx::rest_glow(radius)`** — the one shared definition; each widget passes only its halo radius | whether surfaces halo **before** any hover/focus/active state |
| **State glows** | each widget (hover sweep, toggle-on, checked pop, active pill/bar, attention pulse…) | drawn **on top** of the rest glow, same chokepoint |

### Each widget's own glow and border

**The numbers a widget writes for its halo and its edges are intended — they are not a style
written by hand.** Reviewers flag them often; this is why they are there.

The theme owns the glow's **colour** and the `glow_size` setting owns **how much** glow there is,
for every glow at once (`PaintCx::scaled_glow`, which nothing bypasses). But one halo does not
sit well on every surface: a ring the size that suits a dialog swallows a 6 px status dot, a
bubble a few pixels tall, or a 2 px bar, and a 1 px edge that reads on a card disappears on a
drag ghost. So each widget carries **its own measure** — a radius and a strength (`GLOW_RADIUS`,
`GLOW_INTENSITY`, a `*_GLOW_SCALE`), or the weight of a mark's border — tuned by eye on that
widget, and `glow_size` scales that measure like any other. Each place is marked
`// Per-widget glow, intended` (or `border width`) and points here.

The rules that still hold:

- **Colour never comes from here** — it is the theme's `glow` (or the widget's tone).
- **Amount always goes through `glow_size`**: draw with `cx.rect(.., glow)` and the setting
  reaches it; `none` removes it.
- **A surface that can say it in the theme's words does**: an [`Overlay`](#overlay) panel's halo is
  a [`PanelGlow`](#overlay) — multipliers of the theme's glow, `GlowLevel` for the common pairs —
  so a theme that changes its glow changes the panel's too.

**Carries the rest glow:** Button (every bordered variant — Primary/Secondary/Destructive/
Outline — at a tight `REST_GLOW_RADIUS`, far smaller than the hover halo), Input, Toggle track,
Checkbox **box**, Select trigger, Pane (all frame variants), DockFrame fill, **filled** `Row`
(list/pane cards), styled `ScrollRegion` (scrollable panel), Tag, Alert, Toast card (theme glow
color — a severity-toned halo under the always-accent bracket frame blended to a muddy fringe)
— plus the widgets that always glowed (Badge, StatusDot, active Tab, lit Gauge, MarkerGroup,
and any surface given an explicit StyleExt `.glow(..)`, which always **wins over** the rest
fallback).

**Deliberately flat at rest:** Ghost/Link buttons (surface-less — Ghost's fading-in hover
surface + border glow with the fade), unfilled `Row` list rows, `Choice` option rows (the hosting
control owns the surface), the `Tabs` strip (no container surface; the active pill + underline
glow), `RailCell` (rest = bare icon), frameless `ScrollRegion`, layout shells
(`Flex`/`ChromeRegion`) — they have no surface, so there is nothing to halo. Disabled controls
never halo. `Button::glow(false)` opts a single button out of rest + hover glow.

**Icons/glyphs can glow** (since the glyph-halo work): `TextCmd` carries an optional glow just as
`RectCmd` does, and `heca-renderer` realizes it by **blurring the glyph's coverage mask** into its
own atlas entry and drawing that once behind the sharp glyph, with zero alpha so premultiplied
blending adds light without occluding.
Opt in per glyph with [`Icon::glow(true)`](#icon), or let a control publish a **content glow** its
composed glyphs inherit (how [`RailCell`](#railcell) lights its resting icon). It runs through the
same `scaled_glow` chokepoint as every other glow, so `glow_size` scales it and `none` removes it.
**Terminal cell glyphs never take it** — they are the hottest path in the app and a halo multiplies
a run's vertex count.

> The halo is a *renderer* choice, not a scene one: the scene says "this run glows", the renderer
> decides how. The blur is a true Gaussian (three box passes) computed once per
> `(glyph, size, sigma)` and cached in the atlas like any other glyph, so it costs **one** quad to
> draw and scales with `glow_size` for free.
>
> An earlier attempt drew the glyph many times around a ring instead. It was abandoned: a ring is a
> discrete shell, so the copies read as spokes and arcs rather than as light, and it degraded as the
> radius grew because a fixed tap count spreads thinner. Do not reintroduce it.

### The focus model — ring visibility

| Question | Answer |
|---|---|
| When does the ring draw? | Only on **keyboard** focus: the framework draws it only when `Base::shows_focus_ring()` (= `focused && focus_visible`, CSS `:focus-visible`). A mouse click focuses the widget (Enter/Space work, the caret shows) but never rings; Tab/arrows (`FocusManager::advance`) ring. |
| Can I turn it off? | Yes — `[appearance] show_focus_border = false` (config override → theme `show_focus_border` token, default `true`); live-reloads with `prefix+Shift+r`. |
| How thick / what color? | `focus_border_width` (`[appearance]`, default `thin` × `focus_border_share` 1.5 = 1.5 px — independent of `border_width` so the ring survives borders-off) and the `focus_ring` theme token (unset ⇒ per-tone derivation via `effective_focus_ring()` / `focus_ring_tone()`). |
| What does it wrap? | The **control**, not its label: `Checkbox` rings its box only; `Toggle` its track; list rows (`Row`/`Choice`) ring their row as the selectable unit. |
| What does a click do? | Focuses the deepest focusable under it **without** a ring (mouse focus). Enter/Space work and an `Input`'s caret shows; the ring waits for Tab or the arrows. |
| What if the focused thing is an **area**, not a control? | Wrap it in [`FocusScope`](#focusscope) — it draws the ring while the keyboard is anywhere inside it, so there is nothing to wire and the ring cannot disagree with where the keys go. A control owns its focus so it draws its own ring; an area the keyboard is *in* (a sidebar dock the scroll keys act on) is outlined by its wrapper. Same outline, same theme tokens. |

### `Color`

`Color { r, g, b, a: u8 }`. Constructors: `Color::rgb(r,g,b)`, `Color::new(r,g,b,a)`,
`Color::TRANSPARENT`; parses hex via `FromStr` (`"#1affd4".parse()`). Helpers:
`.with_alpha(u8)`, `.lerp(other, t)`, `.to_f32x4()`.

### Signals (reactivity)

`signal(value)` creates a `Signal<T>` (a `Copy` handle). `.get()`/`.get_untracked()`
(`SignalGet`), `.set(v)`/`.update(|v| …)` (`SignalUpdate`).

**A value handed to a builder is followed by the library.** Give a widget a value that changes — a
`Signal`, a `Memo` or a function reading signals — and when it changes the widget is measured and
drawn again (a value its size depends on, such as a label's text) or drawn again (a value that only
changes how it looks, such as an icon's glyph). Nothing is written for it:

```rust
Label::new(title)                 // a Signal<String>: measured and drawn again on change
Icon::new(Glyph::Folder).glyph(move || if open.get() { Glyph::FolderOpen } else { Glyph::Folder })
```

Nothing checks the value every frame, and nothing written while the tree is being built counts as a
change. The browser's shape (changing an element's text re-lays it out), Flutter's
`markNeedsLayout` from a render object's setter, SwiftUI re-running a view's `body` when an
`@Observable` value it read changes. Inside the library, a builder that takes a live value hands it
over with `LiveValue::layout_in` / `paint_in`, which declare what the
widget follows; there is no public call for it, because there is nothing for an author to declare.

### Events, keys, focus

- **`GridKey`** (renderer-agnostic): `Char(char)`, `Enter`, `Space`, `Tab`, `Escape`,
  `Backspace`, `Delete`, `ArrowLeft/Right/Up/Down`, `Home`, `End`.
- **`Modifiers`** `{ ctrl, alt, shift, meta }` — `meta` is Cmd/Super/Win. The host
  broadcasts changes via `Event::ModifiersChanged`.
- **`PointerButton`**: `Left`, `Right`, `Middle`, `Other(u16)` — on every press and release, which
  is what lets a widget answer a right-click itself.
- **`Event`**: see [the event model](#the-event-model--the-framework-resolves-the-pointer-and-walks-the-tree)
  for the whole vocabulary. In short: hosts build `Event::Raw(RawPointer)` and the framework
  delivers the resolved events (`Click`, `RightClick`, `PointerEnter`, `Scroll`, `Drop`, `Focus`,
  …) plus `Key`, `TextInput`, `ModifiersChanged` and `Widget(WidgetIntent)`.
- **`Handled`** `{Yes, No}` — returned by `on_event`/`on_event_capture`; `Yes` stops propagation.
- **`Base::hovered()`** — whether the pointer is over this widget **or a descendant** (the CSS
  rule). Read it instead of testing `bounds.contains(pos)`: the router already resolved which
  widget the pointer is over, including what is on top and what is clipped away.
- **`FocusManager`**: `new()`, `focused() -> Option<usize>`, `advance(root, forward)`
  (Tab/Shift+Tab, wraps, honors `tab_index`), `focus_at(root, pos)` (click-focus; mouse focus
  shows no ring), `clear(root)`. It moves focus; it delivers nothing — events go in through
  `heca_grid_ui::dispatch`.

### Controlled and uncontrolled values

Six widgets hold a value the user changes: `Select`, `Tabs`, `Toggle`, `Checkbox`, `Input` and
`ScrollBar`. They all work the way React's form controls do, and they all work the same way — the
rule is written once in the library, so no widget answers it on its own.

| Widget | The caller's value | Where it starts, then its own | The user changed it |
|---|---|---|---|
| `Select` | `.value(v)` | `.default_value(impl Into<String>)` | `.on_change(Fn(String))` |
| `Tabs` | `.value(v)` | `.default_value(impl Into<String>)` | `.on_change(Fn(String))` |
| `Toggle` | `.value(v)` | `.default_value(bool)` | `.on_change(Fn(bool))` |
| `Checkbox` | `.value(v)` | `.default_value(bool)` | `.on_change(Fn(bool))` |
| `Input` | `.value(v)` | `.default_value(impl Into<String>)` | `.on_change(Fn(String))` |
| `ScrollBar` | `.value(v)` | `.default_value(f32)` | `.on_change(Fn(f32))` |

There are three ways to give the value:

- **A `Signal`** to the caller's builder — shared both ways. The user's change writes it, and setting
  it moves the widget.
- **A fixed or derived value** (a plain value, a `Memo`, a closure) to the caller's builder — shown as
  it is (React's controlled `value`). The user's change only reaches `on_change`; the widget moves
  when the caller moves the value.
- **`default_*`** — where it starts; from then on the widget keeps its own value (React's
  `defaultValue`). Giving nothing is the same as starting at the widget's empty value.

`on_change` hears **only the user's** changes — a click, a pick, a keystroke, a drag — with the new
value, typed. A change the caller makes is shown, never reported back.

```rust
// 1. Shared both ways: a flip writes the caller's signal.
Toggle::new().value(settings.wrap)

// 2. The caller decides: the box shows `locked`, a click only asks.
Checkbox::new().value(locked).label("LOCKED").on_change(|on| ask_to_unlock(on))

// 3. Starts on the second tab, then keeps the user's clicks.
Tabs::from(["OVERVIEW", "SIGNALS", "LOGS"]).default_value(1).on_change(|i| show_tab(i))
```

**From a plugin (a description).** The same names cross as properties. `value` is the plugin's
value: shown, and a user's change only sends
the `change` intent, carrying the new value as `args["value"]` — `Bool` for a toggle or checkbox,
`Text` for an input, `Float` for a scrollbar, and for a select or tabs the chosen option's value (its
index when the option has none). The control moves when the plugin describes it again.
`default_value` is where it starts; the control then keeps the user's changes.

Submitting a field is the same shape: [`Input::on_submit`](#multi-line-input) hears the whole
text, typed — `.on_submit(|text| send(text))`.

### `Scene` / `DrawCommand` / `PaintCx` (for building widgets)

`paint` receives a `PaintCx` exposing shared Tron drawing helpers (all reused so widgets
stay DRY):

| `PaintCx` method | Draws / does |
|------------------|--------------|
| `.theme() -> &Theme` | Active theme tokens. |
| `.viewport() -> Size` | Visible window size (set by the host via `.with_viewport(size)`); overlay widgets use it to flip/cap their popup. Defaults to "infinite" for headless callers. |
| `.rect(rect, fill, Option<Border>, radius, Option<Glow>)` | Rounded rect + optional border + glow. |
| `.drop_shadow(rect, radius, Shadow)` | Soft **drop shadow** behind a shape (dark, blurred, offset). Darkens the background (reads on dark themes, unlike the additive glow) and is independent of the glow/border tokens. Call before the shape's fill. Used by `Dialog` to lift off the scrim. |
| `.focus_ring(rect, color, radius)` | **The** keyboard focus outline for every widget — a thin accent-toned ring drawn *just outside* `rect` (CSS-`outline` style, offset gap), corner radius widened to stay concentric. Visible whether or not the widget has its own border (works on borderless Ghost/Link buttons). Width = `focus_border_width`; halo tracks `glow_size`. Pair with the theme's `focus_ring`/`effective_focus_ring()`/`focus_ring_tone()` for the color. |
| `.bracket_frame(rect)` | Decorative L-shaped corner-bracket reticle (Pane/DockFrame/Dialog chrome) — **decoration, not focus** (focus uses `.focus_ring`). |
| `.text(rect, &str, color, size, TextAlign, TextStyle)` | Text centered in `rect` (per `align` horizontally, vertically centered). `TextStyle { weight, italic, letter_spacing }` is the **font** style — what the shaper does to the glyphs (`TextStyle::REGULAR` / `BOLD` / `ITALIC`, or `TextStyle::REGULAR.weight(row_weight).letter_spacing(em)`). Decorations (underline, strikethrough) are **not** here: a line is a rect, and the widget draws it — see [`Label`](#label). Italic is a *synthesized oblique*, since the embedded family has no italic face. |
| `.flash(rect, amount, radius)` | Brightening press-flash overlay (see `Flash`). |
| `.dim(rect, radius)` | Background scrim — the standard disabled look. |
| `.paint_base(&Base)` | Background/border/glow from a base's style. |
| `.outline(\|cx\| …)` | Paint the closure **over this widget's children**. A widget paints first and its children after, so a frame drawn in `paint` sits *under* whatever the widget holds — a border under a terminal. Drawn here, it is recorded in the scene's **outline band**: after every base command, before the overlay band. The clips open around the call are re-opened for it (and closed after), so it is clipped exactly as it would have been in place — a pane scrolled inside a column keeps its border inside the column. **Inside an overlay or another outline it paints in place** (the overlay band is already on top). `Pane` uses it for its border, glow and brackets, so a pane holding a terminal frames it with nothing for the author to do; a custom widget writes `cx.outline(\|cx\| cx.rect(bounds, Color::TRANSPARENT, border, radius, glow))`. `Scene::base_layer()` returns the base commands then the outline. |
| `.with_overlay(\|cx\| …)` | Route the closure's draws to the scene's **overlay layer** (painted on top of everything) — used by dropdowns/popovers. Re-entrant: an overlay painted **inside** another overlay's paint (a `Select` in a `Dialog` body) records a **deeper segment**, and `Scene::overlay_segments()` yields segments depth-ordered — the nested panel composites above everything its parent draws, including what the parent paints *after* it. **Inside it the accent is the theme's**, not the container's: a tooltip or a menu opened from a pane that is not the active one keeps the theme's edge — so read `cx.accent()` inside the closure. |
| `.with_content_color(color, \|cx\| …)` | Scope a drawing operation to an inherited ink colour. A widget declares what its children inherit via `ToneExt::content_style`; the paint walk applies it without a custom child-paint hook. |
| `.with_accent(color, \|cx\| …)` | Scope a drawing operation to a control tone. For a widget's children, declare `ContentStyle::new().accent(color)`. A [`Button`](#button)/[`IconButton`](#iconbutton) resolves own `.accent(..)` → inherited accent → theme accent. See [the two channels](#two-things-a-container-publishes-to-what-it-holds--content-colour-and-control-tone). |
| `.control_tone() -> Option<Color>` | The inherited control tone, if a parent published one. A control with an intrinsic semantic hue (a `Destructive` button) ignores it. |
| `.content_color() -> Option<Color>` | The inherited content color, if a parent published one. Widgets that render bare text/glyphs resolve: **own explicit color → this → a theme token** (usually `foreground`). A widget with an intrinsic semantic color (`Badge::danger`) ignores it. |
| `.with_translate(dx, dy, \|cx\| …)` | Paint the closure's subtree **translated** — the same components, drawn somewhere else. Deliberately narrow: a component is laid out in exactly one place, and its bounds are the contract for drawing *and* hit-testing alike. But a control occasionally has to render content it owns but does not hold — a [`Select`](#select) shows the chosen option in its trigger while that option is away in the open list. Nothing can be in two places, so the trigger draws a second **image** of it. What is drawn this way is **not interactive** (no bounds of its own ⇒ not hit-tested, focusable or hoverable); the control's own bounds are the click target. Never use it to *move* a widget — a floating box is moved by `component::place_floating` in `on_layout`, which keeps bounds honest. |
| `.surface(rect, id)` | Place content **something else rasterised** — a terminal, an image, a video, a plugin's own canvas — in `rect`. The widget says where; the host owns the texture. `id` is opaque here: nothing about textures, formats or devices crosses into this crate. See [`Host`](#host--work-only-the-host-can-do). |
| `.backdrop_blur(rect, radius, alpha)` | **Blur whatever is already drawn behind this widget**, within `rect`. Recorded in scene order, so it blurs what came before it and nothing after. `alpha` fades the blurred copy, so a surface arriving fades its backdrop in with itself. A zero radius or alpha records nothing — a host asked to do no work still pays for a full-screen pass. |

`DrawCommand` variants: `Rect`, `Brackets`, `Text`, `Scanline`, `PushClip`/`PopClip`, `Host`.
`Scene`: `new()`, `push`, `clear`, `len`, `is_empty`, `iter`, plus the overlay layer
(`begin_overlay`/`end_overlay`, `base_layer`/`overlay_layer`), the outline band
(`begin_outline`/`end_outline`, what `PaintCx::outline` records) and, for a host,
`base_runs()`: the base layer (then the outline) cut at every `HostDraw::Surface`, as `BaseRun { draws, then }`.
Flush `draws`, put the surface `then` names where the scene put it, flush the next run over it — so a
terminal is covered by exactly what the scene draws after it. Every run is self-contained (clips open at a
cut are closed at its end and re-opened at the start of the next); a scene with no surface is one run.


**Can it be seen? — `cx.out_of_sight(rect)`.** True when `rect` is off the window or cut away
entirely by what holds it (a dock scrolled past it). Something that moves with time asks it before
booking its next frame: a card flashing below a dock's edge draws nothing and asks for nothing, and
the frame that brings it back into sight (the scroll) paints it and it books again.

#### `Host` — work only the host can do

Some content cannot be expressed as rectangles and text, and must not be forced into them. A
**terminal** is rasterised into a texture because its cell glyphs are the hottest path in the app —
drawing them as ordinary commands is rejected. A **frosted backdrop** is the frame so far, blurred,
which is a pass over what is already drawn rather than a shape.

Neither is a special case in this crate. A widget says *what it wants* and where; the host owns the
GPU and does it — the same bargain `Text` already makes, where the scene names a role and the
renderer owns the atlas.

Requests are recorded **in scene order with the clip stack resolved**, so a surface inside a
`ScrollRegion` clips like anything else, and a backdrop blurs exactly what was drawn before it and
nothing after. They carry the paint context's opacity like every other command, so a surface inside a
fading overlay fades with it — and a frost fades in with the surface that asked for it, instead of
holding the session out of focus and snapping sharp in one frame at the end of the fade.

**Native:**

```rust
// Place content something else rasterised. `id` is opaque here — no texture,
// format or device crosses into this crate.
cx.surface(self.base.bounds, self.surface_id);

// Blur whatever is already behind this widget.
cx.backdrop_blur(self.base.bounds, theme.colors.overlay_frost_radius, 1.0);
```

**Declarative:** neither is describable, and deliberately so — a described tree names widgets, and
both of these are a widget's own paint. A plugin rendering its own content gets a surface id from the
host and places it with one builder on its own widget; it never names a `DrawCommand`.

### Asking the host to lay the tree out again — `take_needs_layout`

**A repaint cannot fix a structural change.** When a widget adds or removes children between
frames — reconciling a host-owned list, revealing a subtree — the widgets *around* it are still
laid out around the shape the tree used to have. Marking it dirty repaints the same wrong
positions.

So a widget says so, and the host runs the pass:

**Showing and hiding is the common case, and it has its own setter.** `hidden` is the engine's
`display: none`, so flipping it moves every sibling — never write `style.layout.hidden` yourself:

```rust
self.base.set_hidden(true);        // sets it AND asks, in one call
```

It asks **only when the value actually changed**, which is what makes it safe to call from
`remeasure` (that runs *inside* the layout pass, so a widget syncing itself every pass cannot
request one every pass). A test fails the build if anything writes the field directly.

```rust
// For a tree that changed some other way — children added or removed:
self.base.children.remove(i);
self.base.mark_needs_layout();

```

`take_needs_layout(root)` walks the tree, uses up the requests as it reads them, and answers a
**bool** — there is nothing to union, because layout is a whole-tree pass. It is the layout twin of
the damage walk. The window runtime consumes these requests before painting. A check that must only look —
inside the library, or in a test — calls `asks_for_layout(root)`, which leaves every request for
the host to take.

**Keep the two apart.** They cost different things: a repaint is per-frame and cheap, a layout pass
re-measures the whole tree. A widget that only changed colour must call `mark_needs_paint` and
nothing else.

> The case that asked for it: a [`ToastStack`](#toaststack) drops a dismissed card only once its
> exit has **played**, which is several frames after the click. Nothing re-laid-out at that moment,
> so the cards below kept their old positions — and the gap where the card had been simply sat
> there until an unrelated click happened to trigger a layout.

### Reading a box — `offset_box` / `scroll_size`, now or followed

Every layout leaves each widget two numbers, measured **before any scroll or placement shift** —
scrolling moves what is painted, never these:

| Reader | DOM | What it is |
|---|---|---|
| `base.offset_box()` → `Rectangle` | `offsetLeft` / `offsetTop` / `offsetWidth` / `offsetHeight` | its box, relative to its parent's box |
| `base.scroll_size()` → `Size` | `scrollWidth` / `scrollHeight` | how far its content reaches from its top-left: the farthest edge of the children it lays out (a placed child and a hidden one are not part of it), never less than its own size |
| `base.offset_box_signal()` → `ReadSignal<Rectangle>` | a `ResizeObserver` | the same box, as a value to follow |
| `base.scroll_size_signal()` → `ReadSignal<Size>` | — | the same reach, as a value to follow |

**Which to use where.** Read in `on_layout`, paint or an event — `offset_box()` /
`scroll_size()`: the pass writes them before the widget's own `on_layout`, so they are this
layout's there. Follow from a builder or a memo — `offset_box_signal()` / `scroll_size_signal()`:
the pass publishes them once it is done, only the ones that changed and all together, so a follower
runs once per layout with every box final, and a scroll wakes nobody.

```rust
// an underline that follows the selected tab, read from the tab itself
let tab = selected_tab.base().offset_box_signal();
underline.left(move || tab.get().loc.x).width(move || tab.get().size.w)

// a region clamping its scroll in its own on_layout, to this layout's content
let bottom = self.base.scroll_size().h - self.base.bounds.size.h;
```

A followed box that changes the layout runs it again, and that publishes the boxes again; equal
values stop it at once. A follower that never settles — its width answering its own box — is
reported once per occurrence through `defect`, and the boxes it loops on are held at their last
value, so it stops waking frames; a layout that gives one of them a value the loop never wrote lets
it go.

### `clock` — what time it is, for every widget that moves with time

A flash pulsing, a caret blinking and a double click told from two clicks all ask
`heca_grid_ui::clock::now()` — and "how long since" `clock::since(then)`, never `Instant::elapsed` —
never the system's clock directly. It is `heca_core::clock`, the same clock the layout's
animations (a column sliding, a pane growing) read, so holding it holds those too; a lint
(`heca-core/tests/one_clock.rs`) fails on a direct read of the system's clock. In the app it *is*
the system's clock. A test **holds** it and moves it by hand, so it says "100 ms later" instead of sleeping —
it sees exactly the frames it asked for on any machine, however slow or busy:

```rust
heca_grid_ui::clock::hold();                                   // time stops for this thread
flash.repeat_for(Tone::Warning, Duration::from_secs(1));
while let Some(delay) = root.next_redraw() {
    heca_grid_ui::clock::advance(Duration::from_secs_f32(delay)); // the frame the widget asked for
    // … tick, lay out, paint, look at the scene
}
heca_grid_ui::clock::release();                                // the system's clock again
```

The held time is per thread. **A widget that keeps time reads `clock::now()`** — reading the system
clock directly makes it untestable without sleeping, and a test that sleeps fails on a slow machine.

**Stepping together — `clock::until_beat(period)`.** Anything that moves in steps (a flash at its
theme's steps a second) waits for the next beat of `period`, counted from one instant shared by the
whole program, instead of from when it started. Two things stepping at the same rate then step at
the same instants and one frame draws both: four cards flashing cost what one does.

### `Flash`

The fade a press flash and a [`FlashHandle`](#flashhandle) run on: snaps to `1.0`, fades to `0.0`.
**A widget does not hold one for its press**: every widget's [`Base`] holds its press flash, and the
framework lights, fades and draws it — see [What a widget shows of its
state](#what-a-widget-shows-of-its-state).

### `FlashHandle`

**A pulsing light on any widget.** Use this for a status change, a completed
operation or a plugin event. It reuses `Flash` through the shared framework paint
walk. The component needs no timer, custom painting, `tick` forwarding, key or id.

```rust
use heca_grid_ui::prelude::*;

let flash = FlashHandle::new();
let row = Row::new()
    .animation(Animation::Fade)
    .flash(flash)
    .child(Label::new("Background operation"));

// From the operation's event handler:
flash.trigger(Tone::Success);
```

The two declarations answer different events. `show()` and `close()` drive the fade; binding
`flash` does not start a pulse. A notification can request attention while the row is already on
screen. Its border moves and fades with the row, but `flash.clear()` removes only the feedback.
For pane notifications the client filters revisions before triggering the handle: a retransmission
does not restart the pulse, and an acknowledgement of an older revision cannot clear a newer one.

`FlashExt` is implemented for every `Component` and exported in the prelude.
The same `.flash(handle)` works on a `Surface`, `Card`, `Row` or a custom plugin
widget. A new handle is idle. Copying a handle shares the request, so several
widgets can flash together. `trigger(tone)` starts a finite burst using the theme's
pulse count. `pulse(tone)` emits exactly one pulse with the same themed colour and duration.
`repeat(tone)` keeps pulsing until `clear()`, for an operation awaiting
acknowledgement. `repeat_for(tone, duration)` caps the total repeating time. Repeating pulses rise
and fall smoothly; their cadence comes from the same theme. `set_repeat_duration(Some(duration))`
changes the cap without restarting the request; `None` removes the cap. This also lets a config
reload update an existing request without replaying the event. `clear()` stops every
target sharing that handle. Another explicit trigger restarts it. For example, a plugin can call `flash.repeat(Tone::Warning)`
when it needs attention, then `flash.clear()` from its existing focus or action handler.

The theme resolves `Tone::{Accent, Muted, Success, Warning, Danger}` at paint time.
Each pulse lights the border and adds a subtle glow and tint inside the widget's
bounds, then fades to a dark pause. Text, content colours and selection remain intact.
Normal clipping and frame scheduling apply. Each `PaintCx::new` automatically
re-arms the shared frame requester, so hosts need no animation-specific work.
It stops requesting frames when cleared, when a finite burst ends, or when disabled.
Hidden widgets do not keep an animation loop running.

In a **theme file**, the shared settings are:

```toml
[flash]
enabled = true
duration = "2s"
pause = "1s"
pulses = 3
frames_per_second = 15
border_width_em = 0.12
border_alpha = 235
fill_alpha = 18
glow_radius_em = 0.65
glow_strength = 0.45
```

`border_width_em` follows the target's resolved font size. `border_alpha` is the
peak border opacity, from 0 to 255; `fill_alpha` controls the subtle tint. Glow size
also follows the font. `duration` is the lit fade, `pause` the dark interval (each a motion step or a
time with its unit),
and `pulses` the finite burst count (at least one). `frames_per_second` limits the
lit fade's redraw frequency; dark pauses sleep until the next pulse through the
existing widget deadline scheduler. Set `enabled = false` to disable
these flashes. A duration of no time at all, or an invalid width, produces no animation.

An event, plugin command or existing action handler can trigger the same handle:

```rust
let flash = FlashHandle::new();
let panel = Surface::new()
    .flash(flash)
    .on_action("demo.completed", move || flash.trigger(Tone::Success));
```

Expose the action through Heca's existing action path when it should be callable
from RPC. The handle needs no registry lookup. Audio stays with the host's
configured sound service; triggering a visual flash never enables audio.

The workspace dock only paints the server session's feedback projection. Actual command
and program completions produce success/error feedback, including shell commands and editors,
without an executable allowlist or duration threshold. Enabled integrations' configured
`feedback_events` also select semantic attention events. Each new eligible event gets a revision;
metadata updates, retransmission, dock rebuild and theme changes do not create one.
Interactive command completion uses shell-integration hooks; a directly launched process also
reports its own exit. These are backend events, not inferred runtime-status transitions.

A background pane repeats gentle pulses until acknowledgement or the configured
`[settings] notification_flash` timeout in milliseconds; zero means no timeout.
A pane with actual input focus in the active OS window receives no flash and automatically
acknowledges the current revision. Timing expiry stops the flash but does not acknowledge feedback.
A palette, modal or focused dock prevents acknowledgement; mere selection is not focus.
The acknowledgement is shared by every client of that session and leaves the reported
agent status unchanged. A late acknowledgement cannot erase a newer event. New clients
receive current pending/seen revisions, not a replay of acknowledged events. Animation
and FlashHandle remain client-local. A server-granted sound is played once per pending revision,
not per animation cycle or window, using the configured status sound and
`[settings] notification_sound` (enabled by default). The default `notification_flash` is 8000ms.
For accepted values, examples, config precedence and reload behaviour, see
[Pane Feedback Settings](configuration.md#pane-feedback-settings). The timeout is the total flashing
time, not the theme's per-pulse duration; `0` is endless, not disabled. Sound accepts only
unquoted `true`/`false` and can be muted without stopping the visual feedback.

### Animations — how a surface arrives and leaves

A `Flash` draws attention to a widget while it is present. A **presence animation** moves or
fades a widget and its children together when shown or closed. Every widget accepts it; omitting
it keeps that widget's default (usually a cut; a toast slides). An explicit `None` requests a cut
even if the widget wraps a surface with its own default.

```rust
// Native
use heca_grid_ui::prelude::*;
let notice = Label::new("Updated").animation(Animation::Fade);
```

```rust
// Plugin / RPC description: {"kind":"label","props":{"text":"Updated","animation":"fade"}}
use heca_view::{build::*, ViewAnimation};
let notice = Label::new("Updated").animation(ViewAnimation::Fade);
```

**A caller names one. Nobody composes one at a call site.**

```rust
Overlay::new().panel(body).animation(Animation::Fade)
Overlay::new().panel(body).animation(Animation::ZoomFade)           // the exposé's gesture
Overlay::new().panel(body).animation(Animation::Zoom.from(0.8))     // tuned
Overlay::new().panel(body).animation(Animation::of(MyDrift::new())) // …or one you wrote
```

| | |
|---|---|
| `Animation` | The vocabulary: `None` (the default — a cut) · `Fade` · `Zoom` · `Slide` · `ZoomFade` · `Custom`, built with **`Animation::of(impl Animate)`**. Tuners: `.from(scale)` (how far away it starts — below `1.0` grows in from smaller, above it pulls back from larger) and `.seconds(s)`; a built-in with no such dimension, and a `Custom` one, are returned unchanged. The variants are also the **names a description writes** (`"zoom_fade"`, `"slide"`) — one builder, both authors |
| `Animate` | The **trait**, and the extension point: `enter()` / `leave()` begin an arrival and an exit · `cancel()` settles fully present · `tick(dt) -> bool` advances it · `is_leaving() -> bool` says whether the surface may be taken away yet · `frame() -> AnimationFrame` is what to draw · `duration() -> f32` (default `0.0`) is how long one gesture takes |
| `AnimationFrame` | `{ opacity, scale, offset }` — the whole vocabulary a surface's presentation needs, plus `IDENTITY`, `over(other)` (compose: multiply, and add the offsets) and `apply(cx, origin, f)`, **the one place a frame becomes a picture** |
| `Presence` | Whether a surface is up, plus the **`Option<Box<dyn Animate>>`** carrying it — `enter()` / `leave()` (which own the two rules below), `follow(open)` for a signal-driven surface, `assume_open(open)` (adopt without playing — a surface born open, or one carried across a rebuild), `is_open()`, `is_animated()`, `is_leaving()`, `tick(dt)`, `frame()`. **No animation is an absence, not a null object**: nothing is ever mid-gesture, so nothing waits for it |

The parts behind the names are public too — `Fade` (`new()` both ways, `out()` for a cut in and a
dissolve out, `.seconds`), `Zoom` (`.from`, `.seconds`), `Slide` (`.from(SlideFrom)` for the edge,
`.distance(px)`, `.seconds`), `Sequence::new(lead, follow).lag(share)` and `ZoomFade` — but reach
for them only to build a gesture the vocabulary does not have. `Sequence`
is where "the dissolve **rides** the movement, lagging by a *share* of it" lives: a share, never a
second duration, so tuning the lead keeps the sequencing.

**Two rules you never write twice.** Entering a surface that is already up is not an arrival (a
rebuilt surface must not zoom open again), and entering one that is **leaving** turns it back from
where it is, in the time it had travelled — never a snap to full, never a restarted arrival. Both
live in `Presence`, so every host — the layer stack, a plugin panel host, a composing widget — gets
them for free. A host that **rebuilds** a surface does not show it again: it moves the old tree's
state over with `take_presence()` / `carry_presence(..)`, so a surface rebuilt while it leaves keeps
leaving. A gesture you write yourself turns back by implementing `Animate::turn_back`; without it,
a re-open mid-exit cuts to fully present.

A custom `Animate` that keeps moving while visible does not step or keep the window drawing
under a hidden ancestor. It resumes when shown. An exit already in flight still settles so its
owner can remove the widget. The frame supports opacity, uniform scale and translation. A
child zooms about its own origin without scaling its parent's displacement. Culling and
partial redraw use window coordinates; a moving subtree invalidates its old and new positions.
Layout and hit targets do not move. The frame cannot rotate a subtree; there is no built-in `Spin`.

**Writing one is a single new file.** `heca-grid-ui/src/animation/` is one file per animation
(`fade.rs`, `zoom.rs`, `slide.rs`, `sequence.rs`, `zoom_fade.rs`, and `vocabulary.rs` for the names). A **third party** adds nothing
anywhere: they implement `Animate` in their own crate and pass `Animation::of(..)`. A built-in
shipped *by this library* is a new file plus one arm in `Animation` — the name is the only thing
written down. Either way nothing in the painter, the widgets or any host changes:

```rust
/// A surface that swings in from the left. Nothing else in the library knows this type exists.
impl Animate for SlideIn {
    fn enter(&mut self)  { self.leaving = false; self.left = Some(self.duration); }
    fn leave(&mut self)  { self.leaving = true;  self.left = Some(self.duration); }
    fn cancel(&mut self) { self.leaving = false; self.left = None; }
    fn tick(&mut self, dt: f32) -> bool { /* count down; true while going */ }
    fn is_leaving(&self) -> bool { self.leaving && self.left.is_some() }
    fn frame(&self) -> AnimationFrame { AnimationFrame::offset(self.x(), 0.0) }
    fn duration(&self) -> f32 { self.duration }
}
```

If a new animation ever makes you touch a second file, `AnimationFrame` is missing a channel — widen
it **once**, here, where every surface picks it up at the same time.

**A frame is a paint transform, never a layout number.** The tree is laid out once, at life size;
opacity, scale and offset are applied to the picture on the way out through `PaintCx`. Nothing is
re-measured, no bounds move — so a surface mid-animation is still exactly where its bounds say, and
hit-testing, focus and drag are untouched.

### Moving values — `animate(..)`, `cycle(..)`

A widget moves a single value — a toggle's knob, a tab's underline, a caret's blink — through its
base, and reads the handle where it draws. It never steps the value: the base keeps the run and the
frame walk steps it, so a widget written outside the library moves the same way.

```rust
// CSS `transition`: to each new value of its source
let knob = base.animate(move || if on.get() { 1.0 } else { 0.0 }, Transition::new(Speed::Fast));
// CSS `animation`: between two values on its own
let caret = base
    .cycle(1.0, 0.0, Cycle::new(blink).easing(Easing::Steps(Steps::None(2))).repeat_forever())
    .running(focused);
caret.restart(); // a keystroke: on again, from the start
// in paint
let x = track.loc.x + travel * f64::from(knob.get());
```

| | |
|---|---|
| `base.animate(source, Transition)` → `Animated<T>` | follows `source` (a value, a signal, a memo or a function reading signals). A new value runs for the full time from where the value is; going back takes only the share of the way it undoes; the same value changes nothing; no time at all is a cut. |
| `base.animate_flag(flag, Transition)` → `Animated<f32>` | an amount following a yes-or-no: `0.0` while false, `1.0` while true — a switch's knob, a check mark, a hover glow. |
| `base.hover_lit()` → `Memo<bool>` | hovered and enabled (CSS `:hover:enabled`), the state a control lights in: `base.animate_flag(base.hover_lit(), ..)`. |
| `base.cycle(from, to, Cycle)` → `Cycling<T>` | plays from `from` to `to` once, `.repeat(n)` times or `.repeat_forever()`, then rests at `to`. `.running(value)` plays and stops it (stopped: at `from`, no frame); `.restart()` starts it over. |
| `Transition::new(time)` / `Cycle::new(time)` | the time is a motion step (`Speed::Fast`), a time with its unit or a theme field, read when each run starts. `.easing(Easing::Linear \| Standard \| Steps(..))`, `Standard` by default. |
| `Steps::End(n)` / `Steps::None(n)` | CSS `steps(n, jump-end)` / `steps(n, jump-none)`; no jumps at all moves at an even pace. |
| `Interpolate` | what a value needs to move: implemented for `f32`, `f64`, `Color` (the theme's one mixer), `Point`, `Size` and `Rectangle`; a value of your own implements it the same way. |

Nothing moves before the widget is laid out, and nothing moves — and no frame is asked for — while
the widget or any parent is hidden; shown again, a transition is at its source's value and a cycle
starts over. Everything the widget follows stops when the widget is dropped.

A value a widget only *shows* is followed with `value.paint_in(signal, &mut base)` (drawn again
when it changes), `value.layout_in(signal, &mut base)` (measured and drawn again) or
`value.show_in(signal, &base)` (kept equal) — the doors heca's own builders use.

### Search — matching, ranking by use, and query history

`heca_grid_ui::search` — a capability a widget **embeds**, the way anything that needs to scroll
nests a [`ScrollRegion`](#scrollregion). It owns the matcher, the ranking and the history so a
searchable widget owns none of them.

**No filesystem, no clock, and no widget type is named in the module.** That is what keeps it
testable without a window and reusable by whatever searches next.

```rust
use heca_grid_ui::search::{SearchModel, SearchStore};

// The store is the HOST'S: a palette is rebuilt every time it opens, and a memory
// living in the widget would be empty every time.
let store = Rc::new(RefCell::new(SearchStore::new()));
let mut search = SearchModel::new("command", store);   // "command" is the scope
```

| Call | When | What it does |
|------|------|--------------|
| `.rank(&items, query, key)` | filtering | Returns `Vec<Ranked>` — index into `items`, score, and the matched character indices. `key` yields `(Option<&str> id, &str text)`. |
| `.rank_with_secondary(&items, query, key)` | filtering items that also have a description, folder or body | The same, where `key` yields `(Option<&str> id, &str text, Option<&str> secondary)` and the query is matched against the secondary text too. `Ranked::hits` are the matches in `text`, `Ranked::secondary_hits` those in the secondary text (an item may match either or both). **A match on `text` always ranks above a match on the secondary text alone**, whatever either scored and however much the secondary-only item has been used; within each group the order is score plus use. An item with `None` is matched on `text` alone, so a list opts in by what it supplies. |
| `.handle(intent, query)` | on `MenuHistoryUp`/`Down` | Walks the history. Returns `SearchAction::SetQuery(..)` to apply, or `Ignored`. **The whole of history navigation** — a widget that walks a history itself has copied this. |
| `.query_changed()` | the user typed | Leaves the history walk; the field is theirs again. |
| `.record_run(query, id)` | something ran | Remembers the query (for recall) and the id (for ranking). Only on a run — an abandoned search is not one anyone wants back. |

**A second text to search.** A name is what a user types first, but a half-remembered word often
lives in the second line — a session's folder, a notification's body. An item offers it as its
secondary text and `rank_with_secondary` matches it as well; nothing else about the item changes. A
text match still leads, and the highlight (`Label::marks`) is drawn from `hits` on the title and
from `secondary_hits` on the second line, wherever each matched. The palette turns this on **per
mode** (`CommandPalette::match_description_in`, below), never per row and never at a call site.

**Identity is optional.** `key` returns `Option<&str>`; an item without an id matches and sorts
normally and simply carries no ranking boost, so nothing has to grow an id field to become
searchable.

**Ranking** is the match score plus a frecency boost — use count (which wins from the *second* use)
and recency, capped so a much-used entry never overtakes a clearly better textual match. Recency is
**distance in a use-sequence, never a timestamp**: no clock in a UI library means no skew and tests
that assert exact numbers.

**Matching takes the best alignment, not the first.** A single greedy pass reads the query out of
whatever comes earliest — `left` against `Toggle Left Sidebar` took the `l`/`e` from *Toggle* and
then the `f`/`t` of *Left*, never matching the word, and scored the same as a clean match.

#### Scopes — a second search surface

**A scope is not built, it is named.** It is a plain string you choose — a namespace label for
"whose memory is this" — handed to `SearchModel::new`, created on first use and registered nowhere.
Any string works; the convention is a lowercase singular noun for *what is being searched*:
`"command"`, `"pane"`, `"workspace"`, `"file"`.

It is **not** a sigil and not an icon. VS Code's `>` / `@` / `:` are *query prefixes* — a UI gesture
for switching which list you are looking at — and a scope is the storage key behind one. A surface
could read the prefix and repoint its model at a different scope, but the two are separate ideas and
neither implies the other.

```rust
// Three surfaces that will not tread on each other. The strings are chosen here and
// nowhere else — there is no enum to extend and nothing to register.
let commands = SearchModel::new("command",   state.search_store.clone());
let panes    = SearchModel::new("pane",      state.search_store.clone());
let files    = SearchModel::new("file",      state.search_store.clone());
```

They become keys in the persisted file the first time each one records something:

```json
{
  "version": 2,
  "scopes": {
    "command": {
      "history": [{ "query": "clo",  "at": 1754300000 }],
      "uses":    [{ "id": "close_pane", "count": 7, "last_used_at": 1754300000 }]
    },
    "pane": {
      "history": [{ "query": "nvim", "at": 1754300100 }],
      "uses":    [{ "id": "~/projects/heca:nvim", "count": 3, "last_used_at": 1754300100 }]
    }
  }
}
```

Note the second scope's ids: **an id is whatever you rank by**, and it is persisted, so it has to
mean the same thing tomorrow. An action name does. A pane's numeric id does not — it is unique
within a session and meaningless after a restart, so a ranking keyed on it would accumulate dead
keys and rank nothing. For rows that outlive nothing, rank on a natural key (a path plus a program,
a workspace's name) or pass `None` and take pure text matching.

Worked end to end — a widget that filters a list of its own and remembers what was picked:

```rust
struct PanePicker {
    base: Base,
    panes: Vec<PaneEntry>,      // { id: String, title: String }
    query: Input,
    selected: usize,
    search: SearchModel,        // handed in by the host, over a scope of its own
}

impl PanePicker {
    /// Filtered + ordered. The matcher, the smart-case rule and the ranking by past
    /// picks all live in the model; this reads the answer back.
    fn results(&self) -> Vec<Ranked> {
        self.search.rank(&self.panes, &self.query.value_str(), |p| {
            (Some(p.id.as_str()), p.title.as_str())
        })
    }

    /// Painting a row: the marks come from the match, not from the widget.
    fn row_label(&self, r: &Ranked) -> Label {
        Label::new(self.panes[r.index].title.clone())
            .truncate(Ellipsis::End)
            .marks(r.hits.clone())
    }

    fn run_selected(&mut self) {
        let results = self.results();
        if let Some(r) = results.get(self.selected) {
            let query = self.query.value_str();
            let id = self.panes[r.index].id.clone();
            (self.on_pick)(&id);
            // The only persistence call a consumer makes — and it is not a save.
            self.search.record_run(&query, Some(&id));
        }
    }
}

impl Component for PanePicker {
    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        match ev {
            // History: forwarded, never walked here.
            Event::Widget(i @ (WidgetIntent::MenuHistoryUp | WidgetIntent::MenuHistoryDown)) => {
                let q = self.query.value_str();
                if let SearchAction::SetQuery(text) = self.search.handle(*i, &q) {
                    self.query.set_value(&text);
                    self.selected = 0;      // NOT `query_changed` — that ends the walk
                }
                Handled::Yes
            }
            // A real keystroke leaves the walk behind.
            Event::Key { pressed: true, .. } => {
                let handled = dispatch(&mut self.query, ev);
                self.search.query_changed();
                self.selected = 0;
                handled
            }
            _ => Handled::No,
        }
    }
}
```

Nothing here saves anything: the host writes when `SearchStore::revision()` moves.

The two share the store and share nothing else: separate query histories, separate rankings. The
scope name is what the persisted file is keyed by, so a new surface appears there on its first save
and `clear_search_history scope=symbol` addresses exactly it.

Keyed from the first line ever written, deliberately: retrofitting a key into a file that already
exists means migrating it, so `"command"` was never allowed to be implicit even while it was the only
one.

**What does not exist yet:** nothing switches scope at runtime. VS Code-style `>` / `@` / `:` modes
would be one surface changing which scope its model points at as the query prefix changes — the
storage supports it, the UI does not do it.

**The two intents are shared vocabulary**, not one widget's feature:
`WidgetIntent::MenuHistoryUp` / `MenuHistoryDown`, bound in `[keys.widgets]` as
`menu_history_up` / `menu_history_down` (Shift+Arrows and Ctrl+p / Ctrl+n by default). Up is older;
past the newest, the field gets back the draft the walk interrupted.

**Marks:** feed `Ranked::hits` to [`Label::marks`](#label) and the widget draws the highlight — do
not paint it yourself.

#### Persistence is the host's

The library holds the data; the app owns the path, the format and the failure behaviour. In heca
that is `heca/src/search_state.rs` → `~/.local/share/heca/search-history.json`
(`~/Library/Application Support/heca/` on macOS), loaded once at startup.

**A consumer never calls save.** `SearchStore::revision()` bumps on every `record_run`, and the host
calls `search_state::persist_if_changed(state)`, which writes only when it moved. Making every
consumer remember to save would mean the second one silently stops being remembered, with nothing to
report it.

Settings: `search_history` (off ⇒ the file is neither written nor read), `search_history_size`
(queries per scope, 50), `search_usage_size` (ranked entries per scope, 500).

---

## Widgets

Every widget implements `Component` and embeds `Base`, so all support `.disabled(true)`,
`.tab_index(n)`, `.width/.height`, visibility, etc. (via `LayoutExt`). Below, "Builders"
lists widget-specific methods; layout/style builders come from the traits above.

> **A widget's border is inside its box; its outline is outside it** — the CSS box model with
> `box-sizing: border-box`
> ([layout.md § A border is inside the box; an outline is outside it](layout.md#a-border-is-inside-the-box-an-outline-is-outside-it)).
> A border takes layout space and is part of every size the widget is given; an outline (the
> focus ring, a selection edge) takes none. What a widget draws round its box is **declared once
> on its `Base`** — its `Outline`: the edges it may draw and the frame style. Its paint builds each
> line with `cx.edge(&self.base, edge, colour)` (or reads `cx.edge_width(&self.base, edge)`), which
> draws a border inside and an outline outside, and the layout reads the border from the same
> declaration. An edge it did not declare is 0 wide, so nothing is drawn that was not laid out; no
> widget writes a width of its own.
>
> ```rust
> // in a widget's constructor
> let base = Base::new().outline(Outline::of(Edge::Theme));                    // a control
> let base = Base::new().outline(Outline::of(Edge::Selection).or(Edge::Measured(ring_width))); // a row
> let base = Base::new().outline(Outline::of(Edge::Theme).style(FrameStyle::Bracketed));       // a card
> // in its paint
> let border = cx.edge(&self.base, Edge::Theme, colour);
> ```
>
> The borders: `Edge::Theme` (the theme's border), `Edge::Style` (the style's `.border(..)`, worn
> by every outline), `Edge::ThemeWhenStyled` (the theme's width while the style carries a border),
> `Edge::Px(w)` (a width of its own) and `Edge::Panel` (a floating panel's edge under the theme's
> `overlay_frame`). The outlines: `Edge::Selection` (the selection outline), `Edge::Token(t)` (a
> width of its own), `Edge::Stroke` (a line through the box, half its width each side) and
> `Edge::Measured(f)` (a measure of its own, from the theme and its font). The catalog check
> paints every kind and fails when one draws past its box further than its outlines reach.
>
> **Every line is built through that one door; no widget places a line by hand** (the syntax
> check's `border-placement` rule refuses `Border::inside` / `Border::outside` outside the paint
> context and the scene):
>
> ```rust
> let frame = cx.edge(&self.base, Edge::Theme, colour);        // its own border or outline
> let style = cx.style_border(&self.base);                     // the border its style asks for
> let pill = cx.mark(&self.base, Edge::Selection, colour);     // a line round a mark inside its box
> cx.outlined(chip, fill, colour, width, radius, None);        // a mark over a box, not its frame
> ```
>
> A mark painted on a rect inset into the box — a selected row's pill, a cursor ring — takes its
> line from `cx.mark`, drawn inside the mark, so it never reaches the box's edge. The style's
> `.border(colour, width)` stores a `StyleBorder` (colour and width, no side): where it is drawn is
> the door's. A floating panel's edge is declared where the panel is composed — `Overlay::panel`
> gives it `Edge::Panel` worn while the overlay is `decorated` (`Outline::worn_while`, a live value),
> and `Edge::THEME_OUTLINE` is the theme's border width drawn as an outline.

> **A widget composing its own parts writes them in its constructor's expression** —
> `Base::child`, the same door as `Parent::child`, for a widget that is not a container (an icon
> button, a checkbox, a tag): it says what it is made of, and its callers still cannot add children
> to it. A builder that adds to a part goes through the same door (`IntoChildren::attach`), so a
> list that follows a value (`BoundChildren`) stays in step wherever it lands.
>
> ```rust
> let base = Base::new()
>     .outline(Outline::of(Edge::Theme))
>     .radius(RadiusToken::CONTROL)
>     .child([WidgetModel::new(part), WidgetModel::new(label)]);
> ```

### Flex

Layout-only flexible box — the workhorse for arranging children. It's the tool for grouping: nest
a `Flex` inside a `Flex` to build any arrangement, including form fields (see below), so most
layouts need no dedicated widget.

⚠️ **A `Flex` is for a list of LIKE things** — a row of buttons, a column of rows — where the
children are interchangeable. The moment the children have **different jobs** (a header and a body;
a toolbar, a list and a status line), it is a [`Grid` with a track template](#grid) instead: see
**⭐ THE RULE** there. A flex stack of unlike parts ends up carrying one tuned number per child, and
a parent that counts its children to tell them apart.

- **Construct**: `Flex::row()`, `Flex::column()`.
- **Direction / distribution**: `.direction(Direction)`; `.justify(Justify)` (main-axis:
  `Start`/`Center`/`End`/`SpaceBetween`/`SpaceAround`/`SpaceEvenly`); `.align(Align)` (cross-axis:
  `Start`/`Center`/`End`/`Stretch` — the default `Stretch` makes an `Auto`-sized child fill the
  cross axis; `.align_self(Align)` overrides it for one child).
- **Gap between children**: `.gap(..)` takes **either** — `.gap(8)` for pixels, `.gap(Spacing::S2)`
  or `.gap("2")` for a **theme step** of Tailwind's spacing scale (`S0`/`Px`/`S0_5`/`S1`/`S1_5`/`S2`…`S96`).
  **Name the step**; a raw px gap is a space no theme can retune. One builder, because
  two — `gap` and `gap_spacing` — meant the docs said *prefer the token* and the token was used 8
  times against the other's 112.
- **Padding**: `.padding(..)`, `.padding_x(..)` / `.padding_y(..)`, `.padding_xy(x, y)` — each takes
  a number or a token, the same way.
- **Margin**: `.margin(..)`, `.margin_x(..)` / `.margin_y(..)` — a number or a token, like padding.
- **Sizing** (from `LayoutExt`, shared by every widget): `.width(..)` / `.height(..)`
  (`Auto` / `Px` / `Percent`); on a **child**, `.flex(n)` to take `n` parts of this box whatever it
  holds, or `.grow(f32)` (flex-grow alone, absorb leftover space). See
  [`layout.md` → Shares](layout.md#shares).
- **Traits**: `LayoutExt`, `Parent`. **No `StyleExt`, deliberately** — a `Flex` arranges, it does
  not paint, so `.background(..)` on one is a compile error rather than a missing feature. Put the
  colour on a [`Surface`](#surface) and the `Flex` inside it. See
  [Surface or Flex?](#surface-or-flex--decoration-vs-arrangement).

```rust
Flex::row().gap(12.0).align(Align::Center)
    .child(StatusDot::online())
    .child(Label::new("GRID LINK"));
```

**Form fields — grouping with two gap scales (no `Field` widget needed).** A label and its control
are one *couple* (tight); couples are separated by a larger gap. Express it with two nested `Flex`
columns at different gap steps — the inner tight gap couples label↔control, the outer roomier gap
falls *between* fields:

```rust
let field = |label, control| Flex::column().gap(Spacing::S1)   // tight: label ↔ its control
    .child(Label::new(label).color(theme.muted))
    .child(control);

Flex::column().gap(Spacing::S3)                                 // roomy: between fields
    .child(field("Confirm name", Input::new().value("pane-1")))
    .child(field("Archive target", Select::from(["SCRATCHPAD", "TRASH"])))
    .child(Checkbox::new().label("Also close its column"));
```

A [`Dialog`](#dialog) body puts the dialog's gap between its own children, so dropping the
`field(...)` groups straight into `.body(...)` gives the roomy spacing between fields with no
per-modal setup; a `Flex` handed in as one child keeps the gap it declares.

<!-- props:Flex — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `row()` | A row (horizontal main axis). |
| `column()` | A column (vertical main axis). |

<!-- /props:Flex -->

### Surface

**The generic container — the `div`.** A box that both *decorates* and *arranges*: background,
border, glow and radius, plus padding, gap, direction and children. Reach for it whenever something
needs a background or padding around its content.

- **Construct**: `Surface::new()` / `Surface::column()` (a column), `Surface::row()` (a row).
- **Decoration** (`StyleExt`): `.background(impl Into<Fill>)`, `.border(Color, width)`,
  `.radius(px)`, `.glow(Color)` / `.glow_with(..)`.
- **A background that follows the theme**: `.background(Fill::theme("surface"))` names one of the
  theme's colours (`surface`, `background`, `accent`, `border`, … — the theme's own colour fields)
  and reads it **when it is drawn**, so a theme reload repaints it with no rebuild. A colour the
  theme derives when it leaves it unset (`top_bottom_pane_background`, `selected_background`, …)
  answers with what it derives. `.alpha("scrim")` draws it at one of the theme's opacities (its
  interaction alphas): `Fill::theme("background").alpha("scrim")` is the backdrop veil the exposé
  wears. A plain
  `Color` still works (`.background(color)`) and stays that colour whatever the theme. A name that
  is not a theme colour paints no fill. A description writes the same name as its `fill` token
  (`"fill": "surface"`), resolved through the same lookup (`heca_theme::Theme::color_named`).

- **The panel look — `.elevation(PanelElevation)`**: the surface wears the material every menu,
  dialog and the command palette wear, painted by the one function they share
  (`paint_panel_chrome`): the theme's `surface` fill, its corner radius, the edge the user's
  `overlay_border_style` draws, and a drop shadow — full for `PanelElevation::Panel`, lighter for
  `PanelElevation::Hover`. It follows a theme reload. A `.border(..)` set on the surface is the
  edge's colour when the style draws one, and a `.glow(..)` is kept; fill, radius and shadow are
  the theme's. Unset (the default), the surface paints only what its own `StyleExt` says.

```rust
// A small panel floating over a terminal, in the menus' material.
Surface::column()
    .elevation(PanelElevation::Panel)
    .padding(Spacing::S2)
    .child(Label::new("3/12").muted(true).size(WidgetSize::Caption))
    .child(Input::new())
```

```rust
// The same from a plugin (heca-view SDK) — realize calls the same builder.
Surface::new().elevation(ViewElevation::Panel).child(Label::new("3/12"))
// JSON: { "kind": "Surface", "props": { "elevation": "panel" }, "children": [ … ] }
```
- **An outline — `.outlined(true)`**: a frame round the content with nothing behind it, in the
  theme's own border colour and border width and half its corner radius (a frame, not a pill), read
  when it is drawn — so a theme
  reload repaints it with no rebuild. Where `.border(Color, width)` is a colour and a number chosen
  at the call site, this follows the theme. A `.background(..)` or `.glow(..)` set on the surface is
  still painted. A description writes `"outlined": true`.

```rust
// A run of dots, framed while it is on screen.
Surface::row().outlined(on_screen).padding(Spacing::S1).gap(Spacing::S1).child(dots)
```
- **Arrangement** (`LayoutExt`, `Parent`): the same `.padding*` / `.pad_*(Spacing)` / `.gap*` /
  `.width` / `.height` / `.grow` / `.child(..)` as [`Flex`](#flex).
- **Traits**: `LayoutExt`, `StyleExt`, `Parent`.

<!-- props:Surface — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A vertical surface (column). |
| `row()` | A horizontal surface (row). |
| `column()` | A vertical surface (column). Alias for `Surface::new`. |
| `.elevation(elevation)` | Look like a panel that sits above the page — the same material as a menu, a dialog or the command palette: the theme's `surface` fill, its corner radius, the edge the user's `overlay_border_style` draws, and a drop shado… |
| `.outlined(outlined)` | Draw it as an outline — a frame round its content with nothing behind it: the theme's border colour and border width, and half its corner radius (a frame, not a pill), read when it is drawn, so a theme reload repaints it… |

<!-- /props:Surface -->

#### Surface or Flex? — decoration vs arrangement

They are the same box split by job, and the split is **enforced**, not merely advised: `Flex` has no
`StyleExt`, so `.background(..)` on one does not compile. That error is the rule doing its work —
it is not a missing feature, and the answer is never to add the colour somewhere else.

| you need | reach for |
|---|---|
| arrange children — direction, justify, align, gap | **`Flex`** |
| a background, border, radius or glow behind content | **`Surface`** |
| both | a **`Surface`** with a `Flex` inside it |

The last row is the common shape, and it composes exactly like HTML: the surface is the painted
box, the flex is how its contents line up.

```rust
// A strip with its own background, contents pushed to either end.
Surface::new()
    .background(theme.colors.surface)
    .padding_y(Spacing::S1)                       // token, not px — see Flex
    .width(Length::Percent(1.0))
    .child(
        Flex::row()
            .justify(Justify::SpaceBetween)
            .align(Align::Center)
            .child(Tag::new("~").segment(TagSegment::new(Label::new("zsh")).leading(Icon::new(Glyph::Terminal))))
            .child(Flex::row().gap(Spacing::S1).child(close_button)),
    );
```

**Do not give the box a height to make it fill a strip.** Let it size to its content and let the
parent give it the space — a height computed from the font is a measurement standing in for "as
tall as what is in me", and anything else placed in the same slot then has to reproduce the same
arithmetic. If something outside needs to know how tall it came out, **measure the laid-out tree**
rather than recomputing it.

```rust
Surface::column().padding(16.0).gap(8.0)
    .background(theme.surface).border(theme.accent, 1.5).glow(theme.glow).radius(4.0)
    .child(Label::new("PANEL"));
```

### Card

A titled, padded column surface (header label + body).

- **Construct**: `Card::new(title)`.
- **Traits**: `LayoutExt`, `StyleExt`, `Parent`. Add body content with `.child(...)`.

```rust
Card::new("POWER").background(theme.surface).border(theme.accent, 1.5)
    .child(Label::new("98%").font_size(TextSize::Xl2));
```

<!-- props:Card — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(title)` | A card with a `title` header label. Add body content with `.child(...)`. The text is fixed or one that changes — the values `Label::new` takes. |

<!-- /props:Card -->

### Panel

A titled **section** container: an optional heading over body content.

The difference from [`Card`](#card) is presentation, not structure. A `Card` is a card — padded 18,
framed with the theme border and radius, meant to stand apart. A `Panel` is a slice of a region (a
plugin's section of a sidebar), so it is quiet by default: no frame of its own and lighter padding.
Give it a fill or a border through `StyleExt` when it should stand out.

- **Construct**: `Panel::new()` (untitled) or `Panel::titled(title)`.
- **Builders**: `.title(impl Into<String>)` — an empty title hides the header **and its rule**,
  rather than leaving a blank line or a bare rule across the top of the content.
- **Shape**: heading, a [`Separator`](#separator) under it, then the body. The rule is what makes
  the title read as a header band rather than the first line of content; it takes the theme's
  border colour like any other separator.
- **Live title**: `.title(..)` / `Panel::titled(..)` take a fixed text or one that changes; to
  retitle a mounted panel, give it your own `Signal<String>` and set that.
- **Traits**: `LayoutExt`, `StyleExt`, `Parent`.

```rust
Panel::titled("Containers")
    .child(Label::new("nginx"))
    .child(Label::new("postgres"));
```

**Declarative:**

```rust
ViewNode::new(WidgetId::Panel)
    .text("Containers")                       // `text` is the heading, as it is for Card/DockFrame
    .child(ViewNode::new(WidgetId::Label).text("nginx"));
```

The heading is a real `Label` child, created up front and hidden until a title is set — so `title`
works whether it is applied before or after the children, which is what a description needs since
properties are applied after children are attached.

<!-- props:Panel — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | An untitled panel. Add content with `.child(...)`; add a heading with `title`. |
| `titled(title)` | A panel with a heading. The same as `Panel::new().title(t)`. |
| `.title(title)` | Set the heading — fixed, or a value that changes (a `Signal<String>`, a function reading signals), followed in place. An empty title hides the header rather than leaving a blank line. |

<!-- /props:Panel -->

### Pane

The typed described container is `heca_view::build::Pane::new()`. It accepts arbitrary described
children and nested layouts through `.child(...)`, with `border_style(ViewFrameStyle)`,
`border_color(...)` and `blur(...)`. It constructs the same generic frame as the native widget;
there is no built-in Terminal requirement or automatic header.

> **A pane is only its frame — what it holds keeps its own space.** `Pane::new()` has no padding:
> the content sits against the border unless the content says otherwise. Each kind of content
> declares its own measure in the theme and pads itself — the terminal its
> `widgets.terminal.padding` (overridden by `[appearance.terminal] padding`), the header above it
> `widgets.pane_header.inset`. A new content (a browser, an editor) does the same: one theme measure
> of its own, read where it lays itself out. Nothing to register and nothing for the pane to know;
> a content that declares nothing gets 0.
>
> ```rust
> Pane::new()                                   // the frame: border, glow, radius
>     .child(
>         Flex::column()
>             .padding(Space::theme(measure!(widgets.terminal.padding)))   // the content's own space
>             .child(terminal),
>     )
> ```
>
> **Its frame is never cut by what holds it.** The frame is the pane's border, drawn inside its
> box (CSS `box-sizing: border-box`), and the glow beyond it. What the pane holds is laid out
> inside the frame — its one width, declared in its `Outline`
> ([layout.md](layout.md#a-border-is-inside-the-box-an-outline-is-outside-it)) — so at padding 0
> the frame touches the container's edge, and two panes at gap 0 have frames that touch without
> overlapping. The glow is given no room; a clipping container lets it through
> on every side where the pane lies inside it (`PaintCx::frame`), and cuts it only where the pane
> itself runs out of view.


A generic container for sidebars/panels with three **border styles**
([`FrameStyle`](#theme-glowlevel--intensity), the theme's own vocabulary — the same one
[`Overlay`](#overlay) uses for its edge), set with `.border_style(..)` or the shorthands
`.frameless()` / `.bordered()` / `.bracketed()`:

> **It is `border_style`, not `frame`.** All three choices are about the border — none, a
> continuous line, corner brackets — which is what CSS calls `border-style`. It is not `.border`
> because [`StyleExt::border`](#builder-traits) already takes the colour and the width; CSS splits
> the three for the same reason. The app's `[appearance] border_style` converts straight into it,
> so no caller translates a config value into a widget enum — the six-line host function that used
> to do exactly that is deleted.

- **`None`** — background fill only.
- **`Bordered`** (default) — a clean continuous border. Width comes from
  `theme.border_width` (read at paint, so the global border control governs it)
  **unless** an explicit `.border_width(w)` override is set on the pane; color
  from `.border_color(c)` (takes an `Option` too — `None` leaves it as it was), else an explicit
  `.border(color, _)`, else `theme.border`.
- **`Bracketed`** — the self-contained corner-bracket reticle (`PaintCx::bracket_frame`):
  bright rounded corners over a dimmed continuous line, sharing the theme corner radius, in
  `theme.accent` unless the pane sets `.border_color(c)`. It does **not** also draw `style.border`.

`.border_color(c)` colours the frame in every style — the line of `Bordered`, the brackets of
`Bracketed`. Unset, a border takes the theme `border` colour and brackets the accent.

Any widget can follow an accent, e.g. `Pane::new().accent(pane_colour)` where `pane_colour`
is a `Signal<Color>`. It and its descendants repaint in place; a child with its own colour or
glow multiplier keeps it. The wire property `accent` still takes a fixed colour or theme name.

`background`, `Pane::border_color` and `Pane::blur` also accept live values. A fixed `None`
does not override an earlier builder. A live source owns the property: when it changes to
`None`, the fill, border colour override or frost is cleared on the **same** widget.
Described panes still take the fixed property forms above; Rust signals are not wire data.

```rust
use heca_grid_ui::{Pane, Spacing, StyleExt, style::Fill};
use heca_reactive::{SignalGet, signal};

let floating = signal(false);
let pane = Pane::new()
    .background(move || floating.get().then_some(Fill::theme("surface")))
    .blur(move || floating.get().then_some(Spacing::S2));
```

Border width follows `theme.border_width` (`0` ⇒ no frame) unless overridden per
pane with `.border_width(w)` — used to let one surface (e.g. a self-themed sidebar
shell) carry its own thickness independent of the global control. Reads
`theme.radius` (or `.radius(r)`) / `theme.border_width` / `theme.accent`. In the
app the frame mode + width + radius are configurable per surface under the nested
appearance tables (`[appearance.pane]` / `[appearance.sidebar]`, each with
`border_style` / `border_width` / `border_color` / `border_radius`), and a
bracketed surface sizes and colours its reticle from the same per-surface
width/radius/colour via `bracket_frame_with`.

- **The frame is painted over the children.** The fill goes under what the pane holds; the border,
  glow and brackets are drawn through [`PaintCx::outline`](#scene--drawcommand--paintcx-for-building-widgets), so a pane that holds a
  `Terminal` is not covered by it. Nothing for the author to do.
- **Construct**: `Pane::new()` (column) / `Pane::row()`.
- **Frame**: `.border_style(FrameStyle)` (or `.bordered()` / `.bracketed()` / `.frameless()`),
  `.border_width(w)`, `.border_color(c)`, `.radius(r)`. Each unset one follows the theme, so the
  global controls still drive every pane that does not set its own. The width in
  `.border(color, width)` is not used on a pane — `.border_width(w)` is the builder that sets it.
- **Current** (ARIA `aria-current`): `.current(value)` says whether this is the pane the keyboard is in — a `bool`, a
  `Signal<bool>` or a function reading signals, followed in place, nothing rebuilt. While active
  the frame takes `.active_border_color(c)` (unset keeps the resting one) and
  `.active_glow(radius, intensity)` in that colour, at the same width — a change of focus moves
  nothing; what the pane holds is tinted
  with the frame colour, and the keyboard lands on the pane when nothing inside holds it.
- **Blur**: `.blur(radius)` blurs what is drawn behind the pane by `radius` — a step of the
  theme's rhythm (`Spacing::S3`), a theme measure, or the user's own measure — in scene
  order — it blurs what lies under it and nothing of what comes after, its own content included. A
  floating pane that should show what is under it says this instead of filling itself.
- **No built-in title.** The pane is a frame + child container only. The app's pane-info **header**
  is composed *inside* the pane top (see the showcase's in-pane info bar demo), so frame decoration
  and the header stay independent — composing widgets beats a bespoke border-straddling title that
  fought the transparent terminal pane. The header is a space-between [`Row`](#flex)/[`Flex`](#flex)
  of a segment [`Tag`](#tag) (left) and an [`IconButton`](#iconbutton) cluster (right) — each button a
  tooltip'd pane action (add-pane / move-left / move-right / close).
- **Traits**: `LayoutExt`, `StyleExt`, `Parent`.

```rust
// A sidebar-style shell: its own bracket width, corners and colour.
Pane::new().bracketed().border_width(2.0).radius(7.0).border_color(theme.danger)

// A frame that lights up while its pane has the keyboard.
Pane::new()
    .border_color(idle).border_width(1.0)
    .active_border_color(lit).active_glow(12.0, 0.6)
    .current(move || focused.get() == Some(id))

Pane::new().width(Length::Px(320.0)).gap(2.0).background(theme.surface)
    .child(Row::new().variant(RowVariant::List).child(Label::new("DASHBOARD")).marker(ActiveMarker::Bar).current(true))
    .child(Row::new().variant(RowVariant::List).child(Label::new("SETTINGS")).marker(ActiveMarker::Bar));

// In-pane info bar: segments (left) + action buttons (right), inside the pane top.
Pane::new().bordered().background(theme.surface).border(theme.accent, 2.0).padding(8.0)
    .child(
        Flex::row().justify(Justify::SpaceBetween).align(Align::Center)
            .child(
                Tag::new("Neovim")
                    .leading(Icon::new(Glyph::FileCode).size(13.0).color(theme.accent))
                    .segment(/* branch · diff-stat … */),
            )
            .child(
                Flex::row().gap(2.0)
                    .child(Tooltip::new(IconButton::new(Icon::new(Glyph::FolderSimplePlus)), "Add pane"))
                    .child(Tooltip::new(IconButton::new(Icon::new(Glyph::FolderSimpleMinus).color(theme.danger)), "Close")),
            ),
    );
```

<!-- props:Pane — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new vertical (column) pane with the default `FrameStyle::Bordered`. |
| `row()` | A horizontal (row) pane. |
| `.border_style(style)` | The kind of border this pane draws — none, a continuous line, or the corner-bracket reticle. It is a border *style*, the way CSS `border-style` is, which is why it is not called `frame`: a caller who reads `.frame(..)` h… |
| `.bordered()` | — |
| `.bracketed()` | — |
| `.frameless()` | — |
| `.blur(radius)` | Blur what is behind the pane by `radius` — a step of the theme's rhythm, a theme measure by name, or the user's own measure — in scene order, so it blurs what lies under it and nothing of what comes after, its own conten… |
| `.border_color(color)` | The frame's color, whatever its style: the border of `FrameStyle::Bordered` and the brackets of `FrameStyle::Bracketed`. Unset, a border takes the theme `border` color and brackets the theme `accent`. |
| `.border_width(width)` | The frame's width (logical px), whatever its style: the border of `FrameStyle::Bordered` and the line under the brackets of `FrameStyle::Bracketed`. Unset, the frame follows the theme's `border_width`. |
| `.current(active)` | Whether this is the active pane — the one the keyboard is in. The pane follows it in place, nothing rebuilt: its frame takes the `active_*` colour and glow — one width whatever the state, so a change of focus moves nothi… |
| `.active_border_color(color)` | The frame's colour while the pane is `current`; unset, it keeps `border_color`. `None` leaves it as it was. |
| `.active_glow(radius, intensity)` | A glow around the frame while the pane is `current`, in the frame's colour: its spread `radius` (logical px) and its `intensity`. |

<!-- /props:Pane -->

#### Opening a managed pane

An extension can compose a pane directly with the native builders.

```rust
use heca_grid_ui::{Parent, widgets::{Label, Pane}};

let pane = Pane::new().child(Label::new("Readout"));
```

To open a pane owned by the session, send the catalog action `open_pane`. It takes the
required `factory` id, an optional `args` property map (empty by default), and optional
`float` (false by default). The factory uses the same inputs as the registered widget in a
described tree. An extension registers any additional factory before Heca starts. Plugins and
extensions send the same intent through their host context.

```rust
use heca_view::{Intent, PropMap, PropValue};

let open_readout = Intent::new("open_pane")
    .arg("factory", "label".into())
    .arg("args", PropValue::Map(PropMap::from([("text".into(), "Readout".into())])));
```

RPC accepts a JSON object for the same property map.

```sh
heca rpc open_pane factory=label 'args={"text":"Readout"}' float=true
```

Specify `placement` to target a workspace or column by stable id. An `index` with a
column inserts at a zero-based row. An `index` without a column inserts a new column at that
position. The index may equal the number of items to append. `beside` takes a tiled pane id,
with optional `side` equal to `left` or `right`. A floating pane accepts a workspace id.

A managed pane declares a container menu. `prefix+>` opens it for the active pane, and
`Shift+right-click` opens it for the pane under the pointer. The container menu includes the
primary actions contributed by the content and Heca's pane actions. A plain right-click within
the pane opens the content's own menu when available. On a passive label or empty space with no
content menu, it opens nothing. `prefix+F10` requests the content
menu at the keyboard focus. Components that host an engine can handle
`WidgetIntent::OpenContextMenu` to anchor that engine's menu at its own selection or focus.

Use `.container_actions(...)` to contribute to the outer menu and `.context_menu(...)`
for the component's local menu. Those declarations are independent of the component's placement.

```rust
use heca_grid_ui::prelude::*;
use heca_grid_ui::widgets::{Button, ContextMenu, Menu, MenuItem};

let readout = Button::from("Readout")
    .container_actions([MenuItem::new().label("Refresh").on_click(|| {})])
    .context_menu(
        ContextMenu::new("readout").child(
            Menu::new("Readout", "Selection")
                .child(MenuItem::new().label("Copy selection").on_click(|| {})),
        ),
    );
```

The declarative forms take entries with registered intents.

```rust
use heca_view::{DropdownItem, build::{Button, Style}};

let readout = Button::from("Readout")
    .container_actions([DropdownItem::new("readout.refresh", "Refresh")])
    .menu([DropdownItem::new("readout.copy", "Copy selection")]);
```

Both lists are empty by default. Only shown components contribute, and a nested container's
contributions belong to that container.

For a request that needs a reply, prefer a registered extension service action. It accepts the
catalog's declared arguments and can reply immediately or complete a ticket later. Service events
and projections provide subscriptions and state updates. Use a stable content identity in action
arguments when the caller needs to address a particular instance.

The session saves the factory id and its arguments. Each attached window uses the registered
factory to build its own widget tree. The factory's resource ownership still applies, including
for named terminals shared with other surfaces. An unavailable factory on restore displays its
error in the pane. Closing the pane removes its saved description.

### Terminal

A running shell or command, drawn where you place it — a dock, an overlay, a plugin's panel. It fills
the box it is put in and sizes its own grid from that box; whoever places it writes no rect, no
click handling and no drawing pass. It is a **host** widget (it needs the app's terminal processes).
Native code uses `heca::Terminal::new("shell")` for the app's `heca.shell` session; an extension uses
its handle for its own namespace. Both **get or create**: the first call creates the declaration,
and later calls return handles sharing that session. The host starts its process from the declaration.
See [extension identity and registrations](extending-heca.md#extension-identity-registrations-and-shared-terminals)
for the distinction between widget construction, named sessions and registered actions/builders.

The typed description uses `heca_view::build::Terminal::new("shell").cwd("/project").title("Shell")`.
It requires Heca's host registry, which includes the Terminal factory alongside the grid-ui
factories. An external host registers its own resource implementations. Ownership is supplied by
the host's `WidgetRegistry::realize_for` context; a serialized `owner` property cannot select
another plugin's session. Same owner/name reuses T449's native session store; configuration after
startup never restarts its process. Managed workspace creation and restoration remain P094/T452.

What it does by itself, wherever it is placed — nothing for whoever places it to write:

- **Links follow the text.** The terminal derives click and keyboard-pick targets from the
  backend's cell spans. `prefix+Shift+o` letters the links; zoom and padding move existing
  targets without recreating them. No coordinates or link handlers are part of the author's API.
- **A selection dragged past its edge scrolls the history** and stretches to the edge cell, every
  frame the pointer stays outside, faster the further away, mouse still or not; past the window's
  edge too. It keeps the pointer from the press (`capture_pointer`) without taking it from a window
  gesture.
- **Everything typed reaches the program in order**: keys, typed text and pastes go through one
  path, so text typed under load never arrives shuffled. A paste is bracketed when the program asked
  for bracketed paste, verbatim otherwise.
- **The wheel counts in lines**: a slow turn moves a line after a couple of small turns instead of
  waiting for whole notches.
- **A character the terminal font lacks** falls back to another font; one drawn in colour (an emoji,
  `⏺`) keeps its colours, a plain one takes the text colour.

```rust
let demo = heca::extension("demo");
Flex::column()
    .child(Label::new("Notes"))
    .child(demo.terminal("shell").title("Scratch shell").grow(1.0))   // the terminal demo.shell
// a command instead of the user's shell, in a folder:
demo.terminal("logs").command("tail -f app.log").cwd(dir)
```

| builder | meaning |
|---|---|
| `Terminal::new("short")` | the app's terminal `heca.<short>`, without an extension handle. Same name reuses the session; a different name creates a separate declaration. The name must be nonempty and contain no dot; refused names are reported and start nothing |
| `extension.terminal("short")` | the terminal `<extension>.<short>`. **The name is the identity and never changes.** Every call with the same name is the same terminal, so building the dock again or opening the overlay again shows the process that was already running |
| `.command("…")` | run this under the user's shell instead of the shell itself. Fixed when it starts |
| `.cwd(path)` | start in this folder. Fixed when it starts |
| `.title("…")` | default display title; defaults to the declared name. An explicit user rename wins over this declaration |
| `.header(true)` / `.header(false)` | compose the terminal-owned title bar above its surface, or omit it without reserving space. Returns an ordinary `Grid`; configure the terminal before this call and use the returned layout builders afterwards |
| `.rename()` | open the existing rename dialog for this terminal; no new shortcut. A pane-owned terminal uses the pane's existing name |
| `.run("ls")` | type a line into it and press Enter. Does nothing until it has started |
| `.kill()` | end it — the one thing that does |
| `.find()` / `.find_next()` / `.find_previous()` | open its search bar with the keyboard in the field / step to the next / previous match. Works wherever it is placed |
| `.grow(..)` / `.width(..)` … | the layout builders every widget has |

**Removing it never ends it.** Closing the dock, rebuilding the tree or hiding the overlay is like
detaching: reopening shows the same terminal. Only an explicit kill (`.kill()`, or the `terminal_kill` action), or
heca exiting, ends it; a killed one stays ended — its dock keeps showing the ended terminal, and the
declared table keeps its entry, so asking for the same name again does not start another. A terminal
in a pane is the pane's, and closing the pane ends it.

**The title belongs to the terminal content, not its frame.** For a docked or otherwise named
terminal, use `Terminal::new("logs").title("Logs").header(true)`. The same native composition is
available through `extension.terminal("logs")`; the typed description is
`heca_view::build::Terminal::new("logs").title("Logs").header(true)` and uses the same host factory.
The name uses the reusable [`Caption`](#caption) widget: small, muted text aligned with a quiet
upper-edge line, not a bordered field or chip. The same library widget is available to any other
component; the terminal does not contain a private copy of its styling or empty-text handling. It does not own
another scroll region or change the terminal process. A headerless terminal remains valid everywhere.
An empty or whitespace-only title hides the label and reserves no header space. Updating a retained
terminal handle with `terminal.clone().title("Build")` changes the mounted label; setting it to `""`
hides it, and setting a nonempty title shows it again without rebuilding the terminal. The explicit
`.header(bool)` option chooses whether this composition has a title at all; it is a construction
option, not a separate runtime visibility command. An explicit user rename still has precedence.

The terminal is reachable through the universal KeyHint picker (`prefix+/`) wherever it is placed,
with no hint declaration at the call site. A pane's letter already reaches its terminal, so that
pair keeps one letter; a layout with no letter of its own never removes its content's letter.

A named terminal's context menu offers the catalogued **Rename Terminal** action. It opens the
existing rename dialog with the current custom label, and Cancel or Escape changes nothing.
The server owns that custom label and shares it with attached windows and later attachments.
The precedence is user rename, then the author's `.title(...)`, then the declared identity.
The `terminal_rename_to` action also accepts an empty name to clear the custom label. Neither
renaming nor rebuilding changes the executable, terminal identity or running process. Durable
cross-server-restart saving remains P105/T527; a live-server title is not disk persistence.

Both rename actions accept the exact qualified resource name or its numeric runtime ID in the
existing `terminal` argument. The name is not the mutable display title and does not fall back to
the focused terminal when it cannot be found. For example:

```sh
heca rpc 'terminal_rename terminal=demo.shell'
heca rpc 'terminal_rename_to terminal=demo.shell name=Build'
heca rpc 'terminal_rename_to terminal=demo.shell name='
```

`terminal_rename` opens the dialog in an attached window. `terminal_rename_to` changes server-owned
metadata and also works without an attached window. Numeric runtime IDs are session-local; a
qualified name continues to address the resource after its display label changes. Generic resource
discovery and the read-only GUI Inspector are planned separately in P107/T552, not delivered here.

A pane-owned terminal uses the pane's rename action. The terminal's own menu carries Paste,
addressed to the terminal that declared the menu. The configured pane info bar is now part of terminal content.
The generic pane and column do not reserve header space or infer roles from child count: ordinary
one-or-many children and nested `Grid`/`Flex` compositions use the same frame.

**Wherever it is placed it is a terminal**: the wheel and the scrollbar work, and **a click gives it
the keyboard**, like any focusable. Then it hears the pointer's moves (a program that tracks the
mouse is not driven by a pointer merely passing over a panel; a pane's terminal follows the same
rule by being the focused pane), and **what is typed reaches its program** — text as text, a key that
is not text as the key with what was held (Ctrl+C is `c` and the Ctrl). Nothing is registered for
that: the tree delivers the key to the widget that holds the keyboard, and the terminal takes it.

In a dock the terminal gets the key first, as any focused widget does, and the dock's own keys (the
sidebar's `j`/`k`/`Enter`, the `focus` floor's paging keys) act on what it did not take — so a vim in
a docked terminal gets its PageUp. The one reserved key is the way out: `Escape` leaves the dock as
shipped, ahead of the terminal, so it cannot trap you. Move it in the `focus` block (see [Keybindings](keybindings.md#4-a-surfaces-own-keys--keyssurface))
and `Escape` reaches the program like any other key.

**Selecting, links and font size work wherever it is placed.** Shift+drag selects in it and the
selection is drawn over it; link hints (`prefix+/`) letter its links; Cmd-click opens one. The font
zoom is the terminal's own: Ctrl/Cmd+wheel over it, or the `pane_terminal_font_*` keys while it holds
the keyboard, step that terminal and no other — the keys reach it as the `ZoomIn` / `ZoomOut` /
`ZoomReset` widget intents, which the terminal holding the keyboard answers (a pane's terminal is
reached through the focused pane until panes join the window's keyboard).

**It searches itself.** The search bar — a query field and a match counter — is a **child of the
terminal**, drawn at its bottom-right corner by the same walk as the scrollback chip, so placing a
terminal anywhere places its search with it and nothing is wired by whoever placed it. The terminal
also paints the highlights on its matches (the current one bolder). The user opens it with the
`search_scrollback` action; a terminal that holds the keyboard answers the `find` intent too, so
`[keys.widgets] find = "ctrl+shift+f"` (also `find_next`, `find_previous`; unbound by default) opens
the search of whichever terminal has the keyboard. While the field has the keyboard what is typed is
the query, not the program's; **Enter** leaves the field and keeps the matches (`n`/`N` step), **Escape**
dismisses the search. The terminal only says what the user did; the owner finds the matches (it holds
the process) and shows them back, and an unchanged result asks for no frame.

### Grid

CSS-grid layout (taffy `display: grid`): explicit column/row tracks, named template areas, and
per-child placement. Pure layout (no styling) — the building block for rich composed rows.

> ### ⭐ THE RULE — anything with more than one PART is a `Grid` with a track template
>
> A header and a body. A header, a body and a footer. A toolbar above a list. Two parts or more,
> and the arrangement is a **track template** — `auto` for what sizes itself, `1fr` for what takes
> the rest — never a stack of `Flex` children with `grow` weights and heights tuned by hand, and
> never a parent that **counts its children** to work out which one is which.
>
> ```rust
> Grid::new()
>     .template_row("auto 1fr auto")   // header · body · footer
>     .child([header, body, footer])   // auto-placed, in order — as in HTML
> ```
>
> **Each axis is named** — `.template_row(..)` and `.template_column(..)` — because a bare
> `template` cannot say which axis it means and a reader should never have to remember.
>
> A track is written the way a stylesheet writes it — `"auto"`, `"1fr"`, `"200px"`, `"22"`,
> `"min-content"` — through one parser shared with the wire, so the line above is the same line a
> plugin writes in JSON. The `Track::{Px, Fr, Auto, MinContent, MaxContent, MinMax}` variants still work and
> are what the strings parse *to*; you should not need to type one.
>
> **A child that needs a particular place says so about itself**, as CSS has it — `grid-column` on
> the item, never a coordinate the parent writes into it:
>
> ```rust
> Grid::new()
>     .template_row("auto 1fr")
>     .template_column("auto 1fr auto")
>     .child([icon, title, badge])          // row 1, auto-placed across the columns
>     .child(body.column("1 / -1").row(2))  // row 2, the whole width
> ```
>
> Full reference: [`layout.md`](layout.md).
>
> **Why this and not a `Flex`.** The template says the whole arrangement in one line a reader can
> check against the picture. A flex stack says it in as many tuned numbers as there are children,
> spread across the file, and each one is right only for the child count it was written for. Add a
> footer and every other term needs revisiting.
>
> **The counting failure is the one to watch for.** A pane holds `[header, content]` — so the host
> asks *"does this pane have two children?"* to decide whether it has a header. Put two things in
> the body and the first is mistaken for a header. A template has no such question: a part is in the
> row it was placed in, and a missing part is a missing row.
>
> **A part is optional by being absent**, not by a flag: build the template from the parts you have.
>
> Use a [`Flex`](#flex) for a *list of like things* — a row of buttons, a column of rows
> — where the children are interchangeable and no one of them has a job the others don't.

- **Construct**: `Grid::new()`.
- **Builders (the grid holds only its template)**: `.template_row(..)` and `.template_column(..)`
  set each axis's tracks — one stylesheet line (`"auto 1fr"`, `"repeat(3, 1fr)"`) or a list
  (`["auto", "1fr"]`, `[200, 100]`, `[Track::Auto, ..]`), whichever shape you hold.
  `.template_area(..)` names areas from one row (`"dot title tag"`) or several
  (`["dot title tag", ".  sub  ."]`), `.` or `_` marking an empty cell. `.child(..)` adds one child
  or many, auto-placed in order.
- **Builders (on any child — placement is the item's own property, as in CSS)**: `.column(..)` /
  `.row(..)` (`2`, `"1 / -1"`, `"1 / span 2"`), `.column_span(..)` / `.row_span(..)`
  (`Span::All` for every track), `.area("title")`, and `.align_self(..)` / `.justify_self(..)`.
  A child that says nothing is auto-placed; an unknown area name falls back to that too. Names and
  `1 / -1` are resolved during **layout**, against whichever grid holds the child.
  ⚠️ An unreadable track is `auto` rather than a panic — these arrive from config and from plugins,
  so a typo costs its author a track size, not the host. `"1fr".parse::<Track>()` when you want to
  be told.
  ⚠️ There is no `.cell(child, …)` or `.row(child)` on the grid: a parent writing a position into
  its child is the inversion this replaced. Full reference: [`layout.md`](layout.md).
- **Traits**: `LayoutExt`, `Parent`.

**Native:**

```rust
// icon · title · tag on the top row; subtitle under the title
Grid::new()
    .template_column("22px 1fr auto")
    .template_row("auto auto")
    .template_area(["dot title tag",
                    ".   sub   ."])
    .gap("1")
    .area(Icon::new(Glyph::Terminal), "dot")
    .area(Label::new("nvim"), "title")
    .area(Badge::success("RUN"), "tag");
```

**Declarative:**

```rust
ViewNode::new(WidgetId::Grid)
    .prop("columns", PropValue::List(vec![           // CSS-like track strings
        PropValue::Text("22px".into()),
        PropValue::Text("1fr".into()),
        PropValue::Text("auto".into()),
    ]))
    .prop("rows", PropValue::List(vec![PropValue::Text("auto".into())]))
    .prop("areas", PropValue::List(vec![PropValue::Text("dot title tag".into())]))
    // Placement is a prop on the CHILD: an area name…
    .child(ViewNode::new(WidgetId::Icon)
        .prop("icon", PropValue::Glyph("terminal".into()))
        .prop("area", PropValue::Text("dot".into())))
    // …or a CSS line, as native `.column(..)` / `.row(..)` take it (`"2"`, `"1 / -1"`,
    // `"1 / span 2"`), with optional `column_span` / `row_span`. The SDK's typed form is
    // `Label::new("nvim").column("2").row("1")`.
    .child(ViewNode::new(WidgetId::Label)
        .text("nvim")
        .prop("column", PropValue::Text("2".into()))
        .prop("row", PropValue::Text("1".into())));
```

**Track vocabulary** (parsed by `realize`, case-insensitive, trimmed): `"22px"` (or a bare `22` /
`PropValue::Int`) → `Px` · `"1fr"` → `Fr` · `"auto"` → `Auto` · `"min"` / `"min-content"` →
`MinContent` · `"max"` / `"max-content"` → `MaxContent` · `"minmax(32px, auto)"` → `MinMax` (at least
the pixels, at most `auto` / a fraction / pixels / `max-content` — a row that never gets shorter than
32 and grows with what it holds, as the window's bar rows do). **Anything unrecognised degrades to
`Auto`** — never a panic, never an error: the model is untrusted input, so a typo costs its author a
differently-sized track, not a broken host. (No new schema is invented here; CSS grid already has
this vocabulary and plugin authors know it.)

<!-- props:Grid — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | An empty grid (no tracks). Add tracks with `.template_row(..)` / `.template_column(..)`. |
| `.template_row(tracks)` | The row tracks — `"auto 1fr"`, or a list: `["auto", "1fr"]`, `[Track::Auto, ..]`. |
| `.template_column(tracks)` | The column tracks. Same spellings as `template_row`. |
| `.template_area(rows)` | Named areas, as a stylesheet writes `grid-template-areas`: one string per row, whitespace-separated cell names, `.` or `_` for an empty cell. One row or a list of them. |

<!-- /props:Grid -->

#### The `areas` template defines the structure — `rows` / `columns` only *size* it

`.template_area([...])` is the source of truth for the grid's shape: one string per row, one token per
column. `.rows(...)` / `.columns(...)` merely give sizes to the tracks the template implies. So if
the template has **more rows than there are row tracks**, the extra rows still exist — taffy creates
them **implicitly** (`Auto`-sized). Nothing errors; the grid just has more rows than you declared.

That is the source of the classic "my text isn't vertically centred" bug:

```rust
// WRONG — one row track, but a TWO-row template. `icon` spans both rows (the second is implicit),
// so it is centred over a taller area than `title` and the two stop sharing a centre line.
Grid::new()
    .template_row("auto")
    .template_area(["icon title status",
            "icon subtext ."])           // ← this line still creates a row
    .align(Align::Center)

// RIGHT — one row: one line in the template.
Grid::new()
    .template_row("auto")
    .template_area(["icon title status"])
    .align(Align::Center)
```

Rule of thumb: **count the lines in `areas` — that is how many rows you have**, regardless of what
`rows(...)` says.

#### Aligning items inside their cells (read this — the default surprises people)

**By default a grid item is pinned to the TOP-LEFT of its cell.** The default is `Stretch` on both
axes, and an item with an explicit size (which every leaf widget has — a `Label` measures to
`font × 1.4`, an `Icon` to `font`) has nothing to stretch, so it lands at the start of the cell in
both directions. Put an `Icon` and a `Label` in the same row and they will *not* share a centre
line — the icon sits a few pixels high. That is a real thing to fix, not a rendering artifact.

Four knobs, two axes — the grid sets the default, the item overrides it:

| | Vertical (block axis) | Horizontal (inline axis) |
|---|---|---|
| **on the Grid** (all items) | `.align(Align)` | `.justify_items(Align)` |
| **on one child** (overrides) | `.align_self(Align)` | `.justify_self(Align)` |

Values are `Align::{Start, Center, End, Stretch}` — `Stretch` (the default) makes an `Auto`-sized
item fill the cell, and pins a fixed-size one to the start.

> **The trap:** `.justify(...)` is **not** the horizontal item knob. On a grid it maps to CSS
> `justify-content`, which distributes the whole *track set* inside the container and leaves every
> item exactly where it was. Reach for `.justify_items(...)` / `.justify_self(...)`. (Vertically the
> word is unambiguous: `.align(...)` is what you want.)

**Native — a rich row whose items share a centre line:**

```rust
Grid::new()
    .template_column("auto 1fr auto")
    .template_row("auto auto")
    .template_area(["icon title   status",
            "icon subtext ."])
    .gap(8.0)
    // Vertical: centre every item in its cell. The icon spans both rows, so it centres across the
    // pair; the status dot centres against the title. Without this they all sit at the cell top.
    .align(Align::Center)
    .area(Icon::new(Glyph::Terminal), "icon")
    .area(Label::new("zsh").font_weight(FontWeight::Bold), "title")
    // Horizontal, for this item only: pin the dot to the right edge of its cell instead of
    // stretching it across the column.
    .area(StatusDot::online().justify_self(Align::End), "status")
    .area(Label::new("~/projects/heca").color(theme.colors.muted), "subtext");
```

**The same, per axis, in isolation:**

```rust
Grid::new().align(Align::Center)          // all items: centred vertically in their cell
Grid::new().justify_items(Align::Center)  // all items: centred horizontally in their cell
Grid::new().align(Align::Center).justify_items(Align::Center)   // dead centre

// One item departing from the grid's default (each axis is independent):
.area(Badge::success("RUN").align_self(Align::Start), "tag")     // top of its cell
.area(Badge::success("RUN").justify_self(Align::End), "tag")     // right of its cell
.area(Icon::new(Glyph::Terminal).align_self(Align::Stretch), "icon")  // fill the cell vertically
```

**Declarative — the same four knobs are props:**

```rust
ViewNode::new(WidgetId::Grid)
    .prop("columns", PropValue::List(vec![
        PropValue::Text("auto".into()),
        PropValue::Text("1fr".into()),
        PropValue::Text("auto".into()),
    ]))
    .prop("areas", PropValue::List(vec![PropValue::Text("icon title status".into())]))
    // On the grid: the default placement of every item in its cell.
    .prop("align", PropValue::Align(ViewAlign::Center))            // vertical
    .prop("justify_items", PropValue::Align(ViewAlign::Center))    // horizontal
    .child(ViewNode::new(WidgetId::Icon)
        .prop("icon", PropValue::Glyph("terminal".into()))
        .prop("area", PropValue::Text("icon".into())))
    .child(ViewNode::new(WidgetId::Label)
        .text("zsh")
        .prop("area", PropValue::Text("title".into())))
    // On a child: override the grid, one axis each.
    .child(ViewNode::new(WidgetId::StatusDot)
        .prop("area", PropValue::Text("status".into()))
        .prop("justify_self", PropValue::Align(ViewAlign::End)));   // hard right in its cell
```

`align_self` / `justify_self` are read for **every** kind, not just grid items — they describe a node
inside its parent, so they work on a flex child too (there, `align_self` is the cross axis and
`justify_self` is inert).

`Grid` is the one kind whose configuration is genuinely **list-shaped**, and the only reason
[`PropValue::List`](#the-model--a-node-is-four-things-all-its-own) exists. Placement lives on the
child rather than in a table on the parent, which keeps `ViewNode`'s shape flat — no second child
vector, nothing to keep in sync with the children.

### List

**A long list that builds only what is on screen**, with a selection the arrows and `Ctrl+j` /
`Ctrl+k` move and Enter or a click chooses — React Native's `FlatList`, Flutter's
`ListView.builder`, SwiftUI's `List`. Three hundred items open as fast as twelve: only the items in
view and four beyond each edge are built, and scrolling builds the ones coming into view and drops
the ones leaving it.

```rust
use heca_grid_ui::widgets::{Label, List};
use heca_reactive::signal;

let rooms = signal(vec!["lobby".to_string(), "kitchen".to_string()]);
let selected = signal(Some(0));
List::new(rooms)
    .render_item(|room, _index| Label::new(room.clone()))   // any widget: a Grid, a Card, yours
    .selected(selected)                                     // the row the keyboard is on
    .on_choose(|index| println!("chose {index}"))           // Enter, or a click
    .border_width(1.0)                                      // a flat line, as a pane's frame
```

- **Construct**: `List::new(items: Signal<Vec<T>>)`, `T: Clone + PartialEq`. An item equal to one
  already built keeps its widget.
- **`render_item(|item, index| …)`** — the widget for one item, **any widget**. Called only for the
  items in view and a few beyond each edge, so it must not count on being called for every item.
  Required: without it the list shows nothing.
- **`selected(Signal<Option<usize>>)`** — the selected position, in your signal; unset, the list
  keeps its own. The arrows and `Ctrl+j` / `Ctrl+k` (`menu_down` /
  `menu_up` in `[keys.widgets]`) move it and bring the row into view, even one that was not built;
  pointing at a row selects it without scrolling; writing the signal selects that row and brings it
  into view.
- **`item_menu(|item, index| Option<ContextMenu>)`** — what else can be done with an item: the
  **row** declares the menu, so a right-click anywhere on it opens it, and the keyboard's menu
  action does when the row is selected. `None` for an item with nothing more.
- **`selected_item()`** — the selected row by its identity, for a field that keeps the keyboard
  while the arrows move through the list: hand it to
  [`active_descendant`](#where-the-keyboard-goes--follow_focus-follow_focus_modal).
- **`on_choose(|index| …)`** — what choosing a row does: Enter on the selected row (`activate` in
  `[keys.widgets]`), or a click.
- **`border_width(f32)`** — the width of the selected row's outline, the same builder
  `Row::border_width` is; unset, the theme's glowing ring.
- **`visible_items(n)`** — how many items it shows before it scrolls: its height is that many of its
  items, measured, so rows of any height show exactly `n`. A count or a value that changes
  (`Signal<usize>`, a function). Before anything is measured it builds exactly those items, so the
  first frame is already as tall as the list will be.
- **Owns**: which items are built, the room standing in for the others (their height estimated from
  the items built so far, so the scroll bar and the scroll range are those of the whole list), the
  scrolling (a `ScrollRegion` inside), the selection's look and the hover (a `Row` round each item),
  and the keys. `render_item` draws the item and nothing else.
- **Its height comes from its container**, like any scrolling box, or from `visible_items(n)`: a list
  as tall as its content shows everything and so builds everything. Give it a height, a
  `max_height`, a share of a column, or a number of items.
- **Keys reach it** when the keyboard is in it, or when they bubble through it. A surface whose
  keyboard is on a field beside the list (the command palette's query) writes the selection signal
  itself, and the list follows.

**Described** — a plugin's items are the list's **children**, any kind, realized only as they come
into view; `activate` carries the chosen item's position and `move` the newly selected one, each as
`index`:

```rust
use heca_view::build::*;
use heca_view::Intent;

List::new()
    .selected(0)
    .on_activate(Intent::new("rooms.join"))
    .on_move(Intent::new("rooms.move"))
    .child(Label::new("lobby"))
    .child(Label::new("kitchen"));
```
```jsonc
{ "kind": "list", "props": { "selected": 0, "border_width": 1 },
  "events": { "activate": { "action": "rooms.join" } },
  "children": [ { "kind": "label", "text": "lobby" }, { "kind": "label", "text": "kitchen" } ] }
```

A named field inside an item built later reports to no form. Used by the
[`CommandPalette`](#commandpalette) for its results.

<!-- props:List — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(items)` | A list of `items`. Give it `render_item` to show them. |
| `.selected(selected)` | The selected position, in your signal. Unset, the list keeps its own. |
| `.border_width(width)` | The width of the selected row's outline — the same builder `Row::border_width` is. Unset, the theme's ring. |
| `.visible_items(count)` | How many items it shows before it scrolls — its height is that many of its items, measured, so a list of rows of any height shows exactly that many. |

<!-- /props:List -->

### ScrollRegion

**Pinned children — what sits on the edges of a list, not in it.** `.pinned(child)` puts a child
over the content: not scrolled, out of the content's flow, the size of the region (content added
later with `.child(..)` still goes before it). A decoration needs no scroll data. A custom
indicator can take `PinnedScroll` as its factory argument: `facts()` follows the offscreen counts
and nearest tones, and `reveal(edge)` scrolls to and picks the nearest row in **this** region.
A pinned child that is a surface passes the pointer through where it draws nothing, so the rows under it stay
clickable. Described: a child of `scroll` with `slot: "pinned"` — `build::Scroll::new().pinned(..)`.

```rust
use heca_grid_ui::prelude::*;
use heca_grid_ui::widgets::{PinnedScroll, RevealEdge};

let list = ScrollRegion::new().child(Label::new("Build")).pinned(|pin: PinnedScroll| {
    Button::from("Next alert")
        .hidden(move || pin.facts().attention_below == 0)
        .on_click(move |_| pin.reveal(RevealEdge::Below))
});
```

`ScrollFacts` starts empty: `attention_above` and `attention_below` start at zero;
`tone_above` and `tone_below` are `None` when that side has no alerts. Partial overlap counts as
visible. Scrolling, layout, flash requests and timed expiry update the facts without a frame poll.
The standard `.pinned(EdgeHint::new())` and described `edge_hint` need no factory.

<!-- props:ScrollRegion — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new vertical scroll region. |
| `.scroll_offset(offset)` | The vertical scroll offset, in your signal (content px, `0` = top) — shared both ways, as a `value` is: the region writes where it scrolled to, and an offset you write is where it scrolls on the next layout, clamped to i… |
| `.scroll_offset_x(offset)` | The horizontal scroll offset, in your signal — as `scroll_offset`, for a region that scrolls sideways. |
| `.pinned(child)` | Place a widget above the content, fixed to this viewport. An `EdgeHint` takes its region's facts automatically. A custom pin can take them as its factory argument; a plain decoration installs no attention observer. |
| `.follow_bottom(follow)` | Keep the bottom visible after content grows, only while already at the bottom. Disabled by default. Scrolling up suspends following; returning to the bottom resumes it. |
| `.vertical()` | — |
| `.horizontal()` | — |
| `.both()` | — |
| `.overflow_x(overflow)` | What it does past its box across (CSS `overflow-x`): `Scroll` the user moves it, `Hidden` only code does, `Clip` it does not move. The same as `LayoutExt::overflow_x`, reachable from a description. |
| `.overflow_y(overflow)` | What it does past its box down (CSS `overflow-y`) — see `overflow_x`. |
| `.visible_children(count)` | How many of its children it shows before it scrolls: its height is that many of its content children, measured — rows of any height show exactly `count` — with its padding around them. |
| `.scroll_anchor(share)` | Hold the point at this share of the content at the middle of the viewport, on each axis that scrolls — a share or one that changes (a `Signal`, a function reading signals). |
| `.reveal_align(align)` | Where the followed descendant is put (default `RevealAlign::Minimal`). |
| `.overscroll(on)` | Let the view move past the ends of its content, so a centred target reaches the middle even when there is nothing on one side of it to fill the space. |
| `.scrollbars(on)` | Whether a scrollbar may appear (default `true`). |
| `.smooth_scroll(on)` | Glide the view to where it is going, instead of jumping there — CSS `scroll-behavior: smooth`. How quickly is the theme's `widgets.scroll_region.glide`. |

<!-- /props:ScrollRegion -->

#### EdgeHint

**How many rows wanting attention are out of sight**, on the region's edges — a caret up and the
count at the top, a caret down and the count at the bottom, hidden when there are none. Each pill
flashes in the tone of the nearest row it stands for, and stops when nothing on its side asks. A row wants attention while it has a **repeating
flash** (`.flash(handle)` + `handle.repeat(tone)`, or `repeat_for` until it runs out); a finite
burst does not count, and nothing else is declared. A click on a pill brings the nearest such row on
that side into view and picks it, as its letter would (focus, then its own click); `prefix+/` letters the pills like any button.

```rust
ScrollRegion::new()
    .child(rows)                          // each row flashes with `repeat` while it wants you
    .pinned(EdgeHint::new())
```

Described (a plugin): `{ "kind": "scroll", "children": [ …rows…, { "kind": "edge_hint", "props": { "slot": "pinned" } } ] }`,
or `build::Scroll::new().child(rows).pinned(build::EdgeHint::new())`. It takes no properties: what
it shows is its region's. heca's workspaces dock pins one, so a pane whose agent finished out of
sight is said on the edge.

**Following appended content.** `.follow_bottom(true)` keeps the new bottom in view only when the
reader was at the previous bottom. Off by default. Scrolling up pauses it; returning to the bottom
resumes it. It also handles reflow and viewport resize. The same `follow_bottom` Bool property and
`build::Scroll::follow_bottom` builder are available to descriptions. `MessageList` composes this
capability rather than implementing another scroll offset.


An embeddable **scroll viewport**: children laid out at their natural size (the layout engine never shrinks them, so they overflow), clipped to the region's own
bounds. The visible window is the `ScrollRegion` itself; content beyond it is
clipped (`PushClip`). It is a **dumb viewport** — it owns no selection state;
selection/cursor is the host container's concern, and the region just scrolls
where it's told (see *Real-app integration* below).

**Axes.** Vertical by default (back-compat); opt into horizontal with
`.horizontal()` or both with `.both()`. Each axis whose content overflows grows
its own scrollbar (vertical on the right edge, horizontal on the bottom).

**Scrollable surface.** `ScrollRegion` implements `StyleExt`, so a plain one is
frameless while `.background(..).border(..).radius(..)` makes it a framed,
scrollable panel — all values from the `Theme`, none hardcoded.

**Mechanism — same as the whole-page scroll.** Rather than a separate
translation layer, `ScrollRegion` reuses the page-scroll pattern: it bakes
`-scroll_offset` (both axes) into its children's **bounds** (so paint,
hit-testing, and DnD all see the *visual* position — bounds === what's drawn) and
clips to its own rect via `PushClip`. Because bounds always match the visual,
pointer routing and the drag framework's `source_at`/`resolve_at` just work while
scrolled. A fresh layout pass would compound the shift, so the layout engine's
post-order `on_layout` hook resets the baked offset (children back at natural) and
re-applies it from scratch — no compounding across relayouts. `on_layout` also
**re-clamps both axes**: a relayout that grew the viewport (window resize,
zoom-out) would otherwise re-apply a stale offset beyond the new max, leaving
content shifted past the edge with no scrollbar to bring it back.

- **Construct**: `ScrollRegion::new()`. Append children with [`Parent::child`].
  Give it a fixed `.height()` (and usually `.width()`) via `LayoutExt` so the
  content actually overflows; otherwise it sizes to its children and never scrolls.
- **Axes**: `.horizontal()`, `.both()`, or `.axes(ScrollAxes::…)` (default
  `Vertical`). Only enabled axes shift/clip/scrollbar.
- **Builders**: `LayoutExt`, `StyleExt` (surface framing), `Parent`.
- **`visible_children(n)`** — how many children it shows before it scrolls: its height is that
  many of its content children, measured, with the same padding below them as above — rows of any
  height show exactly `n`. A count or a value that changes (`Signal<usize>`, a function). The same
  capability as [`List::visible_items`](#list), for a region whose children are already built (a
  [`Select`](#select)'s options).
  ```rust
  ScrollRegion::new().visible_children(6).child(row_a).child(row_b) /* … */
  ```
- **Scroll position**: `.scroll_offset(signal)` (vertical) and `.scroll_offset_x(signal)`
  (horizontal) take **your** `Signal<f32>`, shared both ways as a `value` is: the region writes
  where it scrolled to, and an offset you write is where it scrolls on the next layout, clamped to
  its content. Code holding the region calls `.scroll_to(f32)` / `.scroll_to_x(f32)`, which clamp,
  **bake the shift into bounds at once** and return the applied value.
- **Scroll-into-view** (host cursor following): `.ensure_visible(rect)` scrolls
  minimally so a descendant's current `bounds` (visual space) is fully inside the
  viewport — above → align tops, below → align bottoms, already visible → no-op.
  `.scroll_to_child(index)` is the convenience for a flat list of direct children.
  The widget recovers natural positions via its baked shift, so the host never
  tracks the offset or does offset math. (Vertical axis.)
- **Ctrl/Cmd + wheel is a zoom, not a scroll.** The region declines it and it carries on outward,
  so the gesture means the same over a list as over a terminal (the browser's rule).
- **A wheel carries its device's unit.** `PointerEvent::delta_pixels` is `Some` when the device
  counts pixels (a trackpad), in logical pixels, and `None` for a notched wheel — the DOM's
  `deltaMode`. The line deltas are always filled in (the host counts a trackpad's pixels in lines of
  its UI text, through `RawPointer::with_wheel`); read the pixels if you scroll by a unit of your own
  (a terminal, by its cell height).
- **Wheel** (built-in): plain wheel scrolls **vertically**, **`Shift`+wheel
  horizontally**, and a trackpad's 2-D delta drives both — the host maps
  modifiers→axis (`Event::Scroll` carries `delta_x`/`delta_y`). ~10% of the
  viewport per notch of a wheel (viewport-proportional); a trackpad moves the content by its own
  pixels, so the content follows the fingers. **The wheel carries its position**,
  so the router delivers it to the region under the cursor and this widget has no
  hover gate of its own to keep in step; it simply declines an axis it cannot
  scroll, and the event carries on outward. **Nested regions compose**: the
  innermost region under the pointer gets it first, and an outer whole-page region
  only scrolls when nothing inside it could.
- **Scrollbar thumbs** (built-in): auto-shown per overflowing axis; **draggable**.
  A theme-**accent** grip that brightens on hover/drag (mirroring `MarkerGroup`'s
  grip bar), in a wider invisible **grab lane** (16px) so the thin 5px thumb is
  easy to click. Radius from `Theme::control_radius()`, color from `theme.accent`
  (nothing hardcoded). Each bar reserves a **gutter equal to the whole grab lane**, and each bar's
  track stops short of the other's gutter so they never overlap in the corner.
  **The hit area never reaches outside the reserved gutter** — it used to reserve 7px while grabbing
  across 16, so 9px of lane sat on the row beside it and one pixel belonged to two widgets. A host
  cannot arbitrate that: a press there was both "grab the thumb" and "start dragging this row", and
  the workaround (let whichever widget consumes the press win) stopped rows being draggable at all.
  If you add a hit area wider than what your widget drew, widen the reservation with it.
- **The bar takes layout space, it is not drawn over content.** When an axis overflows, the region
  reserves the bar's lane as padding on that side, so a child is laid out **beside** the bar and
  keeps its rounded corner. Clipping alone was not enough and looked wrong: a card laid out full
  width and trimmed at the lane ends on a hard vertical cut, because it still *is* wider than the
  space it has. The reservation takes `max(existing padding, gutter)` rather than the sum — where the
  padding is already roomy the bar simply sits in it and both sides stay even. It is applied after
  layout and lands on the next pass, like a classic scrollbar, and it cannot oscillate: narrowing
  content only ever makes it taller. `SCROLLBAR_W` is the visible thickness — turn it to make the bar
  look thinner; `THUMB_HIT_W` is the grab target **and** the space reserved, so it is the one to turn
  if the bar claims too much room. The clearance between bar and content is what is left over (11px).
- **The lane belongs to the scrollbar.** A move over it is consumed, so the row *behind* the bar does
  not light up as hovered. The whole lane, not just the thumb — a press in the track pages, so the
  track is part of the control, not content.
- **Click-in-track paging**: clicking the scrollbar track above/below (or left/
  right of) the thumb pages a screenful toward the click — the standard affordance.
  **Press-and-hold repeats**: after a short initial delay (0.35s) the held press
  keeps paging toward the cursor at a fixed rate (every 0.1s, via `tick`), pausing
  when the thumb reaches the pointer and stopping on release.
- **Keyboard — NONE, on purpose.** The region binds **no keys** and is **not
  focusable / not a tab-stop**. heca is tmux-style: plain keys belong to the
  underlying app (terminal/editor), so the widget must not swallow them. Keyboard
  scrolling is a **host** concern — the app dispatches **prefix-gated, configurable
  scroll actions** (`WmAction` → `ActionRegistry`, RPC-ready) that call
  `scroll_to`/`scroll_by`/`ensure_visible`.
- **Whole-page scroll**: size a `.both()` region to the window and put the page
  inside it — that IS the page scroll (the showcase does exactly this; no manual
  bounds-shifting). Lay the page child at its **natural width** (don't stretch it:
  `align(Align::Start)` on the region) so the region sees horizontal overflow from
  its direct child; overlay widgets (Dialog / palette / menus / toasts) must be
  hosted in a **layer above the region**, never inside the scrolled content (see
  §Dialog).
- **Traits**: `LayoutExt`, `StyleExt`, `Parent`.
- **Current scope**: two-axis, nested-region wheel composition. Future: a
  dedicated scrollbar color token and PageUp/PageDown as app actions.

**Keyboard scrolling — semantic, not keys.** `ScrollRegion` acts on eight
`WidgetIntent` variants: `ScrollPageUp` / `ScrollPageDown` / `ScrollToTop` /
`ScrollToBottom` and the four horizontal ones. The host says *one page on*; the
region decides what a page is (0.9 of its viewport, so the line you were reading
stays on screen) and where the end is, because it is the only thing that knows its
viewport and its content. Delivering `PageUp` as a *key* instead would need
`GridKey` variants and would put paging arithmetic in the app.

A region **declines** (`Handled::No`) any axis it cannot scroll — the axis is off,
or the content fits — so a nested region or the host still gets a turn. Consuming
instead would make the key do nothing at all, silently. Handled after the children,
like the wheel, so the innermost scrollable region wins.

A region needs no flag to say whether it is the one the keyboard is aimed at: a keyboard intent
**enters the focused region**, so the dock the keyboard is in is the one whose `ScrollRegion` answers,
and a region in another dock is never offered it. That is how "scroll the focused surface" works
without the host knowing where any region sits in the tree.

**In heca the host moves the keyboard into a dock by name** (`focus_dock` →
`heca_grid_ui::focus_scope`), and the [`FocusScope`](#focusscope) the host wraps the container in
draws the ring while the keyboard is inside — so what the ring shows and what the scroll keys reach
are the same fact, the tree's.

<!-- props:EdgeHint — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | Two edge pills, empty until placed with `ScrollRegion::pinned`. |

<!-- /props:EdgeHint -->

### Scrolling is composed — nest a scroll area where the scrolling belongs

A scroll area **is a container**. Nest one wherever content should scroll, including
inside another container. Nothing hands the capability down and no layer owns it:

- A container that needs its own scrolling nests its own `ScrollRegion`, with its
  own offset. Two containers in one sidebar scroll independently because each has
  one — not because anything relocated a shared viewport.
- A shell that holds containers **does not** wrap them in a viewport. A viewport
  measures its content at natural height — that is the point of one — so wrapping
  the stack leaves the containers content-sized, and a fractional share then has no
  height to divide. The shell's job is to give containers bounds.
- Nesting resolves which one acts: the innermost that *can* move on that axis, for
  the wheel and the keyboard alike.

**An offset belongs to whatever nests the scroll area, per placement.** Keyed by the
container's mount id, so the same container placed twice keeps two positions while
both show the same content — the split a component reused twice has. Keying an
offset by container *kind* makes two placements scroll together, which is invisible
until there are two.

### A container's share of its region

A container says how much of its region it takes the way any widget does: **`.flex(n)` on itself**
(see [`layout.md` → Shares](layout.md#shares)).

| Declared | Result |
|---|---|
| `.flex(1.0)`, or nothing | an equal part — alone it takes the whole region, two take half each |
| `.flex(3.0)` beside `.flex(1.0)` | three quarters and a quarter |
| `.flex(0.0)` | as big as its content: no part of the rest |

**Parts, never pixels.** A part survives a window resize; a pixel height does not.

**Along the region's direction, not its height.** One number is the height in a sidebar (a column)
and the width in a bar (a row), with nothing to add when bar regions arrive.

**Said by the container, not by the region.** A region is a list anyone may append to — a plugin
adds a dock after the app built its own — so a size list written on the region is wrong the moment
one more dock arrives. Each dock carries its own part, and a new one brings its own.

**Where to write it: on the body the container builds** — or, when you are adding a dock someone
else wrote, on the dock as you add it: `regions("sidebar.left").append(|| Docker::new("d").flex(3.0).order(-1))`.
`.flex` and `.order` are there on every dock type, built once. What the adder says wins over what
the dock's body says.

A widget that is already built (a `WidgetModel`) takes `.flex(..)` and `.order(..)` too — the host
uses them to put the part on the outermost wrapper, and a bar's item is placed the same way.

The host reads it and repeats
it on the focus and letter wrappers it puts around the body, so the part lands on the outermost node
without the container knowing those wrappers exist.

```rust
// Inside a provider's build seam — the body it returns carries its own part.
ContainerContribution::new(self, |ctx, bx| my_list(ctx, bx).flex(3.0))
```

```rust
// Several docks in one sidebar: 1 : 3 : 1, and a plugin's dock appended later brings its own.
regions("sidebar.left").append([docker, workspaces, notes]);
regions("sidebar.left").append(git);   // brings its own part; the others keep theirs
```

There is no size method on the provider and no size list on the region — a `fn grow()` on the
provider and a `template_row` on the region both existed and were removed (P082(F003)/T518). The
region says only the air between its docks, with `regions(..).gap(..)` (see
[Providers and regions](#providers-and-regions)); unset, the theme's `"2"`
step. A rule is drawn between two docks; it asks for no part, so the docks divide what is left
exactly as asked.

**Where a dock sits** is the order it was added — `append` at the end, `prepend` at the start —
unless its body says `.order(..)`: lower first, ties as added, and `[0, 5]` to land between two docks
at `0` and `1` that you do not own. The rule stays between docks whatever their order. See
[`layout.md` → Order](layout.md#order).

**A container holding more than its part keeps its part.** Two docks with 1214px of rows each in a
600px sidebar come out 300px each and scroll inside. That is what `.flex` does beyond `.grow`: it
starts every part from zero and lets it shrink, so the region's box is what gets divided (CSS
`flex: <n> 1 0`).

### Using one — the whole surface

**A caller implements nothing.** The wheel, the thumb drag, the click in the track and the
click-and-hold repeat are all inside the widget. Mount it, give it a size, put children in it:

```rust
let files = ScrollRegion::new()
    .both()
    .height(Length::Px(240.0))
    .child(rows);
```

That is a working scroll area. Everything below is optional.

**To watch it**, attach any of three listeners. They only report; none of them makes it scroll:

```rust
ScrollRegion::new()
    .both()
    .height(Length::Px(240.0))
    .on_scroll_start(|_| status.set("scrolling…"))
    .on_scroll(|s| gutter.set(s.offset_y / s.max_y))     // every movement — keep it cheap
    .on_scroll_end(|s| {
        // `event` is None when OUR OWN `scroll_to` moved it. Reacting to that is how a
        // "follow the cursor" call ends up fighting the user's wheel.
        if s.event.is_some() && s.offset_y == s.max_y {
            load_more_rows();
        }
    })
    .child(rows);
```

`ScrollInfo` answers everything without asking the region back:

| Field | Is |
|---|---|
| `offset_x` / `offset_y` | where it is, in content px (`scrollLeft` / `scrollTop`) |
| `max_x` / `max_y` | as far as it goes — `offset_y == max_y` is "at the bottom" |
| `content` | the full size being scrolled (`scrollWidth` / `scrollHeight`) |
| `viewport` | the visible window (`clientWidth` / `clientHeight`) |
| `event` | the wheel or press that moved it — **`None` when the host's own `scroll_to` did** |

**When each fires:** `scroll_start` on the first movement, `scroll` on every one, `scroll_end` on the
release that ends a drag or a held track press. A wheel gesture has no release — nothing tells you
the user stopped turning it — so its end is a short pause, the same way browsers settle `scrollend`.

**The host's side is one line**, and it is the same line for every widget: deliver the pointer
events it receives. A container never forwards anything by hand — `dispatch` walks the tree — and a
host that hands over a subset is caught by `tests/pointer_delivery.rs` and `heca/tests/pointer_funnel.rs`
rather than by someone eventually noticing a scroll area that doesn't scroll.

**Native.**
```rust
// A two-axis, framed scrollable surface driven from the host.
let mut grid = ScrollRegion::new()
    .both()
    .height(Length::Px(180.0))
    .width(Length::Px(300.0))
    .background(theme.colors.surface)     // StyleExt → scrollable panel
    .border(theme.colors.accent, 1.0);
for i in 1..=25 {
    grid = grid.child(Row::new().variant(RowVariant::List).child(Label::new(format!("item {i:02}"))));
}
grid.scroll_to(0.0);      // vertical
grid.scroll_to_x(40.0);   // horizontal
```

**Declarative (`ViewNode`).** `WidgetId::Scroll` realizes to a `ScrollRegion`
with its children attached, and **`axes` is a prop** — a described region can be
horizontal or two-axis, not just vertical:

```rust
ViewNode::new(WidgetId::Scroll)
    .prop("axes", ViewScrollAxes::Both.into())   // Vertical (default) | Horizontal | Both
    .prop("width", PropValue::Int(300))
    .prop("height", PropValue::Int(180))
    .child(wide_and_tall_content);
```

The axis name is `ScrollAxes`' own variant, snake_cased, so adding a variant
extends the accepted vocabulary with no list to update; an **unknown name keeps
the widget's default** (vertical) rather than failing. `.horizontal()` /
`.both()` stay host-only — they carry no value, and `axes` is the property form
of the same setting. **Styling is still host-side**: the app builds the framed
region and mounts a realized subtree inside it.

> **Real-app integration (a mounted container):** selection is container-owned, not widget
> state. Mount the container's rows (DockFrames + rows) inside a `ScrollRegion`; the
> component's own cursor action (`workspaces.cursor_up`/`cursor_down`, selection-driven) calls
> `region.ensure_visible(selected_row.bounds)` (or `scroll_to_child`) after moving
> the cursor to keep it on screen. The row's visual state stays container-driven
> via `Row::marker` / `current`. Keyboard *scrolling* of the region is separate: it
> comes from the app's prefix-gated scroll actions, not from the widget. See
> [`heca-renderer/examples/showcase/main.rs`](../heca-renderer/examples/showcase/main.rs) for
> the wheel / thumb / click-track / two-axis demo.

### Caption

A small, left-aligned label with a quiet horizontal rule. It is composed from `Label`, `Flex`
and `Separator`; it does not add a surrounding frame or a body, and knows nothing about terminals.
Place it before any content using ordinary composition.

- **Construct**: `Caption::new(text)`.
- **Text builder**: `.text(text)` changes the same label; it does not rebuild the row.
- **Common properties**: `.size(WidgetSize)`, `.content_tone(Tone)`, `.width(...)`, `.gap(...)`,
  `.padding(...)` and the other normal layout builders. Defaults are `Small`, muted text, the theme's
  border colour for the rule, `Xs` gap/horizontal padding and full available width. No pixel sizing
  or caller-computed text width is required. Text truncates at the end when space is tight.
- **Live text**: `Caption::new(..)` and `.text(..)` take a fixed text or one that changes (a
  `Signal<String>`, a `Memo<String>`, a function reading signals — see "A text that may change");
  to change a mounted caption, give it your own signal and set that. Blank or whitespace-only text removes the
  entire caption from layout, including its padding, rule and any parent gap. No caller-written
  `Visibility` is needed. A caller's own `.hidden(..)` takes the place of that rule, as the last
  `.hidden` given always does.
- **Theme changes**: size/spacing follow the inherited font; text/rule colours read the current theme.
- **Children/events**: no body slot or caption-specific event. Normal tooltips, hints and event
  declarations remain available like on other widgets.

```rust
use heca_grid_ui::{Caption, LayoutExt, Tone, ToneExt, WidgetSize};

let caption = Caption::new("Logs")
    .text("Build output")
    .size(WidgetSize::Normal)
    .content_tone(Tone::Accent)
    .gap("2")
    .padding_x("2");
```

The typed description uses the same constructor/property style and the same registered native widget:

```rust
use heca_view::build::{Caption, Style};
let caption = Caption::new("Logs").text("Build output").gap("2").padding_x("2");
```

Its open registry id is `"caption"`; serialized trees carry the text in the `text` property. Live
native signals stay inside the host and are not serialized. The showcase's Caption example binds
an input to the caption, including the empty-text case.

<!-- props:Caption — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(text)` | A small, muted caption — fixed text or text that changes (a `Signal<String>`, a `Memo<String>`, a function reading signals), the values `Label::new` takes. The line follows the theme's border colour. |
| `.text(text)` | What it says — a fixed text or one that changes (a `Signal<String>`, a `Memo<String>`, a function reading signals). Blank text collapses it. |

<!-- /props:Caption -->

### Elapsed

How long ago something happened — "45s", "2m", "3h", "4d" — kept current without rebuilding the
tree. It writes the words of a [`Label`](#label) the caller styles, and never redraws on a timer of
its own: it reports when its words next change through `own_redraw`, so the host sleeps until
then (each second for the first minute, then each minute, hour, day). Time comes from
`heca_grid_ui::clock`, so a test holds and advances it instead of sleeping.

| API | Default / meaning |
|---|---|
| `Elapsed::since(at: SystemTime, label)` | How long ago `at` was, written into `label`; a future moment reads as no time |
| `.at_millis(epoch_ms)` | The moment as milliseconds since the Unix epoch, as a stored record carries it |
| `.format(fn(Duration) -> String)` | Own words (a language, a longer form); default `Elapsed::compact` |
| `.minutes(bool)` | Whole minutes only: under a minute reads "<1m", and the time is checked once a minute instead of once a second — for a list with many times on screen. Default `false` |
| `Elapsed::compact(duration)` | The default words: the largest whole unit as a unit symbol |

```rust
use heca_grid_ui::{Elapsed, Label};
use heca_grid_ui::style::WidgetSize;
let ago = Elapsed::since(sent_at, Label::new("").size(WidgetSize::Caption));
```

The label keeps its own look; `Elapsed` is transparent to layout, so it sits in a row exactly where
the label would.

`at_millis` is a property: a description's numbers keep full precision (an epoch time in
milliseconds arrives exact), so it is ready for a described kind, which is not declared yet.
`format` is host-only — a function cannot cross as a static property.

<!-- props:Elapsed — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `since(at, label)` | How long ago `at` was, in `label`'s look. A moment in the future reads as no time at all. |
| `.at_millis(epoch_ms)` | When it happened, as milliseconds since the Unix epoch — the form a stored record carries. |
| `.format(format)` | The words for an elapsed time, when the default `compact` is not what the caller shows — its own language, or a longer form. |
| `.minutes(on)` | Whole minutes only — under a minute reads "<1m", and the words are checked once a minute instead of once a second. |

<!-- /props:Elapsed -->

### Label

A single text run bound to a `Signal<String>`.

- **Construct**: `Label::new(text)`.
- **Builders**: `.text_align(TextAlign)`, `.color(Color or Fill)` (a colour, or a theme colour by name at a
  theme opacity that follows the theme: `.color(Fill::theme("muted").alpha("menu_shortcut"))`),
  `.muted(bool)`, `.font_size(TextSize::Sm)` (a text step of the base UI font; pixels pin a size),
  and how the text is set (CSS's names, each with its default):
  - `.font_weight(FontWeight)` — `Regular` (default) · `Medium` · `SemiBold` · `Bold` (CSS
    `font-weight` 400 / 500 / 600 / 700);
  - `.letter_spacing(LetterSpacing)` — `Tight` · `Normal` (default) · `Wide` · `Wider` (CSS
    `letter-spacing`, a step of the font size);
  - `.line_height(LineHeight)` — `Tight` · `Normal` (default) · `Relaxed` · `Loose` (CSS
    `line-height`, a step of the font size);
  - `.transform(TextTransform)` — `None` (default) · `Uppercase` · `Lowercase` · `Capitalize` (CSS
    `text-transform`);
  - `.italic(bool)`, `.underline(bool)`, `.strikethrough(bool)` (default `false`).

- **Cut text offers itself on hover**: whenever the label cuts its text (below), hovering it shows
  the whole text — after half of the default tooltip rest — and the tooltip goes when the text fits
  again. Nothing to write; a tooltip written by hand, on the label or on anything holding it, wins.
  See [Tooltip](#tooltip).
- **When the text does not fit**: `.truncate(Ellipsis)` cuts it to one line with `…`; `.wrap(true)`
  reflows it onto as many lines as the width needs instead (the two are exclusive, the last one set
  wins). A word longer than the line is broken **after a path separator** (`/` or `\`) when one lies
  inside the line, so a path folds at its directories, and hard-broken at the line's width when there
  is none. `.max_lines(n)` caps a wrapping label — fixed, or a value that changes, followed in
  place: text that needs more ends its last line with `…` (measure and paint share the one wrap
  function, so the box is exactly the drawn lines tall). `None` is no cap, and one
  `Signal<Option<usize>>` given to several labels caps them all together.
- **Live text**: give `Label::new(..)` your own `Signal<String>` and set it — the label follows it
  in place. There is no getter for the label's own text.
- **Live look**: `.wrap(..)`, `.marks(..)`, `.italic(..)`, `.underline(..)` and
  `.strikethrough(..)` take a fixed value or one that changes. Give one your own signal and set it
  to restyle the label **in place**, with no rebuild: an enclosing widget drives it for a
  state-dependent look — how a link underlines on hover. There are no getters for them. A weight that changes is handed to
  `.font_weight(..)`, or inherited: a list [`Row`](#row) declares bold for its text while current.

<!-- props:Label — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(text)` | A label showing `text` — fixed (`"Save"`, a `String`) or one that changes (a `Signal<String>`, a `Memo<String>`, a function reading signals), the same values `text` takes. DOM `textContent`, SwiftUI `Text(verbatim:)`. |
| `.text(text)` | What it says — a fixed text, or one that changes: a `Signal<String>` (shared: writing it changes the label), a `Memo<String>`, or a function reading signals. |
| `.truncate(mode)` | Which end is lost when the text does not fit — or `Ellipsis::None` to keep the natural width and overflow instead. |
| `.wrap(wrap)` | Reflow the text onto as many lines as it needs, breaking on word boundaries. |
| `.preserve_whitespace(preserve)` | Preserve spaces and explicit newlines when wrapping (default false). Useful for source excerpts and editable text. The layout and paint share the same wrapper. |
| `.max_lines(n)` | Cap a wrapping label at `n` lines. Text that needs more ends its last line with `…`, so the reader knows there is more, and the label stops growing. |
| `.marks(indices)` | Draw these source character indices as marks — accented and bold — leaving the rest of the text in the label's own colour. |
| `.muted(muted)` | Draw in the theme's muted colour — secondary text, like a description under a title. |
| `.mark_color(color)` | The colour marked characters are drawn in. Unset ⇒ the theme accent. |
| `.text_align(align)` | Where the text sits across its box — CSS `text-align`. Not the layout's `align`, which places a widget's children. |
| `.color(color)` | Explicit text color — a colour, or a theme colour by name at a theme opacity, which follows the theme (`Fill::theme("muted").alpha("menu_shortcut")`). |
| `.font_weight(weight)` | How heavy the glyphs are — CSS `font-weight`: `Regular` (the default), `Medium`, `SemiBold` or `Bold`. Each is a real face of the embedded family; a font the user configures gives its nearest installed weight. |
| `.letter_spacing(spacing)` | The air after every letter — CSS `letter-spacing`, as a step of the font size: `Tight`, `Normal` (the default), `Wide` or `Wider`. A small uppercase heading reads best `Wide`. |
| `.line_height(height)` | How tall one line is — CSS `line-height`, as a step of the font size: `Tight`, `Normal` (the default), `Relaxed` or `Loose`. The text sits in the middle of its line; a wrapping label stacks its lines this far apart. |
| `.transform(transform)` | The case the text is shown in — CSS `text-transform`: `None` (the default), `Uppercase`, `Lowercase` or `Capitalize`. |
| `.italic(italic)` | Render the label slanted — a synthesized oblique, not a separate face (see the module docs): the glyphs are sheared, so the advances (and the monospace grid) are untouched. |
| `.underline(underline)` | Draw a rule under the text. A decoration, not a font attribute: the label paints it as a rect in its own resolved color, so it tints with the label (including a parent's inherited content color). |
| `.strikethrough(strikethrough)` | Draw a rule through the text (a struck-out / completed item). |
| `.font_size(size)` | The font size — a text step (`TextSize::Sm`), a theme measure, or pixels; see `StyleExt::font_size`. `None` leaves it as it was: the surface's own size. |

<!-- /props:Label -->

#### How the text is set — font, shape, decoration

The attributes split three ways, and the split is why each one needed only the change it needed:

| | | Who renders it |
|---|---|---|
| `font_weight` | **font attribute** | The shaper picks the glyphs. The embedded family (Geist Mono) ships a real face for each weight — Regular, Medium, SemiBold, Bold — so none is faked; a font the user configures gives its nearest installed weight. |
| `italic` | **font attribute** | A **synthesized oblique**: the glyphs are *sheared*. The embedded family has **no italic face**, and asking the shaper for a real one would substitute a *proportional* fallback — which would break the monospace advances every measure in this library assumes. The shear keeps the same face, same widths, just slanted. |
| `letter_spacing` | **shape** | Widens the label's **cell** — the one width it measures, cuts, wraps, marks and decorates with — and the renderer spaces the glyphs by the same step. A box sized for the text spaced out holds exactly the text spaced out. |
| `line_height` | **shape** | Sets the **line** — a one-line label's height and a wrapping label's line pitch. The text sits in the middle of its line, so a taller line adds the same air above and below (CSS's half-leading). |
| `transform` | **shape** | Changes the **shown text** only: the measure and the paint read the transformed string, while the text you gave, the accessible name and a cut label's tooltip keep the casing it was written in — a language file keeps ordinary casing and the label shows it in capitals. A letter whose capital is two (`ß` → `SS`) becomes two characters, as in CSS. |
| `underline` | **decoration** | The **label** draws it — a line is not a glyph, it is a rect. |
| `strikethrough` | **decoration** | Likewise. |

**Steps, not numbers.** `LetterSpacing` and `LineHeight` are multiples of the font size, the way a
[`Spacing`](layout.md#space--gap-padding-margin) step is, so a caller never writes a number and a font-size change carries them
along:

| `LetterSpacing` | `em` | | `LineHeight` | × font |
|---|---|---|---|---|
| `Tight` | −0.025 | | `Tight` | 1.15 |
| `Normal` | 0 | | `Normal` | 1.4 (every label's height before the step existed) |
| `Wide` | 0.05 | | `Relaxed` | 1.7 |
| `Wider` | 0.1 | | `Loose` | 2.0 |

The decorations are painted in the label's **resolved color** (own → inherited content color → theme
foreground), so an underlined label inside a `Button` tints with the button's hover/disabled state
like everything else — no wiring, same mechanism as the glyphs.

**Geometry** (all font-relative, so a rule under 10px text is hairline and one under a 28px header is
proportionate — there are no pixel constants to go stale):

| | Value |
|---|---|
| thickness | `font × 0.07`, floored at **1px** so it never vanishes |
| underline | `0.42 × font` **below** the run's centre line — clear of the descenders |
| strikethrough | `0.06 × font` **above** the centre line — a line through the exact middle reads low, because lowercase mass sits above the box centre |

And the part that is easy to get wrong: **a decoration follows the text run, not the label's box.** A
`Label` normally hugs its text, but a *container* can widen a child's bounds — a [`Select`](#select)
does exactly that to its option rows, so the selection pill spans the panel — and `align` then
decides where the run sits inside that wider box. A rule spanning the box would be mostly empty line.
An empty label has a zero-width run and draws no rule at all.

**Color is inherited when unset.** With no explicit `.color(..)` the label paints in the
[content color](#scene--drawcommand--paintcx-for-building-widgets) published by an enclosing control
(`Button`, `Row`, `Choice`), falling back to `theme.foreground` when there is none. That is what
makes a label composed inside a button track that button's hover/disabled state with no wiring
between the two. Calling `.color(..)` opts out of the inheritance.

**It names the subtree it sits in.** `Label` is the leaf that supplies
[`Component::text_summary`](#component-trait) — the accessible name a control reads when it needs the
*text* of content whose type it cannot see (a [`Select`](#select) reporting its current value).
Nothing to wire: composing a `Label` into an option is what gives that option a name.

**Native:**

```rust
let state = signal(String::from("ONLINE"));
let status = Label::new(state).color(theme.foreground).font_size(14.0);
// later: state.set("OFFLINE".into());

// A small section heading: the language file says "Members", the label shows it spaced capitals.
Flex::row()
    .gap(Spacing::S1)
    .child(
        Label::new("Members")
            .font_weight(FontWeight::SemiBold)
            .letter_spacing(LetterSpacing::Wide)
            .transform(TextTransform::Uppercase)
            .muted(true),
    )
    .child(Label::new("4").muted(true));

// A paragraph meant to be read: wrapped, with air between its lines.
Label::new("The workspace keeps every pane you opened, in the order you left them.")
    .wrap(true)
    .line_height(LineHeight::Relaxed);

// The attributes compose freely.
Label::new("ITALIC").italic(true);                      // synthesized oblique (see above)
Label::new("LINK").underline(true);
Label::new("DONE").strikethrough(true);
Label::new("ALL").font_weight(FontWeight::Bold).italic(true).underline(true).strikethrough(true);

// State-driven, in place — no rebuild. A link that underlines while hovered:
let hovered = signal(false);
let link = Label::new("docs/widgets.md").underline(hovered);
// in the enclosing widget's event:  hovered.set(true);

// A completed to-do: the parent strikes its own label through when the row is done.
let done = signal(false);
let row = Label::new("Ship the release").strikethrough(done);
// done.set(true);
```

**Declarative** (`WidgetId::Label`):

```rust
ViewNode::new(WidgetId::Label)
    .text("Members")
    .prop("font_weight", PropValue::Text("semi_bold".into()))
    .prop("letter_spacing", PropValue::Text("wide".into()))
    .prop("transform", PropValue::Text("uppercase".into()))
    .prop("italic", PropValue::Bool(false))
    .prop("strikethrough", PropValue::Bool(false));

// The same, through the description builders:
Label::new("Members")
    .font_weight(ViewFontWeight::SemiBold)
    .letter_spacing(ViewLetterSpacing::Wide)
    .line_height(ViewLineHeight::Normal)
    .transform(ViewTextTransform::Uppercase);
```

Props `realize` reads: `text`; `font_weight` (`regular` · `medium` · `semi_bold` · `bold`),
`letter_spacing` (`tight` · `normal` · `wide` · `wider`), `line_height` (`tight` · `normal` ·
`relaxed` · `loose`), `transform` (`none` · `uppercase` · `lowercase` · `capitalize`) — each a
name, defaulting as above; `italic`, `underline`, `strikethrough` (`Bool`, default `false`). The old
`bold` (`Bool`) is still read, so a description written before `font_weight` keeps drawing bold.
The signals are **not** exposed declaratively — a `ViewNode` is static data and
cannot carry a live signal; a plugin author re-emits the node with the new value instead.
Stateful adapters, such as [`ScrollBar`](#scrollbar), bind data to native signals inside the host.

**Preformatted text and shared values.** `.preserve_whitespace(true)` preserves spaces and explicit
newlines while wrapping (default false); use it for editable text and source excerpts. It is also
the `preserve_whitespace` Bool property / `build::Label::preserve_whitespace`. Native code can pass
a `Signal<String>` to `.text(..)` to share it (see "A text that may change"); descriptions carry
static `text` instead. Layout and painting use the same wrapper, including source character indices.

```rust
use heca_grid_ui::Label;
use heca_reactive::signal;
let value = signal(String::from("two  spaces\nand a newline"));
let label = Label::new(value).wrap(true).preserve_whitespace(true);
```

```rust
use heca_view::{ViewNode, WidgetId, PropValue};
let label = ViewNode::new(WidgetId::Label).text("two  spaces\nand a newline")
    .prop("wrap", PropValue::Bool(true)).prop("preserve_whitespace", PropValue::Bool(true));
```

### Button

Interactive surface; look driven by variant × size, with animated per-variant hover and a
press flash. Focusable; Space/Enter activate like a click. Every bordered variant
(Primary/Secondary/Destructive/Outline) carries a faint theme **rest glow**
(`interaction.control_rest_glow`, tone follows the variant) so `glow_size` visibly scales them
before hover/focus; the surface-less Ghost/Link stay flat at rest (Ghost's fading-in hover
surface glows with it); `.glow(false)` disables both the rest and hover glow.

**Its words are fixed or follow a value** — `Button::from("Save")`, or `Button::from(move || title.get())`
to show a value as it changes, with nothing rebuilt; its hover words (once it shows only its icon)
and a collapsed `ButtonGroup`'s menu row say them as they are then.

**Its content is composed from child components** — the button paints only its own chrome (fill,
border, hover sweep, press flash, focus ring, all from the `Theme`) and lets the layout engine place
its children, which paint themselves. So a button can hold a label, an icon + a label, or an
arbitrary tree of any depth. The convenience forms are **sugar that builds those same children**;
there is no separate "simple mode".

**Sizing: it hugs its content, and once it is down to its icon it refuses to give way** (CSS
`flex-shrink: 0`). A row shares a shortfall among whatever will take it, and a button carrying words
can take some — its `Label` ellipses. One showing only an icon has nothing left to give, so
shrinking it just eats the control: the box narrows around a glyph that does not, leaving a sliver
too thin to click. You get this wherever the button is put, including a plain `Flex` — the author
does not have to know to ask. A container may hold a *worded* button rigid for its own reasons
(`ButtonGroup` does), and the button never writes that declaration back.

<!-- props:Button — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A primary button with no content — compose it with `child` / `icon`. A button that only says something is `Button::from("Save")`: the words fixed or following a value. |
| `primary(label)` | Convenience constructors, one per variant — the words fixed or following a value, as `from` takes them. |
| `secondary(label)` | — |
| `destructive(label)` | — |
| `outline(label)` | — |
| `ghost(label)` | — |
| `link(label)` | — |
| `variant_of()` | Which variant this button is, so a container can tell one that was left at the default from one that named its own — see `ButtonGroup::variant`. |
| `.icon(glyph)` | A leading `Icon` — sugar for a child, so `Button::from("Save").icon(Glyph::Check)` holds `[Icon, Label]`. The icon inherits the button's state color and size variant. |
| `.current(on)` | Mark the button as held on (toggled). When `true` it paints a persistent tone-tinted wash and a firm border under whatever its variant draws — the held version of a hover frame, matching the `Toggle` on-state — so it rea… |
| `.accent(c)` | The hue this button reads in, overriding what its variant would use — its content, its hover wash and its held-on frame. |
| `.icon_only(on)` | Show only the icon, keeping the words. The label is not drawn and takes no space, and the button becomes square — the horizontal room a `Button` reserves exists for text, so a button with none is a button that is too wid… |
| `.variant(variant)` | Set the variant, fixed or live. A button that names its own keeps it inside a group that has another — see `group_variant`. |
| `.group_variant(variant)` | The variant of the group it is in, taken unless it named its own — a value that may change, followed. A container styling a row as one control hands it to each of its buttons (`ButtonGroup::variant`). |
| `.font_size(size)` | The font size — a text step (`TextSize::Sm`), a theme measure, or pixels; see `StyleExt::font_size`. |
| `.glow(enabled)` | Enable or disable the glow — both the hover glow and the faint theme rest glow (`interaction.control_rest_glow`). Default: enabled. |
| `.bordered(enabled)` | Show or hide the border (default: shown for bordered variants). |

<!-- /props:Button -->

#### The two ways to build a Button — same widget, same retained tree

Native code (chrome/sidebar) uses the **builder API** because it needs closures and signals;
plugins / RPC / modal bodies use the **declarative `ViewNode`** because it must serialize. `realize`
turns the second into the first. Both spellings, in both forms:

| | Native (builder API) | Declarative (`ViewNode`) |
|---|---|---|
| **Simple** — a label | `Button::destructive("Delete")` | `ViewNode::new(WidgetId::Button).text("Delete").prop("variant", …Destructive)` |
| **Simple + icon** | `Button::destructive("Delete").icon(Glyph::Trash)` | …the same, plus `.prop("icon", PropValue::Glyph("trash".into()))` |
| **Composed** — any tree | `Button::new().child(…)` | `ViewNode::new(WidgetId::Button).child(…)` |

```rust
// ── 1. SIMPLE (native) ───────────────────────────────────────────────────────────────
// The label is sugar: it becomes a bold `Label` child. Every existing call site is this.
Button::destructive("Delete").on_click(|_| confirm_delete());

// With a leading icon — sugar again: children become [Icon, Label].
Button::destructive("Delete").icon(Glyph::Trash).on_click(|_| confirm_delete());

// ── 2. SIMPLE (declarative) ──────────────────────────────────────────────────────────
// A CHILDLESS node: the scalar props describe the content, and realize() builds the very
// same [Icon, Label] children the native sugar does.
ViewNode::new(WidgetId::Button)
    .text("Delete")
    .prop("icon", PropValue::Glyph("trash".into()))
    .prop("variant", PropValue::Variant(ViewVariant::Destructive))
    .on_press(Intent::new("confirm_ok"));

// ── 3. COMPOSED (native) ─────────────────────────────────────────────────────────────
// Content is just children — any tree, any depth. The Icon and both Labels carry no color
// of their own, so they inherit the button's state color and animate with its hover.
Button::new()
    .variant(ButtonVariant::Destructive)
    .child(Flex::column().gap(4.0)
        .child(Flex::row().gap(6.0)
            .child(Icon::new(Glyph::Trash))
            .child(Label::new("Delete")))
        .child(Label::new("Ctrl+D").font_size(TextSize::Xs)))
    .on_click(|_| confirm_delete());

// ── 4. COMPOSED (declarative) ────────────────────────────────────────────────────────
// The identical tree, as data. Children WIN: with children present, `text`/`icon` are ignored.
ViewNode::new(WidgetId::Button)
    .prop("variant", PropValue::Variant(ViewVariant::Destructive))
    .on_press(Intent::new("confirm_ok"))
    .child(ViewNode::new(WidgetId::VStack).prop("gap", PropValue::Int(4))
        .child(ViewNode::new(WidgetId::HStack)
            .child(ViewNode::new(WidgetId::Icon).prop("icon", PropValue::Glyph("trash".into())))
            .child(ViewNode::new(WidgetId::Label).text("Delete")))
        .child(ViewNode::new(WidgetId::Label).text("Ctrl+D")));
```

**Precedence: children win.** A node *with* children is realized as an empty button holding them; a
**childless** node falls back to the scalar sugar (`text` + optional `icon`). One content model, two
spellings — never two paint paths.

- **Construct**: `Button::from(label)` (= primary, one bold `Label` child) ·
  `Button::{primary,secondary,destructive,outline,ghost,link}(label)` · **`Button::new()`** (no
  content — compose it yourself).
- **Content builders**: `.icon(Glyph)` (prepend a leading `Icon` → children `[Icon, Label]`) ·
  `.child(impl Component)` (`Parent` — append **any** component, at any depth) ·
  `.content(..)` takes a widget **or** a subtree from a mapper — what `realize(&ViewNode)` returns.
- **Look builders**: `.variant(ButtonVariant)` · `.size(WidgetSize)` (`Caption`/`Small`/`Normal`/`Large`/`Header`
  — scales font **and** padding, and **cascades into the content**) · `.font_size(f32)` (pin an
  explicit size) · `.glow(bool)` (hover glow, default on) · `.bordered(bool)` (default on).
- **Behavior builders**: `.on_click(impl Fn() + 'static)`, plus the shared `LayoutExt`
  (`.disabled(bool)`, `.tab_index(i32)`, `.width/.height`, …). **It is pickable by `prefix+/` with
  nothing written** — a click handler is what makes it so; use `.hintable(false)` to keep it out, or
  `.on_hint(…)` when a pick should do something other than the click.
- **Accessor**: `.hovered() -> Signal<bool>`.
- **Variants**: `Primary`, `Secondary`, `Destructive`, `Outline`, `Ghost`, `Link`.

**Sizing — the button doesn't compute it.** It hugs its content (`Auto` + padding), so taffy
measures whatever it holds; richer content simply makes the button bigger. Horizontal padding
carries one character of breathing room per side, which reproduces the historical label-only
geometry exactly.

**Content color is inherited, not assigned.** Each frame the button publishes one state-derived
color via [`PaintCx::with_content_color`](#scene--drawcommand--paintcx-for-building-widgets), and
unstyled children (`Label`, `Icon`) pick it up — which is how composed content **animates with the
hover sweep and fades when disabled** without the button knowing its children's types. A child with
its own `.color(..)`, or an intrinsic semantic color (`Badge::danger`, `StatusDot::online`), keeps it.

**One control, one target.** The button is a single click target and — via
[`Base.focus_barrier`](#base) — a single **Tab stop**, whatever it contains. An interactive child
(a `Toggle`) would render but never get its own clicks or focus.

- **Focus indicator**: like every widget, Button draws `PaintCx::focus_ring` — a thin accent-toned
  **outline just outside** the button (so it shows even on borderless `Ghost`/`Link`), tinted by the
  theme's `focus_ring` token / `effective_focus_ring()` for accent variants and
  `focus_ring_tone(danger)` for `Destructive`. Shown whenever the button is `focused`.
- **Disabled look** (`.disabled(true)`): the chrome drops its vivid accent/danger tone to `muted`
  and the **content color** fades to `muted` at a reduced alpha, so the inactive state reads on
  **every** variant — including transparent `Ghost`/`Link`, where a background scrim is invisible.
  Theme-driven (no hardcoded colours); the button is also inert and unfocusable. Used e.g. by a
  modal's OK button while a required form field is blank ([`Dialog`](#dialog) → *Declaring a modal
  from data*).

**Native (builder API):**

```rust
// Sugar — the common cases.
Button::destructive("DEREZ").size(WidgetSize::Large).on_click(|_| wm.derez_focused());
Button::primary("Save").icon(Glyph::Check);          // → children [Icon, Label]

// Composed — arbitrary tree, any depth. The Icon/Labels inherit the button's state color.
Button::new()
    .variant(ButtonVariant::Destructive)
    .child(Flex::column().gap(4.0)
        .child(Flex::row().gap(6.0)
            .child(Icon::new(Glyph::Trash))
            .child(Label::new("Delete")))
        .child(Label::new("Ctrl+D")))
    .on_click(|_| confirm_delete());
```

**Declarative (`ViewNode` — plugins / RPC / modal bodies):** `realize` reads `text`, `icon`
(Glyph **name**), `variant`, `size`, and the `press` event. **Precedence: `children` win** — a node
*with* children is realized as an empty button holding them; a **childless** node falls back to the
scalar sugar (`text` + optional `icon`), which produces the identical children.

```rust
// Sugar form (childless) — text + icon props.
ViewNode::new(WidgetId::Button)
    .text("Delete")
    .prop("icon", PropValue::Glyph("trash".into()))
    .prop("variant", PropValue::Variant(ViewVariant::Destructive))
    .on_press(Intent::new("confirm_ok"));

// Composed form — children are the content (the props above are then ignored).
ViewNode::new(WidgetId::Button)
    .prop("variant", PropValue::Variant(ViewVariant::Destructive))
    .on_press(Intent::new("confirm_ok"))
    .child(ViewNode::new(WidgetId::VStack).prop("gap", PropValue::Int(4))
        .child(ViewNode::new(WidgetId::HStack)
            .child(ViewNode::new(WidgetId::Icon).prop("icon", PropValue::Glyph("trash".into())))
            .child(ViewNode::new(WidgetId::Label).text("Delete")))
        .child(ViewNode::new(WidgetId::Label).text("Ctrl+D")));
```

Both spellings produce the **same retained tree** — see
[the declarative UI model](#declarative-ui-model-viewnode).

### ButtonGroup

**A row of related actions that fits the space it is given.**

A toolbar is not a `Flex` of buttons, because a `Flex` has no answer for the moment the room runs
out. Left alone, a row of icon buttons is **squashed to slivers** — the layout makes every child
willing to give way once its row is short, which is what stops a long title shoving a caret outside
its frame. Told not to shrink, the same row **overflows its container** instead. Neither is a design;
both are the layout doing exactly what it was asked. `ButtonGroup` owns that question.

As the space narrows it gives things up in the order that costs least:

| stage | what goes | what stays |
| --- | --- | --- |
| 1 | the **words** | the icons — and the words become what the button says on hover |
| 2 | the **buttons that no longer fit** | a single trailing `⋮`, whose menu, built when it opens, reads each button's words and glyph then (`text_summary()`, `glyph_summary()`) |

Nothing is ever squashed, and nothing is ever silently unreachable.
While another action can move into the menu the group has `min-width: 0`. Once only `⋮` remains
it uses `min-width: auto`: Flexbox reserves that button's natural width at the current font,
without measuring a child by name or letting the button spill into the title's gap.

```rust
ButtonGroup::new()
    .size(WidgetSize::Header)                       // one size for every button in the group
    .variant(ButtonVariant::Ghost)                  // …and one variant
    .gap(Spacing::S1)                       // a token, never a pixel count (default: `Xs`)
    .child(Button::from("Split").icon(Glyph::Plus).on_click(split))
    .child(Button::from("Zoom").icon(Glyph::FrameCorners).on_click(zoom))
    .child(Button::from("Close").icon(Glyph::Minus).on_click(close))
```

<!-- props:ButtonGroup — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | An empty group. |
| `.child(button)` | Add an action. Its text is its label in the menu and its words on hover; its icon, if it has one, is what it shows once there is no room for words. |
| `.variant(variant)` | The variant the buttons in this group take — declared once here rather than repeated on each child, because a group is one control and a row of buttons at different variants is not something anyone wants by accident. |
| `.display(display)` | Whether the buttons show their words (default `Display::Auto`). |

<!-- /props:ButtonGroup -->

#### Its children are `Button`s, and that is the point

Typed to `Button` deliberately — the same way [`Select`](#select) types its options to
[`Choice`](#choice). **Every `Button` constructor takes its text**, so a button in a group cannot be
built without words. That is what makes a collapsed row readable, with nothing required of the
author and no runtime check anyone can forget.

The alternative was forcing text with a typestate builder, which this library
[considered and rejected](#forcing-a-key--a-warning-not-a-type) for `key`: noise on every widget, and
meaningless to a plugin sending JSON. The type does it instead.

#### A collapsed button runs its own click

There is no handler on the group. Each button keeps its `on_click`, and a menu row runs **that same
button** through [`Component::activate`] — the one entry every way of pressing a button already goes
through (pointer, keyboard, a caller invoking it). So the visible button and the collapsed row do
not merely agree: they are the same handler, and cannot drift.

#### Builders

| builder | what it does |
| --- | --- |
| `.child(Button)` | add an action. Its text is its menu label and its hover words; its icon is what it shows once there is no room for words. |
| `.display(Display)` | `IconOnly` (default) — always icons, words kept for hover and the menu · `Full` — always words · `Auto` — words while they fit. ⚠️ **`Auto` is not settled**: taking the words off makes the row narrower, so it then fits, which is the condition for putting them back; at some widths it still alternates. Use `IconOnly` or `Full`. |
| `.variant(ButtonVariant)` | the variant the group's buttons take. **A button that named its own keeps it** — which is what lets a toolbar be uniformly quiet while its close button still reads as destructive, without either fact being written twice. |
| `.size(WidgetSize)` | from [`LayoutExt`](#builder-traits), and it cascades: children inherit their parent's size variant. |
| `.gap(Spacing)` / `.gap(px)` | from `LayoutExt`, applied to the row inside. **Prefer the token.** |
| `.shown_count()` / `.is_collapsed()` | what the group decided, for a caller that needs to know. |

> ⚠️ **`display` governs stages 1 and 2 only.** Collapsing into the menu still happens whenever the
> buttons genuinely do not fit, whichever display is pinned — otherwise pinning `Full` would bring
> back the squashing this widget exists to end.

#### How it decides — it reads the layout, it does not measure

**Nothing here measures a button or works out a budget.** The group takes the room that is left and
lays its buttons out at their own size, aligned to the **end** of it. Anything too wide for that room
is placed *outside* the box — off the left, exactly as an end-aligned row overflows in a browser —
and the group counts those and drops the same number from the trailing end. All of it is read off the
finished layout, the way the pane header reads its own height.

Two things make it stable:

1. **It grows into the room it is given.** A group that hugs its content is as wide as whatever it
   decided to show, so asking it how much room there is returns the answer it just produced — hide a
   button and the room shrinks, which is the reading that hid it. It costs nothing visually, because
   the buttons sit at the end of that room.
2. **The buttons are built in the mode they will be shown in.** Otherwise the first layout is of
   buttons with their words whatever the mode says, and the first decision is made from an
   arrangement that was never going to be drawn.

#### The ⋮ is one of the row's own buttons

It is a `Button` like the rest, not an icon button — a different control has different padding and a
different height, and a group's own affordance has to be one of the things the group arranges.

**It declares nothing about picking, and does not need to.** It is a button, so it wears a `prefix+/`
letter for that reason alone, and picking it runs its click. Where it sits does not come into it.

That was not always true. The picker used to switch letters off for anything inside something that
had declared a pick of its own — so every button in a pane's bar repeated its own click as a hint to
win its letter back, and this one control, which the widget builds for itself, had no author to do
that for it and silently wore none. See [the picker's rule](#which-widgets-get-a-letter).

#### Composition, and where it sits in a header

It **arranges with a `Flex`**, like anything else would — the group decides *what* is in the row and
`Flex` decides where those things sit. A widget that sets direction, align and justify on its own
base has quietly re-implemented a row, and then owns every question a row already answers.

**It hugs its buttons and gives way when the row is short** — it does not fill the space it is
offered. That is what lets it be one end of a header:

```rust
Flex::row().justify(Justify::SpaceBetween).align(Align::Center)
    .child(title)
    .child(ButtonGroup::new().display(Display::IconOnly) /* … */)
```

A group that filled the row would leave `SpaceBetween` nothing to distribute, and the title and the
actions would sit side by side at the left. Hugging while remaining **shrinkable** is also what makes
the decision well founded: a flex item that may shrink is laid out at `min(its content, the room
there is)`, so when the buttons do not fit, the group's own width *is* the room available.

#### Its first caller — the pane header

heca's in-pane header is a `ButtonGroup`. It replaced a hand-built row of icon buttons plus a second
throwaway layout pass whose only job was to measure that row, so the title's width budget could be
guessed from a character count and two font multiples — with the per-pane render clip named in the
code as the backstop for when the guess was wrong. The bar is a child of its pane now, so that clip
is gone and nothing was catching it. The row divides the space instead.

#### Declarative (`ViewNode`)

`WidgetId::ButtonGroup`. `display` and `variant` are ordinary props; `child` is **host-only**,
because a description adds actions through `children` like every other container.

```rust
use heca_view::build::*;
use heca_view::{Intent, ViewDisplay, ViewGlyph};

ButtonGroup::new()
    .display(ViewDisplay::IconOnly)
    .child(
        Button::new()
            .text("Close")                      // its menu row, and its words on hover
            .icon(ViewGlyph::Close)             // what it shows once there is no room for words
            .on_press(Intent::new("docker.stop").arg("id", id)),
    )
    .child(
        Button::new()
            .text("Split")
            .icon(ViewGlyph::SquareSplitHorizontal)
            .on_press(Intent::new("pane.split").arg("id", id)),
    )
```

| prop | type | default | what it does |
| --- | --- | --- | --- |
| `display` | `"auto"` \| `"icon_only"` \| `"full"` | `"icon_only"` | how wide each action is before the row starts collapsing. `"auto"` is **not settled** — see the warning above. |
| `variant` | the shared variant vocabulary | *(each button's own)* | the look every action takes, said once. A button that named its own variant keeps it. |

**Give every action both `text` and `icon`.** The group reads a label, a glyph and a click out of
each child to build the ⋮ menu, so an action missing its text produces a blank menu row that does
nothing. **Children that are not buttons are skipped**, not wrapped: there is nothing in a `Label`
for the group to read.

The actions a described group holds are built by the same path a standalone described button is, so
a grouped action is a real button — press intent, composed children and all. Each is pickable by
`prefix+/` in its own right, and so is the ⋮, which is how a collapsed action stays reachable from
the keyboard.

### IconButton

The icon-only cousin of `Button` — a compact, clickable icon affordance for toolbars/headers.
Ghost at rest (just the icon); an animated tone-tinted hover frame (+ optional glow) fades in,
with a press flash and keyboard focus ring. Hugs its icon + padding by default; pin a square
with `.cell(Size::S6)`. Focusable once `.on_click(...)` is set.

- **Construct**: `IconButton::new(Icon)`.
- **Builders**: `.cell(side)` (pin a square, its side a step or a theme measure), `.size(WidgetSize)` (size variant — see
  [Size variants](#size-variants); `Header` is the emphasized one for info-bar / pane-header
  buttons), `.accent(Color)` (hover/press hue, default the theme accent — `ToneExt`),
  `.glow(bool)`, `.current(bool)`, `.on_click(impl Fn() + 'static)`.
- **Header buttons**: for an emphasized icon in a pane/info-bar header, use
  `IconButton::new(Icon::new(g).color(c)).size(WidgetSize::Header)` — **no** explicit icon px
  and **no** `.cell(...)`. The button self-sizes from the variant (glyph at the variant's `xl` text step
  + a snug cluster padding) so the whole cluster scales with the bar font. Never hand-compute
  the icon/cell size in the caller.
- **`.current(true)`**: held-on (toggled) status — a persistent tone-tinted fill + firm border
  (the held version of the hover frame, matching the `Toggle` on-state), so the button reads as
  an active *status* not a passive icon. Hover/press still layer on top. Used by the in-pane
  zoom/float buttons when their column is zoomed / the pane is floating.
- **Accessor**: `.hovered() -> Signal<bool>`.

```rust
IconButton::new(Icon::new(Glyph::Close).color(theme.danger))
    .accent(theme.danger)
    .on_click(|_| close());
```

<!-- props:IconButton — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(icon)` | A new icon button wrapping `icon`, centered. |
| `.cell(side)` | Pin a square button whose side is `side` — a step (`Size::S6`), a theme measure or an `em` length, the values every size builder takes — with the icon centred; otherwise it hugs the icon. |
| `.accent(c)` | Override the hover/press hue (default: the hue a container published, else theme accent). |
| `.glow(enabled)` | Enable or disable the hover glow (default: enabled). |
| `.current(on)` | Mark the button as held on (toggled). When `true` it paints a persistent tone-tinted fill + firm border (the held version of its hover frame, matching the `Toggle` on-state) so it reads as an active *status* rather than… |

<!-- /props:IconButton -->

### Toggle

Sliding on/off switch (translucent accent fill + light knob + glow when on; the track carries
the faint theme rest glow — `interaction.control_rest_glow` — while off). Focusable;
Space/Enter or click flips it.

- **Construct**: `Toggle::new()` (off).
- **Builders** ([controlled or uncontrolled](#controlled-and-uncontrolled-values)): `.value(value)` —
  the caller's value: a `Signal<bool>` shared both ways, or a fixed or derived `bool` that is shown
  as it is; `.default_value(bool)` — where it starts, then its own; `.on_change(impl Fn(bool))` — the
  user flipped it, with the new state.

```rust
Toggle::new().default_value(true).on_change(|on| set_grid_uplink(on));   // its own state
Toggle::new().value(settings.wrap);                                      // the caller's signal, both ways
Toggle::new().value(locked).on_change(|on| ask_to_unlock(on));           // the caller decides
```

<!-- props:Toggle — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new toggle, off by default. |
| `.value(on)` | Whether it is on — the caller's value (React's controlled `checked`). A `Signal<bool>` is shared both ways: a flip writes it. |
| `.default_value(on)` | Where it starts, then its own (React's `defaultChecked`): the toggle keeps its state from here, and `on_change` hears each flip. |

<!-- /props:Toggle -->

### Checkbox

Bordered box with a pop-in accent indicator, plus an optional **clickable label** on
either side — HTML's `<label>` with its `<input type="checkbox">`. A row of two parts laid out by
the library: the **box** is the control (one Tab stop; flashed, dimmed while disabled and ringed by
the library, on the box only, and it carries the faint rest glow), and a `Label` that takes the rest
of the row and leaves it while empty (no room, no gap). A click on the label clicks the box
(`ev.click_part`); the checkbox's one pick letter is the row's and clicks the box the same way;
the `activate` keys flip the focused box. While disabled the box is dimmed and the label muted.

- **Construct**: `Checkbox::new()`.
- **Builders** ([controlled or uncontrolled](#controlled-and-uncontrolled-values)): `.value(value)`
  — the caller's value: a `Signal<bool>` shared both ways, or a fixed or derived `bool` shown as it
  is; `.default_value(bool)` — where it starts, then its own; `.on_change(impl Fn(bool))` — the
  user flipped it, with the new state. Also `.label(text)`, `.label_side(LabelSide)` (`Right`
  default, `Left`).

```rust
Checkbox::new().default_value(true).label("ENCRYPT")
    .on_change(|on| println!("encrypt: {on}"));
Checkbox::new().value(settings.confirm_quit).label("CONFIRM QUIT");   // the caller's signal
Checkbox::new().label("LEFT LABEL").label_side(LabelSide::Left);
```

<!-- props:Checkbox — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new checkbox, unchecked and label-less by default. |
| `.value(checked)` | Whether it is checked — the caller's value (React's controlled `checked`). A `Signal<bool>` is shared both ways: a flip writes it. A fixed or derived value is shown as it is: a flip only tells `on_change`. |
| `.default_value(checked)` | Where it starts, then its own (React's `defaultChecked`): the checkbox keeps its state from here, and `on_change` hears each flip. |
| `.label(label)` | The label beside the box — fixed or live; clicking it flips the checkbox. Empty, the label leaves the row and the checkbox is the box alone. |
| `.label_side(side)` | Which side the label sits on (default `LabelSide::Right`) — the row laid out from its end for a label on the left (CSS `row-reverse`), so the box stays the first Tab stop either way. |

<!-- /props:Checkbox -->

### Line

A connection inside a layout box. Its endpoints are **shares of that box**, so it follows resizing.
It emits `DrawCommand::Line(LineCmd)`; the renderer uses the existing antialiased primitive and clip
pipeline. Zero-length, non-finite and non-positive-width segments draw nothing.

| Builder | Default | Meaning |
|---|---|---|
| `Line::new()` | horizontal, centred | Full width; one font line high unless sized by the parent |
| `.start_x(f32)`, `.start_y(f32)` | `0`, `0.5` | Starting shares, clamped to `0..=1` |
| `.end_x(f32)`, `.end_y(f32)` | `1`, `0.5` | Ending shares, clamped to `0..=1` |
| `.arrows(ArrowHeads)` | `None` | `None`, `Start`, `End`, or `Both`; open arrowheads |

Stroke colour follows the inherited content colour, or the theme accent; width follows
`theme.colors.border_width`. Arrow size follows the
resolved font and is capped at half the segment length. `LayoutExt` supplies ordinary sizing and
placement. It has no events or children. `PaintCx::line(LineCmd)` is the lower-level primitive for
widgets drawing connections between their own resolved child bounds; the command carries `start`,
`end`, `color`, `width`, `arrows`, and `arrow_size`. Translation, scale, opacity and clips apply to all
strokes, including arrowheads.

```rust
use heca_grid_ui::{Line, LayoutExt};
use heca_grid_ui::scene::ArrowHeads;
let connection = Line::new().arrows(ArrowHeads::End).width("100%");
```

```rust
use heca_view::{ViewNode, WidgetId, PropValue};
let connection = ViewNode::new(WidgetId::Line)
    .prop("arrows", PropValue::Text("end".into()))
    .prop("start_y", PropValue::Float(0.0))
    .prop("end_y", PropValue::Float(1.0));
```

The typed SDK has the same five setters on `heca_view::build::Line`. See the **connections and text**
row at the start of the [showcase](../heca-renderer/examples/showcase/page/connections_and_text/mod.rs).

<!-- props:Line — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A horizontal segment; the caller supplies its layout box. |
| `.start_x(share)` | Starting horizontal share (default zero). |
| `.start_y(share)` | Starting vertical share (default one half). |
| `.end_x(share)` | Ending horizontal share (default one). |
| `.end_y(share)` | Ending vertical share (default one half). |
| `.arrows(arrows)` | Arrow placement (default none). Size follows the resolved font. |

<!-- /props:Line -->

### TreeLayout

A parent above a row of equally shared branches. Grid and Flex size the content; the tree draws
only the connecting lines, using the same theme stroke as `Line`. The level gap is the shared `lg`
spacing step, and the branch gap is `md`.

- `TreeLayout::new(parent)` takes any component, including an already boxed subtree.
- `.branch(component)` appends a branch. Nest another `TreeLayout` to add a level.
- `LayoutExt` sizes and places the whole tree. There are no tree-specific scalar props, events or
  signals. Buttons, inputs and other children keep their own normal input handling.
- No branches: only the parent. One branch: a vertical connection. Several branches: elbow
  connections to each branch. No application-specific node types or IDs are required.

```rust
use heca_grid_ui::{TreeLayout, Label};
let tree = TreeLayout::new(Label::new("Root"))
    .branch(Label::new("One"))
    .branch(TreeLayout::new(Label::new("Two")).branch(Label::new("Nested")));
```

A description puts the parent **first**, followed by the branches. An empty description makes an
empty tree. The typed SDK uses the same children through `heca_view::build::TreeLayout`.

```rust
use heca_view::{ViewNode, WidgetId};
let tree = ViewNode::new(WidgetId::TreeLayout)
    .child(ViewNode::new(WidgetId::Label).text("Root"))
    .child(ViewNode::new(WidgetId::Label).text("One"))
    .child(ViewNode::new(WidgetId::TreeLayout)
        .child(ViewNode::new(WidgetId::Label).text("Two"))
        .child(ViewNode::new(WidgetId::Label).text("Nested")));
```

<!-- props:TreeLayout — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(parent)` | Place `parent` above an initially empty row of branches. Content supplies its own controls. |
| `.branch(child)` | Append an equally weighted branch. No application-specific node or identifier is required. |

<!-- /props:TreeLayout -->

### Resizable

A content-sized box with a vertical resize grip. It composes `Grid`, `Line` and `Splitter`; it
owns height changes and the content keeps its own input and overflow behavior. It works with an
Input, a scroll region, or another composition.

| Builder | Default | Meaning |
|---|---|---|
| `Resizable::new(content)` | natural content height | Wrap one widget or a composed subtree |
| `.grip(Glyph)` | three diagonal corner strokes | Optionally replace the default mark with an icon; size and colors follow the theme |
| `.min_height(...)`, `.max_height(...)` | content's pixel minimum; no ceiling | Shared layout constraints on the whole container; a larger content minimum is preserved |
| `.height(...)` | automatic | Initial height; dragging selects a new height within the limits |

The grip sits inside the bottom-right corner with the theme's `xs` inset; it adds no footer row.
The control keeps its natural height and aligns to the start of its parent by default. An Input
cannot be dragged below one readable text line plus its configured padding, including after a
font change. A vertical Flex stack keeps the same gap between the resized control and its neighbors.
Before dragging, content changes can grow or shrink the box. After dragging, content fills the
chosen height. The pointer stays captured until release, including outside the box. Resizing does
not take keyboard focus from the content. No new key binding or callback is required.

```rust
use heca_grid_ui::{Resizable, Input, LayoutExt};
let composer = Resizable::new(Input::new().multiline(true))
    .width("100%").min_height(60.0).max_height(240.0);
```

Descriptions use `WidgetId::Resizable`. One child is the content; multiple children are stacked
in a column. `grip` takes a glyph name. Shared layout props set the height limits. There are no
container-specific events; child controls keep theirs. Typed SDK: `build::Resizable`, with `child`,
`grip`, and the shared layout setters.

```rust
use heca_view::{ViewNode, WidgetId, PropValue};
let composer = ViewNode::new(WidgetId::Resizable)
    .prop("min_height", PropValue::Float(60.0))
    .prop("max_height", PropValue::Float(240.0))
    .child(ViewNode::new(WidgetId::Input).prop("multiline", PropValue::Bool(true)));
```

<!-- props:Resizable — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(content)` | Wrap any content. Starts at natural height and preserves the content's pixel minimum. |
| `.grip(glyph)` | Replace the default diagonal corner strokes with an icon. Colors and size follow the theme. |

<!-- /props:Resizable -->

### MessageList

A growing list of **composed entries**. `ScrollRegion` owns clipping, wheel/thumb input and following
the bottom. `Label` wraps the plain-text convenience entries. Scrolling up pauses following;
returning to the bottom resumes it. A resize or new entry keeps the current reading position when
the reader is away from the bottom.

| API | Default / meaning |
|---|---|
| `MessageList::new()` | Empty list; height comes from its parent; follows the bottom |
| `.child(..)` | Its entries — any composed content with its own controls, or a list that grows (`lines.keyed(..)`): one entry per item, each kept as the list grows |
| `.message(text)` | The sugar for a plain-text entry with Label's normal prose wrapping |
| `.visible_lines(usize)` | Optional viewport height in font lines, at least one; unset by default |

`LayoutExt` supplies sizing. Explicit `height` wins over `visible_lines`. The latter sizes the
**viewport**, not the entries. Give either the parent a bounded height or the list a line count.
The entries are the caller's: a value that grows, and the list follows it — an entry already
shown keeps its widget. Entries have their own ordinary events; the list declares none.

```rust
use heca_grid_ui::{MessageList, MapChildren};
let lines = signal(vec![(0, "Build started".to_string())]);
let list = MessageList::new()
    .visible_lines(6)
    .child(lines.keyed(|(n, _)| *n, |line| Label::new(move || line.get().1).wrap(true)));
// later, on the UI thread:
lines.update(|l| l.push((l.len(), "Build finished".into())));
```

A described list accepts `message`, `visible_lines`, generic layout properties, and ordinary
children. `message` is appended before the children. Rich entries are composed children; the list
does not assign roles, authors or formatting. The typed SDK is `heca_view::build::MessageList`.

```rust
use heca_view::{ViewNode, WidgetId, PropValue};
let list = ViewNode::new(WidgetId::MessageList)
    .prop("visible_lines", PropValue::Int(6))
    .prop("message", PropValue::Text("Build started".into()))
    .child(ViewNode::new(WidgetId::Label).text("A wrapped report")
        .prop("wrap", PropValue::Bool(true)));
```

<!-- props:MessageList — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | Empty list. Its scrolling child fills whatever viewport the parent gives it. |
| `.message(text)` | Append a wrapped text entry (also the `message` property for a described list). The text is fixed or one that changes — the values `Label::new` takes. |
| `.visible_lines(lines)` | Bound the viewport to this many text lines (at least one), instead of its parent height. Unset by default. This limits the viewport, not the size or number of entries. |

<!-- /props:MessageList -->

### Input

Editable text field, single-line by default, with a blinking caret, placeholder, and a full
mouse/keyboard selection + editing model. Focusable. The field carries the faint theme
rest glow (`interaction.control_rest_glow`).

- **Construct**: `Input::new()`.
- **Builders** ([controlled or uncontrolled](#controlled-and-uncontrolled-values)): `.value(text)` —
  the caller's text: a `Signal<String>` typed into both ways, or a fixed or derived text shown as
  it is; `.default_value(text)` — where the text starts, then the field keeps what is typed;
  `.on_change(impl Fn(String))` — the user edited it, with the full new text, on every keystroke,
  paste and clear. Also `.placeholder(text)` — a fixed text or one that changes (a
  `Signal<String>`, a `Memo`, a closure returning a `String`), which the field follows with nothing
  rebuilt: `Input::new().placeholder(mode)` and later `mode.set("Search panes".into())` —, `.font_size(f32)` (else inherits;
  field height tracks the font), `.clearable(bool)` (default
  `false`). Plus the shared `LayoutExt`:
  `.disabled(bool)` (dims + inert + unfocusable), `.tab_index(i32)`, `.width/.height`.
- **Accessors / mutators**: `.value_str() -> String` (to share the text live, give `.value(..)` your
  own `Signal<String>`),
  `.set_value(text)` (replace the content imperatively; not an edit, so `on_change` is not told),
  `.selection() -> Option<(usize,usize)>`, `.selected_text() -> Option<String>`.
- **Replacing text from outside is not typing.** A new `.value` signal value clears the old
  selection and puts the caret at the end before the next keystroke, even without an intervening
  frame. An accepted edit keeps its insertion point. If a controlled field rejects an edit,
  subsequent editing uses the text still displayed, not the rejected proposal.
- **Clearable — `.clearable(true)`**: an × at the field's right end while it holds text, gone when
  it is empty — a small [`IconButton`](#iconbutton) (`Glyph::XCircle` in the muted text tone), so it
  lights up under the pointer like any icon button. A click empties the field, tells
  `on_change` `""` exactly as typing would, and leaves the keyboard in the field: a
  clearable field [keeps the keyboard](#focusscope) (`Base::keeps_keyboard`), so the × gets its
  click and not the keyboard; the click bubbles to the field, which empties itself. The keyboard twin is `WidgetIntent::ClearInput` (`clear_input`), which works
  on every field, clearable or not.

```rust
// Native: a search field with an × that empties it.
Input::new().value(query).clearable(true).on_change(|text| rerun_search(text))
```

```rust
// Declarative (heca-view SDK); JSON: { "kind": "Input", "props": { "clearable": true } }
Input::new().clearable(true)
```

> **Focus + keys come from the container.** The Input consumes keys **only when focused** and the
> host delivers them (e.g. a [`FocusManager`](#), or a [`Dialog`](#dialog) which routes keys
> **field-first**). It reads modifiers from the broadcast `Event::ModifiersChanged`, so put an Input
> in a Dialog body and it types + selects with the full model below — **no re-declaration**.

**Keyboard model** (modifier = Ctrl on Win/Linux, Option/Alt or Cmd on macOS, as noted).
The **built-in** keys are handled by the widget from a raw `Event::Key`:

| Keys | Action |
|------|--------|
| printable / Space | insert at caret (replaces selection) |
| ← / → | move caret by char |
| Ctrl/Cmd + ← / → | move caret to start / end |
| Alt + ← / → | move caret by word |
| Home / End | caret to start / end |
| Shift + (any of the above) | extend/shrink selection the same distance |
| double / triple click | select word / select all (4th click clears) |
| Backspace / Delete | delete char before / after caret (or the selection) |
| Ctrl/Alt + Backspace/Delete | delete word |
| Cmd/meta + Backspace/Delete | delete to start / end |

**Configurable editing shortcuts (`widget-keys-config`).** The readline / select-all shortcuts are
**not** hardcoded — the widget ignores a modified char and instead consumes the semantic
`Event::Widget(WidgetIntent::{EditDeleteBack, EditDeleteToLineStart, EditSelectAll})`. The **host**
resolves these from the `[keys.widgets]` bindings and delivers them field-first (through a `Dialog`
to the focused field):

| Intent | Default binding (config name) | Effect |
|--------|-------------------------------|--------|
| `EditDeleteBack` | `Ctrl+h` (`edit_delete_back`) | delete one char before the caret |
| `EditDeleteToLineStart` | `Ctrl+u` (`edit_delete_to_line_start`) | delete from the caret to line start |
| `EditSelectAll` | `Ctrl+a` / `Super+a` (`edit_select_all`) | select the whole field |
| `ClearInput` | `Super+Shift+Backspace` / `Ctrl+Shift+Backspace` (`clear_input`) | empty the field, wherever the caret is |

App wiring: `build_widget_keymap` → `AppState.widget_keymap` (`heca_grid_ui::Keymap`), dispatched in
the overlay key branch (`heca/src/app/events.rs`). See the `widget-keys-config` requirement and [Keybindings](keybindings.md#widget-navigation-and-editing--keyswidgets).

```rust
let name = Input::new().placeholder("CALLSIGN")
    .on_change(|text| store(text));
```

**From a plugin (`ViewNode`).** Declare an input in a modal / panel body; the host `realize`s it to
this widget and owns styling + the whole keyboard model above — a plugin never sends an `Edit*`
intent itself, it declares the field and the host resolves the shortcuts. Supported props / events:

| Prop / event | Meaning |
|---|---|
| `.value(s)` (`"value"` prop) | the plugin's text: shown; an edit only sends `change`, and the field shows the new text when the plugin describes it again |
| `.default_value(s)` (`"default_value"` prop) | where the text starts; the field then keeps what is typed. A bare `"text"` prop is read the same way |
| `.prop("placeholder", PropValue::Text("filter…".into()))` | the placeholder shown while the field is empty and unfocused. **Its own key** — `text` is the *value*, so the two are never confused |
| `.prop("name", PropValue::Text("field".into()))` | opts the field into **form submission** — its live value is returned in `ModalResult::Action.data["field"]` when the overlay is submitted |
| `.value("change", Intent)` | intent dispatched on every edit, with the new text in `args["value"]` |

```rust
// A rename field inside a modal body — pre-filled + submitted under "name".
ViewNode::new(WidgetId::Input)
    .prop("default_value", PropValue::Text(current_name))
    .prop("name", PropValue::Text("name".into()))
    .on("change", Intent::new("plugin.rename.changed"));

// An empty filter field that says what to type.
ViewNode::new(WidgetId::Input)
    .prop("placeholder", PropValue::Text("filter containers…".into()));
```

<!-- props:Input — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new empty input. |
| `.font_size(size)` | The font size — a text step (`TextSize::Sm`), a theme measure, or pixels; see `StyleExt::font_size`. |
| `.value(value)` | The text — the caller's value (React's controlled `value`). A `Signal<String>` is shared both ways: what is typed is written into it. |
| `.default_value(text)` | Where the text starts, then its own (React's `defaultValue`): the field keeps what is typed, and `on_change` hears every edit. The caret lands at the end. |
| `.placeholder(placeholder)` | The placeholder shown while empty and unfocused — a fixed text, or one that changes (a `Signal<String>`, a `Memo`, a closure returning a `String`), which the field follows with nothing rebuilt: a search field whose hint… |
| `.placeholder_on_focus(show)` | Keep an empty field's placeholder visible while focused (default false). |
| `.clearable(clearable)` | An × at the field's right end that empties it — shown while the field holds text, gone when it is empty, with the `IconButton`'s hover from the theme. |
| `.multiline(multiline)` | Enable a growing, wrapping multi-line field (default false). Enter inserts a newline. |
| `.max_lines(lines)` | Override the theme's maximum visible lines. At least one; extra content scrolls. |

<!-- /props:Input -->

#### Multi-line Input

Use `.multiline(true)` on the same Input. It shares the existing selection, editing, IME commit,
paste and change-event model. `Label` owns its text; `ScrollRegion` owns its scrolling. It grows to
`.max_lines(n)` (at least one), then scrolls. Unset, the limit comes from the theme's
`[input].max_lines` setting. The shared `.max_height(...)` layout builder can impose a smaller
ceiling in pixels or as a share of its parent; the field scrolls inside that height.
Its minimum keeps one complete text line and the configured padding readable. The Input shell
owns padding; its internal scroll region adds none.
Resizing a scroll viewport keeps its focused caret in view, including when the caret itself has
not moved. Manual scrolling pauses following across resize until editing or navigation resumes.
An explicit `.height(...)` fills that height instead of the automatic line cap. Wrap the field
in [`Resizable`](#resizable) to let the user choose its height with a grip.
Enter adds a newline; Up/Down move between visual lines, with Shift extending
the selection. Home/End and line deletion operate on the current explicit line.

`.on_submit(handler)` receives `input-submit` with the full `SignalData::String` value when the
field receives `WidgetIntent::EditSubmit`. It is **unbound by default**. A host can bind
`[keys.widgets] edit_submit = "Ctrl+Enter"`; a single-line field uses the same handler. Without a
handler the intent bubbles. Modified Enter is left for the keymap. Typing and pasting never submit.

```rust
use heca_grid_ui::{Input, SignalData};
let composer = Input::new().multiline(true).max_lines(6)
    .on_submit(|action| {
        if let SignalData::String(text) = action.data { println!("{text}"); }
    });
```

`.placeholder_on_focus(true)` keeps the empty field's placeholder visible while focused; default
false. Text, caret, selection and pointer placement use the same resolved font in both modes.
Ctrl+H, Ctrl+U and Ctrl/Cmd+A keep their configurable bindings.

The described form uses `WidgetId::Input` with `multiline` (Bool), `max_lines` (Int),
`placeholder_on_focus` (Bool), and `submit`
(Intent). The submit intent carries the full current text in `args["value"]`. Existing `change`,
`name`, value and placeholder properties keep their meanings. Typed SDK: `build::Input` has
`multiline`, `max_lines`, and `on_submit`.

```rust
use heca_view::{ViewNode, WidgetId, PropValue, Intent};
let composer = ViewNode::new(WidgetId::Input)
    .prop("multiline", PropValue::Bool(true))
    .prop("max_lines", PropValue::Int(6))
    .on("submit", Intent::new("chat.send"));
```

#### Suggestions under the caret

`.suggest(trigger, items, row, insert)` turns a word that starts with `trigger` into a pick list: type
`@` at the start of a word and the matching `items` open under the caret, narrowed by fuzzy search as
the word grows (`@bo` keeps `bob` and `bobby`). The field owns everything about it — the trigger, the
list, the keys and the replacement — so the caller writes one line.

| Part | Meaning |
|---|---|
| `trigger: char` | The character that opens the list, at the start of the text or after whitespace (`mail@x` is an address, not a mention) |
| `items` | A fixed `Vec<T>` (`T: Clone + PartialEq`) or one that changes — a `Signal<Vec<T>>`, a `Memo`, a function reading signals (`IntoLive<Vec<T>>`) — followed while the list is open |
| `row: Fn(Signal<T>) -> component` | How an item's row looks: any composed widgets. The row is kept by the text its item inserts and is handed the item **as a value that changes** — bind to it (`Label::new(move \|\| m.get().name)`) so new data for that item reaches the same row in place; a row that reads it once shows it as it was |
| `insert: Fn(&T) -> String` | The text that replaces the word when the item is chosen, trigger included (`"@bob "`); the search matches against it, the trigger left off |

While the list is open it answers the list intents, from whatever keys `[keys.widgets]` binds:
`menu_up` / `menu_down` (the arrows, Ctrl+k / Ctrl+j) move the choice, going round at either end;
`activate` / `complete` (Enter, Tab) put it in place of the word — Enter does not add a new line
then; `dismiss` (Escape) closes the list until a different word is typed. The field gives up its own
use of those plain keys (caret, new line, focus) only while the list is open. A click on an item
chooses it. With no match the list is not shown. How many items show at once is the theme's
`[input].suggestions` (default 8); the list is at least `[input].suggestions_width` wide (default
220) and grows for a longer item. The chosen item is lit by a fill alone, `[interaction].nav_fill`.
The list is an anchored [`Overlay`](#overlay) that leaves the keyboard in the field
(`.keyboard(false)`, `.anchored_to(caret)`): it hangs under the caret, opens above it when the window
has no room below, stays inside the window, and is drawn above the page.

```rust
use heca_grid_ui::{Input, Label};
let composer = Input::new()
    .multiline(true)
    .suggest(
        '@',
        members,
        |m: Signal<Member>| Label::new(move || m.get().name),
        |m| format!("@{} ", m.handle),
    );
```

`suggest` is host-only: its parts are functions, which a description cannot carry.

**Theme settings.** `[input]` in a colour-theme file contains `width` (240 logical px), `padding`
(10 logical px, size-scaled), `caret_width` (1.5 logical px), `blink_period` (`"1s"`; `"0ms"`
means steady), `glow_radius` (12 logical px), and `max_lines` (6). These are shared defaults, never
copied into callers. `LayoutEngine::new().theme(&theme)` gives layout the same metrics as painting;
`base_font` remains available for font-only callers. Font size still comes from the UI font config.

### Tabs

Horizontal segmented selector with an animated sliding underline. Focusable, and **one Tab stop**
([`Base.focus_barrier`](#base)) — the individual tabs are not separate stops. Click selects.

**Its segments are [`Choice`](#choice) children** — the same option primitive [`Select`](#select)
mounts as its dropdown rows. So a tab can be anything: a word, an icon + a label, a label with a
count `Badge`. `Tabs` owns only the strip's chrome (the underline, the focus ring); each tab draws
itself and tints its own content when selected.

**The underline slides between the selected child's real bounds.** It follows whatever the tab
actually *is* — no monospace metrics, no segment arithmetic — so it is correct for a tab holding an
icon or a badge, which a char-count could never have measured. The strip **hugs its tabs** in both
axes; the underline's band is reserved as a bottom margin on the tabs, so the strip measures to "the
tallest tab + the band" without anyone computing a height.

- **Construct**: `Tabs::from(labels)` — `labels: impl IntoIterator<Item = impl Into<String>>`,
  **sugar** that builds a `Choice::labeled(text, text)` per tab (the value *is* the text) ·
  `Tabs::new()` — no tabs, compose them.
- **Content**: `.child(..)`, as any children are given — one `Choice`, a `Vec`, or a changing list
  (`.child(list.map(..))`). The strip finds its `Choice` children **by type** at each layout, also
  inside a transparent wrapper; a child of another kind is laid out but is not a tab. Each tab is
  told once how it belongs to the strip (shown chosen when its value is the strip's, picked on its
  own click), and its hover is the library's — the strip never asks which tab is under the pointer.
- **Builders** ([controlled or uncontrolled](#controlled-and-uncontrolled-values)): `.value(..)` —
  the caller's value, the chosen tab's **`value`** (a `String`): a `Signal<String>` shared both ways,
  or a fixed or derived value shown as it is; `.default_value(impl Into<String>)` — where it starts,
  then the strip keeps the user's clicks; `.on_change(impl Fn(String))` — the user chose a tab, with
  its value. A value naming no tab shows — and, where the strip may write it, becomes — the first
  tab, as a `<select>`'s does. Also `.font_size(..)` (else inherits), plus `LayoutExt`. Its
  [`text_summary()`](#component-trait) is its name, not its value.
- **Keys** (`widget-keys-config`): navigation is host-configured, not hardcoded. As a **horizontal**
  selector the widget moves selection on the semantic `Event::Widget(WidgetIntent::{ItemPrevious,
  ItemNext})` (left/right). The host resolves the configurable `item_previous` / `item_next`
  `[keys.widgets]` bindings into it (defaults ←/`Ctrl+h` → previous, →/`Ctrl+l` → next) via
  `Keymap::dispatch` — delivering to the focused widget.

**Native:**

```rust
// Sugar — plain text tabs.
Tabs::from(["OVERVIEW", "SIGNALS", "LOGS"]).default_value("OVERVIEW")
    .on_change(|tab| show_tab(&tab));

// Composed — a tab is a value plus any content; the underline spans whatever it is.
Tabs::new()
    .child(Choice::new("files").child(Icon::new(Glyph::FolderOpen)).child(Label::new("FILES")))
    .child(Choice::new("issues").child(Label::new("ISSUES")).child(Badge::danger("3")))
    .value(current_tab)   // the caller's Signal<String>: a click writes the tab's value
    .on_change(|tab| show_tab(&tab));
```

**Declarative:**

```rust
ViewNode::new(WidgetId::Tabs)
    .prop("default_value", PropValue::Text("issues".into()))   // starts on ISSUES, then keeps the click
    .on("change", Intent::new("show_tab"))
    .child(ViewNode::new(WidgetId::Choice).prop("value", PropValue::Text("files".into()))
        .child(ViewNode::new(WidgetId::Label).text("FILES")))
    .child(ViewNode::new(WidgetId::Choice).prop("value", PropValue::Text("issues".into()))
        .child(ViewNode::new(WidgetId::Label).text("ISSUES"))
        .child(ViewNode::new(WidgetId::Badge).text("3")));
// The `change` intent fires with args {"value": "issues"} — the tab's value, not an opaque index.
```

Props `realize` reads: `value` (the chosen tab's value, the plugin's — a click only sends `change`)
or `default_value` (where it starts, then the strip keeps the click). Children: `Choice` nodes (a non-`Choice` child is
reported and left out). The `change` intent carries the chosen option's **value**, not its index — see
[Options are children](#options-are-children-select--tabs--choice).

<!-- props:Tabs — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | An empty tab strip — give it tabs with `child`. |
| `from(labels)` | New tabs from plain-text `labels`. |
| `.font_size(size)` | The font size — a text step (`TextSize::Sm`), a theme measure, or pixels; see `StyleExt::font_size`. |
| `.value(value)` | Which tab is shown — the caller's value (React's controlled `value`): the chosen tab's `value`. A `Signal<String>` is shared both ways: a click on a tab writes it. |
| `.default_value(value)` | Where it starts, then its own (React's `defaultValue`): the strip keeps its tab from here, and `on_change` hears each click. Unset, the first tab. |

<!-- /props:Tabs -->

### Select

Single-select dropdown — the first **overlay** widget. The trigger shows the current value; the open
option list paints in the scene's overlay layer (on top of everything) and the widget reports
`overlay_active()` so the host routes input to it first (see
[Overlay layer](#scene--drawcommand--paintcx-for-building-widgets)); while open,
`overlay_occludes(pos)` reports the **panel rect**, so a host's page-level gates (e.g. right-click →
context menu) skip points the list covers (see [`Component` trait](#component-trait)). Focusable,
and **one Tab stop** ([`Base.focus_barrier`](#base)) — the options are not separate stops. The
trigger carries the faint theme rest glow (`interaction.control_rest_glow`).

**Its options are [`Choice`](#choice) children.** So an option is not a string: it is a value plus
whatever content you compose — an icon and a label, a two-line row, a `Badge`. `Select` owns only the
*chrome* (trigger, chevron, panel, keyboard cursor, scrollbar); each row draws itself, and tints its
own content when chosen.

**The trigger shows the chosen option itself — icon and all, open or closed.** The option lives in
the list — a component is laid out in exactly one place — so the trigger draws an **image** of its
content with [`PaintCx::with_translate`](#scene--drawcommand--paintcx-for-building-widgets),
translated from the list into the trigger. Only the content is echoed, never the row's chrome: the
trigger's own box is its chrome, and a selection pill inside it would be a box in a box.

The open panel is **opaque**: it consumes pointer moves over itself, so widgets behind it don't light
up as hovered.

The trigger **width hugs the widest option** (the engine measures the real rows — icons included —
instead of counting characters): the list's layer sits in the trigger's flow for its width only. An
empty select keeps `widgets.select.empty_width` until it has options. The trigger's **height is one
line** (`1lh`) plus `widgets.select.padding_y` and its border, as a native `<select>`'s is, whatever
the options hold: the chosen option is drawn in the trigger's one-line value slot, and an option
taller than a line (heca has none today) is cut there. Its text follows the font and its measures
the size variant. The open
panel **flips above** the trigger when there's no room below, **caps** its visible rows to what fits
in the `PaintCx` viewport, and **scrolls** internally (scrollbar; wheel / keyboard) for longer lists.
The panel's geometry comes from the shared placement authority
([`place_anchored_on`](#overlay), anchored to the trigger rect and clamped into the viewport). The
flip **side is passed in, not re-derived**: opening the list picks the side and the visible-row count
*together* (the panel's height depends on the side), so the placement honours that decision rather
than risking a disagreement with the row count. Its **presentation** is the shared
[`paint_panel_chrome`](#overlay) (drop shadow + surface fill + bracket reticle) with the dropdown's
own accent border and glow layered on — so an open list reads as the same surface as a `Dialog`
panel, while still looking like an open control. The keyboard cursor is drawn by the option under
it, and the list keeps that row in view as it moves.

- **Construct**: `Select::from(options)` — `options: impl IntoIterator<Item = impl Into<String>>`,
  **sugar** that builds a `Choice::labeled(text, text)` per option (the value *is* the text) ·
  `Select::new()` — no options, compose them.
- **Content**: `.child(..)`, as any children are given — one `Choice`, a `Vec`, or a changing list
  (`.child(list.map(..))`); they go in the list. The select finds its `Choice` children **by type**
  at each layout, also inside a transparent wrapper. Each option is told once how it belongs to the
  list: shown chosen and under the cursor while the list is open, padded as a list row, and kept in
  view only when a key moved the cursor to it.
- **Builders** ([controlled or uncontrolled](#controlled-and-uncontrolled-values)): `.value(..)` —
  the caller's value, the chosen option's **`value`** (a `String`, the DOM's `select.value`): a
  `Signal<String>` shared both ways, or a fixed or derived value shown as it is;
  `.default_value(impl Into<String>)` — where it starts, then the select keeps the user's pick;
  `.on_change(impl Fn(String))` — the user picked an option, with its value. A value naming no
  option shows — and, where the select may write it, becomes — the first option, as a `<select>`'s
  does. Also `.font_size(TextSize::Sm)` (else inherits), plus `LayoutExt`. Its
  [`text_summary()`](#component-trait) is its name, not its value — as in the DOM, where a
  `<select>`'s name and its value are two things.
- **Keys** (`widget-keys-config`): a **closed** trigger opens on a raw `Enter` / `Space` / `↓`
  (activation, like a button). The **open** list is a **vertical** overlay driven by the semantic
  `Event::Widget` intents — shared with [`ContextMenu`](#menus--menuitem-menu-contextmenu) / [`CommandPalette`](#commandpalette):
  `MenuUp`/`MenuDown` move the cursor (scroll into view), `Activate` commits, `Dismiss` closes. The
  host resolves the configurable `menu_up`/`menu_down`/`activate`/`dismiss` `[keys.widgets]` keys into
  it (defaults ↑/`Ctrl+k`, ↓/`Ctrl+j`, Enter, Esc). Click a row to choose, click outside to close;
  wheel scrolls the open list.

```rust
// Sugar — plain text options.
Select::from(["LOW", "MEDIUM", "HIGH"]).default_value("MEDIUM")
    .on_change(|level| set_level(&level));

// Composed — a value plus any content. The Icon + Label tint together when the row is chosen.
Select::new()
    .child(Choice::new("low").child(Icon::new(Glyph::Circle)).child(Label::new("LOW")))
    .child(Choice::new("high").child(Icon::new(Glyph::Lightning)).child(Label::new("HIGH")))
    .value(level)   // the caller's Signal<String>: a pick writes the option's value
    .on_change(|level| set_level(&level));
```

**Declarative** — the same control, authored as data (a plugin / RPC / a modal body). The options are
**children**, never a `props["options"]` list of strings, which is the whole point: a declarative
option can compose content exactly like a native one.

```rust
ViewNode::new(WidgetId::Select)
    .prop("default_value", PropValue::Text("high".into()))   // starts on HIGH, then keeps the pick
    .prop("name", PropValue::Text("level".into())) // form field: chosen VALUE → data["level"]
    .on("change", Intent::new("set_level"))         // optional: also fire an intent live on change
    .child(
        ViewNode::new(WidgetId::Choice)
            .prop("value", PropValue::Text("low".into()))
            .child(ViewNode::new(WidgetId::Icon).prop("icon", PropValue::Glyph("circle".into())))
            .child(ViewNode::new(WidgetId::Label).text("LOW")),
    )
    .child(
        ViewNode::new(WidgetId::Choice)
            .prop("value", PropValue::Text("high".into()))
            .child(ViewNode::new(WidgetId::Icon).prop("icon", PropValue::Glyph("lightning".into())))
            .child(ViewNode::new(WidgetId::Label).text("HIGH")),
    );
// The `change` intent fires with args {"value": "high"} — the option's value, not an opaque index.
// With `name` set, submitting the enclosing modal also returns data["level"] = "high" (the value).
// `name` is realize-only (a form-submission concept); the native `Select` builder has no equivalent.
```

Props `realize` reads: `value` (the chosen option's value, the plugin's — a pick only sends
`change`) or `default_value` (where it starts, then the select keeps the pick); `name` (`Text`) opts the Select into **form submission** —
inside a modal body its chosen option's value is returned in `ModalResult::Action.data[name]`
([`Dialog`](#dialog) → *Declaring a modal from data*). Children: `Choice` nodes (a non-`Choice` child
is reported and left out). A childless `Choice` with a `text` prop desugars to a `Label` child, exactly as `Button`
does; when it has children, **children win**. See
[Options are children](#options-are-children-select--tabs--choice).

**The open list is a light [`Overlay`](#overlay)** kept in the control's flow (`.in_flow()`, so the
control is as wide as its widest option), hung from the trigger once layout is final — below, flipped
above when there is no room — and drawing the accent edge with its 16 px, 0.1 halo. It leaves the
keyboard with the control, so a press on an option does not blur the select. Inside a scrolled page
the list hangs from where the trigger is on screen, and below a dock's edge it is still clickable.

<!-- props:Select — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | An empty select — give it options with `child`. |
| `from(options)` | A new select over plain-text `options`. |
| `.font_size(size)` | The font size — a text step (`TextSize::Sm`), a theme measure, or pixels; see `StyleExt::font_size`. |
| `.value(value)` | Which option is chosen — the caller's value (React's controlled `value`): the chosen option's `value`. A `Signal<String>` is shared both ways: a pick writes it. |
| `.default_value(value)` | Where it starts, then its own (React's `defaultValue`): the select keeps its choice from here, and `on_change` hears each pick. Unset, the first option. |

<!-- /props:Select -->

#### Where the rows live

The options are the children of a [`ScrollRegion`](#scrollregion) — the control's `list` part —
laid out by the engine as a column **in the control's own flow**. That is where the trigger's width
comes from: the engine sizes the control to the widest row. The list stretches every row across
its width, and each row takes the control's horizontal insets as its own **padding** (a list row's
look, told to it when it joins), which widens the control around it while keeping its content clear
of the chevron and the scrollbar lane.

The list sits in the control's light [`Overlay`](#overlay) (`.in_flow()`), which hangs it from the
trigger once layout is final. The list is [`visible_children(n)`](#scrollregion) rows tall and scrolls the rest itself — wheel,
scrollbar, and the keyboard cursor followed into view. Closed, its overlay is hidden (not drawn, takes
no press) but keeps its place in the flow, so the control's width never changes.

> **bounds === what is drawn === what is clickable.**

The row under the pointer is the row the library marks hovered — the list never measures where the
pointer is — so a row scrolled out of the panel is under no point the panel shows.

### Choice

The **option primitive**: a selectable container that carries a **value** and composes **arbitrary
content**. One `Choice` = one alternative the user can pick. [`Select`](#select) mounts them as its
dropdown rows and [`Tabs`](#tabs) as its segments, so the *look* of an option is written once and its
*content* is whatever the caller composes.

The **value** is what the option *means* (`"high"`), independent of what it *shows* (an icon and the
word `HIGH`). Containers report a pick by index; the host maps that index back to this value — which
is what lets a declarative author receive `{"value": "high"}` instead of an opaque `1`.

- **Construct**: `Choice::new(value)` (no content — compose it) · `Choice::labeled(value, label)`
  (sugar → one `Label` child, exactly what you'd compose by hand).
- **Content**: `.child(impl Component)` (`Parent`) — any component, any depth.
- **Builders**: `.selected(bool)`, `.on_click(|ev| ..)` / `.on_press(Intent)` (click / `Enter` / `Space`; also makes
  it focusable), plus `LayoutExt` (`.size(WidgetSize)`, `.disabled(bool)`, …).
- **Accessors**: `.value() -> &str`, `.state() -> Signal<bool>` (selected — flip it in place, no
  rebuild), `.hovered() -> Signal<bool>`.
- **Chrome only**: it paints the selected pill / hover tint / press flash / focus ring from the
  `Theme` (the same interaction tokens as a list `Row`), and **publishes its state color** so unstyled
  `Label`/`Icon` children tint with the selection — a child with its own color keeps it.
- **A list's cursor**: a container that moves one keyboard cursor over its options (a
  [`Select`](#select)) shows it on the option under it — a highlight under the option's own pill —
  and that option asks an enclosing [`ScrollRegion`](#scrollregion) to keep it in view, unless the
  pointer put the cursor there (what you point at is already visible).
- **One Tab stop** ([`Base.focus_barrier`](#base)), whatever it contains. It **hugs its content**
  (no char-count arithmetic), and the size variant cascades into the content.
- **An option hears its own click.** A container never works out which option is under the pointer:
  each option takes its own `on_click`, and its hover is set by the library on the option itself
  (`Tabs` gives each tab a click that selects it; `Select` reads which row is hovered).

<!-- props:Choice — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(value)` | A new option standing for `value`, with no content — compose it with `child`. |
| `labeled(value, label)` | Sugar for the common case: an option standing for `value`, showing `label`. |
| `.selected(selected)` | Set the selected (chosen) state. |
| `.nav_selected(on)` | The keyboard's cursor is on this option — a list whose cursor moves hands each option `move \|\| cursor.get() == index`, and the option draws the cursor and asks to be kept in view. The same builder a `Row` takes. |

<!-- /props:Choice -->

#### `Choice` vs a list [`Row`](#row) — when to use which

Both are selectable, both compose their content, both are a single Tab stop. They differ in shape
and purpose:

| | [`Row`](#row) (`RowVariant::List`) | [`Choice`](#choice) |
|---|---|---|
| Shape | a **row**: leading · label · trailing, fixed row height | **any content**, hugging it |
| Carries | a label | a **value** — the thing chosen |
| Marker | `ActiveMarker` (bar / check) | a selected pill |
| Use for | sidebar / menu lists that look like rows | choosing among **alternatives** (`Select`, `Tabs`) |

**Rule of thumb:** building a list of rows → `Row` with `RowVariant::List`. The user is **picking one of several** → `Choice`.

```rust
// Sugar — a plain text option.
Choice::labeled("high", "HIGH");

// Composed — any tree. The Icon + Labels inherit the option's state color.
Choice::new("high")
    .child(Flex::column().gap(2.0)
        .child(Flex::row().gap(6.0)
            .child(Icon::new(Glyph::Lightning))
            .child(Label::new("HIGH")))
        .child(Label::new("uses more power").font_size(TextSize::Xs)))
    .selected(true)
    .on_click(|_| set_level("high"));
```

**Declarative:**

```rust
// As an option of a Select/Tabs (the usual case — see "Options are children").
ViewNode::new(WidgetId::Choice)
    .prop("value", PropValue::Text("high".into()))
    .child(ViewNode::new(WidgetId::Icon).prop("icon", PropValue::Glyph("lightning".into())))
    .child(ViewNode::new(WidgetId::Label).text("HIGH"));

// Standalone — then it is activatable in its own right, and hintable like any actionable node.
ViewNode::new(WidgetId::Choice)
    .prop("value", PropValue::Text("high".into()))
    .text("HIGH")                                   // childless sugar → one Label child
    .on_press(Intent::new("set_level"));
```

Props `realize` reads: `value` (`Text`/`Int` — what the option *means*), `text` (the **childless**
sugar → a `Label` child; with children, **children win**, the same precedence as `Button`). With no
`value`, the text stands in for it. Events: `press` — wired **only** when the `Choice` is standalone;
inside a `Select`/`Tabs` the container gives the option its click (a tab's selects it), so a
`press` there is ignored rather than half-wired. See [Options are children](#options-are-children-select--tabs--choice).

### Row

A selectable shell around any content: interactive chrome (hover tint, active/selected outline +
`ActiveMarker`, press flash, focus ring, its click handlers on click / Enter / Space) wrapped around
**any** children — e.g. a multi-line [`Grid`](#grid) of `Label`/`Icon`/`Badge`. Use it for rich,
clickable, selectable Dock rows. Hover follows the row's own background. Selection uses the theme's
selected hue as a light wash and an accent outline; text keeps the theme foreground for
readability. The fill and border use `interaction.row_active_fill` and `row_active_border`.

- **Construct**: `Row::new()`. Add content with `.child(...)`.
- **Builders**: `.on_click(|ev| ..)` / `.on_press(Intent)` (also makes it focusable), `.current(bool)`,
  `.nav_selected(..)` (a hollow same-hue **outline** for the sidebar-nav cursor — shown
  more strongly than the quiet `active` outline; a row can show one, the other, or both. It takes
  a `bool` or a value that changes, followed in place: a list whose keyboard selection moves hands
  each row `move || selected.get() == Some(index)`, and the row draws the outline and scrolls
  itself into view when the selection reaches it),
  `.border_width(f32)` (the width of that outline, the same builder `Pane::border_width` is.
  Unset — the default — it is the theme's glowing ring, bold enough to stand apart from a filled
  `active` row beside it, as in the workspaces dock. Set, it is a flat line of that width over the
  selection's fill, with no glow, for a list where the selection is the only thing marked — the
  command palette's rows are `Row::new().border_width(1.0)`. Native only, like the pane's),
  `.cursor_fill(bool)` (the cursor is marked by a fill alone — no outline, no glow — at the theme's
  `[interaction].nav_fill`, strong enough to read on its own: a short pick list where the cursor
  is the only thing marked, such as a field's suggestion list), `.cursor_look(CursorLook)` (how the
  cursor is marked: `Ring` — the default glowing ring —, `Fill` — what `cursor_fill(true)` sets —
  or `Pill`, a menu's chosen entry: the accent at `panel_row_fill` over the whole row with its
  `panel_row_border` edge and a short accent bar at the leading edge; the pointer moves this cursor
  so the row draws no hover wash, and the text reads muted until the row is the chosen one, in the
  row's own tone when it has one — `.content_tone(Tone::Danger)` for a destructive entry; a disabled
  pill row reads dimmest and is not veiled),
  `.marker(ActiveMarker)`, `.highlight(Color)` (override the derived hue),
  `.previous(bool or a value that changes)` (last-focused row, using the theme's `previous_background` at its configured
  opacity; the current row's `active` style wins), `.previous_tint(Color)` (override that color),
  `.reveal_when(Signal<bool>)` (gate this row's request to be scrolled into view — see
  [Following the cursor](#following-the-cursor); only needed when the cursor also follows the
  mouse), `.variant(RowVariant)` (its background at rest, from the theme — below), plus
  `StyleExt` for a persistent background under the selection overlay.
- **Variants — a background at rest, by name.** A plain row has none; a list of cards names one
  instead of writing a background, a radius and a padding at every call site:

  | `RowVariant` | what it paints | used by |
  | --- | --- | --- |
  | `Plain` (default) | nothing — only the states show | lists, menus |
  | `Tinted` | a veil: the theme's text colour at `card_background_alpha`, the controls' corner radius, `Sm` air inside | the workspaces dock's pane rows; a card in any dock |
  | `Filled` | a solid box: the theme's `surface`, the same corners, `Xs` air inside; its three states differ in kind — `.current(true)` (where you are) fills the card with the theme's selected colour, the cursor (where Enter goes) is the accent outline every row's cursor wears, `.previous(true)` fills it with the card-sized neutral mark (`card_previous_background`, a lift towards the text colour) | the exposé's cards — over something busy |

  ```rust
  Row::new().variant(RowVariant::Tinted).child(Grid::new() /* icon, name, folder */)
  Row::new().variant(RowVariant::Tinted).border(accent, 1.0)   // a variant, plus one change
  Row::new().background(..).radius(..).padding(Spacing::S3)    // all by hand, no variant
  ```

  **Style set by hand wins**: a background set at any point beats the variant's. Its corner and
  its air are the variant's own and are set by `.variant(..)`, so a `.radius(..)` or
  `.padding(..)` written **after** it wins and one written before it is replaced — the last builder
  wins, as everywhere. A new variant is added only when the same look is wanted in
  more than one place; anything else is written with the style builders.
- **Accessors**: `.state() -> Signal<bool>` (active), `.nav_state() -> Signal<bool>` (nav
  cursor) — bind either so the host flips it in place without a rebuild. **In a dock you write nothing for the cursor:** for every dock that moves a cursor
  (`keyboard_navigable`), heca lights the one whose `.key(..)` the cursor is on and darkens the
  rest (`heca_grid_ui::select_key_in_scope`, by key, inside that dock only).

> **`active` and `nav_selected` are two different questions, and only one of them follows focus.**
> `active` is "this row *is* the focused thing"; `nav_selected` is "this is where the container's
> cursor is", which the user moves with the keyboard or a click and which is theirs to keep. In
> `heca` the cursor is pulled to the newly active row **only when the active one actually changes**
> (`cursor_follow`, `heca/src/app/focus.rs`). The rule is easy to get wrong in the other direction:
> the sync that writes it runs after *every* layout change, so writing it unconditionally moved the
> user's cursor on changes that touched no focus at all — renaming a row that was not the active one
> was the report that found it. If you add a "the cursor should follow X" rule, guard it on X having
> changed, and put it beside that one.
- **Attention**: a row that asks for attention flashes with a [`FlashHandle`](#flashhandle)
  (`.flash(handle)`, then `handle.repeat_for(..)`); the host plays any **sound** — the library is
  audio-free.

**Declarative:**

```rust
ViewNode::new(WidgetId::Row)
    .prop("active", PropValue::Bool(selected))
    .on_press(Intent::new("docker.select").arg("id", PropValue::Text(id)))
    .child(ViewNode::new(WidgetId::Label).text(name))
    .child(ViewNode::new(WidgetId::Badge).text(status));
```

Props `realize` reads: `active`, `nav_selected`, `marker`, `variant` (`"plain"` / `"tinted"` /
`"filled"`; typed SDK: `Row::new().variant(ViewRowVariant::Tinted)`). Events: `press` — wired to a click, to
Enter/Space, **and** to a KeyHint target, so `prefix+/` reaches the row like any other actionable
node. With no `press` intent the row is deliberately inert: not focusable, no hover — a described
row that nothing can activate should not look like a control.

> **`Row` is not `HStack`.** The plain horizontal and vertical boxes are `HStack` / `VStack`;
> `Row` means the same thing in the model as it does in `heca-grid-ui` — the selectable row.

> **A native row's click is a NAME too.** `.on_click` takes a closure, so it is
> tempting for host code to write one that does the thing directly — and then that gesture is
> reachable from the click and from nowhere else: not the `prefix+/` picker, not a menu entry, not a
> keybinding, not RPC, and never a plugin. **A component declares its rows' gestures as `Intent`s,
> exactly as a described node does**, and `heca`'s `chrome::fires` turns one into the closure a
> builder wants — the mirror of `realize`'s `press_intent` / `hint_intent`:
>
> ```rust
> // declarative (heca-view-realize)              native (heca/src/chrome)
> node.on_press(intent)                           row.on_press(intent)
> node.on_hint(intent)                            row.on_hint(intent)
> ```
>
> **Name the action and nothing else.** `.on_press(Intent)` and `.on_hint(Intent)`, or a handler's
> `ev.dispatch(..)`, go to the listener of the container that holds the widget
> (`EventExt::on_dispatch`), and heca seats each dock in a wrapper that listens: the intent goes
> out seated on that dock and judged as a gesture in its region — exactly what `fires` / `picks`
> send. So a dock, an extension's or a plugin's included, writes
>
> ```rust
> Row::new()
>     .on_press(Intent::new("focus_pane").arg("pane_id", id))
>     .on_hint(Intent::new("show_pane").arg("pane_id", id))
> ```
>
> and never carries the mount or the emitter. `fires` / `picks` stay for widgets that are not
> inside a seated dock.
>
> **The click and the pick are two declarations, not one**. A click on a sidebar
> row means *go there and leave*; a `prefix+/` pick means *look at that one* and stays in the dock.
> Serving both from one intent is what made the picker walk out of the sidebar. A described node
> that binds only `press` still gets a pick for free — `hint` falls back to it.
>
> **Each item kind declares its own**, and nothing is inherited or forced: in the workspaces
> component a pane row declares `focus_pane { pane_id }`, a workspace row `focus_workspace { ws_idx }`,
> and a column row declares none — a real answer, not a gap. Both of those **bind actions that
> already exist** rather than inventing new ones: apply the ownership test (*remove the component;
> does the action still make sense?*) before declaring a new id for a click.

```rust
let row = Row::new().background(color.with_alpha(22)).radius(RadiusToken::CONTROL)
    .child(/* a Grid of icon + title + Tag + Badge */)
    .on_click(move |_| select(i));
```

<!-- props:Row — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new (horizontal) row. Add content with `.child(...)`; make it clickable/selectable with `on_click`. |
| `.variant(variant)` | Its background at rest, from the theme (`RowVariant`): `Tinted` for a card that lifts just off a dock, `Filled` for a solid box. Sets the look's padding; |
| `.highlight(c)` | Override the hover/active highlight hue. Fill and border strength still follow the theme's interaction tokens, so choosing a hue cannot turn selection into an opaque panel. |
| `.previous_tint(c)` | The colour of the "you were just here" mark, overriding the theme's row-scale `previous_background`. |
| `.current(active)` | Whether this row is the selected one — a `bool`, or a value that changes (a `Signal<bool>`, a `Memo<bool>`, a function reading signals), which the row follows in place. |
| `.marker(marker)` | How the active state is indicated (default `ActiveMarker::Bar`). |
| `.border_width(width)` | The width of the outline the selected row draws (`nav_selected`), the same builder `Pane::border_width` is. |
| `.previous(on)` | Mark this row as the one a back-and-forth binding would return to — the pane `prefix+i` toggles back to, the workspace `prefix+Shift+l` does. |
| `.cursor_fill(on)` | Mark the cursor with a fill alone — no outline, no glow: the row under the cursor takes the theme's `nav_fill`, strong enough to read on its own. |
| `.cursor_look(look)` | How the cursor is marked — the theme's ring (default), a fill alone, or a menu entry's pill. See `CursorLook`. |
| `.nav_selected(on)` | Set the sidebar-nav cursor state — a hollow outline shown distinctly from the filled `active` pill (e.g. the workspaces sidebar highlights the nav cursor while the real focused pane keeps its pill). |

<!-- /props:Row -->

### Avatar

**A small tile that stands for someone or something** — a name's first letter, or a picture, on a
coloured box, with an optional ring round it. What a list shows for a person, a room, a project or a
program; it knows nothing about any of them.

```text
 ┏━━━┓
 ┃ B ┃      ← the letter (or a picture) on the fill; the ring is the box's edge
 ┗━━━┛
```

The caller gives it meaning: the **fill** can say what kind of thing it is, the **ring** how it is
doing, the **picture** what it is (a program's logo, a person's photo).

| builder | what it does | default |
|---|---|---|
| `Avatar::new(name)` | the tile for `name`: its first letter, upper-cased. An empty name shows an empty tile | — |
| `.tint(Tone)` | the fill, a theme tone (`Accent`, `Muted`, `Warning`, `Success`, `Danger`) | `Accent` |
| `.outline(..)` | an edge round the tile in a tone, as wide as the theme's border. Takes `Tone`, `Option<Tone>` (`None`: no ring), or a `Signal` / `Memo` of one — a live value changes the ring in place (`IntoLive<Option<Tone>>`) | no ring |
| `.src(..)` | a picture instead of the letter: as tall as the text, centred in the tile with the room a letter has round it. Takes a file path, `Option<ImageSource>` (`None`: the letter), or a `Signal` / `Memo` of one — a live value changes the tile in place (`IntoLive<Option<ImageSource>>`) | the letter |
| `.size(WidgetSize)` | the shared size variant; the letter and picture follow it | `Normal` |

**How it is built** (THE SYNTAX): two named parts, `letter` and `picture`, in a centring `Flex` row, one
shown at a time — a hidden part takes no room. Each is a square as big as a line of text, so the tile is
the same size with the letter or a picture, and a picture fills it. Its parts are found by name, never by
position. (A `Grid` with two `auto` columns is avoided on purpose: free space can leak into one of them.)

**What it owns:** the box — fill and ring are theme tones, the corner radius (`control_radius()`) and
ring width are the theme's, all read at paint, so a theme reload restyles it — the letter, written in
the theme's colour for the fill (`theme.colors.on(fill)`, as a filled `Button` writes its label) so it
reads on any fill, and its size. **What you own:** the tones you pick and the signals you
hand in: one builder per property, taking a fixed value or a live one, as `.hidden(..)` takes a
`bool` or a `Signal<bool>`. Its accessible name is the letter.

**Native:**

```rust
Avatar::new("bob")
    .tone(Tone::Muted)
    .outline(doing)                             // a Memo<Option<Tone>> the host keeps
    .src(logo)                           // a Memo<Option<ImageSource>>: the picture, else the letter
    .size(WidgetSize::Caption)
```

**Declarative** (`WidgetId::Avatar`) — the text is the name; `tone` and `ring` are tone names
(`accent`, `muted`, `warning`, `success`, `danger`); `picture` is an image file. No children.

```rust
use heca_view::build::*;

Avatar::new("bob").tint("muted").outline("warning")
Avatar::new("claude").src("icons/claude.svg")
```

Props `realize` reads: `text` (the name), `tone`, `ring`, `picture`, `size`. Showcase: "Avatar", under
"StatusDot · Badge".

<!-- props:Avatar — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(name)` | The tile for `name`: its first letter, upper-cased, on the theme's accent. An empty name shows an empty tile. |
| `.tint(tone)` | The fill, in a theme tone — resolved at paint, so a theme reload restyles it. Use it for what kind of thing the tile stands for. Default: `Tone::Accent`. The same name as `Keycap::tint`, SwiftUI's `.tint`. |
| `.outline(tone)` | A ring round the tile, in a theme tone — the box's edge, as wide as the theme's border. Use it for a second fact the fill does not carry (how the thing is doing). |
| `.src(picture)` | A picture instead of the letter — an image file path or source, or `None` for the letter, fixed or live (a `Signal`, a `Memo`): a live one changes the tile in place. It fills the tile as the letter does. |

<!-- /props:Avatar -->

### ScrollBar

Standalone **vertical scrollbar** widget. The host supplies a **total content
extent**, **visible viewport extent**, and current **offset from the top**; the
widget renders a thumb and reports new offsets as the user clicks or drags.
Unlike [`ScrollRegion`](#scrollregion), it does **not** own children or clip
content — it is just the control.

- **Construct**: `ScrollBar::new()`.
- **Builders**: `.scroll_height(..)` (how long the content is — DOM `scrollHeight`),
  `.client_height(..)` (how much is in view — DOM `clientHeight`); each takes an `f32` or a value
  that changes, followed in place. The offset is
  [controlled or uncontrolled](#controlled-and-uncontrolled-values): `.scroll_top(..)` — how far
  down the view is (DOM `scrollTop`), the caller's value: a `Signal<f32>` shared both ways, or a
  fixed or derived offset shown as it is; `.default_value(f32)` — where it starts, then the bar
  moves with the user's drags; `.on_change(impl Fn(f32))` — the user dragged or clicked, with the
  new offset from the top.
- **Look**: same accent thumb language as `ScrollRegion` (thin glowing grip,
  brighter on hover/drag).
- **Use when**: the app already owns scrolling state and only needs a generic
  drag/click thumb to control it.

```rust
let bar = ScrollBar::new()
    .scroll_height(240.0)             // total rows / px / items
    .client_height(48.0)              // visible rows / px / items
    .scroll_top(move || offset.get()) // offset from TOP, derived: shown as it is
    .on_change(move |top| offset.set(top)); // the user dragged: the owner moves the offset
```

**Described ScrollBar.** The typed SDK exposes the same control through serializable
`scroll_height`, `client_height` and `value` inputs — the native builders' names. The host
adapter applies them to the native signals
through `Component::set_props`; signals themselves stay inside the host.

```rust
use heca_view::{build, Intent};
let bar = build::ScrollBar::new()
    .scroll_height(240.0)
    .client_height(48.0)
    .value(96.0)
    .on_change(Intent::new("example.scroll"));
```

`value` is the plugin's value: a drag sends the declared change intent with the new offset as
its numeric `value` (`Float`), and the bar moves when the plugin describes it again.
`default_value` is where it starts; the bar then moves with the user's drags on its own. A `name` property also
exposes the current offset as a form value. `WidgetRegistry::update_state` updates an existing
control through the same native props seam, preserving its signal and form reader.

Use [`Scroll`](#scrollregion) when the content itself should own scrolling, clipping and keyboard
navigation. Use `ScrollBar` when a separate content owner supplies those extents and offset.

<!-- props:ScrollBar — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new scrollbar. Width is fixed; hosts set the height via layout/bounds. |
| `.scroll_height(extent)` | How long the content is, in any unit (rows, px, items) — fixed, or a value that changes, followed in place. The DOM's `scrollHeight` of the content this bar scrolls. |
| `.client_height(extent)` | How much of the content is in view, in the same unit — fixed or changing. The DOM's `clientHeight`. |
| `.value(offset)` | How far down the view is — the caller's value (the DOM's `scrollTop`, React's controlled `value`), from the top of the content. A `Signal<f32>` is shared both ways: a drag writes it. |
| `.default_value(offset)` | Where the view starts, then its own (React's `defaultValue`): a drag moves the thumb, and `on_change` hears each move. |

<!-- /props:ScrollBar -->

### Badge

Self-sizing neon pill for status/metadata (display-only).

- **Construct**: `Badge::new(label)` (= accent) or `Badge::{accent,neutral,success,warning,danger,outline}(label)`.
- **Builders**: `.variant(BadgeVariant)` (`Accent`/`Neutral`/`Success`/`Warning`/`Danger`/`Outline`).

```rust
Badge::success("ONLINE");  Badge::outline("BETA");
```

<!-- props:Badge — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(label)` | A new accent badge showing `label`. |
| `accent(label)` | Convenience constructors, one per variant. |
| `neutral(label)` | — |
| `success(label)` | — |
| `warning(label)` | — |
| `danger(label)` | — |
| `outline(label)` | — |
| `.variant(variant)` | Set the variant — fixed, or one that changes (a `Signal`, a `Memo`, a function reading signals), followed in place: |

<!-- /props:Badge -->

### BadgeButton

Clickable badge/chip — the visual language of [`Badge`](#badge), but interactive
like a button (hover tint, press flash, focus ring, `Enter`/`Space` activation).
Useful for compact in-pane controls such as “N lines above”, filters, or small
mode toggles.

- **Construct**: `BadgeButton::new(label)` (= accent) or
  `BadgeButton::{accent,neutral,success,warning,danger,outline}(label)`.
- **Builders**: `.variant(BadgeVariant)`, `.on_click(f)`.
- **Signals**: `.hovered()`.

```rust
BadgeButton::accent("144 lines above").on_click(|_| jump_to_live_bottom());
```

<!-- props:BadgeButton — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(label)` | A new accent badge button showing `label` — fixed, or a text that changes, followed in place. |
| `accent(label)` | Convenience constructors, one per badge variant. |
| `neutral(label)` | — |
| `success(label)` | — |
| `warning(label)` | — |
| `danger(label)` | — |
| `outline(label)` | — |
| `.variant(variant)` | Set the visual variant. |

<!-- /props:BadgeButton -->

### Splitter

**The edge between two things that a drag moves.** A grab zone with the resize cursor that tells
whoever placed it how far the pointer moved while it is held; it knows nothing of what the two
neighbours are.

```rust
Splitter::vertical().on_resize(|px| /* the left thing grows by px */)   // an edge that runs up and down
Splitter::horizontal().line(true)                                       // moves up and down, draws a rule
```

```rust
// from a description (a plugin's panel): each report goes out as the intent, with `delta`
Splitter::new().orientation(Vertical).line(true).on_resize(Intent::new("mypanel.resize"))
```

It paints nothing unless `line(true)`. Where it sits in the tree is where it is on screen: a widget
laid over it covers it. `grab(..)` widens the zone past its box so a thin gap stays reachable at any
zoom.

<!-- props:Splitter — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `vertical()` | An edge that runs up and down — between two things side by side. It moves left and right. |
| `horizontal()` | An edge that runs left and right — between two things stacked. It moves up and down. |
| `.orientation(orientation)` | Which way the edge runs — the builder behind `vertical` / `horizontal`, so a described splitter can choose without two kinds. |
| `.line(line)` | Draw a thin rule along the edge, in the theme's border colour. |
| `.grab(reach)` | — |

<!-- /props:Splitter -->

### StatusDot

Tiny glowing status dot in a semantic color (display-only).

- **Construct**: `StatusDot::new(DotStatus)` or `StatusDot::{online,warning,error,offline}()`.
- **`DotStatus`**: `Online` (success), `Warning`, `Error` (danger), `Offline` (muted, no glow), `Active` (the theme's accent, with its glow — "this is the current one", e.g. the column that has the keyboard among a row of dots), `Dim` (the muted colour at a fraction of its strength, no glow — further back than `Offline`, e.g. a column scrolled off screen). `StatusDot::active()` and `StatusDot::dim()` are the shortcuts; a description writes `"status": "active"` or `"dim"`.
- **Builders**: `.status(Signal<DotStatus>)` — drive it from state the host already keeps.

```rust
Flex::row().gap(8.0).align(Align::Center)
    .child(StatusDot::online()).child(Label::new("UPLINK"));
```

**One dot that changes, not one dot per state.** A retained tree — the sidebar's pane rows — writes
the status into the signal when a process changes. Building one dot per state and revealing one of
them costs a slot four times too wide and four signals to keep in step, and it only ever looked
right because the hidden ones were being squeezed to nothing by a row out of room.

```rust
let status = signal(DotStatus::Idle);
let dot = StatusDot::new(DotStatus::Idle).status(status);   // follows the value the host keeps
status.set(DotStatus::Online);                              // the pip changes in place
```

**It never gives way.** Everything shrinks by default (see the two layout rules above), which is
right for text and for a card carrying a design width and wrong for a circle: squeezing one axis of
a dot flattens it rather than making it smaller. So it declares `flex_shrink(0.0)` for itself, and a
transparent wrapper around it inherits that refusal.

<!-- props:StatusDot — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(status)` | A new dot with the given `status`. |
| `online()` | Convenience constructors, one per status. |
| `warning()` | — |
| `error()` | — |
| `offline()` | — |
| `dim()` | — |
| `active()` | — |
| `.status(status)` | What the dot shows — a status, or one that changes (a `Signal`, a `Memo`, a function reading signals), followed in place: |

<!-- /props:StatusDot -->

### DotStrip

A row of dots with a **still window** over it — a map of a long strip of things and of how much of
it is in view. The window does not move; the dots move through it. One dot is one item, the current
one in the theme's accent; the dots inside the window are muted and the ones outside it dimmer. The
window is measured in dot units and **not** in whole dots: `1.5..3.0` is half of the second item and
all of the third, so an item half in view has its dot half in the frame. The strip is shifted so the
middle of the window is always the middle of the widget, which holds nine dots; the ends of a longer
strip are cut a whole dot at a time.

- **Construct**: `DotStrip::new()` — empty.
- **State**: `DotStripState { lit: Vec<bool>, window: (f32, f32) }` — `lit` is one entry per item
  (`true` for the current one), `window` the stretch in view as `(start, end)` in dot units.
- **Follow it**: `.state(..)` takes a `DotStripState`, a `Signal` or `Memo` of one, or a function
  reading signals; the dots move and the frame resizes when it changes, with nothing rebuilt.
- **Host-only**: its state is a live host signal, which static data cannot drive, so it has no
  described kind.
- **Look**: the dots are the same [`StatusDot`](#statusdot) (`Active` / `Offline` / `Dim`) and the
  frame the same outline as [`Surface::outlined`](#surface), so both read from the theme.

```rust
// The bottom bar's columns: one dot per column, the focused one lit, the viewport the frame.
DotStrip::new().state(cx.state().column_dots())
```

<!-- props:DotStrip — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | An empty strip: no dots, no window. |
| `.state(state)` | Show this state — a value, or one that changes (a `Signal`, a `Memo`, a function reading signals), followed in place: the dots move and the frame resizes when it changes, with nothing rebuilt. |

<!-- /props:DotStrip -->

### Separator

Thin divider line (display-only), 1px in the theme's border colour. Spans its container — it asks
to be stretched itself (`align_self`), so it spans whether or not the container stretches its
children. A rule dropped into a centring row used to lay out one pixel by zero and simply not
appear; nothing has to be passed to avoid that.

- **Construct**: `Separator::horizontal()`, `Separator::vertical()`.
- **Builders**: `.orientation(Orientation)` (`Horizontal` \| `Vertical`, default horizontal),
  `.length(f32)` — cut the line shorter than the container. An explicit length is a definite size,
  so the container's own alignment then places it.

```rust
Separator::horizontal();                // spans the column's width
Separator::vertical();                  // spans the row's height
Separator::vertical().length(24.0);     // a short rule, placed by the container
```

**Declarative:**

```rust
// A rule between a table header and its body.
ViewNode::new(WidgetId::Separator);

// A vertical rule of a fixed length. Either property may be set first: the widget recomputes
// both axes from the pair, so `length` never lands on the axis the rule runs across.
ViewNode::new(WidgetId::Separator)
    .prop("orientation", ViewOrientation::Vertical.into())
    .prop("length", PropValue::Float(24.0));
```

Props `realize` reads: `orientation`, `length`. Both come from the widget's own builders through the
generated surface — there is no list of names in `realize`.

> A separator is **themed**: its colour and thickness come from the `Theme`. Faking one with a thin
> sized `Surface` hardcodes both and stops following a theme reload, which is why this is a widget
> and not something to compose.

<!-- props:Separator — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `horizontal()` | A horizontal rule (spans the container width). |
| `vertical()` | A vertical rule (spans the container height). |
| `.orientation(orientation)` | Which way the line runs (default `Horizontal`) — the builder behind `horizontal` / `vertical`, so a described separator can choose without the vocabulary needing two kinds. |
| `.length(len)` | Cut the line to an explicit length (px) instead of spanning the whole container. |

<!-- /props:Separator -->

### Spinner

Indeterminate loading ring (dots with a rotating brightness sweep). Animated — return its
`tick` to keep requesting frames.

*Something is happening and nobody knows for how long.* The moment you can say **how far along**,
reach for [`ProgressBar`](#progressbar) instead — a spinner is what you show when you cannot.

- **Construct**: `Spinner::new()`.
- **Builders**: none of its own. Its diameter is `width`/`height` like any other widget's
  (default 28px square), and it animates itself off the frame clock.

**Native:**

```rust
Spinner::new()                              // the default 28px ring
Spinner::new().width(Length::Px(16.0)).height(Length::Px(16.0))   // a smaller one
```

**Declarative (`ViewNode`)** — `WidgetId::Spinner`, and it reads no props of its own:

```rust
use heca_view::build::*;

Spinner::new()                              // the default ring
Spinner::new().width(16.0).height(16.0)     // sized like anything else
```

<!-- props:Spinner — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new spinner at the default size. |

<!-- /props:Spinner -->

### Alert

Callout surface: colored left bar + title + optional body, themed by variant (display-only).

The title and body are labels. Their font sizes, padding and gap determine the natural
height; without a body there is no second line or gap. The accent bar and halo use the
alert's own theme measures. A described `Alert` uses the same labels and chrome:
`view::Alert::new().text("LINK UNSTABLE").severity(ViewSeverity::Warning).body("retrying")`.

- **Construct**: `Alert::new(title)` (= info) or `Alert::{info,success,warning,danger}(title)`.
- **Builders**: `.variant(AlertVariant)` (`Info`/`Success`/`Warning`/`Danger`), `.body(text)`.

```rust
Alert::warning("LINK UNSTABLE").body("retrying handshake…");
```

<!-- props:Alert — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(title)` | A new info alert with `title`. Add body text with `body`. |
| `info(title)` | Convenience constructors, one per variant. |
| `success(title)` | — |
| `warning(title)` | — |
| `danger(title)` | — |
| `.variant(variant)` | Set the variant. |
| `.body(body)` | Set the body text (shown on a second line). |

<!-- /props:Alert -->

### Toast

A compact **notification card**: a bracket-framed surface (the shared Pane/Dialog reticle frame)
with a severity-toned leading `Icon`, a strong title, optional small body, an optional inline
**action** button, and an optional **×** dismiss. **Presentation only** — it holds no queue,
timer, or global state; the host app owns lifecycle (when it appears, how long it lives,
auto-dismiss policy, sound) and reacts to the reported interactions. An ordinary in-tree
component (not overlay-drawn), so it is equally usable **inline** — e.g. a notification row in a
sidebar. Severity maps to theme tokens, never literals.

- **Construct**: `Toast::new(title)` (= info) or `Toast::{info,success,warning,danger}(title)`.
- **Look**: `.severity(ToastSeverity)` (default `Info` — sets the hue *and* the default leading
  glyph), `.icon(Glyph)` to override that glyph / `.no_icon()` to drop it, `.dismissible(bool)`
  (default `true` — the × affordance). Each takes a fixed value or one that changes, followed in
  place: `.severity(move || state.get())`. `.body_text(..)` too — empty words hide the body and its
  gap. `ToastSeverity::default_glyph()` is public, so a list of
  notifications that is not a toast (the notification history in the command palette) shows the same
  glyph for the same severity from this one table.
- **Content is slots, and each takes any component**:
  - `.body(..)` — the column under the title. Takes a widget **or** an already-realized subtree,
    through the one builder. `.body_text(text)` is **sugar** that builds the small **wrapping**
    `Label` you would have built — one code path, not two.
  - `.action(..)` — **repeatable**; call it again for a second action and they sit in a row that
    **wraps** when the card is too narrow. It also takes a list of children, including a keyed
    list. In a `ToastStack`, changing an action's label or variant keeps the button with that
    action key; removing the last action collapses the slot.
- **Placement**: `.position(ToastPosition)` — `TopRight`/`TopLeft`/`TopCenter`/`BottomRight`/
  `BottomLeft`/`BottomCenter`, resolved to **auto margins**, never pixels, so it lands correctly in
  a container of any size. Unset, it sits wherever its parent puts it. The same vocabulary places a
  [`ToastStack`](#toaststack).
- **How it arrives and leaves**: `.animation(Animation)`, `.default_open(bool)`, and the verbs
  `show()` / `close()` / `toggle()`. **A card slides in by default** — that is what a notification
  does, it arrives from the edge it lives on rather than materialising in place — and any other
  gesture is one builder away (`Animation::Fade`, `Animation::of(mine)`, `Animation::None` for a
  cut). A card stays laid out while it *leaves*, which is what the exit plays over; once it has
  gone it takes no space at all.
- **Callbacks** (the host removes the toast / runs the effect): `.on_dismiss(f)` — the ×;
  `.on_click(f)` — the whole card, which also makes it focusable so Enter/Space activate it. There
  is **no `on_action`**: an action is a real control you passed in, so its own `on_click` is its
  callback.
- **Countdown bar**: `.progress(bool)` (default **off**) draws a hairline along the bottom edge that
  depletes over the toast's lifetime, so a timed card shows how long it has left. It needs a span to
  run over — `.countdown(Duration)`, the host's auto-dismiss duration — and shows nothing without
  one (a sticky card has no timer, so no bar). `.countdown_paused(Signal<bool>)` binds the stack's
  hold-still signal so the bar freezes with the deadline while the pointer rests on a card. The host
  owns the timer; the bar animates locally over the span. `ToastStack` turns this on for any card
  whose `ToastSpec` carries `.countdown(..)`, so the app never sets it per card by hand.
  Updating that span on an existing ID updates the bar; a sticky replacement removes it.
- **Open**: `.open(signal)` — the card follows your `Signal<bool>` (flipping it plays the arrival or
  the exit, as `show()` / `close()` do) and writes it `false` when dismissed.
- **Accessors**: `.is_showing() -> bool` (true **including while leaving**, which is when it is still drawn and no
  longer interactive).
> `Toast::new(..)` takes a fixed title or one that changes: give it your own `Signal<String>` and
> set that to retitle a live card with no rebuild.

**Its content is children, and the engine places them.** The card paints only its own chrome — the
tinted surface, the bracket frame, the action's face, the press flash, the focus ring — while the
leading icon, the text column (title / body / action) and the × are real components laid out by the
layout engine. It measured and placed them itself until F003/P082/T481, and a card squeezed
narrower than its own icon column then laid its title out past its right edge, because a constant
column cannot consult the width the card was actually given. What follows from that:

- **The text wraps, it is never cut to one line.** The title and the `body_text` are wrapping
  `Label`s, so a long path or error shows whole, folding after a `/`. `.max_lines(n)` is the one cap
  they share — fixed, or a value that changes: text that needs more ends its last line with `…`.
  Unset, a card takes as many lines as it needs. The app reads the cap from
  `[settings.notification_system] max_lines`; the card holds no number of its own.
- **The action button hugs its label**; the title and body fill the column.
- **The severity tone is published, not painted on**: the icon and the title inherit it (the same
  mechanism a list `Row` uses for its row colour), so anything composed into the card follows it. The
  body line is the theme `muted` token, and the × is `muted` at rest, `foreground` under the pointer.
- **The action and the × take their own press** and stop it there; `on_click` fires for a press they
  declined, which is what "the whole card" means.

**Native:**

```rust
// Sugar — one line of body text, one action.
Toast::danger("Connection lost")
    .body_text("Reconnecting to the grid…")
    .action(Button::outline("Retry").on_click(|_| retry()))
    .on_dismiss(|| dismiss(id));

// Composed — the body is anything, and actions repeat. Neither Button carries a colour:
// the card publishes its severity as a control tone and they take it.
Toast::danger("Build failed")
    .body(Flex::column().gap(Spacing::S1)
        .child(Label::new("3 errors in heca-grid-ui"))
        .child(Label::new("cargo check exited 1").font_size(TextSize::Sm)))
    .action(Button::from("Retry").on_click(|_| rebuild()))
    .action(Button::ghost("View log").on_click(|_| open_log()))
    .animation(Animation::Fade)        // it slides in unless you say otherwise
    .on_dismiss(|| dismiss(id));
```

**Declarative** (`WidgetId::Toast`):

```rust
ViewNode::new(WidgetId::Toast)
    .text("Build failed")                                         // the title
    .prop("severity", ViewSeverity::Danger.into())           // Info | Success | Warning | Danger
    .prop("icon", PropValue::Glyph("warning".into()))             // optional; severity picks a default
    .prop("body", PropValue::Text("3 errors in heca-grid-ui".into()))
    .prop("action_text", PropValue::Text("RETRY".into()))         // the inline action's label
    .prop("dismissible", PropValue::Bool(true))
    .on("action", Intent::new("rebuild"))                         // fires when RETRY is clicked
    .on("dismiss", Intent::new("close_toast"))                    // fires on the ×
    .on_press(Intent::new("open_build_log"));                     // whole card
```

- **Props**: `text` (title), `severity` (`Text` — an unknown name degrades to `info`), `icon`
  (Glyph name), `body`, `action_text`, `dismissible` (Bool).
- **Events**: `press` (the whole card), `dismiss` (the ×), `action` (the inline button — only wired
  when `action_text` is set **and** no `actions` child was given).
- **Slots**: **`body`** — the **default** slot, so an unslotted child is the body — and
  **`actions`**, one control per child. A described action is an ordinary described
  [`Button`](#button) carrying its own `press` intent, which is what makes it a `prefix+/` target
  with nothing hint-related written: being pickable is not opt-in. An unknown slot name is
  debug-logged and falls back to the body, never an error.
- **Precedence: children win** over `body_text` / `action_text`, the way a `Button`'s children win
  over its `text`/`icon`. One content model, two spellings — the text props remain because they are
  the plain-data path a [`ToastSpec`](#toaststack) uses.

> The catalog said **"no slots, deliberately"** until F003/P096/T488. The reason was the widget's
> own limitation — it hand-drew its card and could not hold arbitrary content — and that limitation
> is gone. Do not restore the old rule.

**Declarative, composed** — a rich body and two actions, each firing its own intent:

```rust
ViewNode::new(WidgetId::Toast)
    .text("Build failed")
    .prop("severity", ViewSeverity::Danger.into())
    // No slot named: the body is the DEFAULT slot.
    .child(ViewNode::new(WidgetId::VStack)
        .child(ViewNode::new(WidgetId::Label).text("3 errors in heca-grid-ui"))
        .child(ViewNode::new(WidgetId::Label).text("cargo check exited 1")))
    .child(ViewNode::new(WidgetId::Button)
        .text("Retry")
        .prop("slot", PropValue::Text("actions".into()))
        .on_press(Intent::new("rebuild")))
    .child(ViewNode::new(WidgetId::Button)
        .text("View log")
        .prop("variant", PropValue::Variant(ViewVariant::Ghost))
        .prop("slot", PropValue::Text("actions".into()))
        .on_press(Intent::new("open_log")));
```

> **A declarative `Toast` is for INLINE use** — a notification row inside a panel. It is **not** how
> you fire an app notification: the host owns the queue and expiry policy through
> [`ToastStack`](#toaststack) + `ToastSpec` (which is plain data it can push, time out and dedup).
> Realizing a `Toast` node just renders a card wherever you put it.

<!-- props:Toast — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(title)` | A new info toast showing `title`. Add body text with `body`, an action with `action`, severity via the convenience constructors, and wire dismissal with `on_dismiss`. |
| `info(title)` | Convenience constructors, one per severity. |
| `success(title)` | — |
| `warning(title)` | — |
| `danger(title)` | — |
| `.severity(severity)` | Set the severity (hue + default leading glyph) — fixed, or a value that changes, followed. |
| `.icon(glyph)` | Override the leading glyph — fixed, or a value that changes; `None` is the severity's. |
| `.no_icon()` | — |
| `.body(body)` | The card's body — anything you composed. A `Flex`, a `Grid`, a realized subtree: the card gives it the column under the title and lets the engine lay it out. |
| `.body_text(body)` | Sugar for the common body: small text that wraps onto as many lines as it needs, up to the card's `max_lines`. It builds the `Label` the caller would have built, so there is one code path and not two. |
| `.action(action)` | Add an action — a real control, appended to the row under the body. |
| `.position(position)` | Where this card sits in the box that holds it — a corner or an edge, resolved to auto margins by the engine. Unset, it sits wherever its parent puts it. |
| `.dismissible(on)` | Whether the × dismiss affordance is shown (default `true`) — fixed, or a value that changes. |
| `.progress(on)` | Show a countdown bar that depletes over the toast's lifetime (default `false`). |
| `.countdown(lifetime)` | — |
| `.countdown_paused(paused)` | Bind the hold-still signal the stack reports hover into, so the bar freezes with the deadline while the pointer rests on a card and resumes when it leaves. |
| `.max_lines(n)` | The most lines the title and the `body_text` may each take; text that needs more ends with `…`. Unset, they take as many as they need. |
| `.default_open(open)` | Whether it starts on screen. Order-independent with `animation`, exactly as an `Overlay`'s is. |
| `.open(by)` | What keeps the card up — your `Signal<bool>`, or the name of the action that opens it. Flipping the signal is the same act as calling `show` / `close` — the arrival or the exit plays either way — and the card writes it `… |
| `.animation(animation)` | How it arrives and leaves — `Animation::Fade`, `ZoomFade`, or one of your own. Defaults to `Animation::Slide`. Use `Animation::None` for an immediate cut. |

<!-- /props:Toast -->

### ProgressBar

Determinate progress track whose accent fill eases toward a value via `tick`.

- **Construct**: `ProgressBar::new()` (0).
- **Builders**: `.value(v)` — fixed, or the caller's value followed (a `Signal<f32>` is shared
  both ways); the fill eases to each new value.

**Native:**

```rust
ProgressBar::new().value(0.4)               // fixed
ProgressBar::new().value(download.done)     // the caller's value; the fill moves with it
```

**Declarative (`ViewNode`)** — `WidgetId::Progress`:

```rust
use heca_view::build::*;

Progress::new().value(0.4)
```

| prop | type | default | what it does |
| --- | --- | --- | --- |
| `value` | number `0.0..=1.0` | `0.0` | how far along. Out-of-range values are **clamped**, not refused — a description is untrusted input, and a bar that renders nothing is worse than a full one. |

**The easing is the widget's, not the caller's.** A described tree re-sent with a new `value`
animates toward it rather than jumping, with nothing declared — which is why there is no
"animate" property to set. A described bar changes by being re-described.

<!-- props:ProgressBar — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new bar at 0. |
| `.value(value)` | How far along it is, `0.0..=1.0` — fixed, or the caller's own value: a `Signal<f32>` is kept equal both ways. Before the bar is first laid out the fill starts there; after, it moves there. |

<!-- /props:ProgressBar -->

### Gauge

Segmented Tron energy meter; lit segments grow with the value and shift colour
(success → warning → danger).

- **Construct**: `Gauge::new()` (0).
- **Builders**: `.value(v)` — fixed, or the caller's value followed; drawn clamped to 0–1.

```rust
Gauge::new().value(0.85)                    // fixed
Gauge::new().value(move || load.get())      // follows the caller's value
```

<!-- props:Gauge — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new gauge at 0. |
| `.value(value)` | How full it is, `0.0..=1.0` — fixed, or the caller's own value, followed: a `Signal<f32>` is kept equal both ways. Outside `0.0..=1.0` it is drawn at the nearer end. |

<!-- /props:Gauge -->

### Icon

A single **duotone** glyph from the embedded Phosphor Duotone font. Renders two stacked layers
— a dimmed *secondary* wash + a full-strength *primary* — in the same hue. Colors are
theme-driven, never baked in. Square, font-sized: with no `.size(..)` its box is `1em` each way, so
a size variant or a font change resizes it with nothing else written ([`NfIcon`](#nficon) is the
same). **It never gives way** in a row too narrow for everything, as an image keeps its size in
CSS: the text beside it is what is cut, and no caller writes `.shrink(0.0)` on an icon.

Both layers retain the font's shared origin and advance when centered, so asymmetric
details stay aligned at every size. Ordinary labels still align by their visible ink.

**Color is inherited when unset** (like [`Label`](#label)): with no explicit `.color(..)` the primary
layer takes the [content color](#scene--drawcommand--paintcx-for-building-widgets) published by an
enclosing control, falling back to `theme.foreground`; the secondary layer follows the primary at
`theme.icon_secondary_alpha`. So an icon composed inside a `Button` tints and fades with it.

- **Construct**: `Icon::new(Glyph)`.
- **The glyph may change**: `.glyph(value)` takes a `Glyph`, a `Signal<Glyph>`, a `Memo<Glyph>` or a
  function reading signals, and follows it in place (`Icon::new(Glyph::Circle).glyph(move ||
  line().icon)`). Native only — a description names its glyph with the `icon` property.
- **Builders**: `.size(measure)` (the glyph and its square box — pixels, a step, `"1.5em"`; **not**
  the `WidgetSize` variant: write `LayoutExt::size(icon, WidgetSize::Small)` for that, since `size`
  is taken), `.color(Color)` (primary — opts out of
  inheritance), `.secondary_color(Color)`, `.glow(bool)` (default `false` — see below).

**A glyph can halo** (`.glow(true)`). Until now only bordered *surfaces* carried the resting glow
(`interaction.control_rest_glow`); a bare glyph was always flat, because glow lived only in the SDF
**rect** renderer. `TextCmd` now carries an optional glow the way `RectCmd` does, and the renderer
realizes it by drawing a pre-blurred copy of the glyph behind itself.

  - It goes through the **same `scaled_glow` chokepoint** as every surface, so `glow_size = none`
    removes it along with every other halo, and the other levels scale it. It is not a second glow
    system.
  - It is **opt-in, not automatic**: most icons sit inside a control that is already glowing (a
    Button's leading icon, a pane-header action), and haloing those too would double the light.
    Turn it on for a glyph that stands alone on the background.
  - Only the **primary** layer haloes — haloing the secondary wash too would double the light on
    every duotone glyph and cost a second set of taps for nothing.
  - A glyph inside a control that publishes a **content glow** inherits one without the flag. That
    is how [`RailCell`](#railcell) lights its resting bare icon: a control holds its children as
    `impl Component` and cannot style them, so it publishes and the glyph pulls — exactly the
    mechanism [content color](#scene--drawcommand--paintcx-for-building-widgets) already uses.
  - **Never on terminal text.** Cell glyphs are the hottest path in the app; the halo multiplies a
    run's vertex count, so the terminal path hard-codes no glow.
- **Declarative**: `WidgetId::Icon`, prop `icon` (a Glyph **name**, e.g. `"trash"`, `"git_branch"`
  — resolved by `glyph_from_name` in `realize.rs`; an unknown name renders no icon, never panics).

```rust
ViewNode::new(WidgetId::Icon).prop("icon", PropValue::Glyph("git_branch".into()))
```
- **`Glyph`**: the curated icon set. **`Glyph::ALL` is the authoritative, enumerable list** —
  the showcase (`cargo run -p heca-renderer --example showcase`) renders every glyph by iterating
  it, and `Glyph::secondary()` gives each one's Phosphor Duotone codepoint. To **add** a glyph:
  add the variant, its codepoint in `secondary()`, and the variant to `ALL` (a unit test enforces
  unique codepoints). Enum names are heca-local and sometimes differ from the Phosphor icon name
  (shown in parentheses below only when they differ):

  > `Folder`, `FolderOpen`, `File`, `FileCode`, `GitBranch`, `GitCommit`, `GitMerge`,
  > `GitPullRequest`, `Terminal` (`terminal-window`), `Gear` (`gear-six`),
  > `Search` (`magnifying-glass`), `Close` (`x`), `Check`, `CheckCircle`, `ChatCircleDots`, `Hourglass`, `Bell`, `Lock`, `CaretRight`, `CaretLeft`, `CaretDown`, `Play`,
  > `Pause`, `Stop`, `Warning`, `WarningCircle`, `Info`, `Circle`, `Lightning`, `List`,
  > `Sidebar` (`sidebar-simple`), `DotsThreeVertical`, `ArrowRight`, `ArrowLineLeft`,
  > `ArrowLineRight`, `Plus`, `Minus`, `SquareSplitVertical`, `XSquare`, `FrameCorners`, `Cards`,
  > `Pencil`, `NotePencil`, `Backspace`, `Trash`, `ClipboardText`, `XCircle`, `PlusCircle`, `FolderSimpleMinus`,
  > `FolderSimplePlus`, `PlusSquare`, `StackPlus`, `StackMinus`, `ColumnsPlusLeft`,
  > `ColumnsPlusRight`, `SquareHalf`, `SquareSplitHorizontal`, `SquareHalfBottom`

<!-- props:Icon — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(glyph)` | A new icon for a named `Glyph`. |
| `.glyph(glyph)` | No DOM word; SwiftUI `Image(systemName:)`. |
| `.size(size)` | Explicit glyph size (overrides the inherited font size): a step (`Size::Icon`), a theme measure (`SizeToken::theme(measure!(widgets.dock_frame.rail_icon_size))`) or pixels, read at every layout. |
| `.color(c)` | Primary-layer color (default: theme foreground). The secondary layer follows it (dimmed) unless set via `secondary_color`. |
| `.secondary_color(c)` | Explicit secondary-layer color (default: the primary color at the theme's `icon_secondary_alpha`). |
| `.glow(glow)` | Give the glyph the theme's resting halo (default `false` — flat). |

<!-- /props:Icon -->

### Image

A local image widget, shared by native UI, described trees and plugin-authored UI. SVG, PNG and
JPEG use **one source/decoding/cache/rendering path**. GIF, WebP and BMP are also decoded by the
existing codec library; animated files show their first frame. This widget does not fetch URLs.

```rust,ignore
use heca_grid_ui::{Image, ImageFit, Svg};
use heca_grid_ui::builders::LayoutExt;
use heca_grid_ui::image::ImageSource;

Image::from(ImageSource::file("assets/preview.png"))
    .width("100%")
    .aspect_ratio(16.0 / 9.0)
    .fit(ImageFit::Contain);

Svg::from(ImageSource::svg(include_str!("../assets/logo.svg")));
Image::from(ImageSource::bytes(include_bytes!("../assets/logo.png").as_slice()));
```

`Svg` is an **alias of Image**, not a second widget, decoder or cache. **The picture has one door,
`.src(..)`** — `Image::from(source)` is `Image::new().src(source)`. It takes an `ImageSource`
(`file(path)`, `svg(text)`, `bytes(data)`), a path as text, `None` (no picture: the `fallback`
shows), or a value that changes. `Image::new()` starts with no picture. The file format is detected
from its contents, so callers do not branch on filename extensions.

<!-- props:Image — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | An image with no picture yet — say which with `src`; until then its `fallback` shows. `Image::from(source)` starts from one. |
| `.src(picture)` | The picture — the image's one door for it: a source (`ImageSource::file(path)`, `ImageSource::svg(text)`, `ImageSource::bytes(data)`; |
| `.asset_root(root)` | Resolve relative filenames against this explicit directory, such as a plugin package root. |
| `.fit(fit)` | Contain (default), cover or stretch the picture inside its laid-out box. |
| `.color(color)` | CSS `currentColor` for SVGs; unset inherits the enclosing control or theme foreground. Bitmap pixels and explicit SVG brand colours are preserved. |
| `.alt(alt)` | Accessible description, also used as the image's identity in the widget tree. |
| `.placeholder(view)` | A composable loading view. Hidden after the request settles. |
| `.fallback(view)` | A composable error view. `on_state` is still told the error. |

<!-- /props:Image -->

#### Sources and paths

- A relative filename starts at the widget's creation directory. It is not resolved later on the
  decoder thread, and it is not relative to the Rust source file.
- `.asset_root(directory)` supplies an explicit base for relative filenames. A plugin host can
  supply the installed package's asset directory through this same API; a native caller can supply
  a project asset directory. Absolute filenames remain absolute. **This is path resolution, not a
  plugin sandbox or a plugin discovery mechanism.**
- `include_str!` / `include_bytes!` embed an asset when Rust compiles the caller. Their paths are
  relative to that caller's `.rs` file, and the asset file need not be present at runtime.
- SVGs are self-contained: external image/file references are not resolved. SVG text/font loading
  and embedded bitmap images inside SVG are not enabled; use SVG paths for portable artwork.

#### Layout and fitting

`width`, `height`, `min_width`, `max_width`, `min_height`, `max_height`, `aspect_ratio`, grid placement,
flex shares and all other common builders are the **ordinary LayoutExt properties**. Image-specific
sizing arithmetic does not belong in callers. The decoded dimensions provide intrinsic size without
replacing the caller's authored layout properties.

| Setting | Result |
|---|---|
| no dimensions | natural image dimensions, subject to the surrounding layout |
| one automatic dimension | follows the explicit aspect ratio, or the image's natural ratio |
| two explicit dimensions | define the box; the ratio does not replace them |
| min/max constraints | constrain the box through the shared layout engine |

The **box** and the **picture inside it** have separate jobs:

| `.fit(..)` | Picture |
|---|---|
| `ImageFit::Contain` (default) | preserve proportions, show the whole image, centre unused space |
| `ImageFit::Cover` | preserve proportions, fill the box and crop overflow |
| `ImageFit::Stretch` | fill both dimensions, allowing distortion |

The picture follows scene clips, rounded clipping, scaling and opacity. SVGs are rasterised for the
actual physical pixel size instead of scaling a small baked bitmap. `.color(Color)` sets SVG CSS
`currentColor`; unset inherits the enclosing control's content colour, then the theme foreground.
Explicit SVG brand colours and bitmap pixels are preserved.

#### Loading, errors and live sources

File reading, bitmap decoding and SVG rasterisation run on the shared background image queue.
Completion wakes the window through the **existing frame requester**; there is no timer or continuous
redraw. Hosts install the normal `install_frame_request` callback, which is now `Send + Sync` so
background jobs can use a captured `FrameWake`. Multiple windows keep their own requester.

`.on_state(|state| ..)` is told `ImageState::Empty` (no picture), `Loading`, `Ready { width, height }` or `Failed(message)`
on the UI thread, as `<img onload onerror>`. Missing files, unsupported/corrupt data and decoding errors fail the image request, not the
application. **A picture that follows a value** is said with `.src(..)`: a fixed source, a
`Signal`, a `Memo`, a component's `LiveValue` or a closure reading signals — the library's one door
for a value that may change (`IntoLive`) — and the image loads it again in place when it changes, so a
caller never copies one signal into another by hand:

```rust,ignore
let logo = signal(None::<ImageSource>);          // later: logo.set(Some(ImageSource::file(path)))
Image::new().src(logo).fallback(Icon::new(Glyph::Robot))
```

**No picture is the fallback.** `None` — never given one, or taken away — shows the `fallback`, as a
failed load does: a placeholder built from empty bytes is never needed.

The widget handles the new request and the relayout itself. Live consumers of an unchanged source share decoded data. Cached requests
are released when their consumers disappear; files are snapshots, not live filesystem watches.

```rust,ignore
Image::from(ImageSource::file("assets/preview.jpg"))
    .width("100%")
    .aspect_ratio(16.0 / 9.0)
    .placeholder(Spinner::new())
    .fallback(Label::new("Preview unavailable"));
```

Loading and error views are **real composed children**. They participate in the normal layout,
painting and event system; neither the host nor the caller forwards input to them. No view is
required. `.alt(text)` supplies an accessible image description; set it for meaningful pictures.

#### Described and typed plugin form

`WidgetId::Image` has `src`, `asset_root`, `fit` (`contain`, `cover`, `stretch`), `color` and `alt`.
`src` is the native one door: a `ViewImageSource` — `file(path)`, or `svg(text)`, which crosses as
HTML's `src` carries inline content, a `data:image/svg+xml,…` URL the host reads back into the same
picture. A plain `&str` is a path. `build::Avatar::src` takes the same. Common layout properties, including
`aspect_ratio`, use the shared style merge. Optional children with `slot = "loading"` and
`slot = "error"` are the described equivalents of placeholder/fallback.

```rust,ignore
use heca_view::{build, ViewImageFit, ViewImageSource};
use heca_view::build::Style;

build::Image::from(ViewImageSource::file("icons/logo.svg"))
    .asset_root(package_asset_directory)
    .width_pct(1.0)
    .aspect_ratio(1.0)
    .fit(ViewImageFit::Contain)
    .alt("My Harness")
    .placeholder(build::Label::new("Loading"))
    .fallback(build::Label::new("Unavailable"));
```

These are descriptions read by `heca-view-realize`, which builds the **same Image widget**. They do
not depend on private renderer types, surface IDs or a harness-name catalog. Plugin package loading
is separate work; these properties do not imply that the WASM loader already exists.

**Showcase:** the image section compares inline SVG, file PNG/JPEG, the three fitting modes and a
typed described image. Source: `heca-renderer/examples/showcase/page/images/mod.rs`.

### NfIcon

A single glyph from the embedded **Nerd Font** — the app's *second* glyph set, and **single-layer**
(a Nerd Font glyph is one codepoint, not a duotone pair).

**Three faces, three jobs** — `FontRole` names which one a text run is shaped with:

| role | face | for |
|---|---|---|
| `Text` | Geist Mono | all UI text |
| `Icon` | Phosphor Duotone | [`Icon`](#icon) — the pictogram set |
| `NerdFont` | Maple Mono NF (also the terminal face) | `NfIcon` — what Phosphor has none of |

**Why a second set at all.** Phosphor has **no keyboard glyphs whatsoever**, and the UI face has
`⇧ ↑ ↓ ← → ⏎ ␣ ⇥ ⌫ ⌦` but **not `⌃ ⌥ ⌘ ⎋ ⇞ ⇟`** — so a shortcut spelled as plain text renders half
its keys as empty boxes. Both facts are measured, not assumed:
`heca-renderer/tests/font_coverage.rs` reads the embedded faces' `cmap` and fails if any named glyph
is missing (and if the UI face ever *gains* the four, it says so, so the decision can be revisited).

The font is the one already embedded for the terminal — a real Nerd Font, shipped in the binary, so
a glyph looks identical on every platform. It is addressed **by family name** and loaded
unconditionally at renderer init, so a user configuring their own terminal font cannot take the
glyphs out from under the UI.

- **Construct**: `NfIcon::new(NfGlyph)`; `.size(px)`, `.color(Color)` (inherits the enclosing
  control's content color when unset, like [`Icon`](#icon)).
- **`NfGlyph`**: the curated **keyboard set** — `Shift`, `Control`, `Option`, `Command`, `CapsLock`,
  `Enter`, `Escape`, `Tab`, `Space`, `Backspace`, `ArrowUp/Down/Left/Right`. `NfGlyph::ALL` is the
  authoritative list; the showcase renders it as a gallery with each name and codepoint.
- **Adding one**: add the variant, its codepoint in `codepoint()`, its `name()`, and the variant to
  `ALL`. The coverage test proves the codepoint is *in* the font; **it cannot prove the name matches
  the picture** — Nerd Font glyphs are named `uniF0636` in the file, so the five
  `nf-md-apple_keyboard_*` codepoints are read off the Material block's alphabetical order and
  **confirmed by eye in the showcase gallery**. Same caveat `Glyph::CaretLeft` carries.
- **Keycaps**: `KeyCap::Nf(NfGlyph)` draws one inside the shared keycap chip
  (`paint_keycap_nf`) — the path the [command palette](#commandpalette) uses. A glyph char passed to
  the plain `paint_keycap` would be shaped in the **UI** face, which does not have it: a silent
  empty box. That is why the two are separate entry points.

**Native:**

```rust
NfIcon::new(NfGlyph::Command).size(14.0);
NfIcon::new(NfGlyph::Shift).color(theme.colors.accent);
// Render the whole set (what the showcase gallery does):
for &g in NfGlyph::ALL { /* NfIcon::new(g) … */ }
```

**Declarative (`ViewNode`)** — `WidgetId::NfIcon`, with its **own** glyph vocabulary
(`ViewNfGlyph`) because it is its own font:

```rust
use heca_view::build::*;
use heca_view::ViewNfGlyph;

// A plugin spelling out its own shortcut, the way heca's key hints do
HStack::new()
    .gap(2.0)
    .child(NfIcon::new().glyph(ViewNfGlyph::Command).size(14.0))
    .child(Label::new("K"))
```

| prop | type | default | what it does |
| --- | --- | --- | --- |
| `glyph` | key name — `"shift"`, `"control"`, `"option"`, `"command"`, `"caps_lock"`, `"enter"`, `"escape"`, `"tab"`, `"space"`, `"backspace"`, `"arrow_up"`, `"arrow_down"`, `"arrow_left"`, `"arrow_right"` | *(required)* | which key. **An unknown or missing name renders nothing**, rather than a different key — a ⌘ where the author asked for ⇧ reads as correct, which is worse than a gap. |
| `size` | number | *(inherited font size)* | glyph size in logical px. |
| `color` | colour **token name** | *(the enclosing control's content colour)* | glyph tint, so it follows a theme change. |

The two vocabularies are held to their libraries in both directions by the same guard, which also
takes one name of each through to a painted glyph — matching names is not the same as a name being
understood, and the codepoints behind them are a separate mapping that a name check cannot see.

**Icon examples, for comparison:**

```rust
Icon::new(Glyph::GitBranch).color(theme.warning).size(18.0);
// A standalone glyph that should read as lit:
Icon::new(Glyph::Lightning).color(theme.accent).size(34.0).glow(true);
// Render the whole set (what the showcase does):
for &g in Glyph::ALL { /* Icon::new(g) … */ }
```

> **Declarative note:** `glow` is not a `ViewNode` prop. It is a *rendering* decision the host
> makes about a glyph standing alone versus one inside a lit control — a plugin describes what the
> icon **is**, and the host decides how it is lit, the same split that keeps colors out of props.

<!-- props:NfIcon — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(glyph)` | A new icon for a named `NfGlyph`. |
| `.size(px)` | Explicit glyph size in logical px (overrides the inherited font size). |
| `.color(c)` | Glyph color (default: the enclosing control's content color, else the theme foreground). |

<!-- /props:NfIcon -->

### LandingSlot

A place something can land, outlined, with a letter in the middle when a key picks it. One widget for
both ways of choosing a place: the empty places a carried thing could land, and the keyboard pick
(existing things outlined with `.filled(true)`, plus empty places between them).

```rust
LandingSlot::new().label("b").while_dragging("pane").key("slot:1")   // appears only while a pane is carried
LandingSlot::new().filled(true).label("a")                               // outlines what is already there
```

It fills the box it is given and computes no geometry. `while_dragging(kind)` accepts that kind and
shows itself on `DragInFlight`, hides on `DragSettled` — nothing hands it a flag. It is a drop target
like any other: the framework paints the line or outline while a drag is over it, and a drop names
it by its key.

**As an edge** — `.edge(true)` — it is a line instead of a place: faint while a carry is on, bright
and thicker in the theme's `drag_edge_target_color` while a drag is over it. It reacts over its box
and `.reach(step)` (a spacing step or pixels, default `Spacing::S6`) either side of its line, so a
border of no thickness is still a target.

`.line(EdgeLine)` says **where the line runs inside the box**, as a share across it —
`EdgeLine::Upright(share)` from the left, `EdgeLine::Flat(share)` from the top. Unset, the line runs
along the box's longer side in its middle, and the box is the line itself. Set, the box can be the
whole area a drop counts in, with the line at one side of it: the space after the last column is one
place, its border drawn at its left side.

```rust
LandingSlot::new().edge(true).accepting("pane").key("slot:3")                          // a border
LandingSlot::new().edge(true).line(EdgeLine::Upright(0.0)).accepting("pane").key("slot:3") // a border and the space right of it
```

Host-only: `.reach` and `.line` are positions the host's layout works out each frame, not values a
description carries.

<!-- props:LandingSlot — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | An empty placeholder: a faint wash with an accent outline. |
| `.filled(filled)` | Outline something that is already there instead of marking an empty place: no wash, the thing underneath stays readable. |
| `.edge(edge)` | A line instead of a place: the box is drawn as one thin line along its middle — faint at rest, bright and thicker while a drag is over it — in the theme's `drag_edge_color` (accent when unset) and `drag_edge_width`. |
| `.reach(reach)` | — |
| `.line(line)` | Where the line runs inside the box — for an edge whose box is the whole area a drop counts in, with the line at one side of it. |
| `.label(label)` | The letter drawn in the middle — the key that picks this place. |
| `.accepting(kind)` | Take drops of `kind`, for a place that is only there for the length of a drag — the owner seats it when places open, so it is shown from the start. |
| `.while_dragging(kind)` | Exist only while a drag of `kind` is in flight. It accepts that kind, is hidden until the drag begins and hidden again when it ends — told by the framework, so nothing hands it a flag. |

<!-- /props:LandingSlot -->

### Keycap

**One key, drawn as a chip.** A shortcut is a row of them, laid out by the engine like any other
children, so nothing measures or positions a chip by hand. The chip itself — its size for the text,
its two looks, the glyph's contrast with its fill — is `KeyCap`'s, the same drawing the picker's
letters use, so a key in a palette row and a letter over a pane are one look.

- **Construct**: `Keycap::new(key)` — a text (`"K"`, `"Esc"`, `"F5"`) or a Nerd Font key glyph
  (`NfGlyph::Command`, `NfGlyph::Shift`, the arrows), which is drawn in its own face.
- **Builders**: `.variant(KeycapVariant)` — `Filled` (default: a solid glowing chip, legible over
  anything) or `Bordered` (a quiet outlined chip for a key on a panel of its own: a palette row, a
  menu). Plus the shared `LayoutExt` — `.size(WidgetSize)` makes the chip and its letter smaller or
  larger, because the chip is measured from the font it inherits.
- **Reads**: `.cap()` — the key it shows.
- **Owns**: its size (from its key and its font; it never shrinks in a squeezed row — the text beside
  it gives way) and its paint. The caller picks the key and the look, nothing else.

```rust
use heca_grid_ui::widgets::{Flex, Keycap, KeycapVariant, NfGlyph};

let shortcut = Flex::row()
    .gap(Spacing::S1)
    .child([Keycap::new(NfGlyph::Command), Keycap::new("K")]);
let quiet = Keycap::new("Esc").variant(KeycapVariant::Bordered);
```

**Declarative**: kind `Keycap` (`"keycap"`), the key in `text`, the look in the `variant` prop
(`"filled"` | `"bordered"`). SDK: `heca_view::build::Keycap::new("K").variant(ViewKeycapVariant::Bordered)`.

```json
{ "kind": "Keycap", "text": "K", "props": { "variant": "bordered" } }
```

**Its hue** — `.tint(..)`: the accent when unset, `Tone::Muted` for a key that cannot be used right
now (a disabled menu entry's letter); fixed or a value that changes.

```rust
Keycap::new("r").variant(KeycapVariant::Bordered).size(WidgetSize::Caption).tint(quiet)
```

<!-- props:Keycap — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(cap)` | A key: its text (`"K"`, `"Esc"`, `"F5"`) or a Nerd Font key glyph (`NfGlyph::Command`). |
| `.variant(variant)` | The chip's look — `Filled` (the default: a solid glowing chip, legible over anything) or `Bordered` (a quiet outlined chip for a key shown on a panel of its own, a palette row or a menu). |
| `.tint(tone)` | The chip's hue, by meaning — the accent when unset; `Tone::Muted` for a key that cannot be used right now (a disabled menu entry's letter). Fixed, or one that changes, followed in place: |

<!-- /props:Keycap -->

### Tag

A bordered metadata chip — git branch / path / filter, hue-configurable and domain-neutral.
**Multi-segment**: each `.segment(..)` is a thin-divided section (e.g. `path │ ⎇ main │ 5 +152 -12`).
Theme-driven radius + border; generous per-axis padding. In a `Grid` cell, wrap in
`Flex::row().child(tag)` so it hugs its content instead of stretching.

**A segment is a `TagSegment`** — its words (a configured `Label`: a path cut at its start, a tone)
and what leads them (`.leading(icon)`), written where the tag is written. A segment that must keep
its natural width while a neighbouring path shortens says so as any child does: `.shrink(0.0)`. A
tone given to the segment (`.content_tone(..)`) colours its icon and its words.

```rust
Tag::of(TagSegment::new(Label::new(path).truncate(Ellipsis::Start)).leading(Icon::new(Glyph::Folder)))
    .segment(TagSegment::new(Label::new("zsh")).leading(Icon::new(Glyph::Terminal)).shrink(0.0))
    .segment_text("5 +152 -12")
    .color(theme.warning);
```

- **Construct**: `Tag::new(label)` (a text first segment), `Tag::of(TagSegment)`.
- **Builders**: `.leading(impl IntoComponent)` (what leads the first segment), `.segment(impl
  IntoComponent)` (a `TagSegment` or any content), `.segment_text(label)` (a text segment),
  `.color(Color)` (hue).

Every text segment reveals its full value in a tooltip, including after live updates. Text reduced
to zero width draws nothing. Segment content and dividers stay inside the chip even when fixed
content cannot fit; full-value tooltips remain available.

**Described by a plugin**: `Tag::new(words)` is the first segment, each child a further segment;
`.segment_shrink(false)` keeps the words at their natural width (a child keeps its own with
`flex_shrink(0.0)`).

<!-- props:Tag — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(label)` | A new chip whose first segment shows `label`. Add a leading icon with `leading`, or further segments with `segment`. The text is fixed or one that changes — the values `Label::new` takes. |
| `of(first)` | A chip whose first segment is `first` — a configured label (a path cut at its start, a tone), what leads it, whether it may give up width. |
| `.leading(c)` | Set the leading slot of the first segment — typically an `Icon`. |
| `.segment(c)` | Append a segment — a `TagSegment`, or any composed content. A thin divider is drawn before it. |
| `.segment_text(label)` | Append a text segment — `segment(TagSegment::new(Label::new(label)))`. The text is fixed or one that changes — the values `Label::new` takes. |
| `.color(c)` | Pill hue for the fill, border and dividers (default: the theme muted token). |

<!-- /props:Tag -->

#### TagSegment

One segment of a [Tag](#tag): its words and what leads them, cut to its own box.

<!-- props:TagSegment — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(content)` | A segment showing `content` — usually a `Label`, so the segment's tooltip follows the label's whole text when it is cut. |
| `.leading(c)` | What leads the words — typically an `Icon`. Before them whatever order the builders ran in. |

<!-- /props:TagSegment -->

### Visibility

A signal-driven wrapper that hides or shows exactly one child without rebuilding the tree.
Use it for optional metadata rows and exceptional-state indicators that should collapse
cleanly when absent.

- **Construct**: `Visibility::new()` — empty and shown — then `.visible(value)` (default `true`) and
  `.child(widget)`: the one widget it shows and hides (a second `.child` replaces the first; wrap a
  `Flex` to hide several together). The order of the two builders does not matter.
- **The value may change**: `.visible(..)` takes a `bool`, a `Signal<bool>`, a `Memo<bool>` or a
  function reading signals, and follows it in place — the library's one fixed-or-live value
  (`LiveValue`), as `.hidden(..)` takes. On a widget you can put a builder on, `.hidden(value)` on the child itself needs no
  wrapper (see "The two ways of not showing something" below).
- **Hidden means gone from the layout**, the wrapper's box as well as the child's: its parent spends
  no gap on it. The child stays mounted; a previously visible child disappears and can appear
  again without restarting a mount-owned subscription.
- **Transparent to layout**: the child is laid out exactly as it would be without the wrapper. A
  child of automatic width stretches wherever its parent stretches the wrapper (a list item in a
  column fills the column), keeps its natural size where it would, and a child that grows still
  grows. No caller writes `.width(Length::FULL)` under it. The same holds for every transparent
  wrapper: [`KeyHint`](#keyhint), [`KeyHintGroup`](#keyhintgroup), [`FocusScope`](#focusscope),
  [`Tooltip`](#tooltip) and every `View` (heca's `FolderLine`) — the layout engine does it once for
  all of them. A wrapper whose child is hidden (`.hidden(..)` on the child) is out of the layout
  with it, so its parent spends no gap on it either — CSS's `display: contents` around a
  `display: none`.

```rust
let failed = signal(false);
let error = Visibility::new().visible(failed).child(StatusDot::error());
failed.set(true);

// Following a value: shown while the pane is in a repository.
Visibility::new().visible(move || facts().git.is_some()).child(git_row)
```

> ⛔ **Attach it always, and wrap nothing around it.**
>
> The wrapper is what lets a line sit in the tree while it has **nothing to say**, so put it there
> unconditionally and let the signal decide. Adding it only when its content already exists cannot
> work — a signal reveals a child, it cannot create one, and a tree that is not rebuilt when the
> content arrives never gets a second chance:
>
> ```rust
> // ✅ the line is there, saying nothing, ready to be revealed
> column.child(Visibility::new().visible(cwd.is_some()).child(folder_line))
>
> // ❌ if the directory arrives later, nothing can ever show it
> if cwd.is_some() { column = column.child(Visibility::new().visible(true).child(folder_line)) }
> ```
>
> And nothing may go **around** it. An inset, an alignment box or a spacer wrapped around a
> `Visibility` is a visible widget holding an invisible one: it keeps its own box and its parent
> still spends a gap on it, which is the empty strip that makes hiding look broken. Put that
> decoration on the child inside, as padding, so it goes with the line.
>
> Both mistakes shipped together in heca's sidebar pane card: the directory line was attached only
> when the pane already had a directory, and the shell reports one *after* the row is on screen, so
> whether a pane showed its path came down to timing and neighbouring rows disagreed.

> ⚠️ **Reach for the wrapper only when there is no widget to declare on.** Both ways of not showing
> something are properties of **every** widget, and the wrapper cannot be put around a widget a
> typed container holds. Same rule as [`Tooltip`](#tooltip) and [`KeyHint`](#keyhint).

<!-- props:Visibility — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | An empty wrapper, shown. Give it its child with `child` and say whether it shows with `visible`: |
| `.visible(visible)` | Whether the child shows (default `true`). Hiding removes it from layout, not from the tree. Accepts a `bool` or a live value (`Signal<bool>`, `Memo<bool>` or a function). |
| `.child(child)` | The one widget it shows and hides. A second call replaces the first: a `Visibility` wraps one thing — wrap a `Flex` to hide several together. |

<!-- /props:Visibility -->

#### The two ways of not showing something

They are CSS's two, and they are **not** interchangeable:

| | property | what happens | reach for it when |
| --- | --- | --- | --- |
| `display: none` | `hidden` | out of the layout — **neighbours close up** | the space should collapse: an optional metadata row, a folded group |
| `visibility: hidden` | `visible` | ink gone, **box kept** | the space must not move: one of four status slots showing at a time |

```rust
// Native — one builder on any widget, no wrapper
StatusDot::error().visible(false)     // keeps its slot; the row does not shift when it appears
Row::new().hidden(true)               // gone from the layout entirely
```

```rust
// Described — the same two, on any node
use heca_view::build::*;

StatusDot::new().visible(false)
Row::new().hidden(true)
```

**Both take a value that changes**: a `bool`, a `Signal<bool>`, a `Memo<bool>` or a function
reading signals (a value derived from others). The widget follows it from the next frame, with
nothing rebuilt and no wrapper — still the same CSS property, now bound to a value. A described
tree sets them as plain booleans; a changing value is native, because a signal cannot be described.

```rust
Label::new("No rooms yet").hidden(move || !rooms.with(Vec::is_empty))   // display, derived
StatusDot::error().visible(failed)                                      // visibility, failed: Signal<bool>
```

**Out while empty — `.hidden_while_empty(true)`** (CSS `:empty { display: none }`): a part that only
has a place when something is in it follows its children — a child added, or a list that empties,
brings it in or takes it out on the next layout. A dialog's action row is one; described, it is
the `hidden_while_empty` prop on any node.

```rust
Flex::row().area(ACTIONS).hidden_while_empty(true).child(actions.map(make_button))
```

#### Where a caller's children go — `Base::content_area` (HTML `<slot>`)

A widget whose callers' children belong in one of its own parts (a frame's body, a dialog's body
and action row) names that part **once**, on its base; `Parent::child` and `child_in_slot` put the
children there, and the widget writes no `child` of its own. The nearest part with that area wins,
so a frame held in another frame's header keeps its own body.

```rust
Base::new()
    .child([WidgetModel::new(Flex::column().area(BODY)), WidgetModel::new(Flex::row().area(ACTIONS))])
    .content_area(BODY)                          // `.child(..)` lands here
    .named_content_area("actions", ACTIONS)      // `.child_in_slot("actions", ..)` lands here
```

**Before a part of its own** — `.content_before(PART)`: the callers' children go into the widget
itself, ahead of its own part in `PART`, which stays last in the tree as on screen (Tab order and
picker letters included) however many children come after it was built. A toolbar's trailing ⋮
(`ButtonGroup`) is the case.

```rust
Base::new().child(WidgetModel::new(more.area(MORE))).content_before(MORE)   // `.child(..)` lands before the ⋮
```

`impl Parent for MyWidget {}` is then the whole of it. Attaching children by hand into a part is
refused by the syntax check (`hand-slot`).

#### A text that may change — `.text(..)`, `.label(..)`, `.value(..)`

The same rule for words: one builder takes a fixed text **or** one that changes, never a second
`with_*_signal` builder. `Label::text`, `Caption::text`, `Tag::label` and `Input::value` take
`impl IntoLive<String>` — a `&str`, a `String`, a `Signal<String>`, a `Memo<String>` or a function
returning a `String`:

```rust
Label::new(title)                                // title: Signal<String> — followed
Tag::new(move || format!("{}/{}", at.get(), n.get()))   // derived from other signals
Input::new().value(query)                                 // query: Signal<String> — shared both ways
```

A `Signal<String>` given to an `Input` becomes the field's own, so what is typed is written into it;
given to a label it is followed. A described tree sets them as plain text. No widget hands out its
own text: the caller that wants to read or change it later owns the signal and passes it in.

#### Every state takes a value that changes — never an effect at the call site

The rule above holds for **every** property a widget follows in place: one builder takes the value
**or** one that changes (a `Signal`, a `Memo`, a function reading signals), and the widget follows
it. Nothing at a call site writes into a widget with an effect — a `create_effect` that copies one
value into another is exactly what THE SYNTAX check rejects.

| builder | value |
| --- | --- |
| `Row::active`, `Row::previous`, `Row::nav_selected` | `bool` |
| `MarkerGroup::active`, `MarkerGroup::nav_selected`, `DockFrame::active` / `previous` / `nav_selected` / `expanded`, `ItemGroup::expanded`, `RailCell::active`, `Choice::selected` | `bool` |
| `.disabled(..)` (every widget), `.hidden(..)`, `.visible(..)` | `bool` |
| `Label::bold` / `italic` / `underline` / `strikethrough` | `bool` |
| `.content_tone(..)` (every widget), `Keycap::tone`, `Avatar::ring` | `Option<Tone>` |
| `Icon::glyph` | `Glyph` |
| `StatusDot::status` | `DotStatus` |
| `Badge::variant` | `BadgeVariant` |
| `Label::text`, `Command::new(label, ..)`, `.tooltip(..)` (also a `Memo<String>`) | text |
| `width` / `height` / `min_*` / `max_*` | `Length`, or a theme measure by name |
| `List::visible_items`, `ScrollRegion::visible_children` | `usize`, or a theme count (`Count::theme(\|t\| t.input.suggestions)`) |

```rust
Row::new()
    .current(move || store.active_pane() == Some(id))       // follows the store, nothing written
    .previous(move || store.is_previous_pane(id))
Badge::neutral("3").variant(move || if here() { BadgeVariant::Accent } else { BadgeVariant::Neutral })
Button::from("Save").disabled(move || name.get().trim().is_empty())
```

A fixed value works everywhere (`.current(true)`), and a value that changes as well:
`.content_tone(signal)`.

**Web names.** A state builder takes the web's name for what it says; the old names are removed:

| write | the web's |
| --- | --- |
| `.current(..)` | ARIA `aria-current` |
| `.open(..)` | HTML `<details open>` |
| `.src(..)` (`Avatar`, `Image`) | HTML `<img src>` |
| `.outline(..)` (`Avatar`) | CSS `outline` |
| `.tint(..)` (`Keycap`) | SwiftUI `.tint` |

`.glyph(..)`, `.previous(..)`, `.status(..)` and `.state(..)` keep their names: none has a web
counterpart. `Badge`'s `variant` keeps its name: besides the colours it holds `Outline`, which drops the fill — a
structure, not a tint.

**One door for every live value: `impl IntoLive<T>`.** Every builder above takes it — the value, a
`Signal<T>`, a `Memo<T>`, or a function returning a `T`, plus the few spellings a type has besides
(a `&str` for a `String`, `0.8` for an `f32`, `"50%"` for a `Length`), each listed with its reason in
`heca-grid-ui/src/builders/live_value.rs`. **A function returns the property's own type exactly**
(`move || Some(size)` for an `Option<WidgetSize>`, a `String` and never a `&str`): with one door for
every function, Rust cannot accept a function of a neighbouring type beside it.

**The last builder wins.** Calling a builder again replaces what it followed — `.width(a).width(b)`
follows only `b`, and `a` changing does nothing — and a fixed value detaches a bound signal:
`.text(signal).text("Deploy")` shows "Deploy" and no longer writes the caller's signal. What a
widget follows lives in its own scope and goes with the widget.

**Adding a builder of a new type** is two lines and no new trait: the type in `own_value!` (the value
itself, for good), and a `FromProp` impl for what a description brings (or `#[derive(PropName)]` for
an enum carried by its variant's name). `#[prop]` emits `<T as FromProp>::from_prop(..)` and knows no
type by name. A trait of a type's own (`IntoMyValue`) is refused by THE SYNTAX check.

#### A theme value — `Length::theme(measure!(..))`, `Count::theme(..)`

A size or a count a widget takes from the theme is **named by its field**, never copied
by hand: the layout reads it from the theme the window is laid out with, so a theme reload changes
it and a plugin writes the same line.

```rust
Flex::column().min_width(Length::theme(measure!(input.suggestions_width)))   // a measure
List::new(items).visible_items(Count::theme(|t| t.input.suggestions))         // a count
```

`measure!(group.field)` names the theme's own field, so the compiler checks it: a misspelt field
does not build, and neither does one that is not a measure (a time — read it through
[`Timing::theme`](theming.md#times)). What it holds travels as the field's name (`"input.suggestions_width"`,
`"widgets.panel.padding"`), the same name a theme file and a description write; a description's
name is read by the one measure parser, which keeps only names the theme has. A count
is read through its field by a function, so it has no name to misspell. A colour by name is
[`Fill::theme(..)`](#theme-glowlevel--intensity).

#### Where the keyboard goes — `.follow_focus(..)`, `.follow_focus_modal(..)`

`.follow_focus(signal)` on any widget takes the keyboard when the signal turns true and lets it go
when it turns false — only a change moves focus, so a click elsewhere while it stays true is left
alone. `.follow_focus_modal(signal)` is the same for a surface over the page, and gives the keyboard
back to whoever held it when the surface opened. Nobody writes `base_mut().follow_focus(..)`.

```rust
Input::new().value(query).follow_focus(search_requested)
```

**Several windows on one thread — `WindowContext`.** What a window installs in the library (where a
frame request, a menu, an action and an unclaimed drop go) and what its layout leaves behind (the
room, the theme) is one per thread. A program with several windows captures a `WindowContext` right
after building each, and enters it before that window handles anything, so a widget in window two
never asks window one for a frame:

```rust
let two = WindowContext::capture();      // after building window two
one.enter(); /* window one's event */ one.leave();
two.enter(); /* window two's event */ two.leave();
```

A program with one window needs none of it. heca's own windows do this for you.

**The item the keyboard acts on — `.active_descendant(..)`**, the DOM's `aria-activedescendant`. A
field that keeps the focus while the arrows move a selection through a list beside it hands it the
list's selected row — `List::selected_item()`, the row named by its own identity, no `key` needed;
the content menu action (heca's `prefix+F10`) then opens **that row's** menu, not the field's and
not whatever is behind the field. The command palette does it for its rows; a Select or a field
with suggestions does it the same way.

```rust
let list = List::new(items).render_item(row).item_menu(|item, _| Some(menu_for(item)));
Input::new().value(query).active_descendant(list.selected_item())
```

Between them there is nothing left for a `Visibility` **kind** to do, which is why there is none.
Note the asymmetry that used to exist and no longer does: `hidden` is a layout property and was
always describable, while `visible` is a signal on the base and was reachable from **neither**
authoring path — so the "keep the box" half silently did not exist for a described tree.

### ItemGroup

A collapsible group: a header row (chevron + label) over a set of rows. Collapsing folds the
rows out of layout (`display: none`); a hidden subtree is never painted or Tab-focused.

- **Construct**: `ItemGroup::new(label)`. Add rows with `.child(...)`.
- **Builders**: `.open(value)` (the caller's value: a `Signal<bool>` is written by every fold; a
  fixed or derived value is shown), `.on_toggle(Intent)` (the action a fold sends, with
  `expanded`, the new state).

**Native:**

```rust
ItemGroup::new("src")
    .child(Row::new().variant(RowVariant::List).child(Label::new("main.rs")))
    .child(Row::new().variant(RowVariant::List).child(Label::new("lib.rs")));
```

**Declarative:**

```rust
ViewNode::new(WidgetId::ItemGroup)
    .text("src")                                    // the header label
    .prop("expanded", PropValue::Bool(true))
    .on("toggle", Intent::new("fold_group"))        // fires with args {"expanded": false}
    .child(ViewNode::new(WidgetId::Row).child(ViewNode::new(WidgetId::Label).text("main.rs")))
    .child(ViewNode::new(WidgetId::Row).child(ViewNode::new(WidgetId::Label).text("lib.rs")));
```

Props `realize` reads: `text` (header), `expanded` (Bool, default `true`). Children: the rows (the group's own header is prepended by the widget). Event: **`toggle`** — the intent carries the state it
moved to in `args["expanded"]`, so one binding tells you which way it went.

<!-- props:ItemGroup — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(label)` | A new open group titled `label`. Add rows with `child`. The text is fixed or one that changes — the values `Label::new` takes. |
| `.open(open)` | Whether it is open — the caller's value (React's controlled value; HTML `<details open>`). A `Signal<bool>` is shared both ways: a fold writes it. |
| `.default_open(open)` | Whether it starts open, then its own (React's `defaultValue`): a fold folds it, and `on_change` hears each one. Without either builder it starts open. |
| `.on_toggle(intent)` | The action a fold sends, for an open state an action owns. Sent with `expanded`, the new state, to the listener of whatever holds the group — as `on_press` sends its action. |

<!-- /props:ItemGroup -->

### MarkerGroup

`.marker(false)` hides the marker and removes its grip gutter and hit area. Child
rows retain their normal selection, focus and pointer behaviour.
The default grip gutter is `Spacing::S2`, 8 px
by default. `.gutter(Spacing::S1)` or another spacing token changes it through the same
builder/property API. The group resolves that gap once, from its own font: the rows' padding and
the grip use the same value. The grip is the gutter as a child of the group, so the library hovers it
like any widget (`.hovered()` is that hover), and a press on it bubbles to the group — a draggable
group is dragged by its gutter.

A vertical group of rows fronted by a left **marker bar** that brightens to the theme accent (+
glow) when the group is `active`. Domain-neutral: a host composes rows in and flips `active` to
show the group holds the current selection (e.g. a sidebar *column* whose bar lights when it holds
the focused pane). The bar reserves a fixed left gutter — children never overlap it — and is the
seam for a move/swap [`KeyHint`](#keyhint) target / drag handle (wrap the group, or mark it
draggable; the bar stays a pure indicator). The bar is a child of the grip, laid out like any widget:
inset from the top and bottom by the theme's `widgets.marker_group.bar_inset`, as wide as `bar_width`
(`bar_width_hover` while the grip is hovered); only its colour and glow are read from the `Theme` at
paint.

- **Construct**: `MarkerGroup::new()`. Add rows with `.child(...)`.
- **Builders**: `.current(bool)`, `.nav_selected(bool)` (sidebar-nav cursor — a full-opacity
  bar **without** the active glow, so it reads distinctly from the active column).
- **Accessors**: `.state() -> Signal<bool>` (active), `.nav_state() -> Signal<bool>` (nav
  cursor) — bind either; the host writes it when the group's selection changes and the bar
  repaints without a rebuild. **In a dock you write nothing for the cursor:** for every dock that moves a cursor
  (`keyboard_navigable`), heca lights the one whose `.key(..)` the cursor is on and darkens the
  rest (`heca_grid_ui::select_key_in_scope`, by key, inside that dock only).

**Native:**

```rust
MarkerGroup::new()
    .current(holds_focus)
    .child(Row::new().child(Label::new("pane 1")))
    .child(Row::new().child(Label::new("pane 2")));
```

**Declarative:**

```rust
ViewNode::new(WidgetId::MarkerGroup)
    .prop("active", PropValue::Bool(true))
    .prop("nav_selected", PropValue::Bool(false))
    .child(ViewNode::new(WidgetId::Row).child(ViewNode::new(WidgetId::Label).text("pane 1")))
    .child(ViewNode::new(WidgetId::Row).child(ViewNode::new(WidgetId::Label).text("pane 2")));
```

Props `realize` reads: `active` (Bool), `nav_selected` (Bool). Children: the rows. **No events** — the
marker bar is an indicator; the rows inside carry their own intents.

<!-- props:MarkerGroup — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new (empty) group. Add rows with `.child(...)`. |
| `.current(active)` | Set the active state (brightens the bar). |
| `.marker(visible)` | Show the column marker and its grip gutter. Hidden markers reserve no space and do not intercept pointer input intended for child rows. |
| `.gutter(space)` | Space reserved for the group marker and grip — a step of the spacing scale. |
| `.nav_selected(on)` | Set the sidebar-nav cursor state (full-opacity bar, no active glow). |

<!-- /props:MarkerGroup -->

### DockFrame

For adding, removing or ordering a dock in the application, use the
[Provider and region API](#providers-and-regions). `DockFrame` supplies the UI frame;
the host mounts the provider.

A titled, collapsible, bracket-framed shell for a Dock: a title bar (drag-handle grip + chevron
+ title + a header-actions slot) over a foldable body. Reuses `Pane`'s corner brackets.
**Rail-aware**: bound to a region's [`RegionMode`](#chromeregion) signal, it folds header + body
away to a single centered `Icon` while the region is collapsed to a rail.

- **Construct**: `DockFrame::new(title)`. Add body with `.child(...)`: one component or an
  array/`Vec` of a common type; chain `.child(a).child(b)` for different types. Every child stays in
  the body. The frame's named Grid areas identify its own title, header actions and body. Nested
  components may use the same area names: their content, fold state and rail remain independent.
- **Variants** (`.variant(DockFrameVariant)`) — how the title row is laid out:

  | Variant | Title row | Use |
  |---|---|---|
  | `Dock` (default) | grip, **chevron on the left**, title · header actions | a dock in a chrome region |
  | `Section` | title, **chevron at the right end**, no grip · header actions | a group in a list (a team with its members) |

  A title row of your own (`.header`) takes the title's place: the variant puts the grip and the
  chevron round it the same way. A part before the title (an avatar, an icon, a number) is written
  in that header, beside the title. The variant may be a value that changes: the parts move in place.
  Only the title row differs; the body is laid out the same in every case. **Whether the body's rows
  are indented is the caller's decision**, written in the content it gives (e.g.
  `.child(Flex::column().padding_left(Spacing::S4).child(rows))`) — the frame never indents it.

- **Everything lines up with the rows, with nothing written by the caller.** The first part of the
  title row (a `Dock`'s grip, the first thing of a `Section`'s title or of your own `.header`)
  starts where a [`List`](#row) row's content starts; the header actions end where a row's trailing
  part ends, so a count in the title row sits in the same column as the badges under it; your own
  title row is given a row's air above and below, so it is as tall as a `Dock`'s. The parts of the
  title row are centred on it. The title row **is** a `Row` in its `List` variant, so every inset
is that row's theme step, never a number, so a
  spacer beside a badge is never needed — and would now double the air.

- **Builders**: `.variant(DockFrameVariant)` (fixed or a value that changes),
  `.header(impl Component)` (**a title row of your own** in the title's place — any widget, an
  avatar or icon beside a title included; the frame still folds: a click on it folds the body, and
  the variant places the grip and the chevron round it; controls inside it keep their own input),
  `.header_actions(impl Component)` (the slot at the right of the title row, e.g. a search field or count
  `Badge`; a click on it never folds. With your own `.header` it is usually not needed — put the
  actions inside your header — but the two may be used together),
  `.collapsible(bool)` (fixed or a value that changes; default `true`; `false` keeps the body open, hides the chevron and a click
  folds nothing), `.grip(bool)` (fixed or a value that changes; default `true`; a `Dock`'s grip — a `Section` has none), `.grip_glyph(text)` (default `⠿` — `DockFrame::GRIP`, the reorder handle every reorderable list shares; set one only for a handle that means something else; takes an `Option` or a value that changes, and `None` shows the default; described: `heca_view::build::DockFrame::new(..).grip_glyph(..)`, the `grip_glyph` property), `.title_size(WidgetSize)` (the title row alone, text and padding, **and everything in `header_actions`** — a count beside a caption title is a caption badge, with no size at the call site; a row of a list nested in a dock reads smaller than the dock's header without shrinking what it holds),
  `.open(value)` (the caller's value: a `Signal<bool>` is written by every fold; a fixed or derived
  value is shown), `.on_toggle(Intent)` (the action a fold sends, with `expanded`, the new state),
  `.frameless(value)` (fixed or a value that changes),
  `.rail(Signal<RegionMode>, glyph)` (fold to an icon in `CollapsedRail`),
  `.current(bool)` (paint a faint accent **wash** over the whole frame — alpha =
  `Theme::active_wash_alpha` — to mark it as the current/active dock, e.g. the active workspace;
  off by default. The same opacity controls the previous-workspace background and never dims
  content, badges or navigation outlines),
  `.nav_selected(bool)` (a hollow accent **border** marking the sidebar-nav cursor on a
  workspace frame — distinct from the filled active wash).
- **Accessors**: `.active_state() -> Signal<bool>` (the wash flag), `.nav_state() -> Signal<bool>` (the nav-cursor outline flag) — bind them to flip
  the look in place without rebuilding the tree. **In a dock you write nothing for the cursor:** for every dock that moves a cursor
  (`keyboard_navigable`), heca lights the one whose `.key(..)` the cursor is on and darkens the
  rest (`heca_grid_ui::select_key_in_scope`, by key, inside that dock only).

> **The grip is the frame's handle.** A frame made draggable (`.draggable_as(..)`) is picked up by
> its grip and nowhere else, so the title row still folds on a click and the body keeps its own
> presses (`DragExt::drag_by_handle` / `drag_handle`, which any widget can use the same way). A frame
> that is not draggable leaves the grip doing nothing — it never reaches past the frame to pick up
> what holds it. A whole **dock** is moved by the host, not by a frame: the seat heca puts round every
> dock is dragged with the window's move key, the same key that drags a pane.
>
> In heca the grip shows on each workspace row: the row is `draggable_as("workspace")` and
> `accepts_beside(["workspace"])`, so dragging it by the grip and dropping it before or after another
> row sends `move_workspace` — the action `Shift+k`/`Shift+j` in the dock, a key and a script send.

**Native:**

```rust
let mode = signal(RegionMode::Expanded);                 // the host's; its toggle writes it
let files = DockFrame::new("EXPLORER")
    .rail(mode, Glyph::FolderOpen)
    .header_actions(Badge::accent("3"))
    .child(ItemGroup::new("src").child(Row::new().variant(RowVariant::List).child(Label::new("main.rs"))));

// A group in a list, title row written by hand; the frame still folds it.
let team = DockFrame::new("Development")
    .variant(DockFrameVariant::Section)
    .header(Flex::row().gap(Spacing::S2).child([
        WidgetModel::new(Icon::new(Glyph::Folder)),
        WidgetModel::new(Label::new("Development").grow(1.0)),
        WidgetModel::new(Label::new("3")),
    ]))
    .child(members);
```

**Declarative** (`WidgetId::DockFrame`):

```rust
ViewNode::new(WidgetId::DockFrame)
    .text("EXPLORER")                                          // the title
    .prop("expanded", PropValue::Bool(true))
    .prop("frameless", PropValue::Bool(false))
    .prop("active", PropValue::Bool(false))                    // the accent wash
    .prop("nav_selected", PropValue::Bool(false))              // the nav-cursor outline
    .prop("variant", PropValue::Text("dock".into()))           // or "section"
    .prop("collapsible", PropValue::Bool(true))
    .prop("grip", PropValue::Bool(true))
    .on("toggle", Intent::new("fold_dock"))                    // fires with args {"expanded": …}
    .child(ViewNode::new(WidgetId::Badge)
        .text("3")
        .prop("slot", PropValue::Text("header_actions".into())))     // ← the header-actions slot
    .child(ViewNode::new(WidgetId::Row).child(ViewNode::new(WidgetId::Label).text("main.rs")));   // ← no slot ⇒ body (the default)
```

- **Props**: `text` (title), `expanded` (Bool, default `true`), `frameless`, `active`,
  `nav_selected`, `collapsible`, `grip` (Bool), `variant` (`"dock"` | `"section"`). The typed SDK
  has the same setters (`.variant(ViewDockFrameVariant::Section)`, `.collapsible(false)`, …).
- **Event**: `toggle` — carries the new state in `args["expanded"]`.
- **Slots** (see [Named child slots](#named-child-slots-the-slot-prop)): `header` (a title row of
  the plugin's own), `header_actions` (the slot at the right of the title row), `leading` (the part
  before the title).
  The **body is the default slot**, so an unslotted child is body content; an unknown slot name falls
  back to the body and is debug-logged.
- **`.rail(..)` is host-only** — it binds a host-owned `Signal<RegionMode>`, and static serializable
  data does not carry a Rust signal. This binding stays inside the host; the widget itself is
  available to descriptions. Shared rail-state binding remains an adapter gap in T398.

<!-- props:DockFrame — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(title)` | A new expanded frame titled `title`. Add body content with `.child(...)` and header controls with `.header_actions(...)`. |
| `.variant(variant)` | How the title row is laid out (`DockFrameVariant`): `Dock` (the default) or `Section` for a group in a list — title first, chevron at the end. The body is the same in both. |
| `.header(c)` | A title row written by the caller — any widget, composed as it likes, in the title's place: the variant still puts the grip and the chevron round it, and the frame still owns folding — a click on the row folds the body. |
| `.collapsible(collapsible)` | Whether the header folds the body (default `true`). `false`: no chevron, the body stays open and a click on the header folds nothing. |
| `.grip(grip)` | Whether a `Dock`'s title row shows the grip (default `true`). A `Section` has none. |
| `.grip_glyph(glyph)` | The glyph the grip shows (default `⠿`, the reorder handle every reorderable list shares). Set one only for a handle that genuinely means something else: |
| `.title_size(size)` | The size of the title row alone — its text, its padding and everything in `header_actions`; fixed, or a value that changes. The body keeps its own size. |
| `.frameless(frameless)` | Drop the corner-bracket frame (and tighten the content inset) — fixed, or a value that changes. Use when the dock is hosted inside an already-framed container — e.g. a sidebar shell. |
| `.open(open)` | Whether it is open — the caller's value (React's controlled value; HTML `<details open>`). A `Signal<bool>` is shared both ways: a fold writes it. |
| `.default_open(open)` | Whether it starts open, then its own (React's `defaultValue`): a fold folds it, and `on_change` hears each one. Without either builder it starts open. |
| `.on_toggle(intent)` | The action a fold sends, for an open state an action owns (a workspace folded through its action, so keys and scripts fold it the same way). |
| `.header_actions(c)` | The Dock's own affordances at the right of the title row — a search field, a count. Controls keep their own input and focus; clicking one does not fold the dock. Given again, it replaces what was there. |
| `.fold_hint_tone(tone)` | What the fold control's letter means, for the theme to colour. |
| `.current(active)` | Mark the frame active (the current one). A state background is painted only when the theme enables `active_wash_alpha`; it is off by default. Defaults to inactive. |
| `.previous(on)` | Mark this frame as the workspace a back-and-forth binding would return to (`prefix+Shift+l`). The faintest wash of the selection colour, under the active one, so a frame that is both reads as active. |
| `.nav_selected(on)` | Mark the frame as the sidebar-nav cursor — a hollow accent border, shown distinctly from the active wash. Defaults to off. |
| `.rail(mode, glyph)` | Make the frame rail-aware: while the hosting region's `RegionMode` is `RegionMode::CollapsedRail`, it shows `glyph` (a centred `Icon`) instead of its title row and body. |

<!-- /props:DockFrame -->

### ChromeRegion

The typed described counterpart is `heca_view::build::ChromeRegion`: `new()` / `vertical()`
or `horizontal()`, followed by `.child(...)`. Its `mode(ViewRegionMode)`, `expanded_size(...)`
and `rail_size(...)` reach the native widget. Rust signals remain inside the host.


The generic, oriented **chrome shell** that hosts Docks — one widget for all four regions
(left/right sidebars = vertical; top/bottom bars = horizontal). A dumb, mode-aware container: it
stacks `DockFrame`s and sizes itself to its mode; it owns **no** tree/workspace/drag semantics.
It follows a [`RegionMode`](#chromeregion) the host keeps; the host's toggle action writes it.

- **Construct**: `ChromeRegion::vertical()` / `::horizontal()`. Add docks with `.dock(...)`.
- **Builders**: `.expanded_size(px)`, `.rail_size(px)`, `.mode(..)` — a `RegionMode`, or the
  host's `Signal<RegionMode>`, followed in place; the host hands the same signal to its rail-aware
  docks (`DockFrame::rail(mode, glyph)`).
- **`RegionMode`**: `Expanded`, `CollapsedRail` (thin icon rail), `Hidden` (`display: none`). The
  library supports all three; **the heca app currently uses only `Expanded` and `Hidden`** (the collapsed rail was dropped — see [`chrome-and-ui.md` § 2.5](chrome-and-ui.md#25-chromeregion--sidebar-shell-generic-all-4-regions) and the planner, phase P083(F003)).

```rust
let mode = signal(RegionMode::Expanded);
let sidebar = ChromeRegion::vertical().mode(mode).expanded_size(320.0).rail_size(64.0)
    .dock(explorer).dock(source_control);
mode.set(RegionMode::CollapsedRail);   // the host's toggle action, from a key / RPC
```

<!-- props:ChromeRegion — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `vertical()` | A vertical region — a left/right sidebar. Stacks Docks top-to-bottom; collapse shrinks its width. |
| `horizontal()` | A horizontal region — a top/bottom bar. Stacks Docks left-to-right; collapse shrinks its height. |
| `.mode(mode)` | How the region shows — a `RegionMode`, or the host's signal of one, followed in place: the host hands the same signal to the region's rail-aware docks (`DockFrame::rail`), and its toggle action writes it. |
| `.expanded_size(px)` | Expanded extent along the collapsing axis (sidebar width / bar height, px). Unset, the theme's `widgets.chrome_region.default_expanded`. |
| `.rail_size(px)` | Collapsed icon-rail extent along the collapsing axis (px). Unset, the theme's `widgets.chrome_region.default_rail`. |
| `.dock(c)` | Host a Dock (typically a `DockFrame`). |

<!-- /props:ChromeRegion -->

### RailCell

A focusable **square icon cell** — the per-item unit a *list* Dock (workspaces / panes) shows
when collapsed to a rail, so every pane stays visible and addressable (vs a tool Dock folding to
one icon). Centers one `Icon`; active = accent tint + same-hue border + glow; hover/press flash;
focus ring. It wears a move/swap/select pick letter with nothing written, because its click
makes it actionable — see [`.hintable`](#hintable-and-being-pickable).

**At rest it publishes a content glow so its bare glyph still haloes.** The cell draws no surface
at rest — the bare icon *is* the resting look — so there is nothing to carry the halo every
bordered surface gets. It cannot style its child either (children are `impl Component`), so it
publishes a glow via `PaintCx::with_content_glow` and the [`Icon`](#icon) pulls it, the same
publish/pull mechanism [content color](#scene--drawcommand--paintcx-for-building-widgets) uses.
Hover and active already have their own lit chrome, so they do not double it, and the glyph keeps
ownership of the halo's *reach* — only it knows how big it is.

> **Not currently mounted in the app.** The heca sidebar collapsed rail was dropped
> (a region is Expanded ⇄ Hidden), so nothing in the app builds `RailCell`s today. It remains a
> supported library widget, reserved for a future generic Provider icon rail — see
> the planner, phase P083(F003) and [`chrome-and-ui.md` § 2.5](chrome-and-ui.md#25-chromeregion--sidebar-shell-generic-all-4-regions). If a future rail needs
> a `name`/`number` cell (a short text label instead of a glyph) or a `nav_selected` cursor state,
> those are additions to make then.

- **Construct**: `RailCell::new(Icon)`.
- **Builders**: `.cell_size(px)`, `.current(bool)`, `.on_click(|ev| ..)` / `.on_press(Intent)`.
- **Accessors**: `.state() -> Signal<bool>` (active/selected).

```rust
RailCell::new(Icon::new(Glyph::Terminal).color(theme.success).size(22.0))
    .cell_size(44.0).current(true).on_click(move |_| focus_pane(i));

// The child needs no `.glow(true)`: at rest the cell publishes one and the icon
// inherits it. Setting it explicitly would light the glyph in hover/active too,
// where the cell's own chrome is already lit.
RailCell::new(Icon::new(Glyph::Terminal).size(22.0)).on_click(move |_| focus_pane(i));
```

**Declarative (`ViewNode`).** `WidgetId::RailCell`, prop `icon` (a Glyph **name**) + `size`,
event `press`. The resting halo needs no prop — it comes from the cell.

```rust
ViewNode::new(WidgetId::RailCell)
    .prop("icon", PropValue::Glyph("terminal".into()))
    .on_press(Intent::new("focus_pane").arg("pane_id", PropValue::Int(id)));
```

<!-- props:RailCell — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(icon)` | A new cell wrapping `icon`, centered in a square. Make it clickable/keyboard-activatable with `on_click`. |
| `.cell_size(px)` | Square cell extent in logical px (default 40). |
| `.current(active)` | Set the active (selected/current) state. |

<!-- /props:RailCell -->

### KeyHint

> 📖 **When to reach for this, and when not:**
> [`hint-architecture.md` § 5a — Which one do I reach for](hint-architecture.md). `KeyHint` is only
> for a **region that is not a widget you can put a builder on**. A widget says its own pick with
> `.on_hint(..)`; wrapping one that could declare for itself puts two targets where you wrote one
> thing, and a picker letters both.

> **From a plugin:** the leader/pick overlay is **host-owned and universal**. A described node with
> a `press` intent is reachable by `prefix+/` with nothing written, and a node that wants a pick to
> mean something *else* binds `hint` (see the declarative example below). Likewise a **context
> menu** is a host-owned dropdown the plugin declares with `.context_menu(…)`, not a nested widget.
> See **[plugins.md](plugins.md)** → §0 and "Menus and keyboard hints".

A **transparent wrapper that carries a hint letter on behalf of a region** — a group of widgets, or
something that is not a widget you can put a builder on. It is transparent to focus, layout and
events (the wrapped widget stays clickable and focusable); it only adds a declaration.

> ⚠️ **It no longer draws the letter, and it is no longer how a widget becomes pickable.** Reach
> for it only when there is nothing to hang a declaration on.

**What replaced it, and why.** Two rules used to live here and now live in the framework:

1. **Drawing.** Only `KeyHint::paint` knew how to draw a keycap, so a widget got one by being
   wrapped. The drawing moved into `component::paint_child`, which every container already funnels
   its children through, so **any** widget carrying a letter shows it — a plugin's included. The four
   placement knobs moved with it, onto `Base::hint_style`.
2. **Being pickable.** It used to say *"being pickable is something you opt a region into, so
   `Label::on_hint` is a method that never has to exist."* That is no longer true. **Anything you can
   act on wears a letter with nothing declared** — see [`.hintable`](#hintable-and-being-pickable) —
   and `on_hint` is the *override*, for a region that answers a pick differently from a click.

The slot itself is universal — `Base::hint` — so the framework's collector stays one uniform walk
with no downcasting.

- **Construct**: `KeyHint::new(child)` — a widget or a subtree built
  dynamically — a `realize`d `ViewNode` tree, or a chrome provider's render seam — where the concrete
  widget type is not known at the call site 
- **Builders**: `.hint(Signal<Option<String>>)`, `.placement(HintPlacement)`
  (`TopCenter` for compact square targets | `Center` for large panes | `CenterRight`
  for wide list rows — keycap pinned to the right edge | `TopRight` for tall targets like a
  workspace dock — right-aligned but anchored to the top edge, pair with `.offset_y` to land
  on the header row | `TopLeft` for a large target whose picture the letter must stay clear of —
  a card in the exposé, a content pane — pinned just inside the top-left and centred within a
  shallow band from the top edge, so it lands on the card's top line rather than floating in the
  middle of it | `TopLeftCorner` for a run of text on one line — a link in a terminal — exactly on
  its first character, at the picker's own letter size, never moved beside a short target),
  `.size(px)`, `.color(Color)` (override the keycap tint — default theme `accent`; lets a
  host distinguish target *kinds*, e.g. workspace picks tinted `warning` vs pane picks),
  `.offset_y(px)` (nudge the cap down after placement — e.g. drop a `TopCenter` cap onto a
  tall target's header row). The wrapper is **transparent to a stretching parent**: a wide
  child row fills its column instead of shrinking to content width.

  > ⚠️ **Those four are on every widget too**, as `.hint_placement`, `.hint_size`, `.hint_color`
  > and `.hint_offset_y` (plus `.hint_outside(bool)`, which only the widget form has: the letter
  > beside the widget, never over it — see the `hint_outside` row below — and `.hint_anchor(area)`,
  > which places the letter against a named part, a dock's header row) — the slot they write
  > (`Base::hint_style`) was always universal, and now
  > the way to set it is. **Prefer them; wrap only when there is no widget to declare on.** The
  > wrapper's four delegate to them, so there is one writer per field rather than two that drift.
  > This is the same move the tooltip made, for the same reason: wrapping is impossible on a widget
  > a typed container holds, so a grouped button could not move its own letter at all.
  **`on_hint` is no longer here** — it is
  [`HintExt::on_hint`](#what-every-widget-gets), on every widget, so the two
  facts about a target (who it is, and what picking it does) stop living on two different nodes.
  A `KeyHint::new(row).on_hint(…)` call reads exactly the same; what changed is that a widget which
  can carry the declaration itself no longer has to be wrapped to say what a pick does to it.

**Native:**

```rust
let pick = signal(None);
let cell = KeyHint::new(RailCell::new(icon).on_click(|_| { /* … */ }))
    .hint(pick)
    .placement(HintPlacement::Center)
    // A pick is not a click: this row activates and leaves on a click, and stays put on a hint.
    .on_hint(move || emit(hint_intent.clone()));
// during a pick the host sets pick.set(Some("a".into())); clears it on exit
```

**Declarative** — there is no `KeyHint` node, because a description does not draw the letter: the
host does. A described node says *what a pick does* and *where the letter goes*, and `realize` writes
both into the same slots a native widget uses:

```rust
use heca_view::build::*;
use heca_view::ViewHintPlacement;

Row::new()
    .on_press(Intent::new("docker.select").arg("id", id))   // click: go there
    .on_hint(Intent::new("docker.reveal").arg("id", id))    // pick: look at it, stay
    .hint_placement(ViewHintPlacement::CenterRight)         // a wide row: cap on the right
    .child(Label::new(name))
```

Bind neither and the node is not a pick target; bind only `press` and a pick does what a click does.

| prop | type | default | what it does |
| --- | --- | --- | --- |
| `hint_placement` | `"top_center"` \| `"center"` \| `"center_right"` \| `"top_right"` \| `"top_left"` \| `"top_left_corner"` | `"top_center"` | where the cap sits over the node. |
| `hint_size` | number | *(from the font)* | cap font size in logical px. An integer is accepted as well as a fraction. |
| `hint_color` | colour **token name** | `accent` | cap tint, glow included. A token, never a hex literal, so it follows a theme change. |
| `hint_tone` | `"accent"` \| `"muted"` \| `"warning"` \| `"success"` \| `"danger"` | `accent` | **what the cap means**, left for the theme to colour. `muted` is a structural control — fold this, close that — rather than somewhere to navigate. Prefer it over `hint_color`: a widget composing itself has no theme at build time to take a literal from. |
| `hint_offset_y` | space | `0` | nudge applied after placement; positive moves the cap down. A step (`"2"`) follows the UI font and the zoom. |
| `hint_anchor` | text | — | the named part (`area`) the cap is placed against instead of the whole widget — CSS anchor positioning; a tall dock wears its letter on its header row this way, aligned by the layout. |
| `hint_outside` | bool | unset | `true` puts the cap **beside** the node, never over it (a `"top_left_corner"` cap: above the start, else left, else below, wherever there is room; any other: a caption below, flipped above near the bottom edge); `false` keeps it over the node whatever its size. Unset, the size decides: a node too small to cover gets it beside, anything larger over itself. |

**Placement does not make a node pickable.** Anything actionable already wears a letter with nothing
declared — these only say where it goes, so a node with nothing to act on styles a letter it will
never show.

<!-- props:KeyHint — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(child)` | Wrap `child`. Bind the hint text with `hint`. |
| `.hint(hint)` | Bind the host-owned hint signal. The app sets `Some(letter)` when a pick/jump mode opens (from key or RPC) and clears it on exit. |
| `.placement(placement)` | Where the keycap sits over the target (default `HintPlacement::TopCenter`). |
| `.size(px)` | Explicit keycap font size in logical px (overrides the font-derived size). |
| `.color(c)` | Override the keycap color (default: theme `accent`). The glow follows it too. |
| `.offset_y(offset)` | Nudge the keycap down after placement (positive = down) — a step or a theme measure, as `HintExt::hint_offset_y`. Use it to drop a `TopCenter` cap from a tall target's top edge onto its header row. |

<!-- /props:KeyHint -->

#### Which widgets get a letter

**Anything you can act on, wherever it is.** A button is a pick target because it is a button. Put it
in a pane's bar, a sidebar row, a plugin's panel or on its own — same button, same letter, and its
author never has to know which. Declaring a pick is for saying a pick means something *other* than
the click, never for winning back a letter.

**Anything that holds the keyboard, too** — an `Input`, a `Checkbox`, a `Select`, a terminal. A pick
is a press: the picked widget takes the keyboard exactly as a mouse press would give it (or the
region around it, when that region [keeps the keyboard](#focusscope)), and then its click runs.

**Only what is shown.** Every walk over the tree — letters, the pointer, row navigation, drag
targets, the keyboard — asks one question, `Component::is_shown`. A surface that keeps its box while
closed (`Overlay`, `ContextMenu`, `CommandPalette`) answers it from its open state, so a closed one
is gone to all of them at once. A walk that reads `visible` itself is a second answer; ask
`is_shown`.

**One letter per thing, not per layer.** The one case needing care is a wrapper: a node that exists
only to hold one other node. A decorator saying what picking does, around a card that can itself be
activated, is two nodes and one card. So:

- a wrapper and the single node it holds are **one thing** and share one letter — and if either of
  them *declared* a pick, that is the layer the letter runs, because a declaration is precisely the
  statement that a pick is not the click;
- a node holding **more than one** child is a real container, and what is inside it are separate
  things: each keeps its letter, and so does the container if it is a target itself.

A pane holds a bar and its content, so it is a container: the pane keeps its letter and every button
in its bar keeps one too.

**And nothing you cannot see.** Candidacy asks one question with two halves, and a target failing
either is dropped by the collector rather than at the letter — so it does not spend one of the 52:

- **hidden by a clipping ancestor.** Any overlap at all counts as visible, so a row half past a
  sidebar's fold keeps its letter — you can see it, so you can aim at it. Its keycap is drawn whole
  rather than clipped to match, which is the point of lettering a row you can only half see.
- **squeezed to nothing of its own** — laid out with no width, or no height. Such a widget draws
  nothing, so there is nothing to aim at, and the cap would not even land on it: a placement is
  computed from the target's box, so `Center` on a target of zero width puts the keycap half a cap
  to the *left* of it, outside a thing with no inside.

> ⚠️ **A box with no geometry AT ALL has not been laid out yet** — no position and no size, which is
> what every widget's bounds are before the first layout pass. That is *"no answer yet"*, never
> *"invisible"*: a retained tree is rebuilt with zero bounds and laid out afterwards, and judging it
> in between calls every row hidden and takes its letter back. A widget that is genuinely gone is
> hidden or invisible, which the walk already skips.

Both halves are one predicate, asked in both places a letter is decided: by `collect_hints` when it
spends one, and by the offer walk when it hands one over. Two copies would be two answers, and only
one of them is what you see. **Withdrawal is never refused** — a view that was lettered and has
since collapsed still gives the letter back, or the keycap outlives the picker that put it up.

> ⚠️ **The rule this replaced, so it is not reinstated.** A declared hint used to silence mere
> actionability *anywhere* beneath it. That silenced layers, and could not tell a decorator speaking
> for one card from a pane that merely contains buttons — so a button's letter depended on what it
> had been put inside. Every button in a pane's bar had to repeat its own click as a hint, and the
> `⋮` a [`ButtonGroup`](#buttongroup) builds for itself wore no letter at all.

**How the framework uses it** (`heca_grid_ui::hint`): `collect_hints(root)` walks the laid-out tree
and returns every declaration in document order with the rect its letter goes over; `fire_hint(root,
&path)` **delivers the pick as an `Event::Hint`** on the walk every other event uses, answering
`false` when the tree was rebuilt under the letters. A host picker over **one set** collects with
`collect_hints_scoped(root, Some("links"))` (or `collect_hints_by_surface_scoped`) and runs the
pick with the same `fire_hint`: running a pick names the target outright, so its scope does not
refuse it. heca's link letters (`prefix+Shift+o`) are exactly this — each terminal declares its
links with `.hint_scope(["links"]).hint_placement(HintPlacement::TopLeftCorner)`, and the one picker
letters that set.

**Whose target is whose — `collect_hints_by_surface(root)`** (and `collect_hints_by_surface_scoped(root,
scope)` for a picker over one set). A host that puts things on *layers*
needs more than "what can be lettered": it needs to know which surface each target belongs to, so it
can ask that surface what it hides and stop at the one holding the keyboard. This answers it, and
hands back everything needed with it — no host walks the tree a second time:

```rust
for group in collect_hints_by_surface(&root) {
    group.path;      // where the surface is; EMPTY means the page itself
    group.key;       // the surface's own declared key, for a host that looks it up
    group.bounds;    // its laid-out box, for a host that occludes by geometry
    group.targets;   // its targets, each addressed FROM THE ROOT
}
```

Three rules it holds so that nobody re-derives them:

- **Front → back**, which is lexicographic on the path reversed — sibling order is paint order and a
  child is drawn above its parent, so descending path order *is* "nearest the viewer first". Not a
  second ordering to keep in step with the tree's own.
- **The page is the group with no path**, so "page or surface" is answered by structure and never by
  matching a name.
- **A target belongs to the deepest surface enclosing it**, so a menu inside a dialog groups under
  the menu. A host that reads the first step of a path instead is assuming every surface is a direct
  child of the root — true only while whatever seats them keeps making it true.

A surface is any node marked `Base::surface`, which is what seating one sets; an author writes
nothing. Built **on** `collect_hints`, so the candidacy rules live in one place.

**What a surface says about itself, and what it does not have to say:**

```rust
Overlay::new().lock(true).child(my_panel)   // the ONE line an author writes
```

- **`lock`** is a declaration, because nothing in the tree implies it. A map of the
  working area covers every pixel it draws over and still says `false` — seeing the panes through it
  is the point — while a dialog says `true`. `group.lock` hands it back.
- **`holds_keyboard` is read, never declared.** A surface that wants keys holds focus, and every
  layer widget binds its open signal to `Base::focused`, so an open overlay answers `true` by being
  open and a toast stack answers `false` by holding no focus. `Base::captures_keyboard` overrides it
  for a surface the framework cannot read — reach for it almost never.
- Neither is `overlay_occludes`, which is the *geometric* question the pointer asks.

**A declaration can say what it *is*, not only what it runs.** `on_hint` takes a closure or a
`Hint` — `Hint::of(intent, run)` — carrying the `Intent` the act names. That is what lets a host ask
its own policy about a candidate *before* spending a letter on it: `hint_intent(root, &path)` hands
the declaration back and the library takes no view. heca uses it for one rule in one place — a pick
whose action the current focus domain would refuse is dropped from the candidate list, so
`prefix+/` stops lettering panes you cannot focus while a pane is floating. A plain closure has
nothing to ask about and is always offered. **Nothing is
registered** — a target is addressed by its path for exactly as long as the letters are up, so there
is no allocator to keep in step with three rebuild cadences and nothing to un-register. This
replaced an opaque `HintTargetId` the host mapped back to a `pub(crate)` enum, which a plugin could
not construct.

#### Standalone keycap — `paint_keycap` / `keycap_size` / `KeycapVariant`

The keycap chip is factored out of `KeyHint` so it can be stamped directly into a
scene over targets that are **not** widgets (terminal hyperlink spans, via the host's
overlay pass) or reused by other overlays (the **context-menu** quick-pick). This is the
**single source** for the chip metric + visual — never re-derive keycap padding/sizing.

- `keycap_size(font: f32, text: &str) -> Size` — the exact chip size `KeyHint` uses.
- `paint_keycap(cx, cap, text, font, color: Option<Color>, variant: KeycapVariant)` —
  paints the chip: opaque glowing base + accent tint + centered dark glyph. `color`
  overrides the theme `accent` (fill + glow); the caller picks a **variant**, the
  primitive owns all styling (theme tokens only, no hardcoded values):
  - `KeycapVariant::Filled` — solid glowing chip. The default hint/pick look stamped
    over arbitrary content, where it must stay legible against whatever is beneath it.
  - `KeycapVariant::Bordered` — an **outline-only** chip: **no fill** (empty interior) + a
    **full-strength accent border** (the `color`/`accent` at full alpha, so it reads as the theme
    accent, not a washed tint), **no glow**, accent glyph. Matches the showcase KeyHint (which has
    no background). For keycaps on an already-dark, host-owned surface (e.g. the
    [ContextMenu](#menus--menuitem-menu-contextmenu) quick-pick inside the menu panel). The [ContextMenu](#menus--menuitem-menu-contextmenu)
    draws its letter at a **sub-font scale** so the chip stays compact.

```rust
let cap = Rectangle::new(Point::new(x, y), keycap_size(font, "a"));
paint_keycap(cx, cap, "a", font, None, KeycapVariant::Filled);   // over content
paint_keycap(cx, cap, "a", font, Some(accent), KeycapVariant::Bordered); // on a panel
```

**Plugins** never call this directly — a described node with a `press` (or `hint`) intent is a pick
target and the host stamps the keycap for it.

### KeyHintGroup

> 📖 **How to use it, and the mistakes it invites:**
> [`hint-architecture.md` § 5a — Which one do I reach for](hint-architecture.md). Its children
> declare their own picks — **do not wrap them in `KeyHint`**.

A **picker you can declare**, over a subtree you choose. [`KeyHint`](#keyhint) carries one region's
declaration; this opens a picker over *many*: while open it letters every target beneath it, holds
the keyboard, and runs the one whose letter you type.

**Why it is a widget and not a host facility.** It used to be host-only, which made the picker a
shipped feature nobody outside the app could have — a plugin could contribute *targets* to heca's
picker and never own one. Nothing about it needed the host: a widget can hold focus, and a focused
widget gets the keys. So the whole picker is (1) walk my own descendants for targets, (2) hand each
one a letter — `Base::hint_label`, which the declaring widget **draws itself**, (3) hold focus while
open and fire on the next typed character.

The host keeps exactly one thing, because only it can answer it: **which surfaces are eligible** when
the picker's scope is the whole screen. `prefix+/` is this widget's behaviour at screen scope with
that filter applied; a plugin's is the same behaviour scoped to its own panel.

- **Construct**: `KeyHintGroup::new(child)` — a widget or a
  subtree built dynamically 
- **Builders**:
  - `.open("mypanel.pick")` — **the action that opens it**, and the whole of what a picker costs
    its author. The widget owns its open state, holds the keyboard while it is up, and declares the
    name; config binds the key to that name (`[[keys.surface]]`), RPC and plugins call it by name.
    This is the [one `.open(..)` every surface takes](#opening-and-closing-a-surface--open).
  - `.open(Signal<bool>)` — the same builder given **your** state instead, for when something *other*
    than one action opens the picker: it is open exactly while the signal is `true`, and writes it
    `false` when it closes. Either way the group holds focus while open — holding focus *is* taking
    the keyboard, so there is no gate to write and nothing to decline.
  - `.letters(impl IntoIterator<Item = char>)` — **the letters this picker hands out, in order.**
    Defaults to `DEFAULT_LETTERS`. Host-only (an app's choice of alphabet, not data a described tree
    carries).
  - `.scope("close")` — **which set of targets it letters.** Unset means the ordinary set:
    everything beneath it that named no scope, which is how every picker behaved before this
    existed. See **[Two verbs over one tree](#two-verbs-over-one-tree)** below.
- **Accessors**: `.is_open() -> bool`.
- **Dismissal** comes from `[keys.widgets]`, so the widget names no key of its own.
- **Letters are claimed in capture**, before the subtree sees them: the regions a picker covers
  commonly answer typed characters themselves — the exposé's cards take `x`, `r`, `d` — and while it
  is open those letters are the picker's.
- A group **does not letter itself**, so a group nested in another is a target of the outer one only
  through its children.

**`DEFAULT_LETTERS`** — the shared alphabet, `pub` from `heca_grid_ui::widgets`:

```
asdfghjklbceimnopqrtuvwxyzASDFGHJKLBCEIMNOPQRTUVWXYZ
```

**Home row first**, so the targets a picker finds first get the keys your fingers rest on; lower case
before capitals because they are one keystroke on every layout. **One letter per pick, always, and 52
is the cap** — past the end of the sequence a target simply gets no letter. Two-key sequences were
raised and refused — one letter, always, and 52 is the cap: anything needing more than 52 at once is a picker covering too much, and the answer is a
smaller picker, never a longer keystroke.

The app reads the same constant, so `prefix+/`, the pane / column / workspace / dock picks and a
widget picker all spend letters in the same order.

**Native:**

```rust
let picker = KeyHintGroup::new(
    Flex::column()
        .child(Row::new().variant(RowVariant::List).child(Label::new("one")).on_click(|_| choose(1)))
        .child(Row::new().variant(RowVariant::List).child(Label::new("two")).on_click(|_| choose(2))),
)
.open("mypanel.pick")              // config binds the key to this name
.letters("asdfghjkl".chars());     // optional — home row only, for a small panel
```

Note neither item declares anything to be pickable: both are actionable, so both wear a letter — see
[`.hintable`](#hintable-and-being-pickable).

**Declarative** — a described tree opens a picker over its own subtree the same way, and binds the
key through `[[keys.surface]]` on the name it declares:

```json
{ "kind": "KeyHintGroup",
  "props": { "open": "mypanel.pick" },
  "children": [
    { "kind": "Row", "events": { "hint": { "action": "docker.restart", "args": { "id": { "text": "web" } } } } }
  ] }
```

```toml
[[keys.surface]]
name = "mypanel"
pick = "s"          # → mypanel.pick
```

That is the whole of it: a string in the plugin's own tree and a key in the user's own config. No
registry, no id to hold, no signal and no closure — which is why the picker is the *same* widget the
exposé uses and not a cut-down copy of it.

**Any node can declare a verb**, not just a picker: `on_action(name, intent)` is on the SDK's shared
builder trait, because `EventExt::on_action` is on every widget natively. A described surface
therefore owns verbs of its own instead of borrowing ones the app compiled in, and whichever node on
screen declares the name is the one that runs — so a verb whose surface is not up resolves to
nothing. A verb whose intent names *itself* is refused at realize time: it would resolve back to the
same widget and re-post itself forever.


<a id="two-verbs-over-one-tree"></a>

<!-- props:KeyHintGroup — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(child)` | Wrap `child`. Say what opens it with `open`. |
| `.open(by)` | What opens this picker — your `Signal<bool>`, or the name of the action that opens it: |
| `.letters(letters)` | — |
| `.scope(scope)` | Which scope this picker letters. Unset — the default — means the ordinary set: every target that named no scope, which is how every picker that exists today behaves. |

<!-- /props:KeyHintGroup -->
#### Two verbs over one tree — `hint_scope` and `KeyHintGroup::scope`

One surface can mean more than one thing by a letter. A map of cards means *go there*; the ⊠ on each
card means *remove that*. A single picker over both hands out twice the letters, and half of them
delete what you meant to jump to.

So a **target** names the sets it answers to, and a **picker** names the set it letters:

```rust
// the cards — no scope, so the ordinary picker gets them
Row::new().on_hint(go_to(id))
// the ⊠ — only a picker that asked for "close"
IconButton::new(Icon::new(Glyph::X)).on_hint(remove(id)).hint_scope(["close"])

KeyHintGroup::new(cards).open("map.jump")                  // letters the cards
KeyHintGroup::new(cards).open("map.close").scope("close")  // letters the ⊠s
```

Described, the same thing:

```json
{ "kind": "KeyHintGroup", "props": { "open": "map.close", "scope": "close" },
  "children": [ { "kind": "IconButton",
                  "props": { "hint_scope": ["close"] },
                  "events": { "hint": { "action": "card.remove" } } } ] }
```

**The four rules, and each is held by a test:**

| rule | why |
|---|---|
| **Naming a scope takes a target OUT of the ordinary picker** | a ⊠ that deletes something must not wear a letter in the picker you move around with |
| **A picker whose scope matches nothing letters nothing** | fail closed. The other way, a "close" picker that quietly lettered every card would remove what you meant to go to |
| **A picker stops at another picker's subtree** | its children are ordinary targets from *their* picker's point of view, so nothing else keeps them out |
| **A target may name several scopes** | and then belongs to each of those pickers |

⚠️ **Addressing a widget by KEY ignores scopes.** `prefix+q` and "move a pane to a column" name one
target outright (`pane:7`, `col:3`) rather than collecting a set, so there is nothing to filter —
which is what lets a column wear a letter as a *destination* while staying out of `prefix+/`.

### FocusScope

A **generic** transparent wrapper that outlines its child while **the keyboard is anywhere inside
it** — CSS `:focus-within`, read off the tree.

Every focusable *control* already rings itself and answers for its own keys, because it owns its
focus. `FocusScope` is for the other case: when the thing holding keyboard focus is **a whole area** —
a sidebar dock the scroll keys act on, a panel a mode is aimed at — so the focus belongs to the
subtree, not to one widget. The wrapper asks the tree one question, `contains_keyboard(self)`, and
rings while the answer is yes. **There is no flag to set**: the ring reads the tree, and the tree is
where keyboard focus lives, so the ring cannot say "the keys come here" while the keys go elsewhere.

How the keyboard gets there is the ordinary way: Tab, a press on something inside, or the host asking
for the region by name — `heca_grid_ui::focus_scope(root, "name")` (and `release_scope` to take it
back). A region asked for goes back to the control inside that last held the keyboard; one that has
held nothing yet hands it to **the first control inside that takes the keyboard** — a terminal, an
input — like a dialog focusing its first field, so whatever the dock holds answers the next key with
nothing declared. A region built with `.keeps_keyboard(true)` is the exception: it holds the
keyboard itself, always — see the builder below. Those two take a **name string**, which only the host knows (an action, an RPC line), so they
are **for the host**; a plugin that wants its own region focused calls a method on the widget it
built and never passes a name. Keys and intents follow the tree's focus too: an intent **enters the
focused region** and whatever inside owns the capability (a `ScrollRegion`) answers, so a host
sends one semantic intent (say `WidgetIntent::ScrollPageDown`) and only the dock the keyboard is in
hears it.

**A frame can hand its keyboard to a part of itself** — HTML's `<label for>`, on any widget:
`.keyboard_to("content")` (`PresenceExt`). A press or a pick anywhere on the frame that lands on
nothing taking the keyboard gives it to the first thing in the part placed in that area, whatever
the part holds and however deep it sits. That thing wears **no pick letter of its own** — the frame's
reaches it — unless it declared a pick itself. heca's pane hands its keyboard to its content, so a
pane wears one letter and picking it types into the terminal (or editor, or plugin tree) inside; a
terminal placed in a dock is handed nothing and keeps its own letter.

`.focus_fallback(true)` declares the default only when the shown tree has no keyboard owner.
It delegates through `keyboard_to` when present, ignores hidden/disabled content, and never
steals focus from a control, dock or overlay. The default is `false`. Native `PresenceExt` and
declarative `Style` expose the same property; `realize` applies the boolean to every widget kind.
Heca's active pane declares this on its shell so newly attached content has real input focus,
including for feedback suppression, without a simulated click or a terminal-specific fallback.

```rust
// Native: a frame whose header holds no field, and whose body holds whatever types.
Grid::new()
    .template_row("auto 1fr")
    .template_area(["header", "body"])
    .keyboard_to("body")
    .child([header.area("header"), editor.area("body")])

// Declarative — the same setting in a description a plugin or RPC sends. `realize` reads the
// `keyboard_to` prop (a text: the area name) onto the widget, for every kind.
heca_view::build::Grid::new().areas(["header", "body"]).keyboard_to("body")
```

**The pointer is never gated.** Click, drag, hover and wheel reach an unfocused scope exactly as
before: the mouse carries its own target, so it needs no focus to say where it meant — and a click on
an unfocused dock is how you focus it. (`tests/pointer_delivery.rs` holds this to the whole pointer
set, focused and unfocused.)

- **Construct**: `FocusScope::new(child)` — a widget or a
  dynamically built subtree (a `realize`d tree, a provider's render seam). Name it with
  `.scope_key("id")` for the host to find it.
- **Builders**:
  - `.radius(..)` — the corner of the outline, the style builder every widget has (`StyleExt::radius`). Default: the controls' corner (`RadiusToken::CONTROL`).
  - `.color(Color)` — outline colour. Default: `effective_focus_ring()` (the `focus_ring` token, or
    the accent shifted toward `foreground`). Override to mark a *kind* of focus distinctly, the way
    `KeyHint::color` distinguishes kinds of pick target.
  - `.keeps_keyboard(bool)` — **the region holds the keyboard for everything inside it**, for an
    area with its own cursor (heca sets it on every dock whose component moves a cursor). A press or
    a pick on a row inside still clicks the row, but the keyboard goes to the region; taking the
    keyboard into the region never hands it on. So `Enter` acts on the cursor's row, never on the
    row clicked last. Default `false`.
- **Reads (host)**: `contains_keyboard(node)` (is the keyboard inside this subtree),
  `keyboard_area(root)` (the nearest named area around what holds the keyboard — a surface by its
  slot, or a region by its name — which is who answers a key, a menu or an action; it never looks
  through a surface) and `page_scope(root)` (the named region the keyboard is in on the page,
  looking through a dialog above it to where it returns).
- **Rebuilding a part of the tree (host)**: `replace_child(parent, index, new)` puts a freshly
  built subtree in place of a child and **keeps the keyboard in the same region**: when it was
  inside a named region of the old subtree, the region of that name in the new one takes it back
  (through `focus_scope`, so a region that keeps the keyboard holds it itself). A host that rebuilds
  its docks — heca's chrome on a resize or a workspace switch — calls this, and no dock has to put
  the keyboard back after it. When the keyboard was anywhere else, only the replacement happens.
- **One widget, by identity (host)**: `keyboard_holder(root)` — the focus identity
  (`Base::focus_id`) of the widget holding the keyboard, the browser's `document.activeElement` —
  and `focus_widget_by_id(root, id)`, its `element.focus()`. For a host that remembers a widget by
  identity rather than by a path a rebuild moves: heca keeps each terminal's on-screen node this
  way, so "which terminal has the keyboard" is asked of the window and never kept beside it.
- **Theme**: the outline is [`PaintCx::focus_ring`] — the same primitive every control's ring uses,
  at `focus_border_width`, offset outside the bounds like a CSS `outline`. A theme with
  `show_focus_border = false` hides this one too: whether focus outlines are drawn is the theme's
  decision, uniformly, not each caller's.

```rust
// Wrap an area; it outlines itself whenever the keyboard is inside it.
let framed = FocusScope::new(my_container).scope_key("my-dock");
// The host, from an action:
heca_grid_ui::focus_scope(&mut window_root, "my-dock");
// The host, rebuilding the part that holds the dock: the keyboard stays in "my-dock".
heca_grid_ui::replace_child(&mut window_root, at, rebuilt.into());
```

The typed described counterpart builds the same native wrapper. Its ring reads the realized
live tree and its child receives input through the ordinary dispatcher:

```rust
use heca_view::build::{FocusScope, Input, Style};

let editor = FocusScope::new(Input::new().placeholder("Notes"))
    .keeps_keyboard(false);
```

No per-placement focus registration is required. Heca also wraps mounted docks with a scope
and dock-pick keycap; see [chrome-and-ui.md](chrome-and-ui.md) → chrome keyboard focus.

<!-- props:FocusScope — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(child)` | Wrap `child`; it outlines itself while the keyboard is anywhere inside. |
| `.color(c)` | Override the outline colour (default: the theme's effective focus ring). Lets a host mark a different *kind* of focus distinctly while keeping `FocusScope` itself target-agnostic. |
| `.keeps_keyboard(keeps)` | Keep the keyboard here, never on a control inside — for an area with its own cursor, whose keys (`Enter`, `j`/`k`) act on that cursor. Clicking a row still clicks it; the keys that follow still come to the area. |

<!-- /props:FocusScope -->

### Keyed

A child that is **rebuilt only when its key changes**. Content that comes from state is often built
every frame just to learn that nothing changed; `Keyed` makes that a non-event. The author sums up
what the content *is* in a key. Changing it requests layout on the placed node; an unchanged
key does not run the builder. Pass changing text to its label, not into the shape key.

```rust
let cwd = heca_reactive::signal(String::from("/project"));
let header = Keyed::new();
header.show("location", || Some(Label::new(cwd)));
```

- `.show(key, build) -> bool` — `build` returns the content (`None` shows nothing) and is called only
  on a new key; returns whether it built. The content arrives in the node's own layout pass, so the
  frame that asked also draws it.
- `.texts(Vec<(key, text)>)` — words, written by the `key` of the widget that shows each onto the tree
  already there. They are not part of the key: a changed word moves that word and nothing else.
- **A handle**, like a terminal: `Clone` gives another node for the same content, so the node a tree
  holds and the one its owner keeps agree. A node placed anew holds nothing, so the next `show`
  builds for it — a rebuilt parent gets its child back.
- The [typed described wrapper](#declarative-ui-model-viewnode) takes `content_key` and children;
  its `texts` map remains supported for existing callers.

<!-- props:Keyed — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | Nothing built yet. |

<!-- /props:Keyed -->

### Children that follow a value

`.child(..)` is the one door for children, and it also takes a **list mapped to widgets**: the
container makes a child per item and keeps them in step with the value. A tree is built once and
kept, so children made from data otherwise go stale when the data changes — nothing builds them
again.

```rust
let rooms = signal(vec![Room::new("lobby")]);
Flex::column().gap(Spacing::S2).child(rooms.map(RoomRow::new))

// a list inside a service's window-side value: say where it is
Flex::column().child(shown.map(|view| &view.rooms, RoomRow::new))
```

- `signal.map(make)` on a `Signal<Vec<T>>`, `shown.map(pick, make)` on a `ServiceState` (heca).
  `T: Clone + Eq + Hash`: each item is its own key, and keys are hashed so a list of ten thousand
  follows a change as fast as a list of ten. Items that cannot hash (a float inside) name a key
  with `keyed`. The general form both are built on is `BoundChildren::new(read, make)`,
  where `read` is any function that reads values that change.
- **A list the component may not have** is an `Option`, exactly as an optional widget is:
  `.child(report.map(|signal| signal.map(build_line)))` — `None` attaches nothing. No always-present
  empty signal is needed just to have something to hand over.
- **Which child an item keeps**: with `map`, an item is its own identity. An item equal to one
  already shown keeps that child wherever it moved — focus, hover, its own scroll and state
  included; a gone item loses its child; a new one gets one; an item whose data changed is a new
  item and its child is made again.
- **Keyed: a child per key, made once, that follows its data** — React's `key`, SwiftUI's
  `ForEach(id:)`, Flutter's `Key`, SolidJS's `<For>`. `signal.keyed(key, make)` names each item's
  identity with `key` (a `K: Clone + Eq + Hash`), and `make` builds the child for a new key from its item **as a value that
  changes** (`Signal<T>`). When the data of an item changes, the same child stays — its focus,
  scroll, hover and own state — and follows the new data through its builders; a new key mounts a
  child, a gone key unmounts its child (`on_mount` / `on_unmount` fire), and the children follow
  the list's order. The general form is `BoundChildren::keyed(read, key, make)`.
  The container owns the list subscription from `.child(..)` until drop. A child's `on_unmount`
  can still read its item; later source changes do not wake a discarded container.
  **A child with an arrival and an exit of its own plays them** (React's `TransitionGroup`, Flutter's
  `AnimatedList`): one that arrives after the list was first filled comes in; one whose key leaves
  closes where it stands and goes once its exit has played — a `ToastStack`'s cards are this list.
  **`make` binds to the value it is handed, it never reads it once**: a kept child is never made
  again, so `Label::new(move || column.get().title)` follows its item while
  `Label::new(column.get_untracked().title)` shows the first title for ever.
  ```rust
  let columns = signal(vec![Column { id: 3, width: 0.5 }]);
  Flex::row().child(columns.keyed(
      |column| column.id,
      |column| Card::new("").width(move || Length::Percent(column.get().width)),
  ))
  ```
- The children sit **directly in the container**, in the place `.child(..)` was called — between the
  children written before and after it — so a `Flex` gap, a `Grid` track and a hint letter treat them
  like any other child.
- The frame after the value changes shows it: the container asks for its own layout pass. **An
  event does not wait for that frame**: the router puts every followed range in step before it
  delivers anything, so a key typed right after a value changed reaches the children that value
  describes.
- **A part that exists only while something is true** is the same door with a list of at most one
  item — React's `{open && <Panel/>}`:
  ```rust
  base.child(BoundChildren::new(
      move || if open.get() { vec![()] } else { Vec::new() },
      move |_| panel(),
  ))
  ```
  The part is built when the value turns true and dropped when it turns false, so it is handed
  nothing to tell it whether it is shown. What must survive the part going away belongs to
  whoever holds the value. Building it again costs what building it costs — every label is
  measured again — so a large part that opens often (a palette) is better built once and shown
  by its `open` instead.
- Host-only: it holds closures and reads signals, which a described tree cannot carry. A plugin's
  counterpart is per-mount values (F003/T360).

### Props — new facts for a widget that is already there

A parent that holds a child across frames hands it new facts instead of rebuilding it. The child
says what it takes, typed to the model it understands, and gets its own `Base` so it can place and
reconcile its own children from what it is handed:

```rust
let workspace = Flex::column().overflow(Overflow::Clip)
    .on_props(|model: &WorkspaceModel, base| { /* place base.children from model */ });
// each frame, from whoever owns it:
let took = workspace.set_props(&model);   // false = wrong type, or the widget takes none
```

- `.on_props::<T>(|props, base| ..)` — declare the props `T` this widget takes. One handler; the
  last declared wins.
- `Component::set_props(&dyn Any) -> bool` — hand it a value. A value of another type, or a widget
  with no handler, is **refused** (`false`), never a silent no-op; report it.
- `reconcile_keyed(&mut base, &[(name, version)], build)` — what a handler reconciles its keyed
  children with: a child still wanted at the same version is kept as it is; one built from another
  version is built afresh. The child carries its version (`Base::built_from`), so the parent keeps
  no table of what each was built from.
- `.overflow(..)` — CSS `overflow` on any widget, in its style (a description writes
  `"overflow": "clip"`). `Overflow::Clip`: what it holds is not drawn, hit or lettered past its
  edge, and its children size as usual (a chip whose segments shrink); as an item it keeps its
  content as its minimum. `Overflow::Hidden`: cut the same way, a scroll container moved by code
  and never by the user — its content keeps its own size, and as a flex item it has no content
  minimum (a dot strip; a dialog's body). `Overflow::Scroll`: the same, moved by the user (a
  viewport). A placed child (`at_rect`,
  `fill_parent`) is out of the flow and keeps the rect it names either way. With a `.radius(..)` the cut has round
  corners, and content the host draws itself (a terminal, an image) follows them too. The framework
  applies the cut to each child as it draws it, so it holds however a widget draws its children,
  and the picture of a dragged widget is cut where the picture is. A widget whose cut is not its
  box says so in `Component::children_clip` (a scroll area keeps its scrollbar lane clear).

### Cursor — what the pointer looks like over a widget

A widget says what the cursor is while the pointer is over it (CSS `cursor`); the tree answers:

```rust
Flex::row().cursor(Cursor::Pointer)               // a link-like area
let cursor = cursor_at(&window_root, point);      // what the pointer is over, right now
```

- `.cursor(Cursor)` — `Default`, `Pointer`, `Grab`, `Grabbing`, `Text`, `ResizeHorizontal`,
  `ResizeVertical`.
- `cursor_at(root, point)` — `Grabbing` while a drag is in flight; otherwise the **nearest** widget
  on the way up from what the hit test finds that declared one; a widget that can be dragged and
  declared nothing is `Grab`; anything else is `Default`.
- A widget whose cursor depends on **where** the pointer is (a link inside a terminal) implements
  `Component::cursor_over(point)` instead; it wins over the declared cursor, nearer widgets win
  over farther.
- The host turns the answer into its window's icon, once, after each move. It keeps no list of what
  is draggable, resizable or a link.

### Tooltip

The deepest hovered widget with a non-empty tooltip takes priority over its
ancestors. A field's full value therefore wins over general help on its row;
moving to another part of the row restores that row's tooltip.

**A tooltip is a property of a widget, not a box around it.** Every widget takes one, on the same
terms, with one builder:

```rust
Button::from("Close").icon(Glyph::Minus).tooltip("Close the pane")
IconButton::new(Icon::new(Glyph::Gear)).tooltip("Settings").tooltip_side(TooltipSide::Bottom)
```

The framework owns everything behind it. The reveal is timed from the hover clock the **pointer
router already keeps** (`PointerState::hovered_for`), and the bubble is drawn in `paint_child` — the
one place every widget passes through — beside the hint letter and the drag feedback. Those three
are the same kind of thing: something the framework draws *over* any widget from state it already
has, so **no widget opts in and no host paints on their behalf**.

| builder | what it does |
| --- | --- |
| `.tooltip(..)` | what this widget says on hover — **words** (they wrap and keep their line breaks: `"zsh\npane-1"` is two lines), a **`Signal<String>`** or **`Memo<String>`** the bubble follows live without the widget being rebuilt, or a **whole widget** (a segmented `Tag`, a row of parts). One door: `impl IntoTip`, which takes an `Option` of any of these too (`None` = no tooltip, the widget left as it was). Unset = it says nothing, and costs nothing. |
| `.tooltip_side(TooltipSide)` | which side to prefer (`Top` default). Flipped automatically when there is no room, so it is a preference, not a placement. No-op with no tooltip declared. |
| `.tooltip_delay(seconds)` | a rest of its own, for a real exception — it no longer follows the default. No-op with no tooltip declared. |
| `.tooltip_quick(true)` | half of the default rest — a name instead of a number, for a tip the reader goes to the pointer for. No-op with no tooltip declared. In a described tree: `.prop("tooltip_quick", PropValue::Bool(true))`. |

All of them are on `TooltipExt`, so they apply to **every** widget — and `tooltip` (with words),
`tooltip_side`, `tooltip_delay` and `tooltip_quick` have the described spellings below. A signal or a
widget as the content is native-only: a description carries words.

**One default rest for the whole app.** How long the pointer must rest is set once by the host —
`heca_grid_ui::widgets::tooltip::set_default_delay(timing)` (`"500ms"` until it is called); heca sets
it from the user's `[appearance] tooltip_delay`, at start and on reload. A quick tip waits
`QUICK_SHARE` (half) of it — a share, so a shorter default shortens it too. Every tooltip that did not ask
for its own rest reads it when the pointer rests, so a changed setting reaches tooltips already
built. No caller passes a delay.

**Cut text offers itself — nothing to write.** A [`Label`](#label) that has to cut its text (an
ellipsis, or a wrapped label that ran out of lines) offers the whole text on hover, after the quick
rest, and stops as soon as the text fits. A [`Tag`](#tag) segment that the chip's edge cuts off does
the same, and so does a [`Button`](#button) showing only its icon (`.icon_only(true)`, or a
[`ButtonGroup`](#buttongroup) out of room): it says its words on hover while they are not on screen,
and nothing once they are back. So **do not** write `.tooltip(same_text)` on a label "in case it is cut": it would show
even when nothing is cut. A tooltip written by hand **always wins** — on the label itself, or on any
widget holding it (a row's details are not covered by the label's own text).

```rust
Button::from("Close").tooltip("Close the pane");                        // words
Label::new(name).tooltip(title);                                       // a Signal<String>, followed live
row.tooltip(Tag::new(program).segment_text(model).segment_text(folder)); // a widget
```

**The bubble is widgets, laid out by the engine**: a panel (the overlay family's own surface, see
below) holding the content, padded with steps of the theme's rhythm. Words are a wrapping `Label`
that keeps their line breaks. Nothing in it is measured by hand, so whatever it holds fits.

> **The runtime draws the bubble**, just like a hint letter or drag feedback. No extra pass is
> needed in an application. To inspect it in a headless test, use `heca_grid_ui::testing::scene`.

**The bubble is an [`Overlay`](#overlay)** placed beside the widget (`.beside(rect, side, gap)`),
framed with the accent edge at `tooltip_border`, the theme's glow at `GlowLevel::Thin` and a hover
bubble's shallow shadow (`PanelElevation::Hover`). A long tip wraps inside the window rather than
running off it.

<!-- props:Tooltip — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(child, text)` | Wrap `child`, showing `text` on hover — fixed words, or words that change (a `Signal<String>`, a `Memo<String>`), followed in place. |
| `.side(side)` | Which side of the target to anchor to (default `TooltipSide::Top`). |
| `.delay(delay)` | How long the pointer rests before the bubble appears: a step, a time with its unit, or a theme field (default: the host's `[appearance] tooltip_delay`). |

<!-- /props:Tooltip -->

#### The wrapper — for a region that is not a widget

`Tooltip::new(child, text)` still exists, and is now **implemented in terms of the property**: it is
a transparent wrapper carrying a tip on its own base, so there is one reveal, one placement and one
bubble rather than two that can drift.

Reach for it only when there is no widget to declare the tooltip on. That is exactly the role
[`KeyHint`](#keyhint) kept when the pick declaration moved onto every widget, and it is kept here
for the same reason.

**Why the property had to exist**, beyond the wrapping being noise: a widget held by a **typed**
container cannot be wrapped. [`ButtonGroup`](#buttongroup) takes `Button` children, and
`Tooltip::new(button, …)` is a `Tooltip`, not a `Button` — so under the old design a grouped button
could not carry a tip at all.

The bubble is drawn on the **overlay layer** so it sits above siblings. It captures **no** input —
the widget stays fully interactive (events + focus pass through untouched).

**It hand-rolls neither its placement nor its surface** — both come from the shared authorities,
so a tooltip cannot drift away from the rest of the overlay family:

- **Placement** is [`place_beside`](#overlay), the four-sided authority: the bubble is **centered**
  on the chosen side of the target, **flips** to the opposite side when there's no room
  (`Top`↔`Bottom`, `Left`↔`Right`), and its **cross-axis** is clamped on-screen. Only the cross
  axis clamps — sliding the bubble along the main axis would move it *over* the thing it
  describes, so an unfittable bubble overflows instead.
- **Surface** is [`paint_panel_chrome`](#overlay), the same painter every overlay panel uses.
  So `[appearance] overlay_border_style` (`none | bordered | bracketed`) governs the tooltip's
  edge exactly as it governs a dialog or a dropdown. The tooltip supplies only its own identity:
  the accent edge colour (`interaction.tooltip_border`), a tighter/fainter halo than a panel's,
  and `PanelElevation::Hover` — the shared shadow at a quarter depth, because the full panel
  shadow is larger than a ~30px bubble.

- **Construct the wrapper**: `Tooltip::new(child, text)` — fixed words, or words that change (a
  `Signal<String>`, a `Memo<String>`), followed in place.
- **Wrapper builders**: `.side(TooltipSide)` (`Top` | `Bottom` | `Left` | `Right`, default `Top`),
  `.delay(..)` (how long the pointer rests before the bubble: a step, a time with its unit or a
  theme field; default the host's `[appearance] tooltip_delay`) — the same two values the
  `.tooltip_side` / `.tooltip_delay` builders set on any widget.
- **`TooltipSide` is `BesideSide`** — the same type, re-exported under the name that reads better
  at a call site. There is one four-sided vocabulary, not two.

```rust
Tooltip::new(
    IconButton::new(Icon::new(Glyph::Close).color(theme.danger).size(20.0)).on_click(|_| close()),
    "Close",
).side(TooltipSide::Bottom);
```

**Declarative (`ViewNode`).** There is no `WidgetId::Tooltip`, and there must not be one — for the
same reason the wrapper stopped being the native answer. A tooltip is a **declaration on any node**,
exactly as a [menu](#menus--menuitem-menu-contextmenu) is:

```rust
ViewNode::new(WidgetId::Button)
    .text("Close")
    .prop("tooltip", PropValue::Text("Close the pane".into()))
    .prop("tooltip_side", PropValue::Text("bottom".into()))  // optional, default "top"
    .prop("tooltip_delay", PropValue::Float(0.25))           // optional, default 0.5
```

```rust
// The same, through the typed SDK — universal, like `.key(..)`
Button::from("Close").tooltip("Close the pane").tooltip_side(ViewTooltipSide::Bottom)
```

| prop | type | default | what it does |
| --- | --- | --- | --- |
| `tooltip` | text | *(none)* | what the node says on hover. Absent = it says nothing. |
| `tooltip_side` | `"top"` \| `"bottom"` \| `"left"` \| `"right"` | `"top"` | which side to prefer; flipped when there is no room. Ignored with no `tooltip`. |
| `tooltip_delay` | number | `0.5` | seconds the pointer must rest. An integer is accepted as well as a fraction. Ignored with no `tooltip`. |
| child with `slot: "tooltip"` | any node | *(none)* | a widget as the tooltip, instead of words. On every kind. |

**A widget as the tooltip: a child in the `tooltip` slot** — on any kind, a leaf included. It is what
the node shows on hover (natively `.tooltip(widget)`), not one of its children, and it wins over the
`tooltip` words. `tooltip_side`, `tooltip_delay` and `tooltip_quick` apply to it the same way:

```rust
ViewNode::new(WidgetId::Label)
    .text("claude")
    .prop("tooltip_side", PropValue::Text("bottom".into()))
    .child(ViewNode::new(WidgetId::Tag).text("claude")             // shown in the bubble
        .prop("slot", PropValue::Text("tooltip".into())))
```

The slot is taken by `realize` before the node's own kind is built, so no kind knows it exists.

A description has no live tooltip: a signal is a live host value, and a description has no way
to name one. A described tooltip whose words change is a re-described node, until a described value
can be bound (P085(F003)/T360).

In the heca app an action button's tip is derived from its `WmAction` centrally (next section),
never authored per call site.

> The raw `Tooltip::new(button, "Close")` above hardcodes the text. **In the heca app,
> do not do this for an action button** — see the next section: the tip (and its
> keybinding) is derived from the action, centrally.

### Action buttons — tooltip + KeyHint from the action (heca app pattern)

Any chrome button that triggers a `WmAction` gets its **tooltip** and its `prefix+/`
**KeyHint** from that action, automatically — the caller names the action, never a
shortcut string, the leader symbol, or a hand-built tip. This keeps every button
uniform and rebind-aware. The grid-ui primitives involved are **`IconButton`**,
**`Tooltip`**, and **`HintExt::on_hint`** ([`KeyHint`](#keyhint) framework); the
resolution seam is app-side.

```rust
// heca/src/chrome/panes/pane_header/shortcuts.rs — one call composes label + the live keybind(s):
let fire = move || emit(InteractionIntent::ActivateAction(action.clone()));
let hint = fire.clone();                        // this button's pick IS its click
let button = IconButton::new(icon).on_click(fire);
row.child(action_tooltip(KeyHint::new(button).on_hint(hint), "close", "Close", &state.action_shortcuts));
//                                                            ▲ action config name  ▲ label
```

- **Tooltip text is resolved by action name.** `ActionShortcuts` (on `AppState`, rebuilt
  at config load/reload) maps each action's config name → its display shortcut via
  `shortcut::shortcut_for_action`, which reads the **user's real binding when they've
  rebound it** (defaults only as fallback), supports **multiple** bindings (joined
  ` / `), and renders the leader through the `PREFIX_SYMBOL` constant — never a literal
  `λ`, never `⌃⌥⇧⌘`. So a rebind in `config.toml` updates the tip with no code change.
- **The name is the canonical key**, because the emitted `WmAction` may be a button-only
  variant that isn't itself bound (`ClosePaneById`, `AddPaneToColumn`).
- **KeyHint** = declare on the wrapper what a pick does. Nothing is registered: the
  framework collects the declarations out of the laid-out tree (`collect_hints`) and runs
  one (`fire_hint`), so a plugin's button is as pickable as the app's. Active-targeted
  buttons (zoom/float) emit a `FocusPane` first, exactly like the click. Full app-side
  rules are in **[hint-architecture.md § 10](hint-architecture.md) → \"Chrome buttons → action, tooltip, KeyHint\"**.

### Opening and closing a surface — `.open`

**Every surface that comes and goes is opened the same way**: [`Overlay`](#overlay),
[`Dialog`](#dialog), [`KeyHintGroup`](#keyhintgroup) and the [`CommandPalette`](#commandpalette)
each take **one** builder, `.open(..)`, given one of two things:

```rust
// 1. YOUR state — a Signal<bool>. The surface is up exactly while it is true, and writes it
//    false when it closes itself, so the holder always knows.
let editing = signal(false);
Overlay::new().panel(body).open(editing);
editing.set(true);                                  // it appears

// 2. The NAME of the action that opens it. The surface keeps its own state.
KeyHintGroup::new(cards).open("map.jump");          // a key, RPC, a plugin opens it by name
Dialog::new("Close pane?").body(..).open("pane.confirm_close");
```

**When to use which**

| you have | write | who can open it |
| --- | --- | --- |
| the state already, in native code (a mode, a flag something else also writes) | `.open(signal)` | whoever writes the signal |
| a condition on other state, in native code (up while a word is typed and something matches) | `.open(move \|\| …)` or `.open(memo)` | nobody writes it: the surface follows the value, and closing itself holds until the value changes |
| nothing — the surface should just open on a key or a call | `.open("panel.name")` | a key bound to the name in `[[keys.surface]]`, `heca rpc panel.name`, a plugin dispatching `Intent::new("panel.name")` |
| a description (a plugin, RPC, config) | `"open": "panel.name"` in the node's props | the same |

A plugin and a script cannot hold a Rust signal, which is why the name form exists: it is the only
door they have, and it opens exactly the same surface a native caller opens with a signal.

**A closed surface still answers its opening action — and only that.** Actions are looked up in
what is on screen, and a closed surface is not; its opening action is the exception, because that
is exactly when it is needed. Every other verb it declares (`on_action`), and everything inside it,
stays out of reach until it is open. So the surface must stay in the tree while closed — which an
`Overlay` does by design: it keeps its box, hidden, so it can be shown again without a rebuild.

**Closing needs no name.** Every open surface closes the same ways, with nothing to declare:

- its **dismiss key** — `dismiss` in `[keys.widgets]`, `Escape` by default;
- a **choice** (a palette row, a picker letter, a dialog button) or a **click outside** (a blocking
  surface with `on_outside_click`);
- `close_overlay` — the action that closes the surface in front, from a key or over RPC.

A surface opened by a signal writes the signal `false` on each of these, so the state never lies.

**Hearing it close — `.on_close(impl Fn())`.** Every surface (every widget, in fact) takes one: it
runs on each change from open to closed, whoever closed it. What a host takes down with the surface
(its layer) goes here, never in an effect watching the surface's flag. It starts listening once the
builders have all run, so it hears the `open` the surface ended up with — `.on_close(..)` written
before `.open(signal)` still hears it.

```rust
CommandPalette::new().open(true).on_close(id.closer(&emit))   // the layer goes when the palette does
```

**Showing it from code you hold.** A host or a composing widget that holds the widget itself uses
the commands every `Component` has — `show()`, `close()`, `toggle()`; code that cannot hold the
widget (a closure in a button) sets the signal it gave `.open(signal)`. These are **commands**
(do it now); `.open(..)` is a **property** (what opens it), written once when the tree is built.

**Starting open.** `.default_open(true)` builds a surface already up, with no arrival played — the
build-time state, separate from what opens it later.

**Why one builder.** These were three names — `open_when(signal)`, `opens_on("name")` and a
a getter handing out the signal — each on some surfaces and not others. One builder that takes either form
is one thing to learn, and a surface cannot open by a name differently from another: the rule lives
once, in the library (`heca_grid_ui::builders::Open`).

### Overlay

The **base overlay surface** every overlay widget shares: a
viewport-filling, centering layer that decorates its single **panel** child with the common
overlay chrome — optional dimming scrim, drop shadow, theme surface fill, and the bracket
reticle. **Blocking is a property of this layer, not a per-widget reimplementation**: a
*blocking* overlay (default) paints the scrim and swallows outside input (modal); a
non-blocking one lets outside input fall through (light-dismiss). **Positioning lives here once**:
`Center` taffy-centers the panel on the viewport (so every descendant gets true bounds), `Top`
sets it in the upper part of the window (a command palette), and
`Anchored` hangs it off a trigger rect for dropdowns/popovers, and the panel can also go beside a
rect, at a point or in a corner of the window (see *Where the panel goes* below). **Every floating
panel in the library is an `Overlay`**: the [`Select`](#select)'s option list, the
[`ContextMenu`](#menus--menuitem-menu-contextmenu), the [`Tooltip`](#tooltip)'s bubble and the
[`ToastStack`](#toaststack)'s cards. None of them places, frames or layers itself. The placement
math and the panel chrome are also exposed as free functions ([`place_anchored_on`](#overlay),
[`place_at_point`](#overlay), [`place_beside`](#overlay), [`paint_panel_chrome`](#overlay)), which is
what the `Overlay` itself calls.

**A layer is placed on the window wherever it is written** (CSS `position: fixed`, the DOM's top
layer). An `Overlay` — and so a `Dialog`, a `CommandPalette`, a component whose `render()` is one of
them — written deep inside a padded, scrolled page still covers the window, takes no room in the
page, is not cut by what holds it, and stays put while the page scrolls. Where it covers nothing it
lets the pointer through to the page under it. So a layer is declared where it belongs, beside the
button that opens it, and no host moves it to the root:

```rust
let confirming = signal(false);
Flex::row()
    .child(Button::destructive("Delete pane…").on_click(move |_| confirming.set(true)))
    .child(Dialog::new("Delete pane?").open(confirming).body(..).action(..))
```

**Composition, not inheritance.** [`Dialog`](#dialog) *composes* an `Overlay` as its subtree:
the `Overlay` owns presentation + geometry ([`overlay_occludes`](#component-trait)); the
specialization owns content and behaviour (focus trap, keyboard, dismissal policy) and
intercepts events before the `Overlay`'s standalone handling runs. Used **directly** (a host
mounting an arbitrary — e.g. `realize`d — panel), the `Overlay` provides the standard layer
semantics itself: nested-overlay-first routing, outside-click callback, blocking swallow.

- **Construct**: `Overlay::new()` (closed, blocking), then `.panel(impl Component)` — the single
  child; the caller owns the panel's internal layout (padding/gaps/children), the overlay owns
  the chrome around it. `.panel(..)` also takes a mapper-produced panel (e.g.
  `heca`'s `realize(ViewNode)`).
- **Builders**: `.blocking(bool)` (default `true` — scrim + swallow outside input; `false` = no
  scrim, outside input falls through), `.blur(bool)` (default `false` — see *The blurred
  backdrop* below), `.decorated(bool)` (default `true` — see *A panel, or content on the
  backdrop* below), `.open(signal | "action")` (what opens it — see
  [Opening and closing a surface](#opening-and-closing-a-surface--open)), `.default_open(bool)` (the
  **initial** state — see *Showing and hiding* below), `.on_outside_click(impl Fn())` (standalone dismissal hook; a composing widget applies its own
  policy instead), `.keyboard(bool)` (default `true` — see *Leaving the keyboard where it is*),
  the positions and the frame below, and `.on_close(impl Fn())` (every surface: run on each close —
  see [Opening and closing a surface](#opening-and-closing-a-surface--open)).

<!-- props:Overlay — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new (closed) blocking overlay with an empty panel slot. |
| `.panel(panel)` | Set the panel — the single child this layer centers and decorates. The caller owns the panel's internal layout (padding, gaps, children); the overlay owns the chrome around it. Replaces any previous panel. |
| `.panel_size(width, height)` | — |
| `.blocking(blocking)` | Layer policy: `true` (default) = modal — dimming scrim + outside input swallowed; `false` = light layer — no scrim, outside input falls through. |
| `.blur(blur)` | Blur what is behind this surface. The counterpart of the scrim: a scrim tints what is underneath, a frost takes its detail away, and a surface may want either, both or neither. |
| `.decorated(decorated)` | Whether the panel is drawn as a panel — its own fill, border and shadow, the material every dialog and menu wears (`paint_panel_chrome`). Default `true`: a dialog is a panel on the dimmed page. |
| `.position(position)` | — |
| `.anchored(rect)` | Anchor the panel to a trigger `rect` (dropdown/popover placement): below, flipped above when no room, left-edge aligned, clamped into the viewport — see `place_anchored`. Uses the theme's `widgets.overlay.anchor_gap`; |
| `.panel_edge(edge)` | The colour of the panel's edge, a theme colour by name at a theme opacity (`Fill::theme("accent").alpha("panel_border")`) or a plain colour. Unset, the edge is the theme's neutral border. |
| `.panel_glow(glow)` | A halo round the panel: the theme's glow scaled by this panel's own multipliers — a `GlowLevel` for the common pairs, or a `PanelGlow` a surface measured for itself. The user's glow size scales the result. |
| `.panel_elevation(elevation)` | How far the panel is lifted off the page — a full panel, or a bubble just above its target (a smaller shadow). |
| `.beside(rect, side, gap)` | Put the panel beside `rect`, on `side` — a tooltip's bubble: flipped to the opposite side when there is no room, clamped into the window. `gap` is the air between them. |
| `.at_point(point, inset, centered)` | Put the panel at `point` — a menu where it was asked for: its top-left there (centred on it when `centered`), `inset` in from the window's edges. |
| `.in_flow()` | — |
| `.at_point_to(point, inset, centered)` | Put the panel at a point that moves — given as a signal of it (viewport coordinates), read each time the panel is placed. What a menu opened where it was asked for uses: the point is set before it opens. |
| `.corner(corner)` | Put the panel in a corner or at an edge of the window — a stack of notifications. A corner, or one that changes (a `Signal`, a function reading signals): the panel moves there on the next layout. |
| `.anchored_to(rect)` | Anchor the panel to a trigger that moves — a field's caret, a row that scrolls — given as a signal of its rect (viewport coordinates). |
| `.keyboard(takes)` | Whether opening takes the keyboard (default `true`). |
| `.default_open(open)` | Whether it starts up. A surface *born* open is already there and plays no arrival. |
| `.open(by)` | What opens this surface — a signal of your own, or the name of an action that opens it. |
| `.default_focus(name)` | Which control the keyboard starts on, by the name that control goes by. |
| `.item_keys(on)` | The arrows across the panel move the keyboard, as Tab does — `item_next` / `item_previous` in `[keys.widgets]` (←/→ and `Ctrl+l`/`Ctrl+h` by default). |
| `.animation(animation)` | How this surface arrives and leaves. |

<!-- /props:Overlay -->

#### Where the panel goes

`Center` (the default) and `Top` fill the window and lay the panel out there. Every other position
**places the panel itself**, once layout is final (`on_placed`), against the window: the layer hugs
its panel, and the panel is kept inside the window, narrowed to it when it is too big (a long tip
wraps instead of running off the screen).

**The panel's edge is the panel's border** — while the overlay is decorated the panel wears
`Edge::Panel`, drawn inside the panel's box (`box-sizing: border-box`), so what the panel holds is
laid out inside the edge and the window never cuts it; the layer that holds the panel wears
nothing. `Overlay::PANEL` names the panel, the box the overlay places and frames:

```rust
let panel = heca_grid_ui::area(&page, Overlay::PANEL)   // a select's list, a menu, a dialog
```

| builder | where | used by |
| --- | --- | --- |
| `.position(OverlayPosition::Center \| Top)` | centred / in the upper part of the window | dialogs, the palette |
| `.anchored(rect)` / `.anchored_to(Signal<Rectangle>)` | under a trigger, flipped above when there is no room, left-aligned | the Select's list, a field's suggestions |
| `.beside(rect, side, gap)` | on a side of a rect, flipped when there is no room, centred on it | the tooltip's bubble |
| `.at_point(point, inset, centered)` / `.at_point_to(Signal<Point>, inset, centered)` | its corner at a point (or centred on it) | the context menu |
| `.corner(ToastPosition)` | in a corner or at an edge of the window | the notification stack |
| `.in_flow()` | any of the above, but the layer keeps its holder's room: the holder is sized by the panel | the Select, as wide as its widest option |

`.set_position(OverlayPosition)` moves an open panel in place (a host following a widget that
moved). A `*_to` signal is read each time the panel is placed, so the panel follows a moving trigger
with nothing written by hand.

```rust
Overlay::new().blocking(false).keyboard(false).anchored_to(caret).panel(list)        // suggestions
Overlay::new().blocking(false).at_point_to(anchor, inset, false).panel(rows)         // a menu
Overlay::new().blocking(false).keyboard(false).anchored_to(trigger).in_flow().panel(options)
```

An overlay drawn over the page stays **clickable where it is drawn**, even outside a holder that cuts
its children at its edge — a select's list hanging below a scrolling dock still takes the press.

#### The panel's frame — `.panel_edge`, `.panel_glow`, `.panel_elevation`

The frame is said in the theme's own words and resolved when it is drawn, so a theme reload or the
user's `glow_size` reaches it:

```rust
Overlay::new()
    .panel_edge(Fill::theme("accent").alpha("tooltip_border"))   // the edge's colour (unset: the theme's border)
    .panel_glow(GlowLevel::Thin)                                  // a halo: the theme's glow, scaled
    .panel_elevation(PanelElevation::Hover)                       // a bubble's shallower shadow
```

`.panel_glow` takes a [`GlowLevel`](#theme-glowlevel--intensity) or a `PanelGlow::new(radius,
strength)` — multipliers of the theme's glow a surface measured for itself (the menu and the Select
keep the halo they always had this way; see *Each widget's own glow and border*). The user's frame
setting still decides whether an edge is drawn. The whole look is a `PanelLook`.

#### Leaving the keyboard where it is — `.keyboard(false)`

A dialog, a menu, a palette take the keyboard when they open and give it back on close. A panel
shown beside a control that keeps it does not: a field's suggestion list while you type, a select's
options. `.keyboard(false)` leaves the keyboard where it is, and **a press on the panel does not
take it either** — the layer is not something the keyboard can land on, so the control that opened
it keeps focus and its list stays open under the press.

#### A panel, or content on the backdrop — `.decorated(bool)`

By default an overlay draws its **panel** — its own fill, border and shadow, the material every
dialog and menu wears — and puts the content inside it: a sheet on the dimmed page.
`.decorated(false)` draws none of it: the content sits straight on the backdrop (the scrim when
`blocking`, the blur when `blur`). That is the shape of a surface that fills the window, like the
exposé's map: its "panel" would be the whole screen, and a panel fill there is only a second tint
over the scrim.

```rust
Overlay::new().blocking(true).panel(dialog)                           // a panel on the dimmed page
Overlay::new().blocking(true).blur(true).decorated(false).panel(map)  // content on the backdrop
```

```json
{"kind": "overlay", "props": {"blocking": true, "blur": true, "decorated": false}}
```

#### The blurred backdrop — `.blur(true)`

**Blur what is behind the surface.** The scrim's counterpart: a scrim *tints* what is underneath,
a blur takes its *detail* away, and a surface may want either, both or neither.

```rust
Overlay::new().blocking(true).blur(true).panel(map)   // the exposé's backdrop
```

```json
{"kind": "overlay", "props": {"blocking": true, "blur": true}}
```

- **Strength is the theme's**, never the caller's — `overlay_frost_radius`, beside the scrim alpha
  it is the counterpart of. A theme that wants a flat backdrop sets it to `0` and every blurred
  surface answers together. A described surface asks for the *effect*, never a radius.
- **It blurs exactly what it occludes** — the viewport when `blocking`, the panel alone when not.
  The same reach [`overlay_occludes`](#component-trait) reports, read from one place, so the frost
  and the input policy can never disagree about how far a surface goes.
- **It fades with the surface that asked for it.** Left at full strength it holds the whole session
  out of focus for the length of the fade and then snaps sharp in one frame — the exact pop the
  fade exists to remove. It takes the animation's *opacity* and nothing else: a blurred **region**
  that also zoomed would be blurring somewhere the surface is not.
- **It is recorded, not performed.** A blur is GPU work, so the widget emits a
  [`backdrop_blur`](#scene--drawcommand--paintcx-for-building-widgets) request at its place in the drawing order and the host
  performs it (`docs/surface-compositor.md` § 0.5). The request goes into the **base** band, not
  the deferred overlay band the surface's own visuals use — the host flushes the base, performs the
  requests, then flushes the overlay bands, which is what "after everything beneath me, before me"
  means in one pass order.

A blurred surface therefore needs **nothing** from whoever places it: no registration, no host pass
keyed on it, no declaration outside the tree.
- **The panel never needs more room than the window has**: its minimum and maximum width and
  height, in any unit, are narrowed to the room inside the overlay's margin — CSS would write
  `min(22em, 100%)` — and given back when the window grows. Every panel gets it: a dialog's `22em`
  floor in a narrow window, a palette, a plugin's described surface.
- **The arrows across a row of buttons** — `.item_keys(true)`: `item_next` / `item_previous` in
  `[keys.widgets]` move the keyboard through the panel as Tab does. Off by default, so a panel whose
  arrows mean something else (a list, a field) keeps them. A [`Dialog`](#dialog) turns it on.
  Described: `"item_keys": true`.
- **Positioning**: `.position(OverlayPosition)` picks how the panel is placed —
  `OverlayPosition::Center` (default: fill the viewport, taffy-center the panel — the modal
  [`Dialog`](#dialog) case), `OverlayPosition::Top` (centred across, its top edge at
  the theme's `widgets.overlay.top_position_frac` of the window's height — 12% — so a list that grows downward has room below
  it; in a short window it moves up only as far as it must to keep the overlay's
  `widgets.overlay.viewport_margin` under it, and never above that margin either; the math is the free function
  `place_top(panel, viewport)`), or `OverlayPosition::Anchored { anchor, gap }` (dropdown/popover:
  below the trigger rect, flipped above when there's no room, left-edge aligned, clamped into the
  viewport). `.anchored(rect)` is sugar for the anchored mode with the default gap
  (the theme's `widgets.overlay.anchor_gap`); `.set_anchor(rect)` re-anchors in place (a host following a moved
  trigger). Anchored placement is baked into the panel child's bounds on layout (the subtree-shift
  trick — so paint and hit-testing follow), and it is idempotent. Pair an anchored overlay with
  `.blocking(false)` for a light-dismiss popover. `.anchored_to(signal)` takes the trigger's rect
  as a `Signal<Rectangle>` and follows it as it moves (a field's caret). An anchored layer wraps its
  panel instead of filling what holds it, so it can sit **inside any widget** — a field, a select —
  and its panel is placed against the window, not squeezed into that widget's box.
- **Keyboard** — `.keyboard(bool)`, default `true`: opening takes the keyboard (and gives it back on
  close) and Tab stays inside the panel — a dialog, a menu, a palette. `false` is for a panel shown
  beside a control that keeps the keyboard — a field's suggestion list while you go on typing:
  the keyboard stays where it is and Tab passes on.

  ```rust
  Overlay::new().blocking(false).keyboard(false).anchored_to(caret).open(up).panel(list)
  ``` The placement math is the free function
  `place_anchored(anchor, panel, viewport, gap) -> Rectangle` — the single authority for
  rect-anchored (dropdown) flip/clamp placement. Its sibling
  `place_at_point(anchor, panel, viewport, inset, centered) -> Rectangle` is the authority for
  **point-anchored** placement (down-right of a cursor, flip up-left, or centered on the point).
  `place_anchored_on(..., side: AnchorSide)` is the full form of the former: `AnchorSide::Auto`
  (default — flip by available room), or `Below`/`Above` to **force** a side the caller already
  chose (still clamped into the viewport, never flipped away). Both
  [`Select`](#select) (rect-anchored, forced side) and [`ContextMenu`](#menus--menuitem-menu-contextmenu)
  (point-anchored) delegate their placement here, so the flip/clamp rule exists once.
- **Sizing**: `.panel_size(width: Length, height: Length)` gives the panel an explicit size instead
  of letting it hug its content. Default = unset (hug). `Length::Auto` on an axis keeps the hug
  behaviour there; a `Length::Percent` resolves against the **viewport**, since the `Overlay` fills it
  (`Percent(0.6)` = 60% of the viewport). Call order does not matter — the size is stored and re-applied
  whenever `.panel()` replaces the child.
  **Why it matters:** a [`ScrollRegion`](#scrollregion) only scrolls when its parent *bounds* it. An
  unsized panel grows with its content, so a long body never overflows and no scrollbar appears.
  Size the panel and the body can scroll inside it.
- **Arriving and leaving**: `.animation(Animation)` — see
  [Animations](#animations--how-a-surface-arrives-and-leaves). The `Overlay` owns appearing and
  disappearing as a *concept* and hands the **how** to the animation, so showing and hiding stop
  being instant: a dismissed overlay stays on screen, **inert**, until its exit has played out.
  Unset ⇒ a cut, which costs nothing.
  ```rust
  Overlay::new().panel(body).animation(Animation::Fade)
  Overlay::new().panel(body).animation(Animation::ZoomFade)           // the exposé's gesture
  Overlay::new().panel(body).animation(Animation::Zoom.from(0.8))     // tuned
  Overlay::new().panel(body).animation(Animation::of(MyDrift::new())) // …or one you wrote
  ```
  **One builder, both authors** — a description names the same animation, because `Animation`'s
  variants *are* the vocabulary:
  A description chooses between the two placements that need no host data — `"position":
  `"center"` (the default) or `"top"`; an anchored placement carries a trigger rect the host
  computes, so it is native only. Any other value is reported and the panel stays centred.
  ```rust
  Overlay::new().panel(list).position(OverlayPosition::Top)   // native
  build::Overlay::new().position("top").child(list)           // the typed SDK (heca-view)
  ```
  ```jsonc
  { "kind": "overlay", "props": { "position": "top" }, "children": [ … ] }
  ```
  ```jsonc
  { "kind": "overlay",
    "props": { "blocking": true, "open": true, "animation": "zoom_fade" },
    "children": [ { "kind": "panel", "props": { "title": "MAP" }, "children": [ … ] } ] }
  ```
  ```rust
  // …or through the typed SDK (heca-view):
  build::Overlay::new()
      .animation(ViewAnimation::ZoomFade)
      .child(build::Panel::new().title("MAP").child(build::Label::new("…")))
  ```
  **Input follows open; painting follows the gesture.** A leaving surface holds no input — it is
  not focusable, occludes nothing and hit-tests to nothing — while it keeps being drawn. (Counting a
  dissolving map as coverage refused every act on the pane it exists to let you choose.)
- **Showing and hiding**: `show()` / `close()` / `toggle()` — on the widget, and on `Component` so a
  host can drive one it only holds as `WidgetModel`. All three are safe at any time: opening
  something already up is not an arrival, and one on its way out turns back from where it is
  (those rules live in `Presence`, so no caller repeats them).
  ```rust
  let mut o = Overlay::new().panel(body);                       // no animation — that is fine
  let mut o = Overlay::new().panel(body).animation(Animation::ZoomFade);

  o.show();     // animation declared? it plays. None? it is simply up.
  o.close();    // animation declared? the exit begins, and it stays on screen, inert, until the
                // gesture has played out. None? it is gone now.
  o.toggle();
  ```
  `.default_open(bool)` is the **build-time** state: a surface born open is already there and plays no
  arrival. `.open(signal)` hands it your signal instead, which is how a *composing* widget drives it
  ([`Dialog`](#dialog)'s buttons flip it); `Overlay::tick` follows the signal, so a flip is an
  arrival or a dismissal exactly as the verbs are.
  Reopening after an animated exit restores visibility through the same lifecycle edge, whether
  driven by a signal or by `show()`. Sibling overlays occupy the same containing viewport instead
  of dividing its layout space, so each panel retains its own centering.
- **Who calls them for a mounted surface** — in `heca`, the **layer stack**, not the surface itself.
  The exposé is the worked example, and it calls none of the three:
  1. `prefix+Tab` → `WmAction::ToggleLayer { name: "heca.expose" }` →
     `handlers::handle_layer_visibility`.
  2. That **rebuilds** the surface first — `chrome::rebuild_named_layer(state, name)`, which calls
     `expose::register(state)`: the content is structural (a pane opened, a column went), and a
     signal replaces a value, never a child. `register` is the only part that touches `AppState`; it
     gathers the session and calls `expose::map(..)`, which builds the `Overlay` — that returned
     `WidgetModel` is the layer's **root**.
  3. Then `LayerRegistry::show(id)` marks the layer visible and calls `l.root_mut().show()` — the
     `Overlay` from step 2. `hide(id)` calls `root.close()` and keeps the layer mounted while
     `is_leaving()`.
  4. A rebuild *while it is up* hands the old tree's `Presence` to the new one, so an arrival
     already played does not play again and one still in flight carries on.

  A surface that is **not** a layer — a popover inside a page — is driven directly: hold it and call
  `show()` / `close()` / `toggle()` yourself — or give it `.open(signal)` and write the signal.
- **Accessors**: `.panel_bounds() -> Rectangle` (valid after
  layout); `.presence()` / `.presence_mut()` (`Component`) — the surface's arrival and exit as one
  value, which is how a host carries a gesture across a **rebuild**: swap the `Presence` into the
  fresh tree and an arrival already played does not play again, while one still in flight carries on.
- **Declarative kind**: `WidgetId::Overlay`. Its `children` are the panel — one child *is* the
  panel, several are stacked into one. Props: `blocking`, `open` (the name of the action that opens
  it), `default_open`, `animation`. Placement is
  host-only (an anchored overlay carries a host-computed trigger rect).
- **Contract**: `focusable`/`overlay_active` only while open (host overlay scan);
  `overlay_occludes` = whole viewport when blocking, else the panel rect.
- **Shared panel chrome**: `paint_panel_chrome(cx, rect, PanelChrome { border, glow, elevation })` is the single
  authority for what an overlay panel *looks like* — drop shadow (lifting it off the page), the theme
  surface fill, the per-widget accents, and the panel's **edge**. The base `Overlay` passes
  `PanelChrome::default()`; [`Select`](#select), [`ContextMenu`](#menus--menuitem-menu-contextmenu), and
  [`CommandPalette`](#commandpalette) call the same painter with their own accent border + glow,
  because each owns content that cannot be handed to an `Overlay` as a single panel child (`Select`'s
  option rows are *placed children*; the menu/palette draw their rows from data). Call it inside a
  `with_overlay` block — it does not open the overlay layer itself, and a blocking layer's **scrim**
  is separate from the panel chrome (the palette paints its own scrim first).
- **The panel edge is a user setting, not a widget decision** — `Theme.colors.overlay_frame`
  (`FrameStyle`), driven by the app's `[appearance] overlay_border_style` (`none | bordered |
  bracketed`, live-reloading like the rest). It owns the **whole** edge, so the three styles are
  genuinely distinct:

  | `overlay_frame` | Edge | Corner reticle |
  |---|---|---|
  | `bracketed` (default) | yes | yes |
  | `bordered` | yes | no |
  | `none` | **no** | no |

  `PanelChrome.border` is the widget's preferred edge **colour** — honoured when the style draws an
  edge, ignored under `none` (otherwise `none` could not remove a `Select`'s accent border). When a
  widget supplies no border, the theme's neutral `border` fills in, so `bordered` still shows an edge
  on the base `Overlay`. The **fill and glow are never suppressed**: the halo is the panel's neon
  identity, not a frame, so it survives `none`. The showcase drives the same token live via its
  **OVERLAY FRAME** select (it builds its own `Theme` and never reads `config.toml`).
- **Depth is a semantic variant, not a number** — `PanelChrome.elevation` (`PanelElevation`). The
  shadow's *shape* is defined once and scaled, so surfaces at different depths still read as the
  same material. A caller picks the depth; it never supplies a blur radius or an offset.

  | `PanelElevation` | Used by | Shadow |
  |---|---|---|
  | `Panel` (default) | `Dialog`/`Overlay`, [`Select`](#select), [`ContextMenu`](#menus--menuitem-menu-contextmenu), [`CommandPalette`](#commandpalette) | full depth |
  | `Hover` | [`Tooltip`](#tooltip) | 25% of it (blur *and* drop scale together) |

  Why it exists: the panel shadow is tuned for surfaces hundreds of pixels across. Applied unscaled
  to a ~30px tooltip bubble it is **larger than the surface casting it** — verified in the showcase
  and rejected. `Hover` keeps the shared chrome at a depth that suits a transient bubble.
  **The shadow is not part of the frame policy** — it is depth, not an edge, so `overlay_frame:
  none` removes the border but never the shadow.
- **Painting**: everything goes through `with_overlay`, so an overlay opened *inside* the panel
  (a [`Select`](#select) dropdown in a modal body) records a **deeper scene segment** and
  composites above everything this layer draws — see the
  [`Scene`/`PaintCx` table](#scene--drawcommand--paintcx-for-building-widgets).
- **Traits**: `LayoutExt`.

**Native.**
```rust
// A host-mounted blocking layer around an arbitrary (here: realized) panel.
let overlay = Overlay::new()
    .panel(realized_panel)                        // opaque tree from realize(...)
    .on_outside_click(move || emit(close_intent)) // host's overlay-close path
    .open(visible);                               // the host's `Signal<bool>`, up while true
```

**Declarative (`ViewNode`).** Host-only — there is no `WidgetId::Overlay`. A plugin never
mounts a layer itself; it submits a spec (e.g. `ModalSpec` with a `ViewNode` body) and the
**host** builds the layer (`Dialog`/`Overlay`) around the realized content — overlay hosting,
z-order, and blocking policy stay host-owned (§2.7 of the plugin plan).

#### Implementing an overlay-panel widget

There are **two ways** to give a widget an overlay panel. Pick by one question: *can the panel's
content be a single child component?*

**A. Compose an `Overlay`** — the default. Your content is one subtree, so hand it over and let the
layer own placement, chrome, scrim, and dismissal. This is what [`Dialog`](#dialog) does.

```rust
use heca_grid_ui::prelude::*;
use heca_grid_ui::widgets::{Overlay, OverlayPosition};

// A light-dismiss popover anchored under its trigger.
let popover = Overlay::new()
    .blocking(false)                       // no scrim; outside input falls through
    .anchored(trigger.base().bounds)       // below the trigger, flip above, clamp on-screen
    .panel(Card::new().padding(10.0).child(Label::new("Popover body")))
    .on_outside_click(move || close())     // light-dismiss
    .default_open(true);

// Re-anchor in place when the trigger moves (scroll, resize) — no rebuild:
// popover.set_anchor(trigger.base().bounds);
```

**B. Paint the panel yourself** — no widget in the library does this any more: the
[`Select`](#select)'s list, the [`ContextMenu`](#menus--menuitem-menu-contextmenu), the
[`Tooltip`](#tooltip)'s bubble and the [`ToastStack`](#toaststack) are all case A, through the
positions an `Overlay` has (*Where the panel goes*, above) and `.in_flow()` for a panel whose
holder is sized by it. If you think you need B, the `Overlay` is missing a position or a builder —
add it there rather than placing and framing a panel by hand.

The placement rules themselves are free functions, and they are what the `Overlay`'s positions call:

| You have | Rule | Overlay position |
|---|---|---|
| A trigger **rect** (dropdown/popover) | `place_anchored_on(anchor, panel, vp, gap, side)` — or `place_anchored(..)` for `AnchorSide::Auto` | `.anchored(..)` / `.anchored_to(..)` |
| A **point** (context menu) | `place_at_point(anchor, panel, vp, inset, centered)` | `.at_point(..)` / `.at_point_to(..)` |
| A target rect, **centered on any of 4 sides** (hover bubble) | `place_beside(anchor, panel, vp, gap, side)` with `BesideSide::{Top,Bottom,Left,Right}` | `.beside(..)` |
| A **corner** of the window | `ToastPosition::corner_in(panel, vp)` | `.corner(..)` |
| A panel to **decorate** | `paint_panel_chrome(cx, rect, PanelChrome { border, glow, elevation })` | `.panel_edge` / `.panel_glow` / `.panel_elevation` |

The three anchored rules differ in **alignment**, which is why they are three functions and not one
with flags:

| Rule | Anchor | Cross-axis alignment | Flips between |
|---|---|---|---|
| `place_anchored_on` | a rect | leading-edge aligned | below ↔ above |
| `place_at_point` | a point | corner-offset from the point | down-right ↔ up-left |
| `place_beside` | a rect | **centered** | all four sides |

An `Overlay` places its panel **once layout is final** (`on_placed`, after every ancestor has moved
its children — a scrolled page), so the rect it is placed at and the rect it is drawn at are the same
one, whatever the viewport did.

### Dialog

A centered overlay **panel that holds real child components**, composing the base
[`Overlay`](#overlay) for its layer presentation (blocking scrim + chrome + centering). It lays
out a padded panel of `[title, body, action-row]` where the `body` is an arbitrary component and
each action is a real [`Button`](#button). Because the buttons are real children (not manually
painted), they get the
universal hint picker (`prefix+/`), standard focus traversal, and pointer routing **for free** —
this is what makes an overlay's buttons hintable.

Same overlay contract as [`Select`](#select): `overlay_active` + `focusable` only while open, so the host
routes input here first. **The keyboard and the pointer are the composed `Overlay`'s** — Tab, the arrows
across the buttons (`Overlay::item_keys`), Esc (`on_dismiss`), a press outside (`on_outside_click`) and
the panel kept inside the window; the dialog adds one thing only a dialog knows: Enter, when nothing
focused took it, presses the primary (first) action. The overlay and its panel are **built in
`new()`**; every builder after it sets a value the panel follows (`danger`, `default_action`,
`open`, `dismissible`), and its callers' children go in the panel's parts through its slots — the
body is its default slot (HTML `<slot>`), the action row its `"actions"` slot
(`<slot name="actions">`).
`Dialog` carries no result closures: a button's own `on_click` is the action, and dismissal
is a callback the host points at its overlay-close path (e.g. emit `CloseOverlay`).

**Nav keys are host-configured, except the universal focus primitive (`widget-keys-config`).**
**Tab / Shift+Tab always move focus** within the modal (classic, always-on, the overlay's — not a
rebindable binding). Beyond that the dialog's button row is a **horizontal**
focus strip, so configurable traversal / submit / cancel arrive as the semantic
`Event::Widget(WidgetIntent::{ItemPrevious, ItemNext, Activate, Dismiss})`. The **host** resolves
these from `[keys.widgets]` and only sends them after a raw key was **not** consumed by a focused
field (field-first):

| Intent | Default binding (config name) | Effect |
|--------|-------------------------------|--------|
| *(always on)* | `Tab` / `Shift+Tab` | focus next / previous (classic, not configurable) |
| `ItemNext` | `→`, `Ctrl+l` (`item_next`) | focus the next field/button |
| `ItemPrevious` | `←`, `Ctrl+h` (`item_previous`) | focus the previous field/button |
| `Activate` | `Enter` (`activate`) | activate the **primary** (first) action |
| `Dismiss` | `Esc` (`dismiss`) | dismiss (also fired by a **scrim** click) |

**Form bodies (text input) — field-first.** A raw `Event::Key` is handed to the **focused descendant
first**, so a [`Input`](#input) body (or a `realize`d `ViewNode` form) receives typed characters,
caret motion, Backspace/Delete. The `Edit*` intents (and any vertical `Menu*`) are also forwarded
field-first; only an unconsumed `Item*` moves focus — so an arrow moves the caret **inside** the
input but navigates when a **button** is focused, and `Enter`→`Activate` fires OK even while typing.
App wiring: `build_widget_keymap` → `AppState.widget_keymap`, dispatched in the overlay key branch
(`heca/src/app/events.rs`). This is what makes the host-owned rename / prompt dialogs (an `Input` +
OK/Cancel) work.

Centering is real taffy layout, owned by the composed [`Overlay`](#overlay) (it fills the
viewport and centers the panel), so every descendant gets true bounds (which the hint picker +
hit-testing need).

**Nested overlays work**: a [`Select`](#select) opened inside the body composites
**above** the dialog's action buttons (its dropdown records a deeper scene segment) and captures
hover/wheel/keys over them — the dialog offers pointer moves, `Scroll`, and the semantic
`Widget*` intents to an overlay-active descendant first, so `Dismiss` closes the *dropdown* (not
the dialog) and `Activate` commits its row.

> **Host it as a top-level overlay layer — never in-flow inside scrolled content.** The taffy
> centering centers the panel **within the Dialog's own box**, so the box must BE the viewport:
> in `heca` the Dialog is a layer root (`LayerRegistry` / the `Modal` band); the showcase mounts
> it in its overlay tree above the page's root [`ScrollRegion`](#scrollregion). Mounted as an
> in-flow `.child(...)` of a scrolled column instead, its box is that slot and the panel centers
> off-screen once the page scrolls (and a self-recentering `on_layout` cannot fix it — inside a
> scrolled subtree bounds are in scrolled-tree coordinates, not screen coordinates; this was
> tried and reverted).

- **Construct**: `Dialog::new(title).child(content).action(button)`. Children and actions can be
  added in either order: `.child(..)` fills the body slot, `.action(..)` the actions slot — the
  same door as `.child_in_slot(Dialog::ACTIONS, button)`. Repeated `.child(...)` calls append body
  content; arrays/`Vec` need a common type, and different types use chained calls. `.body(...)`
  remains a compatibility alias for `.child(...)`.
  Buttons sit in a right-aligned row in action call order; the first action remains primary.
  An empty title leaves no title row, and the body and the action row are
  `hidden_while_empty(true)`: absent, they leave no empty tracks or gaps.
- **The body lays out its children the CSS way**: a column that stretches each child to its width
  and puts the dialog's gap (`DIALOG_GAP`) **between** them. It writes nothing into a caller's
  child: a body `Flex` that needs space between its own children declares its own `.gap(..)`, and a
  scrolled body that should take the room left in a sized panel declares `.grow(1.0)`.
- **Builders**: `.danger(bool)` (a destructive question — the body's text takes the theme's danger colour; title and buttons keep theirs), `.dismissible(bool)` (default `true`; `false` = forced-decision — `Dismiss`/scrim
  swallowed without dismissing), `.on_dismiss(impl Fn())` (fired on `WidgetIntent::Dismiss` / scrim),
  `.open(signal | "action")` (what opens it — see
  [Opening and closing a surface](#opening-and-closing-a-surface--open)), `.default_open(bool)`
  (starts open; focuses the first focusable — a text field body if present, so the user types immediately;
  otherwise the first button as a safe default), and `.body(..)` also takes a realized body
  from a mapper (e.g. `realize`).
- **Default width**: content-sized panels have a preferred **22em** baseline
  (`Dialog::BASELINE_WIDTH`). Larger content may grow the panel; a narrow viewport may shrink it.
  The baseline follows the resolved font and uses flex basis with the content's automatic
  minimum, so it respects Overlay's viewport cap. Native callers and plugin/RPC modal requests
  reach the same Dialog implementation; callers do not calculate a width.
- **Sizing + a scrollable body**: the common `.width(..).height(..)` style builders bound the visible panel
  instead of letting it hug its content (an explicit width overrides the baseline;
  `Length::Auto` restores content sizing with the baseline on width, and content sizing on height;
  `Length::Percent` resolves against the **viewport**). This is what makes a long body scrollable: a
  [`ScrollRegion`](#scrollregion) only scrolls when its parent bounds it, so wrap the body in one and
  size the panel. Put **only the body** in the region — the title and the action row stay fixed:

  Dialog layers share the containing viewport without dividing it among sibling overlays. When
  the window becomes shorter, the bounded body gives space back and scrolls within the panel.

  ```rust
  Dialog::new("Pick a container")
      .width("50%").height("60%")                      // 50% × 60% of the viewport
      .child(ScrollRegion::new().child(long_list))      // only this scrolls
      .action(Button::secondary("Cancel"))
  ```
  A [`Select`](#select) inside a scrolled body still composites **above** the action buttons (the nested-overlay routing above), so overlay-in-scrolled-overlay is supported.
- **Open**: `.open(signal)` — your `Signal<bool>`, written `false` when the dialog closes itself.
- **Typed description**: `heca_view::build::Dialog::new("Items").width("60%").height("70%").child(Label::new("Body")).opened(true)` uses the same native panel, focus and input. `.on_dismiss(Intent::new("cancel"))` closes the described dialog and reports the intent; an in-place `opened: true` update reopens it.

```rust
let dialog = Dialog::new("Delete pane?")
    .child(Label::new("This action cannot be undone."))
    .action(KeyHint::new(Button::secondary("Cancel").on_click(cancel)).on_hint(cancel_hint))
    .action(KeyHint::new(Button::destructive("Delete").on_click(delete)).on_hint(delete_hint))
    .on_dismiss(move || emit(close))
    .default_open(true);
```

> **Self-contained** — the host does nothing modal-specific. While a `Dialog` is up the host just
> forwards pointer + key + `ModifiersChanged` events to it (the same generic overlay routing every
> widget uses). `Dialog::event` owns only **Esc** (cancel) and **Tab / Shift+Tab** (focus); every
> other key is routed **field-first** to the focused descendant, and only keys it doesn't consume
> fall back to container nav (**Enter** → primary action, **↑ ↓ ← →** move focus, **Ctrl+h/j/k/l**
> move focus). So a focused `Input` body keeps its entire keyboard model (typing, Ctrl+h delete,
> Cmd/Ctrl+A select-all, caret motion) untouched — no re-declaration. Dismissal + activation flow out
> as callbacks — in `heca` the buttons emit `SubmitOverlay` and `on_dismiss` emits `CloseOverlay`, so
> one intent path resolves the overlay for click, KeyHint pick, and RPC alike. The developer only
> lists buttons; nav, tooltips, and KeyHint targets come from the widget + the centralized button path.

<!-- props:Dialog — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(title)` | A new (closed) dialog titled `title`. Add content with `child` and buttons with `action`, in either order. Content-sized panels start at a preferred `22em` width, grow for larger content, and give way to the viewport cap… |
| `.panel_size(width, height)` | — |
| `.panel_max_width(width)` | Override the theme's readable width cap. The viewport still limits narrow windows. |
| `.body(children)` | Compatibility spelling for `child`: body content, one or many children. |
| `.danger(on)` | A destructive question: the body says its consequence in the theme's danger colour. |
| `.action(button)` | Append an action button (a real `Button` the caller has already wired with its `on_click` + hint target). Buttons live in a right-aligned row along the panel bottom, in call order; |
| `.default_action(key)` | Which action the keyboard starts on, named by that button's `key`. |
| `.dismissible(on)` | `false` forces an explicit choice — a press outside is swallowed without dismissing (Esc still cancels). Pair with a cancel button so there's always a non-destructive way out. |
| `.default_open(open)` | Set the initial open state. A dialog born open puts the keyboard on its first control, without the ring — so Enter works at once, and the ring waits for keyboard navigation. |
| `.open(by)` | What opens this dialog — a signal of your own, or the name of an action that opens it. |

<!-- /props:Dialog -->

#### Declaring a modal from data — host code **and** plugins

App/agent code and plugins don't build the `Dialog` widget by hand — they **describe** a modal as
data and let the host own it. Both submit a `ModalSpec { title, body: ViewNode, actions }` to
`OverlayHost::open_modal` (`heca/src/chrome/surfaces/overlay/`); the host `realize`s the `ViewNode` body,
injects the action buttons + KeyHint targets, shows it as a `Modal`-band layer, and returns the
outcome as `ModalResult::Action { id, data }` (or `Dismissed`).

The **body is any `ViewNode` tree** (labels, inputs, rows, cards…), so a modal can carry a form.
A value node opts into the returned `data` with a **`"name"` prop** — on submit the host collects
its current value under that name (`Input` → `Text`, `Toggle`/`Checkbox` → `Bool`, `Select` → the
**chosen option's value** as `Text`, not its index). Unnamed value nodes render but aren't
collected. Collection is in the body's declaration order.

**Validation — disable submit until a field is filled.** A `ModalAction` can be
`.disabled_when_empty("field")`: the host binds that button's `disabled` state to the named text
field's live value, so it greys out (and Enter / click do nothing) while the field is empty
(trimmed). This is how the rename dialog blocks a blank name — no per-modal validation code.

**Internal code** (a native handler; behaviour via a Rust completion closure):
```rust
open_modal(
    state,
    ModalSpec {
        title: "Rename pane".into(),
        body: ViewNode::new(WidgetId::VStack)
            .prop("gap", PropValue::Int(8))
            .child(ViewNode::new(WidgetId::Label).text("New name"))
            .child(
                ViewNode::new(WidgetId::Input)
                    .text(current_name)
                    .prop("name", PropValue::Text("name".into())), // → data["name"] (Text)
            )
            // A named Select is a form field too: its chosen option's *value* comes back.
            .child(
                ViewNode::new(WidgetId::Select)
                    .prop("name", PropValue::Text("scope".into())) // → data["scope"] (Text)
                    .prop("default_value", PropValue::Text("pane".into()))
                    .child(
                        ViewNode::new(WidgetId::Choice)
                            .prop("value", PropValue::Text("pane".into()))
                            .text("This pane"),
                    )
                    .child(
                        ViewNode::new(WidgetId::Choice)
                            .prop("value", PropValue::Text("column".into()))
                            .text("Whole column"),
                    ),
            ),
        actions: vec![
            ModalAction::new("cancel", "Cancel"),
            ModalAction::new("ok", "Rename").disabled_when_empty("name"), // OK greys out while blank
        ],
        danger: false,
        dismissible: true,
    },
    |state, registry, result| {
        if let ModalResult::Action { id, data } = result {
            if id == "ok" {
                let name = data.get("name").and_then(PropValue::as_text);
                let scope = data.get("scope").and_then(PropValue::as_text); // "pane" | "column"
                /* dispatch the rename with `name` + `scope` */
            }
        }
    },
);
// A plain confirm is the same shape: `ModalSpec::message(title, msg).action(...).danger(true)`.
```

**Plugin** (declarative + serializable): the **same `ModalSpec`/`ViewNode`**, authored as data —
no Rust closures. Behaviour is carried by `Intent`s and the plugin receives the `ModalResult`
(`id` + the named-field `data`) back over the boundary. Because it's the identical model, a modal
authored by a plugin is realized, hinted (`prefix+/`), keyboard-driven, and confirm-gated exactly
like a native one. (A first-class typed builder — `VStack::new().gap(8).child(…)` — is
`plugin-task-ui-2`; today author the nodes with `ViewNode::new(kind).prop(…).child(…)`.)

### CommandPalette

A fuzzy command launcher. Its query is an `Input`; result titles and descriptions are `Label`
children. `SearchModel` owns matching, ranking and history. Choosing a row runs its callback and
closes the palette. Each mode has its own search scope; a leading sigil selects that mode and is
removed before matching or recording a search.

**Written where it belongs, open on the caller's value.** The palette is a layer on the window
wherever it is written (see [Overlay](#overlay)), so a page declares it in its own tree:

```rust
let palette_open = signal(false);   // Ctrl+K sets it; Escape and a run clear it
ScrollRegion::new()
    .child(page)
    .child(
        CommandPalette::new()
            .placeholder("Type a command…")
            .commands(vec![
                Command::new("Split pane right", split).icon(Glyph::Sidebar),
                Command::new("Close pane", close).icon(Glyph::Close),
            ])
            .open(palette_open),
    )
```

**The panel is built once and kept.** The palette holds `open` (its own, or yours through
`.open(signal)`), and its panel — an `Overlay` at the top of the window over the query field and the
rows — is built on that signal, so it is up exactly while it is true and dissolves in and out
quickly (`Animation::Fade`). Kept rather than built on each opening, because building it again
measured every row's text again and the panel was slow to appear. The panel is built the **first
time it is needed** — the first layout, the first event or the first question about the keyboard —
once every builder has run, so `.open(signal)` is simply what it is built on: nothing is built twice
or reached into to change it. Its width and the number of rows it shows follow the palette's size
(`width(..)` and `List::visible_items(..)` that follow a value). An event arriving
right after it opens still finds the field: the router puts children that follow a value in step
before it delivers, as the layout pass does.

Opening or relaying out the palette beneath a stationary pointer preserves its initial or
keyboard selection. Hover refresh is not movement; actual pointer movement still selects a row,
and clicking still activates it. Hosts use the shared raw `Recheck` event after tree changes,
not a fabricated device move. Widgets need no private first-move flags or distance thresholds.

<!-- props:CommandPalette — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new()` | A new, empty (closed) palette. |
| `.commands(list)` | The commands — a list, or one that changes (a `Signal<Vec<Command>>`, a function reading signals: the query's own signal, for rows that depend on what is typed). |
| `.panel_size(size)` | How roomy the panel is: `Small` / `Normal` / `Large` decide its maximum width and how many rows it shows, and nothing else — the text stays at reading size at every size, which is why this is its own property rather than… |
| `.menu_tip(text)` | The tooltip of a row's ⋯ button when it opens the row's menu (a row with one entry names that entry instead) — a fixed text, or one that changes. Default: `"Open context menu"`. |
| `.placeholder(text)` | The empty-query placeholder — a fixed text, or one that changes (a `Signal<String>`, a function reading signals), which the query field follows with nothing rebuilt: a palette whose hint names the list it is in changes t… |
| `.open(by)` | What opens the palette — your `Signal<bool>`, or the name of the action that opens it (`.open("palette.open")`: a key, RPC, a plugin). |
| `.query(text)` | The query — a text it opens with, or your `Signal<String>`, shared both ways: typing writes it, and writing it is an edit the palette hears as it hears typing. |
| `.default_open(open)` | Set the initial open state. |
| `.search(model)` | The search memory this palette ranks and recalls from — a host-owned store, so what the user has searched and chosen survives the palette being rebuilt on every open. |
| `.query_in(scope, text)` | Prefill a query in a declared mode, using its registered sigil. |
| `.mode(sigil, scope)` | Declare a mode: typing `sigil` as the query's first character switches the list to the commands of `scope`, and the palette's memory to that scope's. |
| `.match_description_in(scope)` | Also match the description of this mode's rows, not only their title. |

<!-- /props:CommandPalette -->

#### Palette API

| Builder or method | Behaviour and default |
|---|---|
| `CommandPalette::new()` | Empty, closed palette; private search memory in scope `command`. |
| `.commands(list)` | The rows — a `Vec<Command>`, or one that changes (a `Signal<Vec<Command>>`, a function reading signals). A list that changes is followed: its rows are made again; the query field keeps its focus and editing. Rows that depend on what is typed (folder completion) read the query signal given to `.query(..)`: `.query(q).commands(move \|\| folders(&q.get()))`. Each command lists in its own mode (`Command::mode`), the default one when it names none. Given again, the new list replaces the last. |
| `.complete_selected()` | Replace the query with the selected row's optional completion text. Keeps the palette open and does not run the callback or record usage. Returns unhandled when no completion is available. Bound through `WidgetIntent::Complete` (`[keys.widgets] complete`, default Tab); ordinary palettes retain focus traversal. |
| `.mode(sigil, scope)` | Declare a sigil and its search scope. The first declaration is the default. Without declarations the search model's scope is the only mode, and leading punctuation is ordinary query text. |
| `.query(value)` | The full query, including any sigil — a text it opens with, or your `Signal<String>`, shared both ways (typing writes it; writing it is an edit the palette hears). A text given after your signal is written into it, so your signal keeps following. Default empty. Replaces an earlier named prefill. |
| `.query_in(Some(scope), text)` | Prefix the declared mode's sigil, then use the same query path. `None` or an unknown scope keeps the text unchanged. Sigils already in the text remain unchanged. Works before or after the mode is declared. |
| `.placeholder(text)` | Empty-query hint. Default `Type a command…`. |
| `.menu_tip(text)` | Tooltip of a row's ⋯ when it opens the row's menu (a row with one action names that action instead). Default `Open context menu`. |
| `.default_open(bool)` | Initial open state; default `false`. |
| `.panel_size(WidgetSize)` | `Small`, `Normal` (default), or `Large`: maximum width and row count. `Caption` uses Small and `Header` uses Large. Font size stays unchanged; the viewport caps the panel. |
| `.search(SearchModel)` | Supply shared search memory and matching options. Each declared mode uses its named scope in that same store. |
| `.select_next()` / `.select_prev()` | Move the selection and keep it visible. |
| `.match_description_in(scope)` | Also match the **description** of that mode's rows (`rank_with_secondary`), with the match highlighted in the description as well as the title; a title match still ranks above a description-only one. Off by default: a mode whose descriptions only explain a row already found (the command list) stays title-only. Heca turns it on in the `MODES` declaration of the sessions and notifications modes. |
| `.on_mode_enter(scope, callback)` | Run `callback` whenever the open palette **enters** that mode — when it opens in it (prefilled query or named mode, whichever order the builders ran in) and when the user types its sigil. Announced once per entry; leaving the mode and coming back, or reopening, announces it again. For a mode whose rows are not known until asked for: the host starts its request here, so every route into the mode asks. |
| `.run_selected()` | Run the selected callback, record its effective query and optional rank id in the active scope, then close. Dismissal records nothing. |

#### Command API

| Builder | Behaviour and default |
|---|---|
| `Command::new(label, callback)` | Required label and callback. The label is a text or one that changes (`Signal<String>`, a function): the row renames itself in place and is matched by its new name. A copy of a command is the same command, so a list given again with the same commands changes nothing. |
| `.completion(text)` | Optional query replacement for completion. When present, matching uses this text rather than the decorated label; highlight offsets are not applied to a different label. Default absent. |
| `.fallback(bool)` | Default `false`. Offer a matching creation/alternate action after matching suggestions, without changing their scores. Applies to typed and empty queries. |
| `.description(text)` | Optional muted second line; default absent. The selected description wraps; other descriptions truncate. Descriptions do not participate in matching **unless the row's mode opted in** with `match_description_in`; then they are matched and highlighted like the title, ranked below a title match. |
| `.path(text)` | A single-line second row for a path; preserves its trailing portion when shortened and exposes the complete value in a tooltip. Does not expand when selected. |
| `.detail(text)` | A separate single-line metadata row below the description or path, sized by the normal layout engine. |
| `.icon(Glyph)` | Optional leading icon; default absent. The icon column stays aligned for rows without one. |
| `.trailing(\|\| widget)` | Something at the end of the row's first line, after the title — any widget (a badge, a count). Handed as a way to **make** it, because a row can be built more than once. The title gives way to it on a narrow panel. Host-only (a function). Default absent. |
| `.keys([KeyCap, …])` | Add one binding as a row of keycaps. Repeat for several bindings — one per line, right-aligned, so two bindings never read as one long chord; default none. The active mode reserves one shared shortcut column. |
| `.id(text)` | Optional stable identity for ranking by past choices. Without one the row still matches and sorts, with no usage boost. |
| `.group(u16)` | Default `0`. Lower groups lead while the effective query is empty. Typing hands ordering to the matcher. |
| `.mode(scope)` | Assign the row to a declared mode. Default unset, meaning the default mode. |
| `.current(bool)` | Mark where the user already is, using the accent; default `false`. |
| `.preselect(bool)` | Start the empty-query selection here; default `false`. First matching claim wins. Typing selects the best match instead. |
| `.context_menu(ContextMenu)` | What else can be done with the row (a session's Rename, Terminate, Delete). The selected row (the list selects the row the pointer moves onto) ends in an outlined ⋯ button — the icon button a pane's header uses, kept apart from the keycaps by a theme spacing step, its box kept on the other rows so nothing moves — and the menu opens from it, from a right-click on the row, and from the keyboard's menu action while the row is selected. The row declares the menu (`List::item_menu`). A menu of **one** entry is not opened: the ⋯ runs it and its tooltip names it. Choosing the row still runs the command. Host-only (a menu holds functions). Default absent. |

`KeyCap::Nf(NfGlyph)` draws a picture in the icon face; `KeyCap::Text(String)` draws text.
Row text colours come from the theme, in every mode: the title is `foreground` when the row is selected
and a muted blend of it otherwise; the **second line (description, detail)** is `colors.muted` on a plain
row and, on the selected row, `foreground` at the overlay hint alpha (`interaction.menu_shortcut`) —
`muted` is nearly the colour of the selection fill, so it is not used there. Rows grow to fit their own
bindings and measured description. The widget owns selection,
mode filtering, search, history, panel drawing and dismissal; the caller supplies rows, callbacks,
words and optional shared memory.

**Something after a row's title** — `.trailing(|| widget)`: a badge, a count, a status, drawn on the
title's line, right of it; the title is cut to make room on a narrow panel. Given as a way to make it,
because a row can be built more than once. In heca, extensions and plugins add to a list's rows with
`extension.palette_list("session").render_item(|item, row| row.trailing(..))`, which arrives here —
see [`extending-heca.md` → The palette's lists](extending-heca.md#the-palettes-lists).

**A row of its own** — `.content(|| widget)`: shown instead of the palette's row (icon, title,
description, keys); the selection, the hover and the choice stay the palette's, and the label is
still what is matched. Given as a way to make it, for the same reason.

```rust
Command::new("work", run).trailing(|| Badge::accent("pro"))
Command::new("crimson", run).content(|| Flex::row().child([swatch, Label::new("crimson")]))
```

<!-- props:Command — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `.completion(text)` | Text inserted into the query by the configurable `complete` binding, without running. Matching uses this value, so a decorated label does not hide a valid suggestion. |
| `.fallback(yes)` | Offer this command after matching suggestions, such as creating a new value. Default false; the search score still orders commands within each category. |
| `.current(current)` | Mark this row as the one the user is already on — the focused pane, the active workspace. It is drawn in the accent, so you can see where you are in a list of near-identical names before choosing where to go. |
| `.preselect(preselect)` | Start the selection on this row, when the palette opens with nothing typed. |
| `.mode(scope)` | Which mode this command belongs to, named by the scope the palette declared for it (`CommandPalette::mode`). Unset, it belongs to the default mode. |
| `.description(text)` | An optional second line, muted — what the command does. |
| `.path(path)` | A single-line path below the title. Preserve its tail and expose the full value in a tooltip. |
| `.detail(text)` | A separate single-line metadata row below the description or path. |
| `.id(id)` | A stable identity, so past choices can rank this command. Usually the action's name. |
| `.group(group)` | Which block this command sorts into while the query is empty — lower first. |
| `.context_menu(menu)` | What else can be done with this row — a session row's Rename, Terminate, Delete. The row gets a ⋯ button at its end while it is selected, and the menu opens from it, from a right-click on the row, and from the keyboard's… |
| `.icon(glyph)` | An optional leading icon. |
| `.keys(chord)` | Add one binding, as the caps of its chord — `[Text("λ"), Nf(Shift), Text("e")]` draws `[λ] [⇧] [e]` at the right edge of the row. |

<!-- /props:Command -->

#### Native composition

```rust
use heca_grid_ui::{Command, CommandPalette};

let palette = CommandPalette::new()
    .mode(':', "command")
    .mode('!', "reports")
    .commands(vec![
        Command::new("Close", || {}).mode("command"),
        Command::new("Build report", || {})
            .description("Read the latest build results.")
            .id("build-report")
            .mode("reports"),
    ])
    .query_in(Some("reports"), "build")
    .open(open);                                   // your `Signal<bool>`: a key or a script writes it
// Place `palette` in the retained tree. The normal event router delivers its input.
```

Adding `! / reports` above declares its sigil and scope once; its rows name it. Both typing `!build` and
`query_in(Some("reports"), "build")` reach those rows. To add a built-in Heca mode, add one `Mode`
entry to `heca/src/chrome/surfaces/palette/modes.rs::MODES`, with its sigil, durable search-scope name,
row-source function, `search_description` (also match the rows' second line) and `on_enter` (an action to
run each time the mode is entered, for rows that must be asked for). `populate` declares each mode and gives every row, named by its mode, to one `.commands(..)`.
Keep existing scope names unchanged so saved searches still belong to the same lists.

#### Declarative hosts

A plugin can describe its own palette with typed constructors. Commands carry intents; the host
binds them to the native command callbacks, modes, query field and keyboard behavior:

```rust
use heca_view::{build::{Command, CommandPalette}, Intent};

let palette = CommandPalette::new()
    .mode('@', "editors")
    .commands([Command::new("Neovim", Intent::new("demo.open_editor")).mode("editors")])
    .query("nv")
    .opened(true);
```

A named palette includes its live query in `FormBindings`. In-place `opened` updates reuse that
native input; accepting a command clears the query as native acceptance does. `Command` is entry
data consumed by the palette, not a stand-alone widget.

To open Heca's existing application palette instead, dispatch its existing action:

```rust
use heca_view::{Intent, PropValue, ViewNode, WidgetId};

let button = ViewNode::new(WidgetId::Button)
    .text("Find a pane")
    .on_press(Intent::new("command_palette")
        .arg("mode", PropValue::Text("pane".into()))
        .arg("query", PropValue::Text("nvim".into())));
```

The matching action/RPC line is `command_palette mode=pane query=nvim`. `mode` and `query` are
optional. An unknown mode adds no sigil, preserving the default-query behaviour. Both routes use
the same palette declarations and dispatch selected rows through the action policy and confirm gate.

#### Input and focus

An open palette holds modal focus and occludes the viewport. The normal widget keymap resolves
configurable `menu_up`, `menu_down`, `activate`, `dismiss`, `menu_history_up` and
`menu_history_down` bindings to semantic `WidgetIntent`s. Raw text and editing intents reach its
query `Input`. No palette navigation keys are hardcoded. The signal given to `.open(..)` is written `false` on dismissal, which is the host's
notification; the caller does not handle individual row navigation or filtering.

### Menus — `MenuItem`, `Menu`, `ContextMenu`

**A menu is a DECLARATION, not something you place.** Both authoring paths say it the same way — one
line on the thing that opens it — and neither builds, sizes or anchors a panel. The framework takes
the anchor from whatever triggered it, dismisses it, and gives it the keyboard.

```rust
// Native — one builder on ANY widget, like `key`
row.context_menu(my_menu)
```

```rust
// Described — one field on ANY node, entries carrying Intents
ViewNode::new(WidgetId::Row)
    .menu([DropdownItem::with_intent("stop", "Stop", Intent::new("docker.stop").arg("id", id))])
```

Each entry is a `DropdownItem { id, label, intent, danger, enabled }`: `id` is its visual identity
(the icon and label resolve from the action catalog), `intent` is what it actually runs. They are
separate on purpose — a "Close pane" entry shows the `close` icon while dispatching
`close_pane_by_id` with the row's pane. Every choice goes through the one dispatch door, so the
interaction policy and the confirm gate apply exactly as they would for a keypress, and a plugin's
entry runs **its own** registered action rather than only heca's.

⚠️ **Do not add a `ContextMenu` widget kind.** A menu a plugin has to assemble out of parts is the
second path, and it will get the anchor, the dismissal and the keyboard half only approximately
right. Nothing declared means nothing opens; bubbling stops at the nearest declaration.


**Menus, split by what each part actually knows.**

| type | what it is |
|---|---|
| `MenuItem` | one row: either sugar (a label and an icon) or **any widget subtree** |
| `Menu` | a titled list of items. **Content only** — it knows nothing about triggers, anchors or keys |
| `ContextMenu` | a named presenter: contains one `Menu` and shows it on right-click or the host's `open_content_context_menu` action |
| `MenuBar` | *not built yet*: contains `Menu`s and shows them as a strip, on a click of a title or its own keybinding |

There is no fourth type, and **the panel is not one** — a `ContextMenu` *is* the panel it shows: it
holds the rows, lays them out, paints them and hit-tests them. The split above is at the joint a
menu bar proves is real: a `MenuBar` will show the **same `Menu` value** as a strip, with its own
trigger and keyboard convention. The trigger, the anchor and the shortcut belong to whatever
*contains* the menu; the menu is content, and stays reusable across every surface that shows one.

**The panel is a light [`Overlay`](#overlay) with real rows.** The menu realizes its entries as
[`Row`](#row)s wearing a menu entry's look ([`CursorLook::Pill`](#row)) — content, then the shortcut
and the quick-pick [`Keycap`](#keycap) at the trailing edge, laid out by the engine, never measured
by hand. The overlay places the panel at the anchor (`at_point_to`, kept inside the window) and draws
its frame: the accent edge at `panel_border` and its 12 px, 0.3 halo. The entry under the pointer is
the chosen one, asked of the framework's hover rather than hit-tested. `ContextMenu::rows()` and
`ContextMenu::panel_bounds()` read back the built panel; `ContextMenu::PANEL` is the name it carries
in a tree.

#### What you write

```rust
let ctx = ContextMenu::new("pane-menu").child(
    Menu::new("Pane", "What you can do with this pane")
        // sugar form — a label and an optional icon
        .child(MenuItem::new().label("Rename").icon(Glyph::Pencil).on_click(move || rename(id)))
        // composed form — any widget subtree, with props
        .child(MenuItem::new().child(|| {
            Grid::new().prop("gap", 10)
                .child(Icon::new(Glyph::Trash))
                .child(Label::new("Close"))
        })),
);

Row::new().child(Label::new(&pane.name)).context_menu(ctx);
```

**There is no row identity to declare, no path string, no menu id to register and no builder
registry**: the closure captured `id` in the loop that was already drawing that row. That is the
whole point of declaring the menu on the widget.

Getting a menu onto a row used to take **four** things, three of them invisible: a `context_path`
mapping a row key to a menu-id string, a builder registered for that id, the items, and — the one
nobody would think of — a `.key(..)` on the row (spelled `nav_key` then), because the host resolved
*what did you right-click* from a **position** and read the answer off that slot. A workspace header had the
first three and not the fourth: right-clicking it opened **nothing**, with no error and no failing
test. The design was the bug.

#### The two forms of a row, and why `child` takes a closure

`MenuItem::label` / `MenuItem::icon` are **sugar** for the row nearly every menu wants.
`MenuItem::child` takes any widget subtree instead, and **children win when both are given** — the
same precedence `Button` has.

`child` takes a `Fn() -> impl Component` rather than a widget **value** because a menu can be shown
more than once, and a widget subtree is owned (`WidgetModel`): handed over once, it is gone.
A *builder* can run again, which is what makes the whole chain — `MenuItem`, `Menu`, `ContextMenu` —
`Clone`, so one menu value can be declared on several rows and captured by handlers. It also means
the rows are built **at the moment the menu opens**, so `enabled(is_custom_name)` is an answer about
the state you are opening it in rather than the state it was written in.

The rows are **real children**, laid out by the same engine as everything else — `gap`, `grow`,
padding and font inheritance all work inside a row, and this widget contains no layout code of its
own: its light `Overlay` places the panel at the anchor.

A row's colour is decided at **paint**, from the theme and the row's state, and published to the
subtree with `PaintCx::with_content_color` — which is what lets a composed row (an `Icon` and a
`Label` an author wrote) read as `danger`, or dim when disabled, without knowing anything about
menus. The quick-pick keycap and the textual shortcut are the *menu's* affordances rather than the
row's content, so the panel paints them into space the row reserved, and a composed row never has to
lay them out.

#### Declaring it: a value or a closure

`MenuExt::context_menu` accepts either, via `IntoContextMenu`:

```rust
Row::new().context_menu(ctx.clone());            // a value — `ContextMenu` is `Clone`
Row::new().context_menu(move || build_menu(id)); // a closure — rows read state at open time
```

Universal, like `key`: an `Icon`, a `Label` and a plugin's own widget carry one on the same
terms as a `Row`, because the declaration lives on `Base`.

#### Two roads to show a menu

```rust
// 1. Declared on the widget — covers the two standard triggers.
Row::new().context_menu(ctx);

// 2. Shown from a handler — for a trigger you invent.
Button::from("More").on_click(move |ev| ctx.show(ev));
```

The declaration exists **because the keyboard needs it**: with the menu only inside a closure,
`prefix+F10` has nothing to find. Both roads run the same code — the declaration is
implemented in terms of `ContextMenu::show`.

#### Triggers, anchors, bubbling

| Trigger | Target | Anchor |
|---|---|---|
| `Event::RightClick` | the widget under the pointer | the pointer |
| the host's `open_content_context_menu` action (`prefix+F10`) | the focused widget | centre of the component declaring the menu, clamped to the viewport |

**The anchor is read out of the event**, never chosen by an author: `Event::position()` gives the
cursor, `Event::target_bounds()` gives the widget the event was delivered to (the router stamps it
once, at delivery). An event with neither shows nothing rather than guessing a corner of the screen.

Both triggers **bubble to the nearest ancestor that declares a menu**: you right-click the `Label`
inside a row, not the row; focus sits on a cell, and the menu belongs to the row. Bubbling stops at
the first declaring ancestor — **menus are never merged**, because a menu is a statement about one
thing. Nothing in the chain declares one ⇒ nothing opens, with no hidden fallback.

A host that wants **"right-click empty space"** puts a menu on the **root**, which needs no
empty-space hit-test: a click that lands between rows or below the last one simply finds nothing on
the way down and bubbles out to it.

> ⚠️ **A right-click needs a press *and* a release.** `RightClick` is synthesised from the pair on
> the same widget, so a host that delivers only presses produces no clicks at all and **no declared
> menu ever opens**. heca lints this in `heca/tests/pointer_funnel.rs`; it is not visible to
> behaviour tests, which dispatch both halves themselves.

#### The one host dependency

A menu opens above everything, which is a *layer*, and a widget cannot reach one. So the host
installs a sink once at startup — the same shape as `install_frame_request` — and every show posts
to it:

```rust
heca_grid_ui::install_menu_sink(move |menu, anchor| {
    // The menu arrives with its anchor; mount it as a layer.
    queue.borrow_mut().push((menu, anchor));
});
```

No `AppState`, no host type, in any closure a widget holds. `ContextMenu::after_select` lets the
host take the layer down after an entry ran, so an item stays a plain closure that knows nothing
about layers — requiring every author to close the menu they opened is a rule that gets forgotten
exactly once per menu.

#### Contributions — the plugin surface

`Menu::name("workspaces.pane")` is **optional**, and it is the only thing left of the contribution
design: a named menu is one a host can offer to everything mounted before it is shown, so a plugin's
"Open in container" can appear on a row it does not own. A menu without a name is closed and needs
nothing.

A contributed row has **no per-row payload**, so it acts on app state (the focused pane, the selected
row) rather than on the row the menu was opened for.

**A plugin never writes a closure.** It registers an action and contributes a row that names it; the
host turns those into `MenuItem`s whose behaviour is an `Intent` dispatched through the central gate,
so a menu entry gets exactly the policy and destructive-confirm a keypress or an RPC call gets. An
entry's **icon comes from the action** (`ActionCatalog::icon`), which is why the sidebar's "Close
pane" and the command palette's `close` cannot drift apart.

On a floating pane, the pane menu and header hide catalogued actions that the floating policy
blocks. This also applies to contributed actions. Native rows can declare their action with
`MenuItem::on_intent`. The component's own context menu is separate.

#### Behaviour and nav

- **Nav (host-driven, configurable)**: **no hardcoded nav keys** — as a vertical list the menu
  responds to `Event::Widget(WidgetIntent::{MenuUp,MenuDown,Activate,Dismiss})`, which the host
  resolves from the configurable `menu_up` / `menu_down` / `activate` / `dismiss` `[keys.widgets]`
  bindings (defaults ↑/Ctrl+k, ↓/Ctrl+j, Enter, Esc). Raw `Event::Key` is only a **quick-pick
  letter** that runs its entry directly. Hover highlights; click runs; outside-click dismisses.
- **`on_dismiss`** fires on **Esc / outside-click** — a *dismissal*, not a selection. Selecting an
  entry runs its `on_click` and then `after_select`.
- **Occlusion**: deliberately keeps the default `overlay_occludes` = `false` even while open, so a
  second right-click **re-anchors** the menu at the new point (the standard menu affordance).


### ToastStack

The typed described counterpart is `heca_view::build::ToastStack::new().item(ToastSpec::new(1,
"Build failed").action("retry", "Retry"))`. The host adapter owns the native queue signals and
reconciles cards by the numeric id, including updates through `WidgetRegistry::update_state`.
`on_action` emits the supplied intent plus `toast_id` (decimal text, preserving all `u64` ids)
and `action`; `on_dismiss` adds `toast_id`. The host owns removal and deadlines, as on the native
path. These bridge tests do not demonstrate a loaded WASM plugin.


An overlay that arranges a **host-supplied** set of notifications into a corner stack. **Presentation
only** — it owns no queue, lifetimes, auto-dismiss timers, or dedup; that's the app's job. The host
owns a `Signal<Vec<ToastSpec>>` (its render list); the stack reconciles cached [`Toast`](#toast)
widgets by **id** (each keeps its hover/flash state), corner-anchors them on the overlay layer,
slides new ones in, routes events to the toast under the cursor, and reports
`on_dismiss(id)`/`on_action(id)` back — the host then removes the id (which reflows the rest). It is
overlay-active only while it has toasts, and **passes through** what misses every toast.
For synchronized lifetimes, `ToastStack::from(items)` takes a signal of `(ToastSpec, Option<ToastClock>)`
pairs. The spec supplies the total duration; `ToastClock::Running { sampled_at, remaining }` supplies
the time left at receipt on the window's monotonic clock, and `ToastClock::Paused(remaining)` holds
the bar still. `None` uses the ordinary local countdown. An `Instant` never crosses the wire.
Its `overlay_occludes(pos)` reports the **cards'** rects (not the whole corner), so a host gate
like "right-click opens the page menu" skips points a toast covers while staying live elsewhere
(see [`Component` trait](#component-trait)).

**A card occludes hover too.** A pointer *move* over a card is consumed, so controls behind it stop
lighting up while a toast is over them; moves between and outside the cards still fall through, and
a button next to the stack keeps hovering as it always did.

**The cards are real children, and the engine lays them out.** The stack is a viewport-sized box
whose `justify`/`align` come from its corner, with its gap between the cards and its margin as
padding — it measures, positions, hit-tests and routes nothing. That is what makes a notification's
action **reachable by keyboard at all**: the picker walks the laid-out tree, so a card kept beside
it in a private list could never be lettered, and hover never reached inside one (the framework
marks hover along the hit-test target's ancestor chain, and a hand-delivered move marks nothing).

**A corner means the window's corner.** A host mounts its layers however it likes — a column of
viewport-sized siblings gives each one a *share* of the height — so the stack anchors the finished
group against the viewport the layout pass stamped on it, in `on_layout`. The arrangement is still
entirely the engine's; only which corner meets which corner is left.

- **Construct**: `ToastStack::new(items: Signal<Vec<ToastSpec>>)`; `.position(ToastPosition)`,
  `.gap(space)`, `.margin(space)` — each fixed or a value that changes, followed while cards are up
  (a corner changed in the settings moves the cards there on the next layout).
- **`.max_lines(n)`** — the most lines each card's title and body may take: a count, or a value
  that changes (a config value the host owns), followed by every card, those already up included.
  The stack holds no number of its own.
- **`.hovered(Signal<bool>)`** — the stack writes whether the pointer rests on a card, so the owner
  of the cards' lifetime can hold them still.
- **`.room(Signal<usize>)`** — the stack writes how many cards of the tallest one's height
  fit the window's height (with its margin and gap). The host decides what to show with it: heca's
  notifications show that many, up to `max_visible`.
- **Intents**: `.on_dismiss(|id| …)` (× clicked), `.on_action(|id, key| …)` (an action clicked —
  `key` is that action's own name, because a card may offer several and "which card" alone would
  not say what to do).
- **`ToastSpec`**: `ToastSpec::new(id, title).severity(..).icon(..)?.body(..)?.action(key, label)*.dismissible(bool)`
  — plain data the host owns, with **no closures**. A card already up **follows its spec**: change
  the title, severity, icon, body or × of an id in the list and that card shows it, with no new
  card. An action is a `key` the host maps back, which is the only form that also survives an RPC
  call or a plugin.
  heca's own notifications keep it that way: a notification button made with
  `NotificationAction::run(label, || …)` runs a closure kept in the notification store on the server,
  and the card still carries only its key (see
  [Notifications with a button of their own](extending-heca.md#notifications-with-a-button-of-their-own)).
- **Several actions, each a real control.** `actions: Vec<ToastAction>` where
  `ToastAction { key, label, variant }`. `.action(key, label)` appends one in the default variant;
  `.action_with(ToastAction::new(..).variant(..))` is the full form and the sugar builds it, so
  there is one path and not two. A notification that can be retried *and* inspected needs two, and
  "one action" was a widget limit rather than a real rule.
- **The stack never chooses how an action looks.** The variant rides on each `ToastAction` (default
  `Primary`), so a card can carry a primary "Retry" beside a ghost "Dismiss". One face hardcoded in
  the widget is wrong for somebody every time.
- **One position vocabulary for the card and the stack.** [`ToastPosition`](#toast) places both —
  `TopRight`/`TopLeft`/`TopCenter`/`BottomRight`/`BottomLeft`/`BottomCenter` — so "top right" means
  the same thing said either way. It replaced a separate four-member `ToastCorner`, which said the
  same thing in a second spelling and could not express the centres.
- **A dropped card leaves before it goes.** Remove its id and the stack plays that card's exit,
  keeping it in place until the gesture has finished — so a notification is never cut off
  mid-dismissal.

```rust
let toasts = signal(Vec::<ToastSpec>::new());            // the app's render list
let stack = ToastStack::new(toasts)
    .position(ToastPosition::TopRight)
    .on_dismiss(move |id| toasts.update(|v| v.retain(|s| s.id != id)))
    .on_action(move |id, key| run(id, key));             // `key` says WHICH action

// The app pushes plain data — two actions, each with its own face:
toasts.update(|v| v.push(
    ToastSpec::new(1, "Build failed")
        .severity(ToastSeverity::Danger)
        .body("3 errors in heca-grid-ui")
        .action("rebuild", "Retry")
        .action_with(ToastAction::new("open_log", "View log").variant(ButtonVariant::Ghost)),
));
```

> Same host wiring as `Dialog` (route pointer to the overlay first). Auto-dismiss/timers live in the
> app: run a timer, then remove the id from `items`.

---

Dialog panels use the theme’s `[dialog] max_width_em` cap (40 font units) and remain bounded by narrow windows. The common `.max_width(..)` overrides that cap. Legacy `.panel_size(width, height)` and `.panel_max_width(width)` remain compatibility aliases. Width, height and constraints belong to the visible panel; the modal scrim and input coverage still fill the viewport. The composed Overlay preserves explicit panel maximum dimensions.

<!-- props:ToastStack — written by scripts/widget-props.py; do not edit by hand -->

**Constructors and properties** (from the code):

| | what it does |
|---|---|
| `new(items)` | A new stack bound to the host's `items` signal (the render list it owns). |
| `.position(position)` | Where in the window the stack sits (default `ToastPosition::TopRight`). |
| `.gap(gap)` | Gap between stacked toasts — pixels or a step, or one that changes. |
| `.margin(margin)` | Inset from the viewport edges — pixels or a step, or one that changes. |
| `.hovered(hovered)` | Report whether the pointer is resting on a card, into a signal the host owns. |
| `.room(room)` | Report how many cards fit the window's height into a signal the host owns: the cards laid out tell how tall one is, and the window how tall the column may be. |
| `.max_lines(max_lines)` | The most lines a card's title and body may each take — a count, or a value that changes (a config value the host owns), followed by every card, the ones already up included. |

<!-- /props:ToastStack -->

## Providers and regions

This section documents the **Heca host API** (`heca`), separate from the GPU-free widget library.

A **widget** builds a piece of UI. A **`Provider`** contributes a dock to the window chrome; the
host builds and mounts its content. You do not construct or access the workspace's internal
`DockView` to add your own dock. Compose its content from the public widgets instead.

**The cards are shown in an [`Overlay`](#overlay)** placed in the window's corner
(`.corner(ToastPosition)`): light, leaving the keyboard and the page alone, drawing no frame of its
own (each card is its own surface), open while any card is on screen. `ToastStack::cards()` reads
the cards in the order they are shown; `ToastStack::CARDS` is the name the column carries in a tree.

### Why a region and a provider are not components

Everything else on this page is a component: built in one expression and placed in a tree (THE
SYNTAX). These two are not, on purpose.

- **A region is a shared place, not something you build.** The two sidebars and the two bars already
  exist in the window, and many hands fill them — heca adds its docks, every extension and plugin
  adds its own from its own code at its own time, and the user's config moves them. No single place
  writes a sidebar's tree, so there is nothing to construct. A region is reached by name and changed
  with operations, the way a page reaches `document.body` and calls `appendChild` / `remove`:
  `regions("sidebar.left").append(..)`.
- **A provider is a dock's controller, not its look.** It is what the dock *is and does*: an id and a
  kind (the namespace of its config and actions), a life (it is started once, subscribes to events,
  declares actions, and is dropped with them when taken out), what the host needs to place it (title,
  accepted regions, whether it moves or folds, whether the user may add more of its kind), and its
  content. **The content is the component** — `build_contribution` returns ordinary widgets written in
  THE SYNTAX. The dock lives long and its UI is built from it many times (each time the region is
  drawn anew, and again when a reload makes the dock anew), so identity and behaviour stay in the
  provider and the look in the widgets it builds. Its cursor, scroll and focus live in the window's
  shared state under its id, so a dock made again finds them.

### How it works

1. Write a type implementing `heca::Provider`; build its content in `build_contribution`.
2. Add it: `regions("sidebar.left").append(|| MyDock::new("id"))` — from anywhere on the window's
   thread, before `heca::run` or while the app runs. The call is queued.
3. The window's host applies the queue as the window starts and then on every frame. It seats the
   dock where the user's `[[docks]]` says (else where the call said), in the order and share the
   entry or the code gives. The runtime starts work only for placements that survive the queue.
4. Each time the region is drawn anew it calls `build_contribution` and wraps the widgets with what
   is the host's: keyboard focus, the `prefix+/` letters, the dock's share and place.
5. Taken out — `regions(..).remove(id)`, or `"none"` on a reload — the dock is dropped with its
   subscriptions; added as a recipe, a reload can make it again.

Acting on a dock from elsewhere goes through its id (the `chrome.container.*` actions, the actions it
declared, `remove`) or through a signal its author kept. **Not yet:** a handle to an added dock to call
its methods, index-based access, and `regions(..)` from any thread (its queue is per thread, so a
call from a background worker or a server-side service is lost) — all planned in F013.

Write a provider, then place it — usually **before `heca::run(..)`**, but a call made while the app
runs is applied too, at the next frame:

```rust,ignore
use heca::{PlaceDock, regions};

regions("sidebar.right").append(|| MyDock::new("tools"));    // a recipe: heca can make it again
regions("sidebar.right").append(MyDock::new("scratch"));     // the dock itself: it works, but once
                                                              // out it comes back only on restart
regions("sidebar.left").prepend(|| MyOtherDock::new("outline"));
regions("sidebar.right").append(|| MyDock::new("logs").flex(2.0).order(-1));
regions("sidebar.left").remove("workspaces");
regions("sidebar.right").retain(|id| id != "notes");

heca::run("heca");
```

`MyDock` and `MyOtherDock` stand for your types implementing `heca::Provider`; they are not built-in
widgets. The complete compiling example is
[`heca/examples/extend_heca.rs`](../heca/examples/extend_heca.rs): its `Notes` provider builds a
label and a Terminal, then adds that dock to `sidebar.right`.

| What you want | Public API | Meaning |
|---|---|---|
| Add at the end | `regions(name).append(provider)` | One provider or an array/`Vec` with a common element type. Chain calls for different types. |
| Add a dock heca can make again | `regions(name).append(\|\| Provider::new(..))` | A recipe instead of the dock: when the user's `[[docks]]` brings it back after a reload (`"none"` → a region), heca makes it again. |
| Add at the start | `regions(name).prepend(provider)` | A collection keeps its own order. |
| Remove a dock | `regions(name).remove(id)` | Remove the dock with that id, **whichever region holds it** (the user may have moved it). Not made again by a reload. |
| Keep selected docks | `regions(name).retain(predicate)` | Filter the region's current list by placement id. |
| Choose visual order | `provider.order(value)` | Lower first; ties keep insertion order. Accepts a number or an order path such as `[0, 5]`. |
| Choose a share | `provider.flex(parts)` | Overrides the share requested by the provider's body. |
| Set space between docks | `regions(name).gap("3")` | Uses the shared spacing vocabulary. |

Region names are `sidebar.left` and `sidebar.right`. **The bars are not dock regions**: they hold bar
items (see [Bars and bar items](#bars-and-bar-items)), and `regions("bar.top")` is reported and does
nothing. An unknown name is reported and changes nothing. Calls are queued and applied as the window starts, then at every frame,
so a dock can be added or removed while the app runs.

**Where a dock goes, in what order and how big is the user's word first.** The config's `[[docks]]`
entries — by kind (`name`) or by dock (`name` + `id`; that one wins) — give a `location` (a region or
`"none"`), an `order` and a `flex` ([configuration](configuration.md#where-docks-start)):

```toml
[[docks]]
name = "tools"               # every dock of the kind `tools`
location = "sidebar.left"
order = -1

[[docks]]
name = "workspaces"
id = "workspaces.2"          # an id no code added: a second workspaces dock, made by `spawn`
location = "sidebar.left"
flex = 2
```

What an entry does not say, the `regions(..)` call and the dock's `.order(..)` / `.flex(..)` say.

**More docks from the config — `Provider::spawn`.** An entry with an id no code added asks a dock of
that kind for another one under that id. Implement
`fn spawn(&self, id: &str) -> Option<Box<dyn Provider>>` to allow it
(`Some(Box::new(MyDock::new(id)))`); the default `None` means the kind is placed by code only, and
such an entry does nothing. heca's workspaces dock allows it. A dock made this way lives as long as
its entry: removing the entry and reloading removes it.

**Reload.** On `prefix+Shift+r` each dock whose entry changed is moved, reordered, resized, taken out,
made again (a recipe, or a dock spawned from the config) or added; a dock added as itself comes back
from `"none"` only with a restart, and heca says so. Docks whose entry did not change stay where
they are, even if the user moved them by hand. A dock's cursor, scroll and folded state are kept by
its id, so one made again finds them.

**How `append` takes both a dock and a recipe.** Rust cannot have two `append`s, so the
`IntoDocks<M>` trait carries a hidden mark (`AsDock`, `AsRecipe`, `AsPlacedRecipe`) that tells a dock,
a recipe and a recipe that also says `.flex` / `.order` apart. Nobody writes it.

The older `left-sidebar` / `left` spellings are also read by the shared region-name parser.
`retain` changes the existing list; Rust's `filter` would instead build another collection. Regions
take no numeric dock indexes or per-dock size lists: appending another provider must not invalidate
another dock's placement. A placer's `.order(..)` / `.flex(..)` overrides the values on the dock's
own body; ties keep insertion order, and spacing belongs to the region.

`Provider::id()` identifies a **placement**. `Provider::kind()` identifies the component type and
its action/config namespace; it defaults to `id()` for the single-placement case. Two placements of
one component have different ids, so their focus, cursor and scroll state remain separate (a
`[[docks]]` entry's `name` is the kind, its `id` the placement). Implement `supported_regions`,
`title` and `build_contribution` to describe the dock. Where it starts is not the dock's to say:
`[[docks]]` in the user's config and `regions(..)` in code place it. A provider with lifecycle
work marks its trait implementation `#[heca::provider]` and declares `#[lifecycle] impl` on the
provider itself. Its mount result survives hiding or moving the dock. The optional
`spawn(id)` lets the user add more docks of the kind from the config (above). The host owns its
mounting, frame, layout and event delivery.

Build the contribution with `ContainerContribution::new(self, |ctx, build| widget)` inside the
provider's `build_contribution` method. Its metadata comes from the provider methods above;
the closure returns an ordinary component or layout, and allocation stays inside Heca:

```rust
fn build_contribution(&self, _ctx: &ChromeCtx<'_>) -> Contribution {
    Contribution::Container(ContainerContribution::new(self, |_ctx, _build| {
        Flex::column()
            .child(Label::new("No notes yet"))
            .child(Terminal::new("scratch").title("Scratch shell").grow(1.0))
    }))
}
```

A plugin-owned terminal uses the extension handle described in [Terminal](#terminal), preserving
its owner namespace. Both constructor forms are ordinary children. A named layer likewise accepts
a plain factory: `demo.layer("detail").view(|cx| Overlay::new().panel(content(cx)))`.
No author boxing, cast or host registry handle is needed for either factory. The complete
compiling example is [`extend_heca.rs`](../heca/examples/extend_heca.rs).

At runtime, already mounted docks can be moved and reordered through registered actions such as
`chrome.container.move_to_region`, `chrome.container.reorder_before` and
`chrome.container.reorder_after`. That action path is separate from the startup list above.

### Plugin startup parity

Native Rust consumers use the public API above. A sandbox plugin sends a typed, serializable
contribution; it does not pass a Rust `Provider`, widget object or closure across the boundary.
The host-owned adapter must offer the **same startup operations and ordering semantics**, apply
them in the startup sequence before mounting the final region list, and retain the plugin's owner
identity. A guest-side filter needs a serializable operation or a guest-evaluated result; a Rust
`retain` closure cannot be sent to the host.

The WASM loading/contribution adapter is **planned, not implemented** (P022(F003)/T075). Its required acceptance is an
actual plugin adding, prepending, removing, retaining and ordering startup docks with the same result
as native code, including defined behavior for unknown regions/ids and calls after startup. Until
that adapter is delivered, a native example or serialized tree alone is not proof of plugin runtime
support. See [Writing a plugin](plugins.md#adding-a-dock-to-a-region) for the boundary and authoring model.

---

## Bars and bar items

The top and bottom bars are **shared places that hold items**, reached by name like a region, with a
different door because an item is not a dock: it has no header, grip, fold or resize, it is sized to
its content, and a dock cannot be put in a bar (nor an item in a sidebar) — a compile error.

```rust
use heca::{BarItem, ChromeCtx, bars};

struct Title;

impl BarItem for Title {
    fn id(&self) -> &str { "title" }                       // what config and RPC address
    fn build(&self, cx: &ChromeCtx<'_>) -> WidgetModel {   // built with the context a dock gets
        Label::new(cx.state().window_title()).into()  // binds a signal, follows it in place
    }
}

bars("bar.bottom").end(|| Title);                     // start | center | end
bars("bar.bottom").start(Title.order(2).flex(1.0));   // where it sits, and a share of the room left
bars("bar.bottom").remove("status");                  // by id, wherever it is
bars("bar.bottom").retain(|id| id != "title");
```

| What | Where it is said |
|---|---|
| which items a bar holds, and the part of each | `bars(..).start / center / end`, queued and applied as the window starts and every frame |
| where an item sits | `.order(..)` on the item, or on the item as it is added (that wins) |
| how wide it is | its content, as in the DOM; a fixed width is the item's own `.width(..)` on what it builds |
| a share of the room its part has left | `.flex(n)` on the item, or on the item as it is added (that wins): `2` is twice an item at `1`, `0` is as wide as its content |
| the user's say | `[[bar_items]]` ([configuration](configuration.md#what-the-bars-hold)) — beats the code's |
| a change from a script | `bar.add`, `bar.move`, `bar.remove` — beats everything until a restart |

The order is read at every step: RPC, then the user's `[[bar_items]]`, then what the placer said, then
the item's own. **The bar never sizes an item**: an item with no `flex` is as wide as its content,
and `flex` only divides what the part has left once every item took its own width. No method takes
an index: an item inserted by a plugin would shift everyone after it.

**The shell.** A bar is a `Surface` holding a `Grid` of three tracks, `1fr auto 1fr`, with a `Flex` row
in each (the parts `start`, `center`, `end`): the middle track is as wide as its items and the two
outer ones share what is left, so the middle part is centred in the whole bar whatever the sides
hold. The shell owns the part, the height, the fill and the air inside — one theme step above and
below an item and two at its sides — so an item sets none of it, and a bar is never squeezed below its
height. The bottom bar has a thin rule along its top edge.

An item that shows a value binds the signal the chrome store keeps for it (`cx.state()`:
`status_segments()`, `active_workspace_name()`, `window_title()`, `column_dots()`), so it changes in
place with nothing rebuilt. The columns' dots are a [`DotStrip`](#dotstrip).

---

## Declarative UI model (`ViewNode`)

`ViewNode` (`heca-view/src/node.rs`) is the **serializable UI description** that both native code
and plugins author, and that the host mapper `realize()` turns into a retained tree of the widgets
above. It's the SwiftUI/Flutter-style layer: you *describe* the UI as data; the host builds it. This
is how a plugin declares UI (it can't ship Rust widgets), and the ergonomic native path too.

### The model — a node is four things, all its own

| Part | What it is |
|------|-----------|
| `kind` | which widget (`WidgetId`: `VStack`/`HStack`/`Row`/`Label`/`Button`/`Input`/…) |
| `props` | this node's **own** values (`name → PropValue`) — **per node, not inherited** |
| `events` | this node's **own** `event → Intent` bindings (`press` / `change`) — an action **id**, never a closure (keeps it serializable) |
| `children` | a **`Vec<ViewNode>`**, each a full node with its *own* props/events/children |

**Props are per-node.** `.prop("gap", …)` on a `Column` styles *the column*, not its children — the
props sitting next to `.child(…)` calls belong to the node you called `.prop` on (the container). A
child is styled by putting props on *that child*. The builder chains for ergonomics but children are
a plain vector, and **one builder takes either shape**: `.child(n)` appends one and `.child([a,b])`
appends many, so `Column().child(a).child(b)` ≡ `Column().child([a,b])`. Same on the native side
(`Parent::child`), so neither authoring path has a plural spelling to discover.

### Style props — every kind, no list

**Any field of [`Style`](#style--layout-enums) is a prop on any kind**, spelled exactly as the
field is — both halves:

- **Layout**: `padding`, `margin` (+ per-axis and per-side), `gap`, `align`, `align_self`,
  `justify`, `justify_items`, `justify_self`, `direction`, `width`, `height`, min/max sizes,
  `flex` (n parts of the parent — [Shares](layout.md#shares)), `order` ([Order](layout.md#order)), `flex_grow`, `flex_shrink`, `hidden`, `grid_cell`, `size`.
- **Appearance**: `fill`, `border`, `glow`, `accent`, `radius`, `font_size` (a text step name or pixels).

`realize` never enumerates them — it merges by name against each half's own fields. Add a field to
either and a description can set it with **no change to the mapper**.

#### Appearance: the theme is the default, not a wall

Appearance is an ordinary property, on every widget. `Visual` used to be deliberately
unserializable, putting it out of a description's reach by construction; it no longer is.

**Set nothing and you follow the theme** — which is what most widgets should do. That is not a new
behaviour bolted on: `fill` / `border` / `glow` are `Option`, and `radius` / `font_size` use a
`0.0 = inherit` sentinel, so "unset" already meant "ask the theme" at paint time. A widget that
overrides nothing is unaffected by any of this.

A **colour** is written two ways, and the difference matters:

```rust
.prop("fill", PropValue::Color("accent".into()))     // a theme token — PREFER THIS
.prop("fill", PropValue::Color("#ff8800".into()))    // a literal (also "#ff8800cc")
```

A **token name** is one of the theme's own colour fields (`accent`, `foreground`, `muted`,
`border`, `danger`, `warning`, `success`, …). The accepted vocabulary *is* that field list — add a
colour to the theme and a description can name it, with no table to update anywhere. It resolves
against the theme the tree is built with, and a theme reload rebuilds every tree, so a token-named
override **follows the new theme**.

A **hex literal** is exactly the colour it says and does not track the theme. That is the trade you
make by writing one.

A colour that is neither — a misspelled token — is dropped like any other bad value: that one
property is skipped and its neighbours on the same node still apply.

This reaches a **widget's own colour builders** too, not only the style halves: `Label::color`,
`Icon::color`, `Tag`'s hue and `Row::highlight` are all ordinary props now.
The host resolves a token to hex before the value crosses into the library, so `heca-grid-ui` still
knows nothing about themes and `Color::from_str` still only knows hex.

A colour that follows from what a widget *is* is not an override at the call site: a destructive
`Dialog` says its message in the danger colour because of `Dialog::danger(true)`, which puts
`content_tone(Tone::Danger)` on its body — CSS's inherited `color`, by meaning. The confirm prompt
just asks for a destructive dialog (`ModalSpec::danger`).

Values read the way you would write them:

```rust
ViewNode::new(WidgetId::VStack)
    .prop("padding", PropValue::Int(12))                     // px
    .prop("width",   PropValue::Text("50%".into()))          // "auto" | 240 | "50%"
    .prop("justify", PropValue::Text("space_between".into())) // enums by name, snake_case
    .prop("gap", PropValue::Text("2".into()))                 // a spacing step: "2" = 8 px
```

The merge lands **on top of** the constructed widget, so a widget's own constructor settings survive
any property the node doesn't mention — a `Scroll` keeps the zeroed min-sizes and shrink factor that
let a viewport be smaller than its content.

<a id="spaces-on-the-wire"></a>
#### Spaces on the wire: a number, or a step of the rhythm

A space — `gap`, `padding`, `margin`, and their per-axis and per-side overrides — takes either
form, the same two a call site writes (full reference: [Writing a space](#writing-a-space)):

```jsonc
"gap": 8          // eight pixels
"gap": "8px"      // the same
"gap": "2"        // a step of the spacing scale: "0", "px", "0.5", "1" … "96" ("2" = 8 px)
```

**Prefer the step.** It is the theme's: a theme that retunes `[spacing] "2"` changes every gap that
names it, with nothing rewritten; a pixel count is fixed wherever it is written.

A value neither form can read is ignored and the widget keeps its own default, like every other
property here — one bad value costs only itself.

**There is no list of allowed property names**, here or anywhere: a property is accepted when its
value fits that layout field's type, which is why `gap` learning a second spelling needed no table
to be updated. That is the rule in [`plugins.md` § 8](plugins.md); it is also why **renaming** a
layout field is a wire break.

⚠️ **Two retired names are still read**, so no existing tree breaks: `gap_spacing` → `gap`, and
`pad_spacing_x` / `pad_spacing_y` → `padding_x` / `padding_y`. They were the step half of the old
two-property pair. **Nothing writes them** — the SDK builders emit only the surviving name, held by
`spacing_is_written_under_one_property_name` — and they should not appear in anything new. They are
mapped in one place, in the property merge; that map is the cost of the rename and should stay
short.

#### Sizes: the three spellings, and the one number written two ways

A size — `width`, `height`, `min_*`, `max_*`, and the per-side margins — accepts exactly three
forms, the same ones CSS does:

| written | means |
|---|---|
| `240` / `"240"` / `"240px"` | logical pixels |
| `"50%"` | **a fraction of the parent** |
| `"auto"` | sized by content and flex rules |
| *nothing at all* | **fills the parent across the cross axis** — CSS `align-items: stretch` |

There is **no second vocabulary for plugins**: the same `Length` deserializer reads a described
tree, an RPC message and a config file, so what an author writes is what the app's own code gets.

⚠️ **`"50"` is fifty pixels, not half** — exactly as in CSS. The `%` is what makes it a fraction.

⚠️ **The same value is spelled two ways on purpose.** On the wire it is `"50%"`, because that is
what an author writes; in Rust it is `Length::Percent(0.5)`, because that is the fraction taffy
takes underneath. One translator does the conversion — `Length`'s `Deserialize`/`Serialize` in
`heca-grid-ui/src/style/length.rs` — and it round-trips, which is what the layout merge relies on. So a
plugin never sees `0.5` and native code never sees `"50%"`, and neither has to know the other
spelling exists.

Through the typed SDK the same thing is `width_pct(0.5)`, which emits `"50%"` for you
(`a_percentage_width_is_written_the_way_length_reads_it`); that a fraction really lands at half the
parent is held by `a_described_node_stretches_to_its_parent_like_css`.

### Identity props — `key` and `hintable`, on every kind

Two more props are read for **every** kind, for the same reason the style halves are: they live on
`Base` and every widget has them, so they belong to no widget's builder surface.

| Prop | Type | Meaning |
|---|---|---|
| `key` | `Text` | **This node's identity**, when it is one of a collection you are iterating — see [Identity](#builder-traits). Written into `Base::key`, the same slot a native `.key(..)` writes. |
| `hintable` | `Bool` | `false` keeps the node **out of the picker**, however actionable it is. Default `true`. |

```rust
// Typed builder (heca_view::build):
Row::new().key(pane.id).hintable(false).on_press(Intent::new("focus_pane"))

// Raw node:
ViewNode::new(WidgetId::Row)
    .prop("key", PropValue::Text("pane:7".into()))
    .prop("hintable", PropValue::Bool(false))
    .on_press(Intent::new("focus_pane"));
```

`key` is required **in a collection and nowhere else**, and a description that breaks that is
reported before it is realized — see
[Forcing a `key`](#forcing-a-key--a-warning-not-a-type). `heca_view::unkeyed_collection_items`
is the check, and it lives in `heca-view`, which compiles without anything that draws, so a plugin's
own build can run it against its own tree.

### Widget props — the builders decide, not a list

`realize` names no widget property. Each widget **generates** its property surface from its own
builders, so what a description can set is decided in one place — the widget:

```rust
#[props]
impl Input {
    #[prop] pub fn placeholder(mut self, s: impl Into<String>) -> Self { .. }
    #[host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(self, f: impl Fn(String) + 'static) -> Self { .. }
}
```

Every builder must be one or the other. A builder that is neither **fails the build** — being left
out silently is exactly how `Input::placeholder` and `ScrollRegion`'s second axis stayed unreachable
for months. A drift guard additionally fails when a whole widget has no surface.

**Order never matters.** Properties are applied after children are attached, so a builder that
reads its children sees the real ones. `#[prop]` rejects any
argument, so a sequencing hint cannot be reintroduced widget by widget.

Deliberately not properties, each with its reason recorded in the code: closures (behaviour crosses
as an `Intent`), composed content (use `children`), and builders bound to live host signals.
Appearance is in that group today and is moving out.

### Props & events by kind

The table below is a **reader's summary** — the widget's builders are the authority. These are the
props a kind reads in addition to the layout set above.

Missing/mistyped props are ignored (the widget keeps its default) — the model is untrusted input,
and a bad value costs only itself: the good props on the same node still apply.

**A number keeps its full precision** until the builder takes it, then becomes the builder's type in
one place (`PropInput::as_f64` / `as_f32` / `as_whole::<T>()`): a whole-number builder (`u8`…`u64`,
`i8`…`i64`, `usize`) gets it rounded and held inside its range — a negative count is `0`, a too-large
one the largest, never wrapped. So an epoch time in milliseconds (`Elapsed::at_millis`) arrives exact.

> **A `Button`'s children are its content, and they win.** A Button node *with* children is realized
> as an empty button holding them (an arbitrary tree, any depth); a **childless** node falls back to
> its scalar sugar — `text` → a bold `Label`, `icon` → a leading `Icon` — which builds the very same
> children. See [Button → the two ways to build one](#the-two-ways-to-build-a-button--same-widget-same-retained-tree).
> A widget with **several places** for children (a `DockFrame`'s
> header) takes a `slot` prop on the child — see
> [Named child slots](#named-child-slots-the-slot-prop).

| Kind | Props it reads | Events |
|------|----------------|--------|
| `VStack` / `HStack` | (layout only — see above) — the plain boxes | — |
| `Row` | `active`, `nav_selected`, `marker` (`bar` \| `check` \| `none`) + children | `press` |
| `Card` | `text` (title) + children | — |
| `Surface` | (container — children only) | — |
| `Panel` | `text` (the heading; omit it and no header row is drawn) + children | — |
| `Scroll` | `axes` (`vertical` / `horizontal` / `both`, default vertical) + children | — |
| **`Overlay`** | `blocking` (Bool, default `true`), `blur` (Bool, default `false` — blur what is behind it, at the theme's radius), `decorated` (Bool, default `true` — `false`: no panel fill, border or shadow, the content sits on the backdrop), `open` (Bool), `animation` (`none` / `fade` / `zoom` / `zoom_fade`), **+ children** = the panel (one child *is* the panel; several are stacked into one) | — (dismissal is the host's) |
| `Label` | `text`, `bold`, `italic`, `underline`, `strikethrough` (Bool) | — |
| `Caption` | `text` (blank collapses the whole caption); common size/tone/layout properties | — |
| `Badge` / `Tag` / `Alert` | `text` | — |
| **`Button`** | `variant`, `size`, **+ children** (the content); `text`, `icon` = the **childless sugar** | `press` |
| `BadgeButton` | `text`, `variant`, `size` | `press` |
| `Icon` / `IconButton` / `RailCell` | `icon` (Glyph **name**), `size` | `press` (button/rail) |
| `Input` | `value` (the plugin's text) or `default_value` (where it starts; a bare `text` is read the same way), `placeholder`, `name`, `multiline`, `max_lines` | `change` — carries the new text, `submit` |
| `Line` | `start_x`, `start_y`, `end_x`, `end_y`, `arrows` | — |
| `TreeLayout` | parent first, then branches as children | — |
| `MessageList` | `message`, `visible_lines`, composed children | — |
| `Toggle` | `value` (Bool, the plugin's) or `default_value` (Bool, where it starts), `name` | `change` — carries the new state |
| `Checkbox` | `value` (Bool, the plugin's) or `default_value` (Bool, where it starts), `text` (label), `name` | `change` — carries the new state |
| `Gauge` | `value` (Float) | — |
| **`Choice`** | `value` (Text/Int), **+ children** (the content); `text` = the **childless sugar** | `press` (standalone only) |
| **`Select`** / **`Tabs`** | `value` (Int, the plugin's) or `default_value` (Int, where it starts), **+ `Choice` children** (the options) | `change` — carries the chosen **value** |
| **`ItemGroup`** | `text` (header), `expanded` (Bool), **+ children** (the rows) | `toggle` — carries the new `expanded` |
| **`MarkerGroup`** | `active` (Bool), `nav_selected` (Bool), **+ children** | — (an indicator) |
| **`Grid`** | `columns` / `rows` / `areas` (List of CSS-like strings), `align` + `justify_items`; per-**child**: `area`, `column`/`row` (CSS lines), `column_span`/`row_span`, `align_self` / `justify_self` | — |
| **`DockFrame`** | `text` (title), `expanded` / `frameless` / `active` / `nav_selected` (Bool); **slots**: `header`, else body | `toggle` |
| **`Toast`** | `text` (title), `severity`, `icon`, `body`, `action_text`, `dismissible` | `press` · `dismiss` · `action` |

**The event vocabulary** is three names: **`press`** (activated), **`change`** (the value changed),
and **`toggle`** (a collapsible group folded/unfolded). Each carries what the author actually needs
to act on: a `change` on a picker carries the chosen option's `value`, a `toggle` carries the new
`expanded` state in its args — so an author binds one action and learns which way it went, instead of
tracking the widget's state on their side.

`PropValue` variants: `Bool` · `Int` · `Float` · `Text` · `Size`(`ViewSize`) · `Variant`(`ViewVariant`)
· `Align`(`ViewAlign`) · `Color`(name/`#rrggbb`) · `Glyph`(name) · `List`(`Vec<PropValue>`). A
**`"name"` prop** on a value widget opts it into a submitted modal's returned `data` (see
[Dialog](#dialog) → *Declaring a modal from data*). **`align_self` / `justify_self` are read on every
kind** — they describe a node inside its parent (see [Grid → aligning items](#grid)).

**`List` is deliberately rare.** The option-shaped widgets do *not* use it — their options are
**children**, because an option is a node with a value and content, not a string. What is genuinely
list-shaped is a [`Grid`](#grid)'s track templates (`columns` / `rows` / `areas`), and that is what
it exists for.

**Coverage and support** come from the host's registered widget definitions, using open
`WidgetId` values. Native Rust children use the existing `Component` trait. Neither path has a
closed enum of permitted content. The full native/described audit remains in P067/T398: registration
alone does not prove that every capability works. [`ScrollBar`](#scrollbar), for example, has a
live native state adapter for described extents and offset; its signals stay inside the host.

**Malformed data is different from an unsupported widget.** A wrong value, such as
`axes = "sideways"`, is diagnosed with its node path and keeps the native default. Valid properties,
children and siblings remain. A semantic control diagnoses and omits a child it cannot use.
Unknown widget identifiers or incompatible schema versions stop realization before factories run,
with an explicit error instead of an empty placeholder. See
[widget-architecture.md](widget-architecture.md#support-and-invalid-data-are-different).

### Named child slots (the `slot` prop)

Some widgets have **more than one place to put a child**: a [`DockFrame`](#dockframe) has a header
and a body, and a `header_actions` place at the right of its title row. `ViewNode.children` is one flat
`Vec`, so the **child says where it goes**, with a `slot` prop:

```rust
ViewNode::new(WidgetId::DockFrame)
    .text("EXPLORER")
    .child(ViewNode::new(WidgetId::Badge)
        .text("3")
        .prop("slot", PropValue::Text("header_actions".into())))   // ← the header-actions slot
    .child(ViewNode::new(WidgetId::Row).child(ViewNode::new(WidgetId::Label).text("src")))    // ← no slot ⇒ the body (default)
    .child(ViewNode::new(WidgetId::Row).child(ViewNode::new(WidgetId::Label).text("tests")));
```

This needs **zero** model surgery — no `slots: Map<..>` on the node, no second child vector, and the
JSON stays flat — and it generalizes to every future slotted widget for free.

Two rules, both of which keep `realize` total for untrusted input:

- **A widget may have a default slot.** `DockFrame`'s is the body, so an unslotted child lands there.
  A widget without one ignores a child with no slot rather than dropping it somewhere it doesn't
  belong.
- **An unknown slot name is not an error.** It is debug-logged, and the child falls back to the
  widget's default slot (or is ignored, where there is none). A plugin's typo costs it a misplaced
  child, never a panic.

The slot names are part of a widget's declarative contract, exactly like its props — each entry below
lists its own.

### Options are children (`Select` / `Tabs` / `Choice`)

An option is **a node with a value and arbitrary content**, and a picker's options are its
**children** — never a `props["options"]` list of strings. That is what lets a declarative option
compose an icon and a label exactly like a native one:

```rust
ViewNode::new(WidgetId::Select)
    .prop("default_value", PropValue::Text("high".into()))
    .on("change", Intent::new("set_level"))
    .child(ViewNode::new(WidgetId::Choice)
        .prop("value", PropValue::Text("low".into()))
        .child(ViewNode::new(WidgetId::Label).text("LOW")))
    .child(ViewNode::new(WidgetId::Choice)
        .prop("value", PropValue::Text("high".into()))
        .child(ViewNode::new(WidgetId::Icon).prop("icon", PropValue::Glyph("lightning".into())))
        .child(ViewNode::new(WidgetId::Label).text("HIGH")));
```

**The chosen value comes back, never a position.** A picker's value is its chosen option's `value`
— a position means nothing to a plugin and breaks silently the moment the options are reordered. The
bound `change` intent fires with **`args["value"]`** set to it, in the type the plugin wrote —
`{"value": "high"}`. An option carrying no `value` is worth its text.

Two rules keep `realize` safe for untrusted input: a childless `Choice` desugars its `text` to a
`Label` child (**children win**, the same precedence as `Button`), and a child of a `Select`/`Tabs`
that is **not** a `Choice` is reported and left out, never realized into a broken option.

### Declaring a tree — internal code and plugins (same model)

```rust
// A labelled input + a primary button. Each node carries ITS OWN props/events.
ViewNode::new(WidgetId::VStack)
    .prop("gap", PropValue::Int(8))                                  // ← the COLUMN's prop
    .child(ViewNode::new(WidgetId::Label).text("New name"))
    .child(
        ViewNode::new(WidgetId::Input)
            .text("current")
            .prop("name", PropValue::Text("name".into())),          // ← the INPUT's props (form field)
    )
    .child(
        ViewNode::new(WidgetId::Button)
            .text("Rename")
            .prop("variant", PropValue::Variant(ViewVariant::Primary)) // ← the BUTTON's prop
            .on_press(Intent::new("rename")),                          // ← the BUTTON's event → action id
    );
```

- **Internal code** authors this directly (as above) and hands it to `realize` / `open_modal`.
- **Plugins** author the *same* nodes and ship them serialized (JSON); behaviour is the `Intent`
  action ids, so no closures cross the boundary. Use the typed SwiftUI-style builders in `heca_view::build`, for example `VStack::new().gap(8).child(Label::new("Hello"))`. Raw `ViewNode` remains the serialization model.
- **Extending the vocabulary is host-side** (never a plugin): register one `WidgetDefinition` with its factory and generated metadata before startup, plus its showcase demo and reference entry. No enum variant or dispatcher arm is needed. Plugins compose descriptions from host-supported identifiers.

#### Arguments — what an `Intent` may carry

An argument is added with `.arg(name, PropValue)`, and the value is an **explicit `PropValue`**
rather than anything convertible. That is deliberate: an argument crosses to RPC and to a WASM
plugin as data, so what it *is* should be readable at the call site instead of inferred from
whatever numeric type happened to be in scope.

```rust
Intent::new("focus_pane").arg("pane_id", PropValue::Int(7));
Intent::new("rename").arg("name", PropValue::Text("scratch".into()));
Intent::new("expand").arg("open", PropValue::Bool(true));
```

⚠️ **Integers are `i64`, and most ids here are `u64`.** `PropValue::Int` is an `i64`, because that
is what JSON and the RPC wire carry. A pane id, a notification id and `ToastSpec::id` are all
`u64`, and there is deliberately **no `From<u64>`** — the conversion is lossy above `i64::MAX`, and
a silently wrapped id would arrive as a *negative* number that nothing could diagnose from the UI.
So cast at the call site, where the choice is visible:

```rust
Intent::new("focus_pane").arg("pane_id", PropValue::Int(pane_id as i64));
```

**Several arguments at once — `.args(pairs)`.** When the arguments already arrive as a list — the
words of an RPC line, the `args` table of a key binding, the entries of a menu row — hand them over
in one call instead of folding them in a loop. Each pair is exactly one `.arg(..)`, applied in order,
so a later key replaces an earlier one, and each value is still an explicit `PropValue`:

```rust
// Native: the pairs come from wherever the caller already holds them.
let pairs = [("ws_idx", 1), ("col_idx", 2)];
Intent::new("delete_column").args(pairs.map(|(k, v)| (k, PropValue::Int(v))));

// The same intent, written by hand:
Intent::new("delete_column")
    .arg("ws_idx", PropValue::Int(1))
    .arg("col_idx", PropValue::Int(2));
```

Declaratively there is nothing to call: an intent is data, and its arguments are its `args` table.
A plugin or an RPC client writes the same intent as

```json
{ "action": "delete_column", "args": { "ws_idx": { "int": 1 }, "col_idx": { "int": 2 } } }
```

— each value tagged with its kind (`int`, `text`, `bool`, …), because a `PropValue` says what it
is — and `.args(..)` is the native spelling of that table, nothing more.

An intent may carry anything `PropValue` holds — `Bool`, `Int`, `Float`, `Text`, a colour or glyph
**name**, a `List`, or a `Map` for a named group of values. It may **never** carry a closure or a
widget: an intent is the one form behaviour takes when it has to survive being sent by RPC, named
in a keybinding, or raised by a plugin.

### The other half of an `Intent` — the action it names

Every `.on_press(Intent::new("rename"))` above is half a contract. The other half is the **action**
that id resolves to. An `Intent` is `{ action: String, args: PropMap }` — a name and some data, nothing
more — which is exactly why the same button works from native code, from a serialized plugin tree, and
from RPC. Two kinds of id resolve, and both go through **one** dispatch door
(`dispatch_view_intent`, `heca/src/app/interaction/view_intent.rs`):

| Id | Resolves to | Examples |
|----|-------------|----------|
| A **built-in** name | a `WmAction` variant, run by its native handler | `close`, `split_vertical`, `zoom_column`, `chrome.container.move_to_region` |
| A **name-keyed** id | an action registered at **runtime** by a provider or plugin | `plugin.docker.restart` |

Built-in names are snake_case (`close`, `focus_left`); the chrome container-placement actions are the
one dotted-namespace group, because dotted is the scheme plugin ids use. **Args ride both paths**: a
parameterized built-in is constructed from them through the very same `build_action` a `config.toml`
binding uses — so these three produce an identical `WmAction`.

```rust
// From a widget:
ViewNode::new(WidgetId::Button)
    .text("Send to right sidebar")
    .on_press(
        Intent::new("chrome.container.move_to_region")
            .arg("container_id", PropValue::Text("workspaces".into()))
            .arg("region", PropValue::Text("right-sidebar".into())),
    );
```
```toml
# From config (a mode binding — flat bindings take no args):
[[keys.mode.bindings]]
action = "chrome.container.move_to_region"
keys = "l"
args = { container_id = "workspaces", region = "right-sidebar" }
```
```
# From RPC:
move-container-to-region workspaces right-sidebar
```

**An unknown id is never a crash.** A menu item or a binding may legitimately name an action whose
provider isn't mounted (config is even read *before* providers register). It logs a debug warning and
does nothing.

**A wrong argument is never silent.** Every action declares what it takes, so a call is compared
against that declaration before it is built — from a widget, from config, from a plugin, from RPC:

```
[heca] action 'chrome.container.move_to_region': unknown argument 'contaner_id' — did you mean 'container_id'?
[heca] action 'chrome.container.move_to_region': missing required argument 'container_id'
```

A missing required argument stops the action; there is nothing to build. An unknown or malformed one
costs only itself and the rest of the call still stands — the same rule a widget property follows.
`describe-action <name>` (below) is how you find out what an action takes without reading its source.

### Registering a custom (name-keyed) action

> **What an action declares is what the palette asks.** Every argument has a kind — `Int`, `Float`,
> `Bool`, `Text`, `Enum` (its words in `values`) or **`Dock`** (the id of a dock mounted now; heca's
> `container_id` arguments are this kind). An action with required arguments is listed in the palette
> with `…`; choosing it opens one step per required argument not given yet — the words for an `Enum`,
> the mounted docks for a `Dock`, true/false for a `Bool`, the typed text for the rest (accepted once
> it reads as the kind) — then it runs, aimed at the component that owns it. A key or a script opens
> the same steps: `command_palette action=<name> arguments="a=1 b='x y'"`. Declare the right kind and
> nothing else is needed.

`WmAction` is a **closed enum** — a provider or plugin cannot add a variant to it. An action of your
own is therefore keyed by a **stable string id** and registered at runtime, after which every surface
treats it like a built-in: it has a label and an icon, it shows up in menus and introspection, it can
be bound in `config.toml`, and it is judged by the same interaction policy.

Metadata and handler live in two places for a borrow reason, not a design one: an action handler is
`fn(&mut AppState, …)` and gets no registry, so **metadata** must be reachable from `AppState` (the `ActionCatalog`) while the **handler** table must be borrowable alongside `&mut AppState` (the `ActionRegistry`). One call registers both.

```rust
use crate::actions::{
    register_dynamic, unregister_dynamic, ActionCategory, ActionMeta, ArgKind, ArgSpec,
};
use crate::app::interaction::ActionPolicy;
use crate::chrome::PropValue;
use heca_grid_ui::Glyph;
use std::rc::Rc;

// At mount — metadata joins the ONE catalog, the handler joins the registry.
let handle = register_dynamic(
    registry,   // &mut ActionRegistry
    catalog,    // &mut ActionCatalog (lives on AppState)
    ActionMeta {
        name: "plugin.docker.restart".into(),  // the id an Intent / a binding / RPC names
        label: "Restart Container".into(),     // menus, tooltips, the command palette
        description: "Restart the selected Docker container.".into(),
        category: ActionCategory::System,
        default_binding: String::new(),        // no default key; the user may bind it by name
        icon: Some(Glyph::Play),
        policy: ActionPolicy::Global,          // REQUIRED — see below
        // REQUIRED too, and for the same reason: an omitted list would read as "takes nothing",
        // and every argument the handler reads below would be one nobody declared. Declaring it
        // is what lets heca tell a caller that `containr` is not `container`.
        args: vec![ArgSpec {
            name: "container".into(),
            kind: ArgKind::Text,
            required: true,
            description: "Id of the container to restart.".into(),
            values: Vec::new(),                // only an `ArgKind::Enum` fills this
        }],
    },
    // The handler receives the Intent, so args arrive as DATA (never a closure across a plugin
    // boundary) — and **as the type declared**: an `ArgKind::Int` arrives as `PropValue::Int`,
    // `Float` as `Float`, `Bool` as `Bool`, whether the call came from code, a script line, a
    // config binding or the palette (`ActionMeta::typed_args`). Read one type; a value that does
    // not parse arrives as the text it was, and undeclared arguments are left as they came. `&mut AppState` is the sanctioned write path: a provider may not mutate state
    // from its build/observe path, but running an action is exactly how it is meant to.
    Some(Rc::new(|state, intent| {
        let Some(PropValue::Text(container)) = intent.args.get("container") else {
            return;
        };
        restart_container(state, container);
        // No redraw here: the dispatcher asks for one after every action.
    })),
);

// At unmount — retires BOTH halves (handler and metadata), so the id stops resolving.
unregister_dynamic(registry, catalog, &handle.0);
```

Now any widget can fire it, and the call site looks no different from a built-in:

```rust
ViewNode::new(WidgetId::Button)
    .text("Restart")
    .prop("variant", PropValue::Variant(ViewVariant::Destructive))
    .on_press(
        Intent::new("plugin.docker.restart")
            .arg("container", PropValue::Text("web".into())),
    );
```

…and a user can bind it, even though it does not exist when their config is read:

```toml
[keys]
"prefix+d" = "plugin.docker.restart"
```

#### `policy` is required, and there is no permissive default

It answers one question: **should this run while a floating pane owns the focus domain?** For a
built-in, an exhaustive `match` makes forgetting to answer a *compile error*; a name-keyed action has
no variant, so the field forces the question instead. A default would mean "the author forgot"
silently resolves to the most permissive setting in the system.

| Policy | Use it when |
|--------|-------------|
| `Global` | App-level with **no layout impact** — must keep working while a floating pane is up (`reload_config` is the model). |
| `FocusedPaneLocal` | Acts on the focused pane in either domain (close, rename). |
| `KeyboardTerminal` | Acts on the terminal the keyboard is on (scroll, select, copy, search, font size) — also while something covers the panes, when a terminal shown in it holds the keyboard. |
| `TiledOnly` | Only meaningful in the tiled column layout (focus, split, resize, move, swap). |
| `WorkspaceLevel` | Switches or mutates workspaces. |
| `SourceDependent` | Allowed only for some interaction sources / targets. |
| `AlwaysAllowed` | ⚠️ **A misnomer** — the router *blocks* it when floating. App-level but layout-affecting (command palette, spawn). **`Global` is the only truly-always-allowed policy.** |

`ActionPolicy` is crate-visible, so an **in-tree** provider names the Rust enum directly (as above). A
WASM plugin, living outside the crate, will declare the same choice as serialized data — the host
honours what the plugin declares. Today's providers are first-party and compiled in, so they are
already fully trusted; the real trust boundary appears at the WASM edge and is designed there.

#### No handler ⇒ a `Declarative` action

Pass `None` instead of a closure and the action is **declared** — it has an id, metadata and a policy,
and it appears in menus and introspection — but the host cannot run it. It is forwarded to its owner
across the plugin boundary. This is how a WASM plugin's actions will be modelled; dispatching one
today is a no-op with a debug warning.

#### Making an action confirm first

Any action — built-in or your own — can declare that it must **confirm before it runs**, as data on
its `ActionMeta.confirm`. The central dispatch gate reads it, so *every* surface that fires the action
(a keybinding, a header button, a **context-menu entry**, RPC) confirms identically; you never add a
prompt at the call site.

```rust
use crate::actions::{ConfirmSpec, ResponseButton};

let mut meta = ActionMeta { /* … name: "plugin.docker.remove", policy, … */ };
meta.confirm = Some(ConfirmSpec {
    message: "Remove the container? This cannot be undone.".into(),
    buttons: vec![
        ResponseButton::cancel("cancel", "Cancel"),
        ResponseButton::proceed("confirm", "Remove", /* danger */ true),
    ],
    dismissible: false,                       // forced choice — Esc / click-outside don't dismiss
    config_name: "plugin.docker.remove".into(), // the [confirm] toggle key (may differ from the name)
    default_enabled: true,                    // used when the user hasn't set [confirm].<key>
});
```

The user turns it off with `[confirm] plugin.docker.remove = false`. `config_name` is the **toggle
key**, a separate field so one spec can govern several `WmAction` variants — `ClosePane` and
`ClosePaneById` share heca's `close` spec. No built-in needs a name of its own, so `[confirm] close =
false` disables the pane-close prompt.

> **Native-only escape hatch — `Outcome::Callback`.** A response button's outcome is normally
> declarative (`Proceed` / `Cancel` / `Dispatch` another named action), which serializes and works
> across RPC and (later) WASM. A **native** button may instead run an `Rc<dyn Fn(&mut AppState,
> &ActionRegistry)>` closure — but a closure is not serializable, so the plugin-facing builder does
> **not** expose it, and when metadata is serialized for RPC introspection a `Callback` outcome is
> rendered opaquely, never dropped. Prefer `Dispatch` (portable, testable); reach for `Callback`
> only when the logic genuinely cannot be a named action.

#### Discovering actions at runtime — introspection

The catalog is queryable, so a tool can ask a *running* heca (with whatever plugins are mounted) what
it can do. Two RPC commands, both returning JSON:

```
list-actions              → [ {name,label,description,category,policy,owner,args,confirm}, … ]
describe-action <name>    → one such object, or an error if the name is unknown
```

`confirm` is the toggle key when the action prompts, `null` otherwise; `policy` is the interaction
policy as a stable string (`global`, `tiled_only`, …). A native `Callback` outcome is never
serialized — introspection reports only *that* a prompt exists. In Rust: `ActionCatalog::describe_all()`
/ `describe(name)` → `ActionInfo`.

`args` is what the action takes, so a caller can learn how to *call* what it just discovered — not
only that the name exists:

```json
{ "name": "resize",
  "args": [
    { "name": "target", "kind": "enum", "required": true,
      "description": "What to resize.", "values": ["column", "col", "pane"] },
    { "name": "axis",   "kind": "enum", "required": true,
      "description": "Which axis to resize along.",
      "values": ["x", "horizontal", "width", "y", "vertical", "height"] },
    { "name": "amount", "kind": "float", "required": true,
      "description": "How much to grow by; negative shrinks." }
  ] }
```

`kind` is one of `int`, `float`, `bool`, `text`, `enum`; `values` appears only for `enum` and lists
every spelling accepted, aliases included. An empty `args` means the action takes none — never "not
stated": heca compares every call against this list and reports an argument that is unknown, missing
or malformed, so a plugin or a script gets told what it got wrong.

For the full **in-tree** built-in checklist (a `WmAction` variant, `action_policy` classification, a
default binding, RPC parity), see **[Actions](actions.md)**.

---

## Patterns

### Handling change events

Each change widget calls its `on_change` with the new value, typed — a `bool`, a `String`, a
`usize`, an `f32` — and only for the user's changes. Hand each one the function that uses its value;
there is no shared payload to match on. See
[Controlled and uncontrolled values](#controlled-and-uncontrolled-values).

```rust
Toggle::new().default_value(true).on_change(|on| set_uplink(on));
Checkbox::new().value(flag).on_change(|b| set_flag(b));
Input::new().default_value("").on_change(|text| set_query(text));
Tabs::from(["A", "B"]).value(tab).on_change(|i| select_tab(i));
```

### Reactive binding

Drive UI from app state by giving a widget the app's own signal (`Toggle::new().value(sig)`, a
`Label`'s text) and `.set()`-ing it; the dependent component repaints. A signal given to a change
widget is shared both ways, so the app state already holds the user's change — no `on_change` is
needed just to mirror it.

### Focus & accessibility

Interactive widgets are `focusable()` (unless disabled). Use one `FocusManager`: `advance`
on Tab/Shift+Tab, `focus_at` on click; every key goes in through `heca_grid_ui::dispatch`. The `focus_ring`
outline shows whenever a widget is `focused` and `theme.show_focus_border` is on.
Order follows `tab_index` (ascending) then tree position.

### Disabled

`.disabled(true)` on any widget dims it (`PaintCx::dim` scrim), makes `event` inert, and
drops it from focus traversal — one shared `Base` property, consistent across widgets.

### Pane Info Rows

The final Phase 7 pane chrome recipe is a two-row composition:

- row 1 is a centered inline `status dot + icon + name`
- row 2 is a flat git metadata line: `branch + optional +N / ~N / -N`

Hide the full second row outside repos with `Visibility`. This matches the app
sidebar more closely than the earlier segmented-`Tag` experiment.

**Note what the recipe does and does not do:** the second row is added to the column
**unconditionally** and hides itself. Do not turn that into `if has_branch { … }` — see
[the rule on `Visibility`](#visibility). A metadata line that is only attached once it already has
something to say can never be revealed when the answer arrives later, and any inset you wrap
*around* it keeps its box and its gap when the line hides. Put the inset inside the row, as
padding.

```rust
Flex::column()
    .gap(4.0)
    .child(
        Flex::row()
            .align(Align::Center)
            .gap(8.0)
            .child(
                Flex::row()
                    .align(Align::Center)
                    .width(Length::Px(12.0))
                    .child(StatusDot::online()),
            )
            .child(Icon::new(Glyph::FileCode).size(14.0))
            .child(Label::new("Neovim").font_weight(FontWeight::Bold)),
    )
    .child(
        Visibility::new().visible(true).child(Flex::row()
                .align(Align::Center)
                .gap(6.0)
                .child(Icon::new(Glyph::GitBranch).size(12.0))
                .child(Label::new("feature/pane-runtime").font_size(TextSize::Xs))
                .child(
                    Flex::row()
                        .align(Align::Center)
                        .gap(4.0)
                        .child(Icon::new(Glyph::Plus).size(12.0))
                        .child(Label::new("+2").font_size(TextSize::Xs)),
                )
                .child(
                    Flex::row()
                        .align(Align::Center)
                        .gap(4.0)
                        .child(Icon::new(Glyph::Warning).size(12.0))
                        .child(Label::new("~3").font_size(TextSize::Xs)),
                )),
    );
```

### Placing a widget at an app-chosen rect

Sometimes the host knows *where* something goes but the widget should still own *what it
looks like* — a chip pinned to a pane's corner, a badge over a cell. The temptation is to
measure the text yourself and call `cx.rect` + `cx.text`; don't. **Let the layout engine
position it**: build a box the size of the target region, offset it with margins, and let
`justify`/`align` place the content inside.

```rust
// A tag pinned to the bottom-right of a pane at (px, py, pw, ph).
let mut root = Flex::row()
    .justify(Justify::End)          // ← push to the right edge
    .align(Align::End)              // ← push to the bottom edge
    .width(Length::Px(pw))          // ← the target region…
    .height(Length::Px(ph))
    .margin_left(px)                // ← …offset to where it lives
    .margin_top(py)
    .padding(Spacing::S2)                              // token, not a literal
    .child(Tag::new(label).color(theme.colors.accent));

// Place this subtree in the view returned by the application's render().
```

Margins work on the **root** as well as on a child — `compute` offsets the root by its own
margin, so the box above lands at `(px, py)` with no wrapper needed. (It did not always:
the root was pinned at `(0, 0)` and its margin silently discarded, which drew `heca`'s
search bar over the sidebar, a whole pane from the terminal it described. Fixed in the
engine rather than worked around, so this reads the way it looks.)

Nothing here measures text or computes a size — `Tag` hugs its content and the engine does
the rest. This is what `heca`'s scrollback-search bar does; it previously guessed its own
width from a hardcoded glyph advance ratio (`chars × font × 0.62`), which broke for any
font whose advance differed and had to be re-tuned by hand.

#### `fill_parent` — the whole parent, out of the flow

`.fill_parent()` places a widget over its parent's whole content box — what a layer on top of the
content takes (a scrim, a [`ScrollRegion::pinned`](#scrollregion) child). It is `at_rect` with the
corner at the origin and both sizes `Length::FULL`, said without numbers.

#### `at_rect` — a rect **inside** a parent, in fractions of it

The margin form above places a **root**. Inside a tree it is the wrong tool twice over: a
margin still takes part in the flow, so the box pushes its siblings along; and a *percentage*
margin resolves against the parent's **width on both axes** (CSS's rule, which taffy
implements faithfully), so a fractional `top` silently produces a number — just the wrong one
— on any parent that is not square.

`LayoutExt::at_rect(left, top, width, height)` is the answer, on every widget:

```rust
// A floating pane drawn over the workspace strip behind it, at its own fraction of it.
strip = strip.child(card.at_rect(
    Length::Percent(f.x / strip_w),      // ← left and width resolve against the parent's WIDTH
    Length::Percent(f.y / screen_h),     // ← top and height against its HEIGHT
    Length::Percent(f.w / strip_w),
    Length::Percent(f.h / screen_h),
));
```

- **It is out of the flow.** The box takes no space from its siblings and is not moved by
  them, so it draws *over* what it is placed on. Later children paint above earlier ones, so
  declare it after what it covers.
- **Each percentage resolves against its own axis** — the difference from a margin, and the
  whole reason this exists.
- **The rect overrides `width`/`height`**: it names both, and a leftover size beside it would
  draw a different rect than the one asked for.
- Units mix freely: a fixed `Px` chip at a proportional `Percent` position is as valid as a fully
  fractional rect.
- A coordinate can also be a length signal, memo or reader. Obtain the handles in `render()`
  and pass them through, e.g. `card.at_rect(rect.left(), rect.top(), rect.width(), rect.height())`.
  A move updates the same node. A later `at_rect` or `fill_parent()` replaces the entire binding.

Declarative form — a plugin authors the same thing as a grouped property, because a rect is
four values and a scalar channel could not carry it:

```rust
ViewNode::new(WidgetId::Card).prop(
    "placement",
    PropValue::Map([
        ("left".into(),   PropValue::Text("25%".into())),
        ("top".into(),    PropValue::Text("10%".into())),
        ("width".into(),  PropValue::Text("50%".into())),
        ("height".into(), PropValue::Int(120)),        // a bare number is pixels
    ].into_iter().collect()),
)
```

Held by `heca-grid-ui/src/layout/mod.rs` (`a_fractional_rect_resolves_each_percentage_against_its_own_axis`,
`a_placed_box_takes_no_space_from_its_siblings`, and the margin-axis guard that explains why)
and by `heca-view-realize` (`a_description_can_place_a_node_at_a_fractional_rect`).

**When a painted primitive is still correct:** content-area *effects* that track something
other than the widget tree — a bell flash washing the pane, a highlight rect over terminal
cells — stay `cx.rect` calls. A widget per terminal match would be absurd. The rule is about
**chrome**: anything the user reads as UI is a widget. Even then the values come from the
theme (`theme.colors.control_radius()`), never literals.

### Building a custom widget

For an app-specific composition, start with [a `#[view]` component](components.md#how-to-write-a-component).
A native widget is appropriate when you need a primitive, such as a reticle that draws its own
frame. Define its type in `<name>/mod.rs` and re-export the type from the parent module if others
need it. Usage does not depend on the implementation path:

```rust
use heca_grid_ui::prelude::*;
use heca_grid_ui::component::{Base, Component, PaintCx};

struct Reticle { base: Base }
impl Reticle {
    fn new() -> Self { Self { base: Base::new() } }
}
impl Component for Reticle {
    fn base(&self) -> &Base { &self.base }
    fn base_mut(&mut self) -> &mut Base { &mut self.base }
    fn paint(&self, cx: &mut PaintCx) {
        cx.bracket_frame(&self.base, self.base.bounds);
    }
}
let _panel = Flex::column().child(Reticle::new().flex(1.0));
```

The constructor is ordinary Rust. `LayoutExt` already supplies layout builders; implement
`Parent` if the widget accepts children. Compose content from widgets such as `Label` and `Icon`;
`paint` is for the primitive's own chrome. The window runtime walks the children, routes events
and advances animations. A widget does not implement `tick`.

The reticle needs no lifecycle annotation. If the **type itself** needs hooks, add
`#[heca_grid_ui::widget]` to its `impl Component` and `#[heca_grid_ui::lifecycle]` to the
inherent `impl` containing the hooks. The [widgets module example](../heca-grid-ui/src/widgets/mod.rs)
shows the declaration. Whoever places the reticle does not supply or invoke its hooks.
See [Lifecycle](lifecycle.md) for mount-owned subscriptions, visibility and teardown order.

### What a widget shows of its state

**The framework draws what a widget shows of its state, over it, after
[`paint_over`](#painting-a-widget-draws-itself-the-framework-draws-its-children)**: its press flash,
its dim while disabled and its focus ring, in that order, on its box with its declared corner
(`Base::corner`), moved with its arrival and exit. The browser draws `:active`, `:disabled` and
`:focus-visible` the same way for every element. No widget draws them, so none can draw one twice,
forget one, or draw it with a corner of its own. A widget only says what it shows, on its `Base`:

| Builder | CSS | Default | What it says |
|---|---|---|---|
| `.press_strength(Option<PressStrength>)` | `:active` | the theme's `[widgets.control] flash` | How strong its press flash is, read from the theme at paint (`Some(\|theme\| theme.colors.widgets.toast.flash)`); `None` draws none — a link, whose text flashes instead, reading `Base::press_amount()`. |
| `.dims_when_disabled(bool)` | `:disabled` | off | Whether it is drawn dimmed while disabled — the form controls' look. |
| `.focus_ring(bool)` | `outline: none` | on | Whether it is ringed while the keyboard has it; `false` for a surface that shows focus its own way (a dialog, a terminal, a grid with a cursor). |
| `.focus_ring_tone(Option<Tone>)` | `outline-color` | the theme's ring | The ring's tone, shifted for contrast — a destructive button rings in danger. |
| `.tab_stop(bool)` | `tabindex="0"` | off | A keyboard stop before anything listens to it — a `Button`, an `Input`. Focusable only; a click wired later makes a control a stop by itself. |

Two readers go with them: **`Base::usable()`** — not disabled, so a disabled element is not used by a
click, a key or a pick (each door reads it) — and **`Base::corner_at(theme, size)`**, the declared
corner for a box of another size, a part painted inside the widget (a toggle's knob).

```rust
let base = Base::new()
    .outline(Outline::of(Edge::Theme))
    .radius(RadiusToken::CONTROL)
    .dims_when_disabled(true);
```

The press flash is lit only on the control that uses an event (see the event rules above) and only
for a control (`Base::control`) that is not disabled. The ring is drawn only for a
focusable widget whose focus came from the keyboard.

**A keyboard stop is declared, never written.** A control becomes one when a click is wired to it
(`EventExt::on`); one that is a stop from the start — a `Button`, an `Input`, a terminal — says
`Base::tab_stop(true)` (HTML `tabindex="0"`). A control that is a stop is also
[one click target](#handled--the-answer-every-widget-gives-and-what-it-costs). Do **not** re-implement `Component::focusable()`:
the trait default already returns `base.focusable && !disabled`; override the method only for genuinely
dynamic focusability (e.g. an overlay focusable only while its `open` signal is set).

### Drag and drop

`heca_grid_ui::drag` runs drag and drop for **any widget, by the name it already declares**. Nothing
to register, no id to hand out, no list of surfaces allowed to take part: a widget says what it is
and what it takes, and the framework runs the gesture over the same tree that lays out and paints.
A plugin's row drags on the same terms as a built-in one. The library never knows what is dragged:
what a drop *means* belongs to whoever declared it.

`draggable_as` and `accepts_beside` can follow a signal or a reader, for example
`.accepts_beside(move || tiled.get().then_some(["pane"]))`. A live `None` withdraws the
named source or the beside filter, not an independently declared `.draggable()` or `.accepts(..)`.

**1. Declaring it (`DragExt`, on every widget).**

```rust
Row::new()
    .key(format!("room:{id}"))      // what is dragged is the widget's identity
    .draggable_as("room")           // it can be picked up, and says what it is
    .accepts_beside(["room"])       // rooms land before or after it, never onto it
    .on_drop(move |ev| { /* send the action the drop means */ })
```

| Builder | What it says |
|---|---|
| `.draggable()` | It can be picked up, as whatever it is; every target takes it. A widget with no identity has nothing to say about what was picked up. |
| `.draggable_as(kind)` | It can be picked up, and is a `kind` — a word its component chose (`"pane"`, `"column"`). Takes an `Option`: `None` leaves it as it was. |
| `.draggable_when(rule)` | Only while `rule` holds for the modifiers when the drag would start (`\|m\| m.meta` is Cmd+drag). Asked once; a drag in flight never ends because a key came up. **Holding the key wins**: a source picked up by its rule beats the rows inside it, so Cmd+drag on a row inside a dock carries the dock. |
| `.drag_by_handle(bool)` | Picked up by its handle — a widget inside it marked `.drag_handle()` — with no key needed; a press anywhere else in it starts no drag of it, so its content keeps its clicks. With `draggable_when` as well it is both: the handle picks it up with no key, the key held from anywhere. `DockFrame` does this with its grip (`DockFrame::GRIP`, the one reorder glyph). |
| `.accepts_when(rule)` | Take a drop only from the sources `rule` allows, by the identity of what is carried — on top of the kinds. For a target that would do nothing with some of them (the space between two docks refuses the two it sits between). A refused source is never drawn on. |
| `.drag_handle()` | This widget is a handle: a press on it picks up the nearest enclosing `drag_by_handle` widget. One that is not draggable leaves the handle doing nothing — it never reaches further out. |
| `.drag_chip()` | Carry the small title chip under the pointer instead of a picture of the widget. |
| `.drop_target()` | It takes drops, of anything. |
| `.accepts(kinds)` | It takes these kinds, and has a real middle: before, **onto**, after. Takes an `Option`: `None` leaves it as it was. |
| `.accepts_beside(kinds)` | It takes these kinds **beside** itself only — a sibling in an ordered list: two halves, no middle. Takes an `Option` too. **Per kind, and it combines with `accepts`**: a workspace row says `.accepts(["pane", "column"]).accepts_beside(["workspace"])`, so a pane lands onto it and another workspace before or after it. |

**Which widget a press picks up** is one rule, used by the gesture and by the grab cursor alike
(`drag::source_at`): of the widgets from the root down to the pressed one, a source picked up by its
key wins; otherwise the innermost that may start, where a handle-only source may start only through
a handle of its own.

A target refuses what it does not accept *before* anything is drawn on it, so a line never appears
over something that would then do nothing. What is being carried is never a target for itself or
for anything inside it.

**2. What a target hears.** `on_drag_enter` / `on_drag_over` / `on_drag_leave` while a drag it
accepts is over it, `on_drop` on release; `on_drag_in_flight` / `on_drag_settled` when a drag it
accepts starts or ends anywhere in the window. The source hears `on_drag_start`, `on_drag`,
`on_drag_end` (always, whether or not anything took it). Every one carries a `DragEvent`: the
source's identity (`item`), the pointer, the modifiers, and the **side** (`DropSide::Before` /
`Onto` / `After`).

**Before and after are list order, not screen directions.** The side is measured along the way the
target's list runs — `Flow::Down` / `Up` / `Right` / `Left`, read from where its nearest drawn
neighbour sits (a neighbour that also takes drops first). A row of tabs flips before/after at its
horizontal middle; a column at its vertical one; a list drawn back to front the other way round; a
target with no neighbour reads as a column. Nothing declares it.

**3. What a drop does — say it with an action.** A drop that changes something sends a **named
action** (`ev.dispatch(intent)`), never changes the model itself, so the same move is reachable from a
key, a menu, a plugin and a script. A drop no widget claimed crosses to the host once, through the
sink the host installed at startup (`drag::install_drop_sink`), as a `Dropped { source, target,
side, action, modifiers }` with both identities already resolved. `action` is `DropAction::Move` or
`Swap`, decided in one place (`DropAction::held()`, from the modifier the host set with
`drag::set_swap_rule`; Shift until it does) — a host acts on it and never reads the modifier again.

**4. What it looks like — drawn by the framework.** The target under the pointer shows an accent
insertion line on the edge the drop lands on (lying along it in a column, standing on it in a row),
or a wash and outline for *onto*; on a swap, a double frame round the whole target. The source fades
where it sits and carries a picture of itself under the pointer, as the browser does: painted as it
is (a terminal's surface included), in the top layer, at the theme's `drag_image_alpha`, shrunk by
`drag_image_scale` toward the point that was grabbed. All colours derive from the theme's `accent`.
A widget that draws its own feedback says so with `Component::paints_own_drag_feedback`.

**Docks sharing a region (heca).** With more than one dock in a region each gets a header — `⠿`, its
name and a fold caret at the end. The grip carries the dock with no key; a fold
(`chrome.container.toggle_collapsed container_id=?`) leaves the header alone and the others share the
room; the edge between two docks is a `Splitter` that sends `chrome.container.resize container_id=…
by=<px>` while dragged. One dock alone owns its region and has no header.

**Moving a dock (heca).** The seat heca puts round every dock is `draggable_as("dock")` with the
window's move key (`settings.interactive_move_modifier`, the key that carries a pane) and
`accepts_beside(["dock"])`; the space between two docks and an empty sidebar take a dock too. A drop
becomes `chrome.container.reorder_before` / `reorder_after` (beside a dock, in any region — the host
moves it there) or `chrome.container.move_to_region` (an empty sidebar): the same actions a key and
RPC send. A dock that is not `movable` is not carried, but is still somewhere to land.

**Seen working anywhere.** The showcase's *Drag anywhere* panel is a row of tabs and a column of
items in one card — not a sidebar — with the same picture, line and swap frame.

**For a host.** `heca_grid_ui::dragging(root)` says whether a drag is in flight (the cursor, hover
suppression and anything that must not reach the program in a pane ask it). `drag::resolve_at` /
`resolve_at_for(root, point, kind)` / `resolve_at_filtered` and `drag::source_at` are the geometry
underneath — the target under a point (`DropHit { key, path, bounds, side, flow }`, the path so it is
never searched for again by name) and what a press would pick up. `PaintCx::drop_indicator(bounds,
side, flow)`, `swap_indicator(bounds)` and `drag_ghost(rect, text, swap)` are the pieces the
framework draws with.

> Never put app concepts (pane, column, workspace) into the `drag` module: a kind is an opaque word,
> an identity is an opaque name, and what a drop means is the declaring component's.

### Registry and public authoring checks

Ordinary native construction needs only `Component` and the standard child builders. A host that
supports an additional serialized widget registers its factory once before startup with
`heca::register_widget(WidgetDefinition::new("vendor.readout", |node, _cx| {
    Ok(Label::new(node.props.get("text").and_then(heca_view::PropValue::as_text).unwrap_or("")))
}))`. Duplicate identifiers and registration after startup return errors. The application uses
that same registry for its actual described trees. The SDK remains independent of the renderer.

Native constructor coverage is executable in `heca/tests/public_authoring.rs`; it compares the
exports against construction examples, including mixed nested children and standalone Terminal.
`plain_authoring.rs` checks public factory signatures and shipped consumers for exposed storage
or required conversions. The bridge additionally checks native property metadata, typed setters,
wire compatibility, focus/input, clipping, menus/hints and stateful adapters.

`heca_view::build::Keyed` uses the native lazy cache. Its optional `content_key` controls when the
child is recreated; `texts` updates keyed labels on the retained tree. `WidgetRegistry::update`
receives the same host emitter/form context for newly created children. `update_for` also carries
the trusted owner. Pure native-state inputs use `update_state`. No declared widget key is required.
