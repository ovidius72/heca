# The Widget Architecture — `ViewNode`, `realize`, and the widgets

**Status: SETTLED. This is the architecture. Do not re-propose alternatives to it.**

If you are an agent starting a session on heca UI work: read this file **before** proposing
anything about widgets, `ViewNode`, plugins, or the declarative model. Every question in §5 has
already been decided — repeatedly. Re-litigating them wastes the maintainer's time.

> **Why this shape at all — the one sentence that explains every rule below.** heca is meant to be
> extended by *other people*. The target is that someone writing a plugin, or contributing to the
> project, authors UI the way they would in **Flutter or SwiftUI**: a declarative tree of typed
> widgets, composed, with behaviour attached to the widget itself — and gets exactly what the app's
> own chrome gets, with no host-private type, no registry, and no second-class path. That is
> ⭐⭐ RULE ZERO (below), and it outranks everything in this file. When a rule below looks
> like ceremony, check it against that sentence: if a plugin author would have to know it, the API
> is the bug.

---

## 1. The two layers, and the one bridge

heca's UI is a declarative tree over a retained widget tree — the same shape SwiftUI and Flutter
use (`Widget` → `Element`/`RenderObject`).

```
   build::VStack / build::Button …   the TYPED SDK   (heca-view/src/build/)
   SwiftUI-shaped builders that lower to a ViewNode  — `Label::new(..).title(..)` will not compile
        │
        ▼
   ViewNode                     the DESCRIPTION   (heca-view — its OWN crate, serde and nothing else)
   { kind, props, events, children }              pure data · serde · no closures · no signals
        │
        │   realize(&ViewNode, theme, emit, forms) -> Result<WidgetModel, RealizeError>
        │   the ONE bridge     (heca-view-realize — its OWN crate, BELOW the app)
        ▼
   Component tree               the LIVE WIDGETS  (heca-grid-ui — the LIBRARY crate)
   Base + children: Vec<WidgetModel>       builder API · closures · signals
        │
        ▼
   taffy layout → paint → Scene → heca-renderer → GPU
```

> ⚠️ **Moved 2026-07-27 (F003/P017/T009).** `ViewNode` and `realize` used to live in the app
> (`heca/src/chrome/view.rs` and `chrome/realize.rs`); older text everywhere still says so. They are
> now two crates **below** `heca`: `heca-view` (the model, serde only, no widget library at all) and
> `heca-view-realize` (the bridge, which owns the `heca-grid-ui` dependency). That is what lets a
> plugin depend on the vocabulary without compiling the thing that draws it — and why
> `heca-renderer`'s showcase, which sits below the app, can render a described tree beside its
> hand-built twin.

**Layer 0 — the typed SDK (`heca-view::build`).** The SwiftUI-shaped surface an author actually
writes: `VStack::new().gap(8).child(Button::from("Restart").on_press(intent))`. Each kind is its own
type, so the compiler refuses what the widget cannot do (`Label::new(..).title(..)` is an error;
`Separator::new().orientation("horizonal")` will not take the typo). It lowers to a `ViewNode` and
adds no capability — it is ergonomics and type-safety over the same data, exactly as Flutter's typed
`Widget` classes lower to `Element`/`RenderObject`.

**Layer 1 — `ViewNode` (description).** A serializable node: `kind` (an open `WidgetId`
resolved by the host registry), `props` (scalars, semantic enums, and appearance — a colour is a hex literal or a
theme token **name**, resolved by `realize` against the theme the tree is built with), `events`
(`press` / `hint` / `change` / `toggle` / `action` / `dismiss`, and every native event by its native
name — `double_click`, `right_click`, `pointer_enter`, `focus_gained`, `key`, `drag_start` … `drop`, `edge_scroll` (a left click is `press`) —
→ an `Intent` = action id + args, **never a closure**; one table in `heca-view-realize/src/events.rs`
maps the names to the native events, read both ways so they cannot drift; a typed builder binds any
of them with `.on(ViewEvent::RightClick, intent)`), and `children` (`Vec<ViewNode>`, recursive). This is what a WASM plugin ships
over the boundary, what RPC can send, and what native code authors when it wants a declarative body
(modals, menus, panels).

**Layer 2 — the widgets (`heca-grid-ui`).** Real retained components: embed `Base`, hold
`children: Vec<WidgetModel>`, own paint/event/tick, expose a builder API with **closures**
(`.on_click(move |_| …)`) and **signals the caller owns** (`Label::new(name)`, `.current(active)`,
each builder taking a fixed value or a `Signal`). The native chrome
(sidebar, pane headers) is built directly here.

**The bridge — `realize`.** The single mapper. It owns the theme lookup and the intent emitter, so
neither layer has to. Both authoring paths converge on the **same retained tree**.

It used to own a third thing — a **hint registry** — and that is gone (F004/P084/T399, 2026-08-11).
A pickable node now writes its own `hint` behaviour into the widget's `Base::hint` slot, and the
framework collects the declarations out of the laid-out tree. There is no sink to hand in, nothing
to un-register, and nothing a plugin cannot reach. This is separate from the widget-definition
registry: the host populates that once with implementations and metadata. Placing a widget
never requires registering input, hints or a surface.

### Support and invalid data are different

Native Rust composition accepts the existing `Component` contract. A widget does not need to
be added to a closed enum to become a child. Described trees carry an open `WidgetId` instead
of a Rust object, so the host registry resolves that identifier to its concrete implementation.
Heca must supply adapters for the full supported widget inventory; live state is not a reason
to make a widget permanently unavailable to descriptions.

Malformed data does not make a known widget unsupported. For example, `scroll` is supported,
but `axes = "sideways"` is not a valid direction. The bridge diagnoses the property and its
node path, ignores that input and lets the native default apply. Valid properties, descendants
and siblings remain. A semantic control diagnoses and omits an unacceptable child while
keeping its valid options. Unknown widget identifiers and incompatible schema versions remain
blocking errors, checked before factories acquire resources. Neither case produces an empty
placeholder. Hosts can route recoverable diagnostics with `WidgetRegistry::on_diagnostic`;
the default is stderr, and Heca uses its existing author-warning channel with deduplication.

---

## 2. The dependency rule (this is why the model looks the way it does)

```
heca (app)  ──depends on──▶  heca-grid-ui (library)
```

**`heca-grid-ui` NEVER depends on `heca`.** Same boundary as `heca-core`: the library is
headless, GPU-free, app-free, unit-testable.

`ViewNode` lives **above** the library, in `heca-view`. (It lived in the app until F003/P017/T009;
moving it into its own crate changed *who may depend on it*, not the direction of the arrow.)
Therefore:

> ### ❌ `Button::from(ViewNode)` is impossible. Never propose it.
>
> A widget constructor cannot take a `ViewNode`, because that would make the library depend on the
> model — and then the library would also need `realize`, which needs the theme and intent wiring
> above it. It inverts the crate graph.

**And moving `ViewNode` down into `heca-grid-ui` is also rejected** — not just for layering, but
because `ViewNode` **cannot carry closures or signals** (it must serialize for WASM). The native
chrome depends on both:

```rust
Row::new().on_click(move |_| select(i))   // a closure — impossible in ViewNode
Row::new().current(active)                  // the caller's signal: `active.set(true)` flips it IN PLACE, no rebuild
Label::new(name)                            // the caller's signal: `name.set(new_name)` is live text, no rebuild
```

If every native tree had to be authored as `ViewNode`, we would lose in-place signal updates and
callbacks: every state change becomes a full rebuild through `realize`. That fights the reactive
chrome store the whole architecture is built on. **So the library keeps its builder API.**

---

## 3. How a widget holds content (THE RULE)

> **A widget's *content* is COMPOSED from child `Component`s — never hand-drawn in `paint`.**
> A widget paints only its own **chrome** (background, border, glow, focus ring, press flash),
> all from `Theme`. Its content (labels, icons, rows) are children the layout engine positions
> and the children paint themselves.

This is what makes a widget:
- **`ViewNode`-realizable** — `realize` has somewhere to attach `node.children`; and
- **extensible by composition** — a new affordance is a child, not a hand-positioned `cx.text` /
  `cx.icon` call.

**When you touch a widget, you refactor it toward this.** A leaf that hand-draws its content is a
refactor target, not something to bolt more hand-drawing onto. (`Button` drawing its own label,
`Item` drawing its own label: both are targets.)

**Children are open.** A slot takes `impl Component` — any widget. Do **not** narrow it to a
closed enum (`Icon | Label`); that is a narrow patch against a general problem. Widgets with an
intrinsic semantic color (`Badge::danger`, `StatusDot::online`) keep it; unstyled text/glyphs
inherit the parent's state color.

**A realized subtree goes in through the slot's own builder.** `realize` returns an opaque
`WidgetModel`, with allocation kept private. Child builders accept both native components and
models through `IntoComponent` / `IntoChildren`; callers do not box, cast or call a conversion.
Typed SDK builders are accepted directly at the realization entry point. A model retains the
original component node, including its input, layout, presence and state behavior.

---

## 4. The two authoring paths (both legal, same result)

**Declarative — the typed SDK** (what a plugin author writes; `heca-view::build`):

```rust
use heca_view::build::*;

Button::from("Delete")
    .variant(ViewVariant::Destructive)
    .on_press(Intent::new("confirm_ok"))
    .child(HStack::new()
        .child(Icon::new("trash"))
        .child(Label::new("Delete")))
```

**Declarative — the raw node** (what that lowers to, and what crosses the wire):

```rust
ViewNode::new(WidgetId::Button)
    .prop("variant", PropValue::Variant(ViewVariant::Destructive))
    .on_press(Intent::new("confirm_ok"))
    .child(ViewNode::new(WidgetId::HStack)
        .child(ViewNode::new(WidgetId::Icon).prop("icon", PropValue::Glyph("trash".into())))
        .child(ViewNode::new(WidgetId::Label).text("Delete")))
```

**Native builder** (chrome, sidebar, pane headers — needs closures/signals):

```rust
Button::destructive("Delete")
    .child(Icon::new(Glyph::Trash))
    .on_click(move |_| emit(intent))
```

`realize` turns the first into the second. **Same widget, same retained tree.**

Adding a described implementation is **host-side** work: one `WidgetDefinition` connects its
identifier, factory and metadata. There is no closed widget enum or parallel realization switch.
Native components remain open through `Component`; sandbox plugins compose implementations
registered by their host. In Heca, `heca::register_widget` adds a definition before startup; the app keeps one registry including its Terminal factory. Duplicate or late registrations return errors. Showcase and widget documentation accompany supported library additions.

---

## 5. SETTLED — do not re-propose these

| Question | Answer | Why |
|---|---|---|
| Should `heca-grid-ui` own `ViewNode`? | **No.** | Inverts the crate graph; and `ViewNode` can't carry the closures/signals native chrome needs. |
| Can a widget constructor take a `ViewNode` (`Button::from(ViewNode)`)? | **No.** | Same reason. The library never sees the app's model. |
| Is `realize` the only ViewNode→widget path? | **Yes.** | One bridge, in `heca-view-realize`, owns theme + intent wiring. (It was app-side until F003/P017/T009 moved it below the app; it never owned a *second* path.) |
| Does placing a widget require input/hint registration? | **No.** | The tree owns routing and hints. The host's widget-definition registry resolves serialized identifiers at bootstrap; it is not per-placement input plumbing. |
| Does a plugin author write raw `ViewNode`? | **They may, but the typed SDK is the surface.** | `heca-view::build` — one type per kind, so the compiler refuses what the widget cannot do. Same relationship Flutter's typed `Widget`s have to `Element`. |
| Do widgets hold children, or hand-draw content? | **Children.** | The rule in §3. Hand-drawn content is a refactor target. |
| Can any component go inside a widget's slot? | **Yes.** | Slots accept `impl IntoComponent`: a native component or an opaque runtime tree. Never narrow to a closed enum. |
| How does a realized subtree get into a widget? | **The slot's own builder.** | Slots take `impl IntoComponent`; the `*_boxed` twins are deleted. |
| Does behaviour cross the plugin boundary as a callback? | **No — an `Intent`** (action id + args). | Keeps the model serializable; click, KeyHint pick, and RPC all fire the same intent. |
| Is styling a prop? | **Yes — changed 2026-07-26, built 2026-07-27.** | The `Theme` gives the default; code may override it with a string (`"#ff8800"` or a theme name). The old "No" is dead — do not restore it. All of `Visual` is settable; a token name resolves against the theme the tree is built with. |

---

## 6. Where the code lives

| Concern | File |
|---|---|
| `ViewNode` / `WidgetId` / `PropValue` / `Intent` | `heca-view/src/` (`kind.rs`, `node.rs`, `value.rs`, `scalars/`) |
| The typed SDK a plugin author writes | `heca-view/src/build/` |
| `realize(&ViewNode, theme, emit, forms) -> Result<WidgetModel, RealizeError>` | `heca-view-realize/src/lib.rs` |
| Overlay: `ModalSpec` → `Dialog` (a realized subtree entering a slot) | `heca/src/chrome/surfaces/overlay/` |
| The widgets | `heca-grid-ui/src/widgets/` |
| `Base` / `Component` / `PaintCx` | `heca-grid-ui/src/component/` |
| Widget catalog (human docs) | `docs/widgets.md` |
| Long-arc plugin design | `chrome-and-ui.md` §2.6.2, §2.7.2 |
| Plugin authoring model | `plugins.md` |

---

## 7. Open (genuinely not yet decided)

These are *not* settled, and are the live design work — everything above is.

~~`realize` coverage~~ — **done.** Every kind maps to a live widget, guarded by a test.
~~Composing the leaf widgets~~ — **done** (F003/P015, F003/P016).
~~Where the plugin-facing types live~~ — **done** (F003/P017/T009). `heca-view` is its own crate,
depending on serde and nothing else, so a plugin can name the vocabulary without compiling the
renderer.
~~Typed builder SDK~~ — **done.** `heca-view/src/build/`; a drift guard in `heca-view-realize`
fails the build when a widget grows a property the SDK cannot set.

- **Generated type definitions** for plugins in *other* languages, from the same widget list —
  **F003/P001/T006**. The Rust author is served; a JS or Python author is not, and that is the gap
  between "a plugin can do this" and "anyone can write a plugin".
- **Every widget buildable from a description, with no permanent host-only exceptions** —
  **F003/P067/T398**. Live state stays inside the host and is reached through typed data adapters.
  The full inventory audit is still in progress; registry membership alone does not prove parity.
- **The WASM boundary itself** — **F003/P022**. Everything above is the authoring model; nothing
  yet loads a plugin.

---

## 8. ⭐⭐ RULE ZERO — a capability is one builder on the widget

This rule is for capabilities the **caller** may configure. For behaviour owned by the
component's lifetime, use [D23 instead](lifecycle.md#ownership-rule-d23): the caller places
the component, not a lifecycle handler. Ordinary click and edit handlers remain public.

**Everything built here must be available to whoever wants to write a plugin or contribute to the
project. THIS IS THE FIRST MOST IMPORTANT RULE.** It outranks
everything below it, including the architecture section.

**The test — apply it BEFORE writing any capability. Write the line a *plugin author* would type:**

```rust
Row::new().child(…).on_hint(move || cursor_to(row_id))     // ✅ one line, on the widget
```

> Can someone get this behaviour by writing **one line on their widget**, without touching anything
> host-private?

**If it needs a registry, an id, or a crate-private type, that IS the bug** — what exists is
ceremony around a missing API. The framework owns everything behind the builder: collection, ids,
dispatch, drawing. The declarative path then maps the same builder to an `Intent` (as `on_press`
already is), so a plugin writes the identical line. **One door, never two.**

**The worked example, live in this repo (`prefix+/`) — now fixed:**

```rust
// ✅ now — one line, on the widget
KeyHint::new(row).on_hint(move || emit(intent.clone()))

// ❌ before — a host-only enum, a registry, and an id to carry around
let id = hints.register(InteractionIntent::FocusPaneThenAction { … });
button.hint_target(id)
```

The old form needed three things a caller had to know: that a registry existed, that they had to
pre-register, and a `pub(crate)` enum (`InteractionIntent`, `heca/src/app/interaction/types.rs`). **A
plugin could construct none of it** — it only reached the `HintTargets` seam, which took a plain
`Intent`, so its rows could not say "focus my container first" and were refused by
`ActionPolicy::ContainerFocused`. That was a second-class version of a shipped feature, which this
rule exists to forbid. `HintTargetRegistry`, `HintTargets`, `HintTargetId`, `Base::hint_target` and
`named_press` are all gone; **do not reintroduce any of them.**

**Corollaries:**

- A host-private composite (`FocusPaneThenAction`, `FocusContainerThenAction`) means the behaviour
  has **no name a plugin can say**. Give it one; do not reach for the private enum.
- **Never add a second path beside one that exists.** Two paths over one input cannot stay
  identical, and nothing fails when they drift — the tests exercise one, the user sees the other.
  In one session this produced two row builders, two quick-pick loops, two menu shapes (a hand-written
  `Clone` that dropped the panel's own style) and two keyboard lookups, all in one session, all
  found by Antonio by eye against a green suite.
- A rule a **caller** has to remember (assign the letters, pick an anchor, choose a lookup) belongs
  in the widget. See `is_one_click_target` (a rule read from the widget, never a flag it sets) and
  `ContextMenu::assign_quick_picks`.
- Tests must be written in the **agreed authoring API**, because a test is documentation of how the
  thing is meant to be used.

This is what made `.context_menu()` replace `context_path` + a builder registry + a `key` nobody
remembered. When you touch a capability, check its neighbours for the same shape.

**State that fires an action or updates content goes through the store, never local-only.** All of
it flows through `AppState` and the reactive chrome store: kept in a `Signal` with a change-guarded
setter, emitted as a `ChromeEvent`, and readable through a `StateView` selector — so a plugin or
another component can observe it and react. **If a plugin can't observe it, it's not done.**
Reference implementations: the KeyHint pending pick (`InputMode::pending_pick` →
`WorkspacesContainerState.pending_pick` → `ChromeEvent::PendingPickChanged` →
`host.pending_pick()`) and the pane custom name (`ChromeEvent::PaneCustomNameChanged` →
`host.pane_custom_name()`).

---

## 9. heca-grid-ui — the library's rules

> Widget catalog: [`docs/widgets.md`](widgets.md). Outstanding work is in the planner.

`heca-grid-ui` is a **GPU-free, signal-driven, composable component library** that gives heca a *Tron/GridCN* visual identity (glow, corner brackets, scanlines, HUD typography). It is a *component framework*, not a theme.

### Rules

- **No GPU in `heca-grid-ui`.** It emits a `Scene` (a `DrawCommand` display list); `heca-renderer` rasterizes it. `heca-grid-ui` must NOT depend on `wgpu`, `winit`, or `heca-renderer`. Same boundary as `heca-core` — headless and unit-testable.
- **Composition, not inheritance.** Every component embeds a `Base` struct and implements the `Component` trait. "Extends base" = embed `Base` + impl trait, with builder-style styling.
- **Reactivity** from the `heca-reactive` crate — the one door to live values; the engine inside it (`floem_reactive`) is named nowhere else, so it can be replaced there alone.
- **Component layout** via `taffy` (Flexbox/Grid/Block). This is *intra-component* layout (widgets inside a sidebar/panel/pane). It is **NOT** a second WM layout engine — `taffy` never positions panes or columns; the niri scrolling engine remains canonical for that.
- **Coordinates**: `Scene` carries `f32` logical pixels; the renderer scales to physical by `scale_factor` (HiDPI crispness preserved at the GPU boundary).
- The existing chrome becomes a **consumer** of `heca-grid-ui`; over time this should evolve toward a pluggable chrome host with left/right/top/bottom regions.
- Important separation: the `Sidebar` in `heca-grid-ui` is a **shell/layout widget**, while the current workspace tree should evolve into a built-in `WorkspacesContainer` mounted inside that shell.

---

## 10. ViewNode + composition — the rule for every widget change

**heca's UI is a declarative, compositional tree — the same shape SwiftUI/Flutter use — and this is the target architecture for EVERY widget.** Two layers, one shape:

- **`ViewNode`** (`heca-view/src/node.rs`) — the **serializable declarative model**. **Styling IS a prop** — the `Theme` gives the default and code may override it with a string; the old "styling is not a prop" rule is dead. See [`docs/plugins.md`](plugins.md). **Behaviour is an `Intent`** (action id + args) — never a closure — so it serializes for native code, RPC, and WASM plugins alike.
- **`realize`** (`heca-view-realize/src/lib.rs`) — the recursive host mapper: build the `heca-grid-ui` widget for `kind`, resolve props against `Theme`, wire events to intents, recurse `children`, attach via `.child(...)`. It **translates**; it never re-implements layout/paint/focus.

**THE RULE (mandatory, every task): a widget's content is COMPOSED from child components — the very tree `realize` produces — never hand-drawn in `paint`.** A widget draws its own *chrome* (background/border/glow/focus ring, from `Theme`); its *content* (labels, icons, rows) must be child `Component`s laid out by the engine, so that:

- it is **realizable via `ViewNode`**, and
- it is **extended by composition, not rewrite** — a new affordance (e.g. a button's accelerator = an `Icon(CaretUp) + Label`) is a **child/slot**, not a hand-positioned `cx.icon`/`cx.text` call.

**When you touch a widget, you MUST refactor it toward this.** Any leaf that hand-draws its content (e.g. `Button` drawing its label text directly, so it can't hold an `Icon`) is a **refactor target**: make it compose its content as children (a content slot: leading / label / trailing, like `Item` already does) before adding to it. Do not bolt a hand-drawn extra onto a hand-drawn widget — that is the anti-pattern this rule exists to kill.

### ⛔ SETTLED — never re-derive or re-propose these

> These are **decided**. They have been re-explained to agents many times; re-opening them wastes
> the maintainer's time. They are written **here**, in the file you read every session, on purpose
> — not behind a link, because you will not open the link.

**The dependency rule — this is why the model looks the way it does:**

```
heca (app)  ──depends on──▶  heca-grid-ui (library)      # NEVER the reverse
```

| Question | Answer — do NOT re-propose |
| --- | --- |
| Should `heca-grid-ui` own `ViewNode`? | **NO.** It inverts the crate graph (the library would then need `realize`, which needs the app's `InteractionIntent` / theme wiring). |
| Can a widget constructor take a `ViewNode` — `Button::from(ViewNode)`? | **NO — impossible.** `ViewNode` lives in `heca-view`, which `heca-grid-ui` does not depend on; the library cannot see it. |
| Then move `ViewNode` down into the library? | **NO.** `ViewNode` **cannot carry closures or signals** (it must serialize for WASM). The native chrome depends on both — `.on_click(move \|_\| …)`, `Row::new().current(active)`, `Label::new(name)` with `active` / `name` signals the caller owns and sets — which update **in place, with no rebuild**. Routing all native UI through `ViewNode` turns every state change into a full rebuild and fights the reactive chrome store. **The library keeps its builder API.** |
| Is `realize` the only `ViewNode`→widget path? | **YES.** One bridge (`heca-view-realize`). |
| Do widgets hold children, or hand-draw content? | **CHILDREN.** Hand-drawn content is a refactor target (THE RULE above). |
| What type is a slot / child? | **`impl Component`** — any widget. **Never** narrow it to a closed `Icon\|Label` enum. |
| How does a **realized** subtree enter a widget? | **Through the slot's own builder** — `.child(..)`, `Dialog::body(..)`, `DockFrame::header(..)`. They take `impl IntoComponent`, which covers a widget and a `Box<dyn Component>` alike, and hand an already-boxed subtree through rather than boxing it twice. **The sixteen `*_boxed` twins are DELETED; do not add a seventeenth.** A new slot takes `impl IntoComponent` — that is the whole rule. |
| How does behaviour cross the plugin boundary? | As an **`Intent`** (action id + args), never a callback. Click, KeyHint pick, and RPC all fire the same intent. |
| Is styling a prop? | **YES.** The `Theme` gives the default; code may override it with a string (`"#ff8800"` or a theme name like `"muted"`). Set nothing and you follow the theme, which is what most widgets should do — a literal colour will not follow a theme reload, and that is the author's trade to make. **The old rule ("NO — the host resolves the pixels") is dead; do not restore it.** `Visual` (fill, border, glow, radius, font size) serializes and merges through the same generic path as `Layout`; a token name resolves against the theme the tree is built with, and a theme reload rebuilds the trees, so the token follows. `border` and `glow` are **structs**, so a scalar property value could not carry them however serde was derived — `PropValue::Map` carries a named group of values, and a colour nested in one is still a theme token. Nothing tested that gap, so nothing failed while it was open: **adding serde to a type is not the same as being able to author it — check the value channel.** Full model: [`docs/plugins.md`](plugins.md). |

**Both authoring paths converge on the same retained tree — that is the whole point:**

```rust
// Declarative (plugins, RPC, modal/menu bodies) — arbitrary tree, arbitrary depth:
ViewNode::new(WidgetId::Button)
    .prop("variant", PropValue::Variant(ViewVariant::Destructive))
    .on_press(Intent::new("confirm_ok"))
    .child(ViewNode::new(WidgetId::HStack)
        .child(ViewNode::new(WidgetId::Icon).prop("icon", PropValue::Glyph("trash".into())))
        .child(ViewNode::new(WidgetId::Label).text("Delete")))

// …realize() produces exactly this — which native code (chrome: closures + signals) writes directly:
Button::destructive("Delete")
    .child(Icon::new(Glyph::Trash))
    .on_click(move |_| emit(intent))
```

> ⚠️ **THREE QUARTERS BUILT.** The API is meant to be transparent — always prefer common, well
> known shapes. Delivery follows focus and bubbles (`takes_raw_keys` and
> `takes_text_input` **deleted**); nobody routes their own subtree (`routes_own_subtree`
> **deleted**); **one handler spelling** carrying the event *and* `stop_propagation()`, with nothing
> consumed for you. **Still to build:** `bounds === what is drawn === what is clickable` —
> `hit_bounds` / `damage_bounds` are still here. The first attempt overwrote `base.bounds` in
> `on_layout` and was reverted: bounds are read by paint, damage and placement too, and moving them
> ghosted the screen and stole hit targets. Doing it properly means the floating panels become
> **real placed children**. **Do not add a new self-describing predicate.**

**SETTLED — the input model:**

- **A host builds ONE pointer event**, `Event::Raw(RawPointer)`, carrying the **button** and the
  **modifiers**. The framework resolves it once — hit-test, hover, press/release pairing, click
  runs, drag threshold — and delivers what it meant: `Click`, `RightClick`, `PointerEnter`,
  `Scroll`, `Drop`, `Focus`, … **A widget never hit-tests a pointer event, and never
  forwards one to its children.** If you are writing `bounds.contains(pos)` in a widget, stop.
- **The keyboard routes by focus, exactly as the pointer routes by position.** The target of a
  `Key`, a `TextInput` or a `Widget` intent is the **deepest focused widget**: capture down its
  ancestor chain, handlers and `on_event` back up — the DOM's walk. A **key or typed text never goes
  down into the focused widget's children** (the browser does not either): it reaches the focused
  widget and bubbles up through its ancestors, which is what stops the first row in a list eating an
  Enter meant for the cursor. A **`Widget` intent also enters the focused region's subtree**, because
  an intent is a capability named out loud rather than a character aimed at whatever is typing. **Nothing focused,
  nothing delivered.** The focus walk takes the **topmost** claim (children last-first, like
  hit-testing), because an open layer and the button clicked before it both carry the flag.
- **A surface that wants keys holds focus**, and a caller wires nothing:
  `Overlay`/`ContextMenu`/`CommandPalette` follow their **open** signal into `Base::focused`;
  `Select` focuses itself when the list opens. A dock is not told by a signal: the host gives it the
  keyboard by name (`focus_scope`), `FocusScope` draws its ring while the keyboard is anywhere
  inside it (`contains_keyboard`, CSS `:focus-within`), and a scroll intent reaches the dock because
  intents enter the focused region. **Do not add a predicate instead.**
- **`focused` means one thing — the widget the keyboard is aimed at, ONE per tree — and has one
  door.** It is written only by `Base::focus(visible)` / `Base::blur()`, or by
  `Base::follow_focus(signal)` / `follow_focus_modal(signal)` for a surface whose focus a host
  decides (open), or the host calls `focus_scope`/`release_scope` for a named region. A widget never *is* the host's signal: aliasing it made
  "this is open" and "the keyboard is here" the same value, and a click that blurred the widget
  would have closed it. `heca/tests/focus_door.rs` fails on any other writer. A widget cannot blur
  another (it holds no tree), so a request is *claimed* and `focus::settle` — run by the router
  before it delivers a key or a press, and once a frame by the host (`settle_focus`) — makes it
  true: the previous holder lets go. A **modal** (`follow_focus_modal`: Overlay, ContextMenu,
  CommandPalette, the hint picker) remembers who held the keyboard when it opened and gives it
  back on close; a **region** (`follow_focus`: a dock) takes it unless something inside already
  has it, and returns to the control it held when it last let go. There is no "most recent wins":
  there is one holder.
- **The tree is the one truth about where the keyboard is, and nothing else keeps a copy.** The host
  asks it two questions, and must not mix them up. **Who answers a key, a right-click menu or an
  action** is `heca_grid_ui::keyboard_area` — the nearest popup or dock around what holds the
  keyboard, never looking through a popup — read by `app/input/surface.rs::focused_surface`.
  **Which dock the keyboard returns to** is `app/tree_focus.rs::focused_dock`, which is
  `heca_grid_ui::page_scope`: it looks through a dialog above the dock. It moves it through the
  same door (`focus_scope` / `release_scope`, **host-only**: they take a region name, which a plugin
  never passes — a plugin calls a method on its own widget). The chrome store hears only an
  announcement, once per change (`ContainerFocusChanged`), and the memory of which dock held it
  last. Never add a flag, signal or store field that says where the keyboard is. **A dock with
  its own cursor keeps the keyboard itself** (`FocusScope::keeps_keyboard`, set by the host from
  `Provider::keyboard_navigable`): a press or a pick on a row clicks the row and leaves the keyboard
  with the dock, so `Enter` acts on the cursor's row through the dock's own bindings — never on the
  row clicked last. Do not hand the keyboard to a row to make a key act on it.
- **A press focuses the deepest focusable under it, in every tree, with nothing declared** — the
  browser's rule, done once in the pointer router (`focus::focus_on_press`). A press on nothing
  focusable changes nothing; a press inside the widget that already holds the keyboard changes
  nothing; a press inside a region that keeps the keyboard gives it to that region; otherwise the
  previous holder lets go. **A letter pick is a press** (`hint::fire_hint` runs this same rule), so
  anything that holds the keyboard gets a letter and takes the keyboard when picked. Do not add `focus_at`, a `.focus_on_press()`
  builder or a trapped variant — the copies of this rule that lived in `Overlay` and `Dialog` are
  deleted.
- **Typed text is `Event::TextInput`, not a key.** A field types from it and from nothing else; a
  raw `GridKey::Char` is a shortcut. Do not re-introduce a host-side "deliver the real character"
  fixup — that patch existed only because a field rebuilt text from keys.
- **Handlers live on `Base`**, written with `EventExt` (`.on_click`, `.on_right_click`, `.on_key`,
  `.on(kind, …)`) — one trait, blanket-implemented, holding everything every component gets:
  handlers, `key`, `hintable`, and the drag slots. Every widget has them; none opts in. **One spelling, one argument**: an `&mut EventCx` carrying the event *and*
  `stop_propagation()`, and **nothing is consumed for you** — a handler that wants the event says so.
- **Events say what happened, never what to do about it**: `right_click`, not `context_menu`.
- Full model: [`docs/widgets.md` → the event model](widgets.md); the rules are held by
  `heca-grid-ui/tests/pointer_routing/` and `tests/pointer_delivery.rs`.

**SETTLED — the menu model:**

Four names, and there is no fifth. **The panel is `ContextMenu`'s own body, not a separate type** —
inventing a `MenuPanel` for it was rejected outright.

| type | what it is |
| --- | --- |
| `MenuItem` | one row: sugar (`.label()` / `.icon()`) **or** any widget subtree (`.child(\|\| …)`); children win |
| `Menu` | a titled list of items. **Content only** — no triggers, no anchors, no keys |
| `ContextMenu` | a **named** presenter holding **one** `Menu`; it *is* the panel |
| `MenuBar` | not built — will show the **same `Menu` value** as a strip |

- **One `Menu` per `ContextMenu`, several `MenuItem`s in it.** Asked directly whether a context menu
  could hold several menus as sections: *"No. Only one menu that contains severl MenuItem"*.
- **`ContextMenu::new("name")` — the name is an id**, not a title. `Menu` carries title + description.
- **`MenuItem::child` takes a builder (`Fn() -> impl Component`), not a widget.** A menu can be shown
  twice and an owned subtree can be handed over once; a builder makes the whole chain `Clone`, so one
  menu value serves every row of a list. `.context_menu()` therefore accepts **a value or a closure**
  (`IntoContextMenu`).
- **Rows are real children** — `Row`s wearing a menu entry's look (`CursorLook::Pill`), laid out by
  taffy. This widget owns no layout: its light `Overlay` places the panel at the anchor and draws its
  frame. A destructive entry reads in danger through its row's `content_tone`, a disabled one dims.
- **The anchor comes out of the event** (`Event::position()` / `Event::target_bounds()`, stamped once
  by the router) — never chosen by an author. His idea, and better than the ambient lookup proposed.
- **Bubbling stops at the nearest declaration; menus are never merged.** Nothing declared ⇒ nothing
  opens. "Right-click empty space" is a menu on the root, not an empty-space hit test.
- **`Menu::name()` is the entire plugin surface**: a named menu can be contributed to. A plugin never
  writes a closure — it names an action, and the entry dispatches an `Intent` through the central
  gate. An entry's icon comes from `ActionCatalog::icon`, so surfaces cannot drift.
- ⚠️ **A right-click is a press AND a release.** `RightClick` is synthesised from the pair; a host
  delivering only presses produces no clicks and no menu opens. Lint:
  `heca/tests/pointer_funnel.rs`. Behaviour tests cannot see this — they dispatch both halves.
- **Rejected, so nobody rebuilds them:** `path` / `target` / `about` on the menu; `alter_menus`;
  `MenuPath::declare`; `MenuRow::at`; `fn context_menus() -> Vec<…>` (*"why a function that return
  vec?? still the same as before.. WHY?? i want simple APIs"*); and a `MenuPanel` type
  (*"YOU HAVE TO ASK AND NOT TO INVENT"*).
- Full model: [`docs/widgets.md` → Menus](widgets.md).

**SETTLED since (do not re-open):**

- **`Button`, `Item`, `Select`, `Tabs` compose their content** (a hand-drawn leaf is a refactor
  target, not a style).
- **An option is a node with a value and arbitrary content, and options are CHILDREN** — the
  `Choice` widget — never a `props["options"]` list of strings. `realize` maps the widget's index
  back through the options' `value` props, so a `change` intent carries `{"value": "high"}`, never
  an opaque index.
- **A widget with several places for children takes a `slot` prop on the CHILD** (`header`,
  `leading`, `trailing`). `ViewNode.children` stays one flat vector — no slots map, no second child
  vector.
- A child inherits its parent's per-state **content color** via `PaintCx::with_content_color` (the
  control publishes one value per frame; unstyled `Label`/`Icon` children pull it).

Background reading (the rules above are self-contained — you do **not** need these to avoid the
mistakes): sections 1–7 of this page (the rationale); `docs/plugins.md` (everything a plugin author writes); `docs/chrome-and-ui.md` §2.6.2 + §2.7.2 (the chrome's own architecture); `docs/widgets.md` → "Declarative UI model (`ViewNode`)".

---

## 11. The event system is DOM-shaped — read this before writing any input handling

**Every agent forgets this and re-invents it.** It is capture → target → bubble, exactly like a
browser. `heca-grid-ui/src/component/dispatch.rs` (`dispatch` / `deliver` / `deliver_to_path`) is the whole
of it; `tests/pointer_routing/` + `tests/pointer_delivery.rs` hold it.

| | The browser | heca |
| --- | --- | --- |
| what enters | a device event | `Event::Raw(RawPointer)` — the **only** pointer event a host builds |
| what a widget sees | `click`, `contextmenu`, `wheel`, … | `Click`, `RightClick`, `Scroll`, `Drop`, … already resolved and hit-tested |
| pointer target | the element under the cursor | the widget under the pointer |
| **keyboard target** | `document.activeElement` | the **deepest widget holding `Base::focused`** |
| the walk | capture down, target, bubble up | capture down, target, bubble up — **identical** |
| stopping it | `e.stopPropagation()` | `cx.stop_propagation()` (or `Handled::Yes`) |
| listeners | `el.addEventListener` | `.on_click` / `.on_right_click` / `.on_key_down` / `.on_key_up` / `.on_scroll` / `.on(kind, f)` — on **every** widget, via `EventExt`, one argument `&mut EventCx` carrying the event |

**The four things agents get wrong, including in the same session they were told:**

1. **Keys DO bubble.** They go to the focused widget and then up its ancestors. The only thing that
   does *not* happen is descending **into** the target's children — the browser does not do that
   either. Do not say or write "a key stops at the owner" as if there were no bubbling.
2. **A widget never hit-tests and never forwards.** Writing `bounds.contains(pos)`, or a `match`
   that hands an event to `self.children`, means you are rebuilding the router. There is no
   container in the library that forwards events, and there must not be one.
3. **Nothing focused ⇒ nothing delivered.** A surface that wants keys **holds focus**
   (`Base::focused`, which it follows from its own open/keyboard-target signal with `Base::follow_focus`). Do not add a predicate instead
   — `routes_own_subtree`, `takes_raw_keys` and `takes_text_input` were exactly that and are
   **deleted**. Never reintroduce them.
4. **Per-element handlers need that element to be the target.** A cursor inside a container
   (`CardGrid`, a list) is not focus by itself — same as a browser, where a listbox moves real
   focus onto the option under the cursor so per-option handlers fire and what they ignore bubbles
   to the container.

**So: to make something respond to input, declare a handler on the widget and let it bubble.** Do
not add an intent, a policy arm, a registry or a host-side key match until you have shown a handler
cannot do it. Full model: `docs/widgets.md` → "The event model" and "The keyboard — delivery follows
focus".

---

## 12. Extra dependencies (in `heca-grid-ui` only)

| Crate | Purpose |
|-------|---------|
| `heca-reactive` | Fine-grained signals/memos/effects; `floem_reactive` is the engine inside it. |
| `taffy` | Flexbox/Grid/Block component layout. |
