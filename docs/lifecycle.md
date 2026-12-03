# Lifecycle — the moments a component, a dock and the app go through

*Agreed with Antonio on 2026-12-01 (decisions D23–D25 in [ui-model.md](ui-model.md); planner:
accepted decision on P114(F013), tasks P114(F013)/T604, P115(F013)/T605, P117(F013)/T606, idea
I036). Every API is marked **[exists]** (in the code today) or **[decided]** (agreed, not built).*

## The moments

| moment | name | runs | |
|---|---|---|---|
| enters the tree / leaves it | `on_mount` / `on_unmount` | once each. What `on_mount` returns (subscriptions, started work) is closed by itself on unmount, so `on_unmount` is only for work that does not close itself | [decided] |
| becomes visible / stops being visible, staying in the tree | `on_appear` / `on_disappear` | any number of times: a dock collapsed or its region hidden, an `Overlay` closed but kept, a row scrolled out | [decided] |
| a value changes → an action (not a redraw) | `on_change(value, …)` | after the change | [decided] |
| the app: server, window, config, session restore, exit | `app.on("…")` | an event — THE EVENTS, the same door for heca, extensions, plugins and scripts | `app.on` [exists]; the app's events [decided] |

They are **builders on any widget**, written once in the library — the shape of SwiftUI's modifiers
— so behaviour lives on the widget (THE SYNTAX), the signature is fixed by what the builder
takes, and a plugin writes the same names:

```rust
impl View for SessionList {
    fn render(&self) -> impl Component {
        Flex::column()
            .child(self.sessions.map(|s| SessionRow { session: s.clone() }))
            .on_mount(|cx| cx.on("session.changed", |ev| …))   // closed by itself on unmount
            .on_appear(|cx| …)                                  // the dock was opened, the tab shown
            .on_change(self.filter, |filter| …)                 // the filter changed: an action
    }
}
```

**Not offered to authors, on purpose:**
- **every frame** and **after every redraw** — the per-frame walk is the library's (`FrameWalk`, D16); animations are a library service;
- **`on_update`** — `render()` runs once per mount (D2); a change updates only the properties that read it;
- **`on_create` / `on_dispose`** — a move keeps the component mounted (below), so "mounted" means "exists".

**Rejected forms:**
- methods with an empty default body on a trait — an anti-pattern;
- one trait per moment (`impl OnMount for Pane`, Angular's `OnInit` / `OnDestroy`) — the library holds widgets as `Box<dyn …>` and cannot ask one whether it also implements `OnMount` without a declaration every author would have to remember.

## A move keeps the component

A dock moved to the other sidebar, a pane tiled ↔ floating, a reorder: the component **stays
mounted, with its state**. The library moves it whole and rewires what depends on the place —
keyboard scope, hint letters, the colour and tone its container publishes. This is the DOM's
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
| **Widget** (heca-grid-ui) | enter/exit animation `show` / `close` / `toggle` with `Presence`; `on_focus` / `on_blur`; `on_layout` / `on_placed`; per frame `tick` / `next_redraw` (in T598: `advance` / `own_redraw` under `FrameWalk`); `set_props`; in T598 a widget's watches start at its first layout (`start_watching`) — a mount with no name. No mount/unmount, no appear/disappear. All in `heca-grid-ui/src/component/behavior.rs` | these hooks stay the library's own; what a widget needs at mount runs at the library's mount; authors get the moments as builders |
| **Component** (`View` + `render()`) | not built (D1) | the builders above |
| **Dock** (`Provider`) | start: `on_activate` returns `ProviderHandles` (`heca/src/providers/mod.rs`); stop: the handles are dropped when the dock is taken out; nothing when collapsed or its region hidden (only the region-wide `chrome.region.visibility.changed`) | its content uses the builders; `on_activate` removed for `on_mount` in the same change (D19); `on_appear` / `on_disappear` on collapse and on a hidden region |
| **Overlay / named layer** | an extension's layer is built again each time it opens; an `Overlay` opened by name stays in the tree while closed; heca's Exposé is rebuilt by a name match in `heca/src/chrome/surfaces/glue.rs` — two behaviours for one thing | mounted once, kept while closed; open/close are `on_appear` / `on_disappear`; heca's overlays through the extensions' door (T606) |
| **Bar item** (`BarItem`) | `id`, `build(cx)`, `order`, `flex` — no lifecycle (`heca/src/chrome/bars/item.rs`) | `render()` and the builders, like a dock (T606) |
| **Service** (an extension's, in the server) | the factory runs once when a server starts; `receive` per message; `stop` at shutdown (`heca/src/entry/service/mod.rs`); `service.on("session.changed", …)` — the only level with a whole lifecycle | unchanged; its start and stop are also raised as app events |
| **Extension** (native, like heca-pro) | everything registered before `heca::run`; late actions, layers and drivers refused (`heca/src/chrome/docks/startup_queue.rs`); region calls applied at any time; no moment for "the app is up", "a window attached", "config reloaded", "exiting" | `app.on("…")` for the app; the builders for its UI parts — nothing extension-specific |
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
| mount / unmount | `.on_mount(..)` / `.on_unmount(..)` | the same | `"on_mount": "<intent>"` |
| appear / disappear | `.on_appear(..)` / `.on_disappear(..)` | the same | `"on_appear": "<intent>"` |
| a value changes | `.on_change(value, ..)` | the same | `"on_change": {value, intent}` |
| the app | `app.on("window.attached", ..)` | the same | the same, through the event bridge |
| work in the server | — | a service: factory / `receive` / `stop` | planned with the plugin boundary |

## Sources

- Flutter: [State](https://api.flutter.dev/flutter/widgets/State-class.html), [AppLifecycleListener](https://api.flutter.dev/flutter/widgets/AppLifecycleListener-class.html)
- SwiftUI: [onAppear](https://developer.apple.com/documentation/swiftui/view/onappear(perform:)), [onDisappear](https://developer.apple.com/documentation/swiftui/view/ondisappear(perform:)), [onChange(of:initial:)](https://developer.apple.com/documentation/swiftui/view/onchange(of:initial:_:)), [task(id:)](https://developer.apple.com/documentation/swiftui/view/task(id:name:priority:file:line:_:)), [ScenePhase](https://developer.apple.com/documentation/swiftui/scenephase), [StateObject](https://developer.apple.com/documentation/swiftui/stateobject); Ole Begemann, [Understanding SwiftUI view lifecycles](https://oleb.net/2022/swiftui-view-lifecycle/)
- DOM: [Element.moveBefore()](https://developer.mozilla.org/en-US/docs/Web/API/Element/moveBefore), [Move DOM element without losing state](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/move-dom-element-without-losing-state)
