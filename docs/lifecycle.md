# Lifecycle — the moments a component, a dock and the app go through

*Decisions D23–D25 in [ui-model.md](ui-model.md), agreed on 2026-12-01; native hook declaration
and ownership clarified on 2026-12-15 (P114(F013)/T604). **[exists]** describes the current code;
**[decided]** describes the target, not a shipped API.*

## Ownership rule (D23)

> **Only the component declares its hooks. Only the UI runtime invokes them.**
> This applies to `on_mount`, `on_appear`, `on_disappear` and `on_unmount` on widgets, views
> and dock providers, including those supplied by extensions. A parent writes
> `.child(Preview::new(..))`. It neither calls `preview.on_mount()` nor attaches
> `Preview::new(..).on_mount(handler)`. A dock host places the dock; it does not call its hooks.

> **C9 is not an exception.** Behaviour that depends on a component's lifetime belongs in
> that component's own lifecycle methods. Never expose a prop or builder for the parent to
> install it — not `.watch(source, handler)`, not `.on_change(source, handler)`, not a renamed
> equivalent. A request to implement an owned reaction is not a request to name a public builder.

**Decide by ownership, not by the name of the callback:**

| What the author needs | Who writes it, and where |
|---|---|
| Show the current value, including on the first frame | The parent passes a live prop, e.g. `Label::new(title)`. No hook. |
| Hear what the user typed | The caller attaches `Input::on_change(handler)`. This is a public interaction event, not an instance lifetime. |
| Listen while this component is mounted | The component implements its own `on_mount` and returns the subscription; the runtime releases it. See `SessionTrace` below. |
| Do work when a value changes while mounted | In its own `on_mount`, the component calls `cx.effect(&self.file, Initial::Run, handler)`. Changing the value behind the same signal does not remount or render the View. |

For example, the caller places `SessionTrace::new(summary)`. It does **not** write
`SessionTrace::new(summary).watch(session, handler)`. Hiding a mounted trace keeps its
subscription; removing the trace releases it, even if its parent is still on screen.
This is why the usual “one builder on the widget” rule does **not** apply to lifecycle hooks.

Lifecycle phases are not public UI events. A generic `.on(..)`, an `Intent` or an RPC action
must not let a caller install a hook on someone else's component or simulate a transition.
Ordinary interaction handlers such as `.on_click(..)` are unaffected. Test a hook by mounting,
showing, hiding or removing the component through the runtime, not by calling the hook.

**Implementation status [exists]:** widgets, views and providers declare native hooks. Their
declarations are not callable methods, even in the declaring module. There are no lifecycle
listener builders or public lifecycle event kinds, and a described child's event map cannot
install an equivalent intent.

The syntax check flags the old provider activation hook, use-site lifecycle listeners and
bindings such as `ViewEvent::Appear`. An interaction named `activate` (for example
`CardGrid::on_activate` when the user chooses a card) is **not** a mount and remains valid.

## The moments

The four phases belong to **one mounted instance** [exists for native widgets, views and
dock providers]:

| Hook | When |
|---|---|
| `on_mount` | The instance enters the tree, whether initially visible or hidden. Once. |
| `on_appear` | Its content becomes visible. May recur while mounted. |
| `on_disappear` | Its content stops being visible: for example, its dock collapses or its row scrolls out of view. Hiding is not removal. |
| `on_unmount` | The instance permanently leaves the tree, including when its window closes. Exactly once per mount, even if it never appeared or defines no handler. |

**Removal order [exists].** Removing a visible instance ends its visible lifetime first:
`on_disappear` → `on_unmount` → release what `on_mount` returned. Removing an already hidden
instance, including one mounted but never shown, skips `on_disappear`. Closing an overlay that
stays in the tree ends only visibility; reopening it does not subscribe a second time. This
guarantee is per instance: a host that replaces a dock's content has created a different instance
(see [A move keeps the component](#a-move-keeps-the-component)).

A control's `.on_change(|value| …)` reports **a user edit**, not a lifecycle transition.
A value changing is not a fifth phase. A value used only for display goes straight to its
builder. App events are a separate contract (D25).

## Declaring a native widget's or View's own hooks [exists]

Put `#[heca_grid_ui::lifecycle]` on an inherent `impl` of the type whose lifetime matters. Write
only the methods that type needs; omit the block if it needs none. There is no hook list on
`#[view]`. An unknown hook name or an invalid signature in the block must be a compile-time error.

For example, a session trace listens while the **trace** is mounted. Its `Label` only displays
the summary:

```rust
use heca::{ChromeSubscription, MountCx};
use heca_grid_ui::{Label, builders::LiveValue, component::{Component, View}};

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub struct SessionTrace {
    summary: LiveValue<String>,
}

#[heca_grid_ui::lifecycle]
impl SessionTrace {
    fn on_mount(&self, cx: &MountCx) -> ChromeSubscription {
        cx.on("session.changed", |event| println!("session trace: {event:?}"))
    }
}

impl View for SessionTrace {
    fn render(&self) -> impl Component {
        Label::new(self.summary.clone())
    }
}
```

Replacing the `Label` with another child does not restart the subscription: it belongs to
`SessionTrace`. The label needs no hook, and the parent needs no listener. A native widget
declares its own hooks with the same annotated `impl` as a `View`.

The [named window event contract](components.md#listening-to-named-window-events) shows the
single-name, name-array and wildcard forms of `cx.on`.

### Reacting to a value while mounted

For a file preview, the label can follow `self.file` directly. Starting a load is different:
the preview does it once for the current path, then again only for a different path.

```rust
#[heca_grid_ui::lifecycle]
impl Preview {
    fn on_mount(&self, cx: &heca::MountCx) {
        let loader = self.loader.clone();
        cx.effect(&self.file, heca::Initial::Run, move |path| loader.request(path));
    }
}
```

`Initial::Skip` takes the mounted value as a baseline instead of requesting the initial load.
Multiple writes before the owning window's next input or paint deliver only the latest distinct
value; changing away and back to the baseline delivers nothing. Hiding or moving the preview
keeps it listening. Removal cancels any undelivered callback, **not** I/O already started.

Borrow the live View field (`&self.file`) if the parent can hand the **same instance** a new
source: the effect switches from A to B without remounting. Passing a signal or memo **by value**
observes that handle. A selector such as `move || (path.get(), revision.get())` tracks its own
reads; incidental reads in the handler never become dependencies. For a pure derived value use
the existing `create_memo`; neither an effect nor a second signal is needed to display it.
A standalone grid-ui widget can take `&heca_grid_ui::component::MountEffects` in the same hook.
Described trees have no effect prop or lifecycle event for a parent to install.

A native widget that declares hooks marks its `impl Component` with `#[heca_grid_ui::widget]`;
a dock marks its `impl Provider` with `#[heca::provider]`. A `View` already has that bridge
through `#[heca_grid_ui::view]` (also `view(root)`). None of these attributes takes a list of
hooks. They work with generic types. Use the same generic bounds on
the type and its implementations. The widget macro supplies Rust's `Drop` so teardown can borrow
the intact concrete widget, even at a window root. Do not write a second `impl Drop` on that
widget; ordinary fields keep their own destructors. A widget with no intrinsic hooks needs no
new annotation.

All four methods borrow `&self`. `on_appear`, `on_disappear` and `on_unmount` take no other
arguments and return `()`. `on_mount` may also borrow the window's `&MountCx` and may return any
owned `'static` guard, including a tuple of subscriptions. One mount owns one guard, not one
per render or per type. Heca supplies the existing window event bus through `MountCx::on`;
there is no second bus, manual registration, `Box` or `dyn` in the component declaration.

On removal, the library calls the instance's `on_unmount` **while the instance is intact**, if it
defines one, then releases whatever `on_mount` returned. The example needs no `on_unmount` just
to unsubscribe. Reactive values and readers created during `on_mount` have the same instance
lifetime, even when the hook returns nothing. They stay readable during cleanup and are freed
after the returned guard, even if the detached widget is kept. A signal supplied by the parent
remains the parent's. Dropping a Rust value that never entered the tree is not an unmount.

**Not offered to authors, on purpose:**
- **every frame** and **after every redraw** — the per-frame walk is the library's (`FrameWalk`, D16); animations are a library service;
- **`on_render` / `on_update`** — `render()` describes children (D2); a live property can change without running `render()` again;
- **`on_create` / `on_dispose` / `on_destroy`** — mount and unmount bound the lifetime in the tree; Rust `Drop` is not another public hook.

**Rejected forms:**
- methods with an empty default body on a trait — an anti-pattern;
- one trait per moment (`impl OnMount for Pane`, Angular's `OnInit` / `OnDestroy`) — the library holds widgets as `Box<dyn …>` and cannot ask one whether it also implements `OnMount` without a declaration every author would have to remember.

## Remembering the last sampled value [decided, not implemented]

Inside a component callback, `previous!(&current)` returns `None` on its first call. On each
subsequent call it returns the value saved on the preceding call and saves the new sample.
For inputs `3, 7, 7` the results are `None, Some(3), Some(7)`.

The slot belongs to the mounted instance and the macro call site, not to the address of the
argument. Two instances do not share it. Hiding keeps it; unmounting frees it. The caller does
not declare a prop or a signal to hold it. Sampling is not a subscription and does not request
a frame: changes between calls are not observed. This is local history, not the authoritative
before/after values of a domain event.

## A move keeps the component
A dock moved to the other sidebar, a pane tiled ↔ floating, a reorder: the component **stays
mounted, with its state**. The library moves it whole and rewires what depends on the place —
keyboard scope, hint letters, the colour and tone its container publishes. A move that leaves it
visible triggers neither a disappear/appear pair nor an unmount/mount pair. This is the DOM's
state-preserving `moveBefore()`, which calls `connectedMoveCallback` instead of disconnected +
connected: one moment, not Flutter's `deactivate` / `activate` pair, because heca's move happens at
once with no "detached" in between. [decided]

Preserving the instance is the runtime's job; the component need not listen. **Parent-change
notification [exists]:** `cx.on("component.parent.changed", handler)` observes
a mounted widget moving to a different **direct parent**. It applies to every widget, without a
declared `key`. After the window commits the transfer, `ChromeEvent::Tree(TreeEvent::ParentChanged
{ component, previous_parent, current_parent })` identifies the three instances. Each
`ComponentInstance` has a stable `id` and an optional `name` (declared key, otherwise scope
name); none gives mutable access to the tree. First mount, removal and intermediate layout
passes are not transfers. The window that owns the tree publishes the event.
Moving a list from dock A to dock B does not produce an event for each row: each row still has
the list as its parent. A reorder under the same parent also produces none. This is not a
`drop` handler, a lifecycle hook or a builder on the child. A subtree rebuilt as new
instances cannot report a transfer of the old ones.

Today [exists]: when only the dock arrangement changes, both sidebar stacks remain mounted.
The host transfers the existing dock, including its body, focus scope and subscriptions.
Reordering docks in one sidebar does not change their parent. Moving a dock across sidebars
changes the parent of the dock seat, not of its individual rows. A separate content invalidation
(for example a theme reload) still rebuilds the chrome; that is not the move operation.
`chrome.container.placement.changed` reports dock placement, including a reorder in the same
region. It carries `container_id` and the destination `region`; it is not a generic notification
that a component changed parent.

The workspace also transfers the **whole pane by `PaneId`** before reconciling columns and
floats. The pane and its content keep their instance IDs, keyboard focus and local state even
when the old column disappears. Fill, frost, border and drag eligibility follow the new
placement. No terminal process or application-specific save/restore is involved: an ordinary
input with an unsaved draft behaves the same way. Closing the pane ends that mount.

## What other frameworks distinguish

| Framework | Closest analogue | What not to infer for heca |
|---|---|---|
| Flutter | [`Offstage`](https://api.flutter.dev/flutter/widgets/Offstage-class.html) keeps a child active without painting it. [`deactivate`](https://api.flutter.dev/flutter/widgets/State/deactivate.html) can be followed by reinsertion in the same frame; [`dispose`](https://api.flutter.dev/flutter/widgets/State/dispose.html) ends the `State` permanently. | `deactivate` is not a visibility notification. Scrolling out of view need not mean detachment. |
| React | [`<Activity mode="hidden">`](https://react.dev/reference/react/Activity) preserves state but cleans up Effects; revealing it recreates them. Ordinary conditional removal discards the component's state. | [`useEffect` cleanup](https://react.dev/reference/react/useEffect) can also run when dependencies change. It is not an unmount hook. A heca mount-owned subscription survives hiding. |
| SwiftUI | [`onDisappear`](https://developer.apple.com/documentation/swiftui/view/ondisappear(perform:)) concerns disappearance from the interface; state lifetime follows [view identity](https://developer.apple.com/videos/play/wwdc2021/10022/). | Apple documents that the exact timing depends on the view type. This is not a guarantee of ordering against destruction. |
| DOM | [Intersection Observer](https://developer.mozilla.org/en-US/docs/Web/API/Intersection_Observer_API) reports viewport or ancestor intersection; [custom-element callbacks](https://developer.mozilla.org/en-US/docs/Web/API/Web_components/Using_custom_elements#lifecycle_callbacks_and_state-preserving_moves) report attachment and support state-preserving moves. | Intersection is asynchronous. Heca specifies the final disappear-before-unmount order itself; it does not depend on a subsequent frame. |

## Each level, today and where it goes

| level | today [exists] | where it goes |
|---|---|---|
| **Widget** (heca-grid-ui) | `#[widget]` and `#[lifecycle]` supply intrinsic hooks. Visible removal runs `on_disappear`, then `on_unmount`, then releases the guard. | Migrate widgets that still drive their own equivalent behaviour. |
| **Component** (`View` + `render()`) | `Mounted<V>` holds the view's lifecycle independently of the tree its `render()` returns. Replacing the rendered child does not restart a mount-owned subscription. | Migrate app compositions to the same API. |
| **Dock** (`Provider`) | `#[heca::provider]` bridges the dock's own `#[lifecycle] impl`. Mount follows the committed placement, visibility follows the painted body. Rebuilding or moving a visible body does not interrupt either lifetime. | The provider's content migration to `render()` is separate (D4). |
| **Overlay / named layer** | an extension's layer is built again each time it opens; an `Overlay` opened by name stays in the tree while closed; heca's Exposé is rebuilt by a name match in `heca/src/app/named_layers.rs` — two behaviours for one thing | mounted once, kept while closed; open/close are `on_appear` / `on_disappear`; heca's overlays through the extensions' door (T606) |
| **Bar item** ([`BarItem`](../heca/src/chrome/bars/item/mod.rs)) | `id`, `build(cx)`, `order`, `flex` — no lifecycle | `render()` and its own lifecycle methods, like a dock (T606) |
| **Service** (an extension's, in the server) | the factory runs once when a server starts; `receive` per message; `stop` at shutdown (`heca/src/entry/service/mod.rs`); `service.on("session.changed", …)` — the only level with a whole lifecycle | unchanged; its start and stop are also raised as app events |
| **Extension** (native, like heca-pro) | everything registered before `heca::run`; late actions, layers and drivers refused (`heca/src/chrome/docks/startup_queue.rs`); region calls applied at any time; no moment for "the app is up", "a window attached", "config reloaded", "exiting" | `app.on("…")` for the app; the same annotated `impl` for its UI parts as for heca's. |
| **Plugin** (WASM) | A `ViewNode` cannot install lifecycle bindings on a child. | A plugin's own lifecycle must respect the same ownership boundary. WASM execution (P022(F003)/T075) and the app event bridge (F003/T79) are separate. |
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
| mount / unmount | `on_mount` / `on_unmount` in the owner's `#[heca_grid_ui::lifecycle] impl` | the same | own lifecycle only; no binding on a child |
| appear / disappear | `on_appear` / `on_disappear` in the same `impl` | the same | own lifecycle only; no binding on a child |
| a value changes | `cx.effect(source, initial, action)` in the owner's `on_mount` | the same | no lifecycle binding on a child; `change` reports a user edit |
| the app | `app.on("window.attached", ..)` | the same | the same, through the event bridge |
| work in the server | — | a service: factory / `receive` / `stop` | planned with the plugin boundary |

## Sources

- Flutter: [State](https://api.flutter.dev/flutter/widgets/State-class.html), [AppLifecycleListener](https://api.flutter.dev/flutter/widgets/AppLifecycleListener-class.html)
- SwiftUI: [onAppear](https://developer.apple.com/documentation/swiftui/view/onappear(perform:)), [onDisappear](https://developer.apple.com/documentation/swiftui/view/ondisappear(perform:)), [onChange(of:initial:)](https://developer.apple.com/documentation/swiftui/view/onchange(of:initial:_:)), [task(id:)](https://developer.apple.com/documentation/swiftui/view/task(id:name:priority:file:line:_:)), [ScenePhase](https://developer.apple.com/documentation/swiftui/scenephase), [StateObject](https://developer.apple.com/documentation/swiftui/stateobject); Ole Begemann, [Understanding SwiftUI view lifecycles](https://oleb.net/2022/swiftui-view-lifecycle/)
- DOM: [Element.moveBefore()](https://developer.mozilla.org/en-US/docs/Web/API/Element/moveBefore), [Move DOM element without losing state](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/move-dom-element-without-losing-state)
