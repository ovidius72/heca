# Lifecycle — the moments a component, a dock and the app go through

*Decisions D23–D25 in [ui-model.md](ui-model.md), agreed on 2026-12-01; native hook declaration
and ownership clarified on 2026-12-14 (P114(F013)/T604). **[exists]** describes the current code;
**[decided]** describes the target, not a shipped API.*

## The moments

The four phases belong to **one mounted instance** [decided]:

| Hook | When |
|---|---|
| `on_mount` | The instance enters the tree, whether initially visible or hidden. Once. |
| `on_appear` | Its content becomes visible. May recur while mounted. |
| `on_disappear` | Its content stops being visible: for example, its dock collapses or its row scrolls out of view. Hiding is not removal. |
| `on_unmount` | The instance permanently leaves the tree, including when its window closes. Exactly once per mount, even if it never appeared or defines no handler. |

`on_change(value, …)` is a **reaction**, not a phase: it runs an action after a value changes, in
the next frame or before the next event if that comes first. A value that is only displayed goes
straight to its builder. App events (server, window, config, session restore, exit) are not widget
phases either; they use `app.on("…")` (D25).

## Declaring a native widget's or View's own hooks [decided]

Put `#[heca_grid_ui::lifecycle]` on an inherent `impl` of the type whose lifetime matters. Write
only the methods that type needs; omit the block if it needs none. There is no hook list on
`#[view]`. An unknown hook name or an invalid signature in the block must be a compile-time error.

For example, a session trace listens while the **trace** is mounted. Its `Label` only displays
the summary. The following illustrates the T604 API, not code that builds today:

```rust
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub struct SessionTrace {
    summary: LiveValue<String>,
}

#[heca_grid_ui::lifecycle]
impl SessionTrace {
    fn on_mount(&self, cx: &MountCx) -> ChromeSubscription {
        cx.on("session.changed", |event| log::debug!("session trace: {event:?}"))
    }
}

impl View for SessionTrace {
    fn render(&self) -> impl Component + 'static {
        Label::new(self.summary.clone())
    }
}
```

Replacing the `Label` with another child does not restart the subscription. Conversely, a listener
attached with `Label::new(..).on_mount(..)` listens to the **label's** mount; it cannot represent
the enclosing view's lifetime. A native widget with intrinsic hooks uses the same annotated
`impl` as a `View`. A plugin describes the hooks on the node it owns, as data carrying `Intent`s.

On removal, the library calls the instance's `on_unmount` **while the instance is intact**, if it
defines one, then releases whatever `on_mount` returned. The example needs no `on_unmount` just
to unsubscribe. Conversely, dropping a Rust value that never entered the tree is not an unmount.

**Not offered to authors, on purpose:**
- **every frame** and **after every redraw** — the per-frame walk is the library's (`FrameWalk`, D16); animations are a library service;
- **`on_render` / `on_update`** — `render()` describes children (D2); a live property can change without running `render()` again;
- **`on_create` / `on_dispose` / `on_destroy`** — mount and unmount bound the lifetime in the tree; Rust `Drop` is not another public hook.

**Rejected forms:**
- methods with an empty default body on a trait — an anti-pattern;
- one trait per moment (`impl OnMount for Pane`, Angular's `OnInit` / `OnDestroy`) — the library holds widgets as `Box<dyn …>` and cannot ask one whether it also implements `OnMount` without a declaration every author would have to remember.

## A move keeps the component

A dock moved to the other sidebar, a pane tiled ↔ floating, a reorder: the component **stays
mounted, with its state**. The library moves it whole and rewires what depends on the place —
keyboard scope, hint letters, the colour and tone its container publishes. A move that leaves it
visible triggers neither a disappear/appear pair nor an unmount/mount pair. This is the DOM's
state-preserving `moveBefore()`, which calls `connectedMoveCallback` instead of disconnected +
connected: one moment, not Flutter's `deactivate` / `activate` pair, because heca's move happens at
once with no "detached" in between. [decided]

It is **internal**. An author has nothing to do when a component moves. Whoever must know hears an
event or reads a live "where am I" value. A public builder for the move waits for a real case:
planner idea I036 says what it would be, why it is not public now (a public API fixed without a case
to shape it), and when to add it.

Today [exists]: a moved dock keeps its `Provider` and its `ProviderHandles`
(`heca/src/chrome/docks/host/mod.rs`, `relocate`), but its content is built again in the new region
(`heca/src/chrome/window/scene/mod.rs`, `build_contribution` per region) and loses its state.
`chrome.container.placement.changed` fires only when a dock changes region — not on a reorder, a
float/unfloat or a parent change — so it is not the move moment.

## What Flutter, SwiftUI and the DOM offer — the four kinds

| kind | Flutter | SwiftUI | DOM |
|---|---|---|---|
| mount / unmount | `initState` / `dispose` (`deactivate` / `activate` for a move in the same frame) | `@State` / `@StateObject` live as long as the view's identity; `.task` starts before it appears and is cancelled after | `connectedCallback` / `disconnectedCallback`; `connectedMoveCallback` for a state-preserving move |
| appear / disappear | `AppLifecycleListener.onShow` / `onHide` (app level) | `onAppear` / `onDisappear` — called again and again in `List`, `TabView`, `NavigationStack` while the state stays alive | IntersectionObserver |
| a value changes | `didUpdateWidget(old)`, `didChangeDependencies` | `onChange(of:initial:)`, `.task(id:)` (cancelled and restarted when the id changes) | `attributeChangedCallback` |
| the app | `AppLifecycleListener` (`onResume`, `onInactive`, `onPause`, `onDetach`, `onExitRequested`) | `scenePhase` (`active`, `inactive`, `background`) with `@Environment` + `onChange` | `visibilitychange`, `beforeunload` |

`setState` (a write) and `reassemble` (hot reload) are not lifecycle moments.

## Each level, today and where it goes

| level | today [exists] | where it goes |
|---|---|---|
| **Widget** (heca-grid-ui) | `EventExt::on_mount` / `on_unmount` attach listeners to the node. Layout delivers `Mount`; `Base::drop` delivers `Unmount` to registered handlers. This is not an intrinsic hook called on an intact widget. | Intrinsic methods in `#[heca_grid_ui::lifecycle] impl WidgetType`; visibility has a separate appear/disappear pair. |
| **Component** (`View` + `render()`) | `Mounted<V>` holds the view and the tree its `render()` returns (`heca-grid-ui/src/component/view.rs`). | The annotated `impl` belongs to the view, independently of which child it renders. |
| **Dock** (`Provider`) | start: `on_activate` returns `ProviderHandles` (`heca/src/providers/mod.rs`); stop: the handles are dropped when the dock is taken out; nothing when collapsed or its region hidden (only the region-wide `chrome.region.visibility.changed`) | The dock's own `on_mount` replaces `on_activate` (D7, D19); its `on_appear` / `on_disappear` follow effective visibility, including collapse or a hidden region. |
| **Overlay / named layer** | an extension's layer is built again each time it opens; an `Overlay` opened by name stays in the tree while closed; heca's Exposé is rebuilt by a name match in `heca/src/chrome/surfaces/glue.rs` — two behaviours for one thing | mounted once, kept while closed; open/close are `on_appear` / `on_disappear`; heca's overlays through the extensions' door (T606) |
| **Bar item** (`BarItem`) | `id`, `build(cx)`, `order`, `flex` — no lifecycle (`heca/src/chrome/bars/item.rs`) | `render()` and its own lifecycle methods, like a dock (T606) |
| **Service** (an extension's, in the server) | the factory runs once when a server starts; `receive` per message; `stop` at shutdown (`heca/src/entry/service/mod.rs`); `service.on("session.changed", …)` — the only level with a whole lifecycle | unchanged; its start and stop are also raised as app events |
| **Extension** (native, like heca-pro) | everything registered before `heca::run`; late actions, layers and drivers refused (`heca/src/chrome/docks/startup_queue.rs`); region calls applied at any time; no moment for "the app is up", "a window attached", "config reloaded", "exiting" | `app.on("…")` for the app; the same annotated `impl` for its UI parts as for heca's. |
| **Plugin** (WASM) | loaded execution not built (P022(F003)/T075); event bridge `on("name", …)` planned (F003/T79); descriptions carry data and intents, never closures | the same names as props of a described node, each carrying an `Intent` (`"on_mount": "rooms.loaded"`, `"on_appear": "rooms.shown"`, `"on_change": {"value": …, "intent": …}`); app moments through the event bridge |
| **App, server, window** | `app.on` exists (`heca/src/host.rs`; a provider's `cx.on` passes to it). The events raised are about panes, workspaces and the chrome only — none for the app itself. Several are in no document (`chrome.container.placement.changed` is heard only by tests) | app events (below); every event documented and listed by `heca --show-events`; one naming form (T605) |

## The app's events — names to agree (P115(F013)/T605)

| event | when | counterpart |
|---|---|---|
| `server.started` / `server.stopping` | the server is up / about to stop | Flutter `onDetach` |
| `window.attached` / `window.detached` | a window connects to / leaves the server — the server outlives windows | heca only |
| `window.focused` / `window.blurred` | the window gains / loses the keyboard | Flutter `onResume` / `onInactive`; SwiftUI `active` / `inactive` |
| `window.shown` / `window.hidden` | minimized, on another desktop | Flutter `onShow` / `onHide`; SwiftUI `background` |
| `config.reloaded` | the user's config was read again | — |
| `session.restored` | a saved session came back at start | — |
| `app.exiting` | the last chance to save — whether it may refuse the exit is to decide | Flutter `onExitRequested` |

## How each author reaches each moment

| | heca's own code | extension | plugin |
|---|---|---|---|
| mount / unmount | `on_mount` / `on_unmount` methods in `#[heca_grid_ui::lifecycle] impl` | the same | `on_mount` / `on_unmount` intents on the described node |
| appear / disappear | `on_appear` / `on_disappear` methods in the same `impl` | the same | `on_appear` / `on_disappear` intents on the described node |
| a value changes | `.on_change(value, ..)` | the same | `"on_change": {value, intent}` |
| the app | `app.on("window.attached", ..)` | the same | the same, through the event bridge |
| work in the server | — | a service: factory / `receive` / `stop` | planned with the plugin boundary |

## Sources

- Flutter: [State](https://api.flutter.dev/flutter/widgets/State-class.html), [AppLifecycleListener](https://api.flutter.dev/flutter/widgets/AppLifecycleListener-class.html)
- SwiftUI: [onAppear](https://developer.apple.com/documentation/swiftui/view/onappear(perform:)), [onDisappear](https://developer.apple.com/documentation/swiftui/view/ondisappear(perform:)), [onChange(of:initial:)](https://developer.apple.com/documentation/swiftui/view/onchange(of:initial:_:)), [task(id:)](https://developer.apple.com/documentation/swiftui/view/task(id:name:priority:file:line:_:)), [ScenePhase](https://developer.apple.com/documentation/swiftui/scenephase), [StateObject](https://developer.apple.com/documentation/swiftui/stateobject); Ole Begemann, [Understanding SwiftUI view lifecycles](https://oleb.net/2022/swiftui-view-lifecycle/)
- DOM: [Element.moveBefore()](https://developer.mozilla.org/en-US/docs/Web/API/Element/moveBefore), [Move DOM element without losing state](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/move-dom-element-without-losing-state)
