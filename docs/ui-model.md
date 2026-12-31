# heca's UI model — decisions, reasons, and how to build with it

*Agreed with Antonio on 2026-12-01 (planner: P113(F013)/T583), with heca-pro's review. This is the
reference the new AGENTS.md will be cut from. Every API below is marked:*

- **[exists]** — in the code today, read before writing this page;
- **[decided]** — agreed, not built yet. Do not use it in code until its task lands.

> ## ⛔ EVERY INCONSISTENCY IS REPORTED AND PROPOSED
>
> **During the refactoring, anything found that does not follow this model and these rules — in
> the code, in the docs, in AGENTS.md, in a widget, in a test, in heca-pro's use of heca — is
> REPORTED to Antonio and a fix is PROPOSED, at the moment it is found.** Not worked around, not
> left for later, not fixed silently in a different shape. One sentence of what is wrong, where
> (file:line), and the fix that removes the whole class of problem.

---

## ⭐ THE SYNTAX — every component and widget is written like this

A component is a type with its properties and a `render()` that returns its tree, declarative and
nested in one expression — the shape of SwiftUI and Flutter, with DOM-shaped events. The library
calls `render()`; nobody else does.

```rust
// pane_card/mod.rs — illustrative props for a component beside its surface
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub struct PaneCard {
    name: LiveValue<String>, // properties: a fixed value or a live one
    open: Intent,            // behaviour: an action, by name
    #[optional]
    active: LiveValue<bool>, // left out of `new`, set by its own builder
}

impl View for PaneCard {
    fn render(&self) -> impl Component {
        Row::new()
            .current(self.active.clone())                       // a live value, given once
            .on_press(self.open.clone())                       // pressing it sends the action
            .child(
                Grid::new()
                    .template_column("auto 1fr")               // more than one part → a Grid
                    .child([
                        Icon::new(Glyph::Terminal),
                        Label::new(self.name.clone()),
                    ]),
            )
    }
}

// Placed like any widget: required properties in `new`, the optional ones and `.key`, `.area`,
// `.grow` as builders. Never a struct literal.
Flex::column().child(PaneCard::new(name, Intent::new("open_pane")).active(is_active).grow(1.0))
```

Write `fn render(&self) -> impl Component`. The returned tree owns its values or live handles,
so it can outlive the borrow of `self`. The author needs no `Box`, `dyn` or lifetime annotation
on the return type.

**Never:** read state in a component; read a live value inside `render()` (pass it to a builder);
call `render()`; write into a widget from outside; find a child by position; write a style, a bound,
a position or a number by hand; rebuild a tree to change a value. If what you need cannot be
written in this shape, the library is missing a builder — **report it and propose it**, never work
around it.

---

## 1. The decisions

| # | Decision | Status |
| --- | --- | --- |
| D1 | **A component is a type with its properties and a `render()`** that returns its tree. The **library** calls it. | [decided] |
| D2 | **`render()` runs once per mount.** It never runs again because a live value changed. A shape that changes is written with live builders inside it — `.child(signal.map(..))` for a list, `.child(signal.keyed(key, make))` for a list whose items change data under one key (React `key`, SwiftUI `ForEach(id:)`), `.hidden(..)` / `Visibility` for a part that comes and goes — which keep the children still present (focus, scroll, hover) by identity. `render()` runs again only when its controller hands it new fixed properties; children with a `key` are kept. | [decided] |
| D3 | **`render()` may not read a live value**: it only hands values to builders. It runs in a scope where a tracked read (`get`, `with`) is an **error in debug builds and tests**, naming the value: *"render() read X: pass it to a builder"*. The mistake is caught where it is made. | [decided] |
| D4 | **`render()` is the only rendering method, everywhere**: a component, the content of a dock, a bar item, a layer. `Provider::build_contribution` (with `Contribution::Container(ContainerContribution::new(..))`), `BarItem::build(cx)` and `extension.layer("x").view( | cx | ..)` are replaced by `impl View … fn render()`. | [decided] |
| D5 | **Components show; they do not read state.** A component receives values — fixed or live — and intents through its properties. It never reads the store, `AppState` or a context. So it is reusable anywhere: heca, an extension (heca-pro), a plugin, a test. | [decided] |
| D6 | **One controller per surface reads the state**: the dock (`Provider` + its `render()`), the bar item, the layer. It takes values from `AppStore` **or from an extension's own service** (`ServiceState`) and hands them to its components. | [decided] |
| D7 | **`Provider` stays as the dock's controller**: id, kind, title, supported regions, actions, `spawn`. `#[heca::provider]` on the trait impl bridges the dock's own hooks (D23). `Provider::on_activate` was removed (D19). Regions keep their operations (`regions("sidebar.left").append / prepend / remove / retain / gap`). Its content method becomes `render()` (D4). | Provider lifecycle [exists]; content migration [decided]. |
| D8 | **The app's state lives in one store, `AppStore`, of live values.** Read-only from outside, reached with `heca::store()` from anywhere on a window's thread, inside and outside the tree. Every read is a live value — never a one-off snapshot. | The [workspace projection](extending-heca.md#reading-the-current-windows-workspace) exists; other chrome reads still use `StateView`. |
| D9 | **Per-id values are created once per id**, not recomputed per row on every change: `pane_flash(id)`, `pane_status(id)`, `pane_name(id)`, and **the pane's facts** that pane lines show. Fifty rows bind fifty values, each touched only when its own pane changes. | [decided] |
| D10 | **`pane_line` (and every "closure heca re-runs on changes") moves to live values**: a pane line receives the pane's facts as live values instead of being re-run. | [decided] |
| D11 | **State is written only by actions, by name**, one path for heca, extensions and plugins. Each action is declared once: name, label, arguments, policy, handler. The `WmAction` enum goes, with the name→variant match and the per-variant registration. The dispatch door stays (policy, confirm, events, RPC, keys, menus, palette). Action **names and arguments stay as they are** (`focus_pane`, `focus_dock`, `cursor_to` …): scripts, key files and heca-pro send them. | [decided] — extensions already declare this way [exists] |
| D12 | **An unknown action name is never dropped in silence**: from the command line (RPC) it is an **error** naming it; from the GUI it is a **notification**. Key bindings are checked once every action is registered (after startup), so a binding to an action that never appears is reported too. | [decided] — today it logs a debug line and does nothing [exists] |
| D13 | **Every widget takes its state from its caller**, fixed or live, and **writes back** to the same value when the user acts — the shape `Input::value(signal)` has today. No widget keeps an inner state that callers write from outside (`state()`, `nav_state()`), and no widget reports with `on_change( | action | ..)` + `SignalData`. Affected today:`Row`,`MarkerGroup`,`Item`,`ItemGroup`,`Choice`,`Toggle`,`Checkbox`,`Input`,`Tabs`,`Select`,`DockFrame`,`ScrollBar`. | [decided] |
| D14 | **Live values connect values to widgets.** A property builder takes a value or a value that changes (`Signal`, `Memo`, a closure reading signals); the widget follows it in place. Only the properties that read a changed value update — fine-grained, as in SolidJS and SwiftUI's observation, not React's re-render. **A write to a value repaints / re-measures whoever follows it** — a library guarantee. | builders [exists]; the guarantee [decided] |
| D15 | **A component's own state is a signal it owns** (SwiftUI `@State`, React `useState`). | [exists] |
| D16 | **The per-frame walk belongs to the library.** `FrameWalk::tick` / `next_redraw` are implemented once for every `Component`. A widget cannot replace them or write its own per-frame code. Following values and animating are library services. | `FrameWalk` [exists] in P114(F013)/T598. See D27 for the services. |
| D27 | **The library's time services — what D16 names, one each, no widget writes its own.** **`Transition`** (CSS `transition`, Flutter `AnimatedContainer`, SwiftUI `.animation(_, value:)`): a live value that moves toward its source over a duration instead of jumping; a reversal mid-flight takes the share it undoes; `.repeat_forever()` / `.repeat(n)` and `.steps(n)` (CSS `animation-iteration-count` / `steps()`) cover the spinner, the caret and a pulse. Durations are theme steps — **fast 100 ms, normal 150 ms, slow 300 ms** — and a user may retune with a time and its unit; easings **linear** and **standard** (plus **`Glide`**, `Base::glide`, the settling that follows a target which keeps moving — CSS `scroll-behavior: smooth`, Flutter `ScrollController.animateTo`; `ScrollRegion` runs on it, its scroll offset the target, and `snap()` lands a move the pointer drives). A run with no time is a cut: the value is written at once, shown or not. A run is held by the widget it is handed to and advanced by the library's frame walk, so it ends with that widget; its moving value is reachable only once handed to a widget; nothing running asks for no frame. **`Timer`**: a clock that ticks at a period (Elapsed, the Toast countdown). **`after_frame`**: one-shot work deferred to after the frame (ButtonGroup, MessageList, ToastStack, Overlay, Row). The library schedules value reactions internally; [D23](lifecycle.md#ownership-rule-d23) defines who may declare them. **`FlashHandle`** (on Transition) replaces the press flash and the attention pulse. Position changes the layout resolves animate with `.transition(Property::Bounds, ..)` on the widget (CSS `transition: left/top/width/height`, Flutter `AnimatedPositioned`); a State never animates. `advance` / `own_redraw` leave the trait once nothing needs them. | [decided]; built in P114(F013)/T598 |
| D17 | **Keyboard first, unchanged.** `KeyHint`, `KeyHintGroup`, `on_hint`, `hint_scope`, `prefix+/` and every picker keep working exactly as today. Every step of the refactoring has a test that picks by letter. | [exists] — constraint |
| D18 | **Plugins use the same shape**, as descriptions (`heca_view::build`) with a `render()`, `Intent`s for behaviour, `on("event")` for changes. Plugin live values are planned (P085(F003)/T360); the WASM runtime is planned (P022(F003)). | descriptions [exists]; the rest [decided] |
| D19 | **Old names are removed, never deprecated**: a rename or a new way removes the old one in the same change, and every caller in heca moves with it. heca-pro pins heca by commit and refactors to the new names when it moves its pin; the change says which names went. | [decided] |
| D20 | **Every component and widget has its own folder, always `<name>/mod.rs`.** One component or widget per file. A function that builds a tree counts as a component. Keep private helpers in that folder. Extract a repeated composition once and [place it beside its surface](#39-where-a-component-lives). Move it to `heca/src/components/<name>/mod.rs` when a second surface imports it. Aim for fewer than 600 lines per file. The hard limit is 800. Agree a split before adding to a file over that limit. | [decided] · [THE SYNTAX checks](development.md#component-folders) |
| D28 | **Layout is CSS, exactly.** border-box (a border is inside the box, an outline — focus ring, selection edge — outside, taking no room); spacing is the author's `gap` / `padding`; the automatic minimum is 0 only for a scroll container (`Overflow::Hidden` / `Scroll`); `.flex(n)` is `flex: n 1 0%`, `.grow` is `flex-grow`; overflow per axis; font size and weight inherit. No rule CSS does not have: where a component needs one, it writes the CSS line itself. | [decided] |
| D29 | **The design-system scale is rem.** Spacing and container steps are Tailwind's, shares of the UI root font (`Theme::root_font`); only `px` is a pixel. Units `em`, `ch`, `lh`, `calc(a ± b)`, `calc(n * a)`. Widgets name tokens, never numbers. | [decided] |
| D30 | **A component is created with `Name::new(required)` + builders** (`#[heca_grid_ui::view]` on its props struct; `#[optional]` props get builders; `.key` / `.area` / `.grow` as on any widget). Its props are data — live values for state, `Intent`s for behaviour, never closures — and never app internals (stores, registries, contexts). A row of parts is composed (`Row` + children), never a widget with slot holes. | [decided] |
| D21 | **THE SYNTAX and THE EVENTS stay**: THE SYNTAX is at the top of this page. For `cx.on` with one name, several names or `"*"`, see the [named window event contract](components.md#listening-to-named-window-events). | [decided] |
| D22 | **Names**: the rendering method is `render()`; the store is `AppStore`. The component trait stays `View`. `View` is a Rust type with a `render()`, written by heca or an extension; `ViewNode` is the data a plugin sends to describe a tree, with no functions inside — two different things, said wherever both appear. | [decided] |
| D23 | **Only the component declares its lifecycle; only the runtime invokes it.** A parent places a widget, `View` or provider. It cannot call a child's hook or attach one at the use site, even via a generic event or a plugin description. A native type declares the hooks it needs in `#[heca_grid_ui::lifecycle] impl`; `render()` only describes its children. The four phases are `on_mount`, `on_appear`, `on_disappear` and `on_unmount`. Visible removal runs disappear, then unmount on the intact instance, then releases the mount guard. The owner observes a value with [`cx.effect(source, initial, handler)` in its own `on_mount`](lifecycle.md#reacting-to-a-value-while-mounted), never via a prop or use-site builder. A value changing is not a phase; there is no `on_render` or `on_destroy`. | Native phases, retained guards, runtime-only invocation and owned value effects [exist, T604]. |
| D24 | **A move keeps the component.** A dock moved to the other sidebar, a pane tiled ↔ floating, a reorder: the component stays mounted with its state; the runtime updates the inherited context. No public move builder. A [named window event](lifecycle.md#a-move-keeps-the-component) reports an actual change of direct parent. | Sidebar dock moves, reorders and pane tiled ↔ floating transfers [exist]. |
| D25 | **The app's moments are events, heard with `app.on("…")`** — server, window, config, session restore, exit (names agreed in P115(F013)/T605). **Every event heca raises is documented in `docs/`** (name, when, data) and listed by `heca --show-events`, as `--show-keys` lists keys; all event names take one form (today three: `chrome.container.…`, `container.…`, `pane.…`). | [decided] |
| D26 | **`docs/` is the one home for how heca is built**, for people and agents alike. AGENTS.md and the agents' skill do not repeat it: they point to `docs/` and add only what concerns agents (worktrees, planner, stopping a test heca, asking before launching it). `README.md` sends a contributor to `docs/development.md`, never to AGENTS.md. | [decided] |
| D31 | **One name for the value a user changes, as Flutter's `value` + `onChanged`**: `.value(v)` / `.default_value(v)` / `.on_change(\|v\| ..)` on every widget whose value the user changes (`Select`, `Tabs`, `Toggle`, `Checkbox`, `Input`, `ScrollBar`). A `Signal` given to `.value` is shared both ways; a fixed or derived value is shown as given and the user's change only reaches `on_change` (React's controlled value); `.default_value` is where the widget starts before keeping its own (React's `defaultValue`). `on_change` hears only the user's change, with the typed value — never `SignalData`. No getter reads a widget's value: the caller owns it (a signal, or what `on_change` gives). Open or closed is a different property, `.open(v)` / `.default_open(v)` (`DockFrame`, `ItemGroup`, `Overlay`, `Dialog`, `CommandPalette`, `ContextMenu`): a `Select` has both. A plugin uses the same names as props; the `change` intent carries the new value as `args["value"]`. | [exists] |
| D32 | **No getter hands out a widget's inner state to be written later** (`state()`, `nav_state()`, `text_signal()`, `*_signal()`): the caller creates the value and passes it to the widget's builder, and keeps it to read or write. | [decided] — most removed; the rest are listed in F013 |
| D33 | **A layer is placed on the window wherever it is written** (CSS `position: fixed`, the DOM's top layer): an `Overlay`, a `Dialog`, a `CommandPalette` — or a component whose `render()` is one — declared deep in a page covers the window, takes no room in the page, is not cut by what holds it and does not scroll with it; where it covers nothing the pointer passes through to the page. A page is one tree with its layers in it, and every event goes in through `heca_grid_ui::dispatch` from the root. | [exists] |
| D34 | **Constructors: `X::new()` takes no value; `X::from(value)` starts from one** (Rust's `From`): `Button::new()` is empty, `Button::from("Save")` says something; `Select::new()` / `Tabs::new()` are empty and `Select::from([..])` / `Tabs::from([..])` take text options. No `empty()`. | [exists] |
| D35 | **`Select` and `Tabs` options are real children** (`.child(..)`, also a list that changes, `.child(items.map(..))`), recognised by their type (`Choice`); the value is the chosen option's `value`, not its position. | [exists] |
| D36 | **`CommandPalette` has one door for its rows and one for its query**: `.commands(v)` (a fixed list, a signal, or a function of other values — candidates that follow the query included) and `.query(v)` (the caller's text). Each `Command` says its mode (`Command::mode(scope)`). | [decided] |
| D37 | **Presentation and event feedback have distinct triggers.** `.animation(Animation::Fade)` declares how a widget appears or leaves. Native extensions can also supply continuous presentation with `Animation::of(mine)`; the paint walk applies opacity, uniform scale and translation to the subtree. Descriptions name built-ins. Rotating a subtree is separate renderer work, not a T613 capability. `.flash(handle)` binds event-driven attention: a new request can restart its pulse; a replay does not. Clearing it does not cancel an arrival or exit. There is no `Animation::Pulse` alias. | [exists] for the three paint transforms and event feedback |
| D38 | **A part that comes and goes is the real part with `.hidden(value)`**, never an empty placeholder filled later (`Flex::empty()` goes). | [decided] |
| D39 | **The context menu is presented by the library** — declared with `.context_menu(..)`, shown as a layer by the library, no host sink or queue; rows other extensions and plugins add are read from `AppStore` when it opens. | [decided]; P115(F013)/T620, after T599 (D8). Includes the showcase's right-click menu. |

---

## 2. Why — and what we are removing

Measured on 2026-12-01.

| What is wrong today | Evidence | Replaced by |
| --- | --- | --- |
| **Actions live in six places.** A built-in action is an enum variant (`heca/src/input/action.rs`), a hand-written name→variant `match` (`input/build.rs`, `input/names.rs`), a handler, a registration by variant (`app/registry/actions/mod.rs`), a descriptor (`actions/builtins/`) and a policy arm (`app/interaction.rs`). From the handler alone nobody can tell it is an action. | 182 `WmAction` variants, 119 `registry.register` calls | D11 |
| **Two action paths.** The enum is closed, so extensions and plugins got a second path by name. Two paths over one input drift. | the docs: "`WmAction` is a closed enum — a provider or plugin cannot add a variant" | D11 |
| **Unknown actions vanish.** A misspelt name in a script, a key file or a plugin does nothing and says nothing. | docs/widgets.md "An unknown id is never a crash … logs a debug warning" | D12 |
| **Three names for "give me your content".** `build_contribution` (wrapped twice), `BarItem::build(cx)`, `layer(..).view( | cx | ..)`. | 9 `Provider`s, 9 `BarItem`s | D4 |
| **State read as snapshots.** `StateView` mixes live values and one-off reads (`active_pane()`, `pane_status(id)`, `pane_custom_name(id)`, `pending_pick()` …) that go stale. | 30 reads, 10 live | D8, D9 |
| **The chrome is rebuilt by signature.** A hash of the state (`ChromeShape::signature`) decides when the whole chrome is built again, fed by side signals (`ChromeSignals`). | 59 uses | D8, D14 |
| **Builders take the whole app and compute pixels.** `build_chrome_root`, `chrome_root`, `build_sidebar_shell` (`inner_w = region_w - gap * 2.0`). Panes are drawn outside the tree. | 48 functions taking `&AppState`; 124 files, ~25,600 lines in `heca/src/chrome` | D1–D6 |
| **The host writes into widgets.** Docs teach "hold the widget's signal and `.set()` it"; heca lights each dock's cursor by calling `select_key_in_scope` every frame. | docs/widgets.md "Reactive binding"; 3 call sites | D13, D14 |
| **Widgets report with an enum payload.** `on_change(impl Fn(Action))` + `SignalData`. | 8 widgets; `Action` / `SignalData` removed | D13 |
| **Pane lines re-run closures.** `pane_line(name, | facts | ..)` is re-run by heca when facts change. | | D10 |
| **Widgets wrote their own per-frame walk.** 35 widgets replaced `tick`; Pane and Image stopped passing the frame to their children; ~15 never finished their exit. The Pane one froze the sidebar rows (0.1.0-6). | 35 overrides | D16 (T598) |
| **Manual render paths.** `Keyed::show(key, build)` called every frame; `on_props` / `set_props` handing new facts every frame; the exposé rebuilt whole on every toggle. | | D1, D2 |
| **Two flash paths.** `Flash` advanced by hand beside `FlashHandle`. | | D16 |
| **The bars' values are copied every frame.** `sync_bar_state(state)` (`chrome/window/bar_state.rs`) copies the status line, the workspace name, the title and the columns from `AppState` into the store once a frame. | | D8: the values are live where they are born |
| **The bars and the window are sized by hand.** Each bar gets `.width(px).height(px)` from `effective_top_bar_height()` / `effective_bottom_bar_height()` (0 when hidden); `ChromeConfig` (`chrome/window/division.rs`) and `chrome_root` subtract the bars' heights to find the panes' area. | | a `Grid` `auto 1fr auto`: bars sized by their content, the panes' area read from the laid-out tree |
| **A bar item is controller and content in one method**, and the status line takes its data **by position** (`segments[0..2]` of a list of strings). | [StatusLine](../heca/src/chrome/bars/builtin/status_line/mod.rs) | D4–D6, values with names (panes, focused pane, mode) |
| **`Overlay` follows `open` every frame** (`advance` → `settle()` reads `open` and moves the presence). | `widgets/overlay/lifecycle.rs` | D14, D16 |
| **`Overlay` is commanded from outside**: `show()` / `close()` / `toggle()` called by heca's `LayerRegistry` (`chrome/surfaces/layers/mod.rs:308, 707, 729, 748`) and the setters `set_anchor(..)` / `set_position(..)` — beside the right forms `.open(..)`, `.anchored_to(signal)`, `.at_point_to(signal, ..)`. Two paths. | | D13: open and position are the caller's values |
| **Numbers in `Overlay`'s API**: `beside(rect, side, gap: f64)`, `at_point(point, inset: f64, ..)`. | | theme steps |
| **Two mechanisms for surfaces**: layers are seated as nodes of the window tree (`place_surface`) and a `LayerRegistry` beside it keeps ids, order and show/hide; heca's own surfaces come from `AppState`. The exposé is rebuilt from `AppState` on every opening (`rebuild_named_layer` → `expose::register(state)`). | `chrome/surfaces/layers/` (798 lines, `#![allow(dead_code)]`) | one tree; each surface a component with its controller, opened by a value or an action |
| **Oversized files doing two jobs.** | 11 files over 800 lines (and `widgets/overlay/mod.rs` 877, `overlay/place.rs` 768, `surfaces/layers/mod.rs` 798) (`drag/resolve.rs` 1156, `lib.rs` 994, `client/mod.rs` 968, `input/action.rs` 808 …) | D20 |
| **Guides that contradict each other.** AGENTS.md and docs/widgets.md teach both shapes. | | this page; AGENTS.md rewritten |

---

## 3. How to build a component

### 3.1 A component that shows something

See THE SYNTAX above. `LiveValue<T>` is "a fixed or a live value"; every builder takes one as
`impl IntoLive<T>` [exists] — the value, a `Signal<T>`, a `Memo<T>` or a function returning a `T`.
A value derived from a prop is `self.prop.clone().map(f)` [exists] — still a `LiveValue`, read by
the builder later, never by `render()`: `.hidden(self.path.clone().map(|p| p.is_empty()))`.

### 3.2 A list

```rust
pub struct SessionList { pub sessions: Signal<Vec<Session>> }

impl View for SessionList {
    fn render(&self) -> impl Component {
        // runs once; the list follows `sessions` by itself and keeps the rows still there
        Flex::column().gap(Spacing::S1).child(self.sessions.map(|s| SessionRow { name: s.name.clone().into() }))
    }
}
```

### 3.3 A part that comes and goes

```rust
impl View for FolderLine {
    fn render(&self) -> impl Component {
        let path = self.path;                                  // a Signal<String>, handed on, not read
        Label::new(path).hidden(move || path.with(String::is_empty))   // read by the builder
    }
}
```

The closure is read by the builder, later, by the library — not by `render()`.

### 3.4 State of its own

```rust
impl View for RenameField {
    fn render(&self) -> impl Component {
        let text = signal(self.initial.clone());               // this component's own state (D15)
        Input::new().value(text).on_submit(/* send self.submit with the text */)
    }
}
```

### 3.5 The controller of a dock

```rust
// what heca needs to place the dock                                            [exists]
impl Provider for Sessions {
    fn id(&self) -> &str { "sessions" }
    fn title(&self) -> &str { "Sessions" }
    fn supported_regions(&self) -> RegionSet { RegionSet::sidebars() }
}

// what the dock shows — the one rendering method (D4)                          [decided]
impl View for Sessions {
    fn render(&self) -> impl Component {
        SessionList { sessions: heca::store().sessions() }    // hands the live value on; reads nothing
    }
}

regions("sidebar.right").append(|| Sessions);                  //               [exists]
```

An extension's dock hands on its service's state the same way:
`RoomList { rooms: self.shown.map(|v| &v.rooms) }` (D6).

### 3.6 Writing state: an action

```rust
Row::new().on_press(Intent::new("focus_session").arg("key", PropValue::Text(key)))   // a widget [exists]
heca::dispatch(Intent::new("focus_session").arg("key", PropValue::Text(key)));       // code [decided]
// today from code: heca_grid_ui::intent::send(Intent)                                         [exists]
```

Declared once. The native window form exists for `clear_search_history` and
`clear_search_ranking` in [handlers/system.rs](../heca/src/handlers/system.rs).
`scope` is optional text. Only omission selects every scope. The handler receives
window state and checked arguments and returns `ActionResult`. Other categories,
including the example below, migrate separately. The extension API still takes `ArgSpec`.

```rust
app.action("focus_session")                                   // [decided] for heca's own actions
    .label("Go to session")
    .arg("key", ArgKind::Text, true, "The session to show")
    .policy(ActionPolicy::Global)
    .run(|store, args| { /* change the store; the store raises the event */ });
```

### 3.7 Reading state outside the tree

```rust
let sessions = heca::store().sessions();          // [decided]
let how_many = sessions.with_untracked(Vec::len); // the value now
// to hear changes: on("session.changed", |ev| ..)   [exists — THE EVENTS]
```

Signals belong to the window's thread; a background thread sends a message instead.

### 3.8 Testing

```rust
// a component: no store, no AppState, no window
let list = SessionList { sessions: signal(vec![Session::new("work"), Session::new("tests")]) };

// a dock's content: render it with values instead of the store                [decided]
// (a headless way to lay out and paint a controller's render() without AppState)
```

Lay out, paint into a `Scene`, assert the `DrawCommand`s — or click and assert the `Intent` sent.
**Every step also picks by letter** (D17).

### 3.9 Where a component lives

Give each component and widget its own `<name>/mod.rs`, even if it fits in a few lines.
This includes a native `impl Component`, a `#[view]` or `impl View`, a dock or bar item,
and a function that builds a UI tree. The same rule applies in extensions and examples.

```text
heca/src/chrome/<group>/<surface>/      the surface: its controller and its own components
├── mod.rs                              the controller (Provider / BarItem / layer + render) — the ONLY
│                                       file of the surface that touches AppStore or a service
├── <thing>_row/mod.rs                  one component per module, smallest first
└── <group>_card/mod.rs                 … composed of the smaller ones

heca/src/chrome/docks/<name>/           a dock of heca — its controller and its own components; the
                                        workspaces dock moves here from heca/src/providers/workspaces/
                                        (P117(F013)/T606). The docks' shared machinery (regions, host,
                                        placement) stays beside them in heca/src/chrome/docks/

heca/src/components/<name>/mod.rs       a component a SECOND surface needs: moved here (never copied),
                                        imported by both — and by extensions

heca-grid-ui/src/widgets/<name>/mod.rs  a widget (section 4)
```

- Define the type and its `Component` or `View` implementation in `mod.rs`. A separate tree
  builder goes in its own module, as in [the detail layer](../heca/examples/extend_heca/detail/mod.rs).
- Private builders, data, lifecycle methods and tests can live beside `mod.rs`. A second component
  gets a subfolder. For example, [Input](../heca-grid-ui/src/widgets/input/mod.rs) has private
  [builders](../heca-grid-ui/src/widgets/input/builders.rs) and a separate
  [content component](../heca-grid-ui/src/widgets/input/content/mod.rs).
- Keep a composition beside its first surface. Move it once a second surface imports it.
  The parent declares the module and re-exports public types so callers keep their imports,
  including extensions using [`heca::FolderLine`](../heca/src/components/folder_line/mod.rs).
- **Files aim under 600 lines; 800 is the hard stop** (D20). An oversized file met while doing
  something else is reported and its split proposed.

### 3.10 How a change reaches the screen

1. a widget sends `Intent::new("focus_pane")`;
2. the dispatch door builds and judges the action (policy, confirm) and runs its handler;
3. the handler writes the store; the store raises the event (`pane.focused`), seen by scripts on
   `heca rpc --events`;
4. every property that reads the changed value re-evaluates; only the widgets whose value changed
   are drawn again. `render()` does not run. If a value changes during another window's turn, it
   wakes the windows that observe it, not the one that wrote it. Multiple writes before a window
   draws need only one redraw request.

### 3.11 The application root [exists]

`heca::Root::new(title).render(App::new())` starts the native program. `#[heca_grid_ui::view(root)]`
on the application's properties gives it `new` and its optional property builders. It implements
the same `View::render(&self)` as a child: the library calls it, not `main`. Every GUI window
mounts a fresh tree; a CLI or server invocation mounts none. For the standard workspace and a
program's contributed docks, use `heca::WorkspaceApp::new()` instead of a custom app.

The author does not call `frame`, schedule redraws, route input, or present the scene. The native
adapters (heca and the showcase) use `heca_grid_ui::runtime::WindowTree`: it measures, lets a
controller update content that depends on a measured box, and paints in the same frame. That is
why closing a sidebar cannot leave the terminals at the previous width for one frame.
[`root_view/main.rs`](../heca/examples/root_view/main.rs) is a runnable custom app.

---

## 4. How to build a widget in heca-grid-ui (only when composing is not enough)

**First compose.** A new thing on screen is almost always a component of existing widgets
(section 8). Write a widget only for a capability no composition gives, after the proposal is
agreed.

- **Domain-neutral**: no `pane`, `workspace`, `column`, `docker`, `agent` in a widget.
- **Embed `Base`, implement `Component`**: `paint` draws the widget's **own chrome** only
  (background, border, glow, focus ring, from the theme); its **content is children**.
- **State from the caller, written back on user action** (D13): every property is a builder taking
  a value or a live value; a value the user changes (on, open, selected, text) is the caller's and
  the widget writes into it — React's controlled and uncontrolled values: a `Signal` given to it is
  shared both ways, a fixed or derived value is shown and the user's change only reaches a typed
  `on_change`, and `default_*` is where the widget starts before keeping its own (docs/widgets.md,
  "Controlled and uncontrolled values"). A builder of any type takes `impl IntoLive<T>`; a new value type is one
  line in `own_value!` in the live-value file, and one `FromProp` impl (or `#[derive(PropName)]`)
  for what a description brings.
- **Mark every builder** `#[prop]` (describable) or `#[host_only("why")]`; an unmarked builder fails
  the build.
- **No per-frame code**: no `fn tick` (the compiler refuses it), no polling; animation through the
  library's service [decided]; `advance` / `own_redraw` are being emptied.
- **No hit-testing, no event forwarding**: handle what reaches you in `on_event_capture` / `on_event`.
- **No numbers**: sizes from the font and the theme (`Spacing`, `WidgetSize`, theme values by name).
- **Keyboard**: a widget you can act on gets a pick letter with nothing declared; keep it so (D17).
- **Describable, shown, documented, tested**: register a `WidgetDefinition`, add it to the
  showcase and docs/widgets.md, test it headless (paint into a `Scene`).

```rust
pub struct Meter { base: Base, value: Signal<f32> }

#[heca_grid_ui_macros::props]
impl Meter {
    pub fn new() -> Self { Self { base: Base::new(), value: signal(0.0) } }

    /// How full it is, 0..1 — a fixed number or one that changes.
    #[heca_grid_ui_macros::prop]
    pub fn value(self, value: impl IntoRangeValue) -> Self { /* bind as the existing builders do */ self }
}

impl Component for Meter {
    fn base(&self) -> &Base { &self.base }
    fn base_mut(&mut self) -> &mut Base { &mut self.base }
    fn paint(&self, cx: &mut PaintCx) {
        // own chrome only: the track and the fill, colours and radius from cx.theme()
    }
}
// Nothing to opt into: `.width(..)`, `.padding(..)` and every layout builder are on every widget.
```

---

## 5. How to build a plugin

**Status:** descriptions, the typed SDK and `realize` [exist]; loading and running a WASM plugin
is planned (P022(F003)); plugin live values are planned (P085(F003)/T360).

```rust
use heca_view::build::*;
use heca_view::{Intent, PropValue};

pub struct RoomsDock { pub rooms: Vec<Room> }

impl RoomsDock {
    pub fn render(&self) -> impl Into<ViewNode> {                   // [decided] same method name
        VStack::new().child(self.rooms.iter().map(|room| {
            Row::new()
                .key(room.id.clone())
                .on_press(Intent::new("rooms.open").arg("id", PropValue::Text(room.id.clone())))
                .child(Label::new(&room.name))
                .child(Badge::new(room.unread.to_string()))
        }))
    }
}
```

- Its actions are declared by name, like heca's and extensions' (D11); its keys ship in its own
  `keybindings.default.toml`.
- It listens with `on("session.changed", ..)`.
- Its changes re-describe; the host keeps the widgets that did not change. Bound values are T360.
- It never puts a surface in the tree itself: it contributes a dock, asks for a modal, or offers a
  named surface opened by an action.

---

## 6. How to build an extension (native, like heca-pro)

```rust
fn main() {
    let rooms = heca::extension("rooms");
    let root = heca::Root::new("Rooms").config(heca::RootConfig::new().extension_defaults(
        &rooms, include_str!("../config.default.toml"), include_str!("../keybindings.default.toml"),
    ));

    rooms.action("join").label("Join room").run(|cx, intent| { /* … */ Handled::Yes });   // [exists]

    let service = rooms.service("rooms", |cx| Ok(Rooms::open(cx.config(), cx.inbox())?)); // server [exists]
    let shown = service.client(RoomsView::default(), |view, update| view.apply(update));   // window [exists]

    regions("sidebar.right").append(move || RoomsDock::new("rooms", shown.clone()));       // [exists]
    bars("bar.bottom").end(|| RoomCount);                                                   // [exists]

    root.render(heca::WorkspaceApp::new());
}

impl Provider for RoomsDock {                                                // controller [exists]
    fn id(&self) -> &str { &self.id }
    fn title(&self) -> &str { "Rooms" }
    fn supported_regions(&self) -> RegionSet { RegionSet::sidebars() }
}

impl View for RoomsDock {                                                    // [decided] D4
    fn render(&self) -> impl Component {
        RoomList { rooms: self.shown.map(|v| &v.rooms), active: heca::store().active_workspace() }
    }
}
```

Other doors [exists]: `extension.terminal("shell")`, `pane_button(..)`, `pane_chip(..)`,
`pane_line(..)` (moving to live values, D10), `palette_list(..)`, `agent_driver(..)`.
A change to these doors removes the old form in the same change; heca-pro refactors (D19).

---

## 7. Never

### In code

- Never let a component read the store, `AppState` or a context. Pass values.
- Never read a live value inside `render()`; never call `render()`; never rebuild a tree to change a value.
- Never write into a widget from outside; never keep a widget state callers write.
- Never report a change with `on_change(|action| ..)` + `SignalData`; the value is the caller's.
- Never write state except through an action; never add a second way to run one.
- Never let an unknown action name disappear in silence.
- Never add an enum that plugins and extensions cannot extend (actions, pick modes, content kinds).
- Never write per-frame code in a widget; never poll; never push state into the tree every frame.
- Never compute pixels in a component; sizes are shares, theme steps, font units.
- Never find a child by position; never hit-test or forward events in a widget.
- Never put a number, a colour or a key in code; they come from the theme and the config.
- Never add a second path beside an existing one (two builders, two flashes, two pickers).
- Never put app concepts in heca-grid-ui.
- Never make a public API a plugin could not use.
- Never break keyboard picking (D17).
- Never keep an old name beside a new one: remove it in the same change and say which names went, so heca-pro refactors (D19).
- Never let a file pass 800 lines.

### In reasoning

- **Every inconsistency with this model is reported and a fix proposed, when found** (top of this page).
- Never propose an API before comparing it with the DOM, Flutter and SwiftUI; use their declarative shape.
- Never answer from memory: read the code or the docs first, and say which.
- Never stop at the first cause: sweep for the same shape elsewhere and report it.
- Never fix locally what the library should own.
- Never translate API names in conversation: `render()`, `AppStore`, `overflow` stay as written.
- Never build before the contract is agreed; never commit without Antonio's word.

---

## 8. The widgets

From docs/widgets.md (the full reference). Grouped by job; each is domain-neutral. Widgets marked
(D13) still keep an inner state or an `on_change` callback and change shape in the refactoring.

### Layout

| Widget | What it is for | How |
| --- | --- | --- |
| `Flex` | a row or column of **like** things | `Flex::row().gap(Spacing::S2).child([a, b])` |
| `Grid` | anything with **parts** | `Grid::new().template_row("auto 1fr").template_area([..]).child([..])` |
| `Surface` | a box that **paints** and arranges | `Surface::column().background(Fill::theme("surface")).child(..)` |
| `Card` | a titled, padded, framed column | `Card::new("POWER").child(..)` |
| `Panel` | a quiet titled section of a region | `Panel::titled("Containers").child(..)` |
| `Pane` | a framed container, optional active look, blur | `Pane::new().bordered().current(move \|\| ..).child(..)` |
| `ScrollRegion` | content that scrolls | `ScrollRegion::new().child(rows)` |
| `List` | a long list that builds only what is on screen, with a selection | `List::new(items).render_item(\|i, _\| ..).on_choose(..)` |
| `TreeLayout` | a parent over equally shared branches | `TreeLayout::new(root).branch(a).branch(b)` |
| `Line` | a connection inside a box | `Line::new().arrows(ArrowHeads::End)` |
| `Resizable` | a box with a resize grip | `Resizable::new().child(Input::new().multiline(true))` |
| `MessageList` | a growing list that follows the bottom | `MessageList::new().message("…")` |
| `Visibility` | show/hide what it holds, with no widget to put `.hidden(..)` on | `Visibility::new().visible(move \|\| ..).child(..)` |

### Text and glyphs

| Widget | What it is for | How |
| --- | --- | --- |
| `Label` | text (cut, wrap, marks, weight, case) | `Label::new(signal)` |
| `Caption` | a small label with a quiet rule | `Caption::new("Logs")` |
| `Elapsed` | "how long ago", kept current | `Elapsed::since(at, Label::new(""))` |
| `Icon` | a Phosphor duotone glyph | `Icon::new(Glyph::Folder)` |
| `NfIcon` | a Nerd Font key glyph | `NfIcon::new(NfGlyph::Command)` |
| `Image` / `Svg` | a local picture | `Image::from(ImageSource::file("a.png")).fit(ImageFit::Cover)` |
| `Keycap` | one key drawn as a chip | `Keycap::new("K")` |
| `Tag` | a bordered multi-segment chip | `Tag::new("main").segment_text("+2")` |

### Controls

| Widget | What it is for | How |
| --- | --- | --- |
| `Button` | a press, content composed | `Button::from("Save").icon(Glyph::Check).on_press(intent)` |
| `ButtonGroup` | actions that fit their room (icons, then ⋮) | `ButtonGroup::new().child(Button::from(..))` |
| `IconButton` | an icon-only press | `IconButton::new(Icon::new(Glyph::Gear))` |
| `BadgeButton` | a clickable badge | `BadgeButton::accent("144 lines above")` |
| `Toggle` / `Checkbox` | on/off | `Toggle::new().value(on)` |
| `Input` | text editing | `Input::new().value(query).clearable(true)` |
| `Tabs` | pick one, horizontally | `Tabs::new().value(shown).child([Choice::new("a").child(..), ..])` |
| `Select` | pick one from a dropdown | `Select::new().value(level).child([Choice::new("low").child(..), ..])` |
| `Choice` (D13) | an alternative with a value and any content | `Choice::new("high").child(Label::new("HIGH"))` |
| `Row` (D13) | a selectable shell around any content; `RowVariant::List` is a list's row | `Row::new().variant(RowVariant::List).current(..).on_press(intent).child(..)` |
| `Splitter` | an edge a drag moves | `Splitter::vertical().on_resize(..)` |

### Display

| Widget | What it is for | How |
| --- | --- | --- |
| `Badge` | a status pill | `Badge::success("ONLINE")` |
| `StatusDot` | a glowing status dot | `StatusDot::new(DotStatus::Online)` |
| `DotStrip` | a row of dots under a still window | `DotStrip::new().window(range).child(dots)` |
| `Avatar` | a letter or picture tile with a ring | `Avatar::new("bob").outline(Tone::Warning)` |
| `Separator` | a themed rule | `Separator::horizontal()` |
| `Spinner` | something is happening | `Spinner::new()` |
| `ProgressBar` | how far along | `ProgressBar::new().value(0.4)` |
| `Gauge` | a segmented meter | `Gauge::new().value(0.85)` |
| `Alert` | a callout | `Alert::warning("LINK UNSTABLE")` |
| `Toast` | a notification card | `Toast::danger("Build failed").body_text(..)` |

### Docks and chrome

| Widget | What it is for | How |
| --- | --- | --- |
| `DockFrame` (D13) | a titled, foldable dock or section | `DockFrame::new("EXPLORER").open(value).child(..)` |
| `ItemGroup` (D13) | a collapsible group of rows | `ItemGroup::new("src").child(Item::new(..))` |
| `MarkerGroup` (D13) | rows fronted by a marker bar | `MarkerGroup::new().current(..).child(..)` |
| `ChromeRegion` | the shell that hosts docks | `ChromeRegion::vertical().dock(..)` |
| `RailCell` | a square icon cell (not mounted in the app) | `RailCell::new(Icon::new(..))` |
| `FocusScope` | outlines an area while the keyboard is inside it | `FocusScope::new().child(child)` |
| `KeyHint` | a pick letter for a region that is not a widget | prefer `.on_hint(..)` on the widget |
| `KeyHintGroup` | a picker over a subtree | `KeyHintGroup::new().open("panel.pick").child(child)` |
| `Keyed` | a child rebuilt when its key changes | *(replaced by `render()`, D1–D2)* |
| `LandingSlot` | a place something can be dropped | `LandingSlot::new().while_dragging("pane")` |
| `Terminal` | a running shell, placed anywhere | `extension.terminal("shell")` |

### Surfaces over the page

| Widget | What it is for | How |
| --- | --- | --- |
| `Overlay` | the one floating layer | `Overlay::new().panel(body).open(signal_or_name)` |
| `Dialog` | a modal question with real buttons | `Dialog::new("Close?").child(..).action(Button::..)` |
| `CommandPalette` | a fuzzy launcher with modes | `CommandPalette::new().query(text).commands(rows).open(shown)` |
| `ContextMenu` / `Menu` / `MenuItem` | a right-click menu, declared on the widget | `row.context_menu(ContextMenu::new("x").child(Menu::new(..)))` |
| `Tooltip` | words or a widget on hover — a property of every widget | `.tooltip("Close the pane")` |
| `ToastStack` | the corner stack of notification cards | `ToastStack::new(items).position(ToastPosition::TopRight)` |
| `ScrollBar` | a standalone scrollbar | `ScrollBar::new()` |

### Capabilities every widget has (builder traits)

`EventExt` (`on_click`, `on_press(Intent)`, `on(kind, f)`, `on_action`), `LayoutExt` (sizes as
shares, `flex`, `order`, spacing steps), `PresenceExt` (`hidden`, `visible`, `overflow`,
`keyboard_to`, `focus_fallback`), `ToneExt` (`accent`, `content_tone`), `TooltipExt`, `HintExt`
(`on_hint`, `hintable`, `hint_scope`), `IdentityExt` (`key` — only for items of a collection),
`DragExt`, `MenuExt`, `FlashExt` (`.flash(handle)`).
