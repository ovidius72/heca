# heca — Architecture & Crate Map

> How the workspace crates are linked, and how each crate is internally structured.
> Generated from the workspace `Cargo.toml` and each crate's `src/` tree.

The workspace has **10 crates**. Four are foundation crates with no internal
dependencies; the rest build on them in clean layers, culminating in the `heca`
app binary.

> Note: the top-level `src/` directory is the **mdBook source** (`book/` is its
> built output) — it is not a crate and is excluded from this map.

## Technology

| Layer | Technology | Purpose |
| ------- | ----------- | --------- |
| **Windowing** | [winit](https://github.com/rust-windowing/winit) | Cross-platform window creation, input events |
| **GPU API** | [wgpu](https://wgpu.rs/) | Vulkan/Metal/DX12/WebGPU abstraction |
| **Text** | [cosmic-text](https://github.com/pop-os/cosmic-text) | Font shaping, glyph atlas, ligatures |
| **Terminal emulation** | `wezterm-term` and `wezterm-surface` | The VT parser, screen and scrollback model, taken from [wezterm](https://github.com/wezterm/wezterm) |
| **PTY** | [portable-pty](https://github.com/wezterm/wezterm/tree/main/pty) | Cross-platform PTY creation (ConPTY on Windows) |
| **Config** | [serde](https://serde.rs/) + TOML | User configuration; sessions are saved as JSON |
| **Language** | Rust | |

This is the single place the stack is written down. The wezterm crates come from a **pinned git
revision**, and the exact revision is set in
[`heca-core/Cargo.toml`](../heca-core/Cargo.toml); crate versions are read from the `Cargo.toml`
files, not from here. Terminal emulation and the PTY both live in `heca-core`
(`backend/terminal/`). heca does not use `alacritty_terminal` or `vte`.

Technologies that were ruled out, and why:

| Technology | Reason |
| ------------ | -------- |
| Dioxus / Tauri / Electron | WebView-based; can't own the GPU render loop freely. |
| GTK / Qt | Fight you for custom GPU surfaces. Heavy cross-platform packaging. |
| egui / iced | Immediate-mode or over-constrained layout; we need to own pane rectangle assignment. |
| Bevy | Game engine ECS fights traditional GUI event loops. |
| skia-safe | Proven (Neovide) but requires C++ toolchain. Rust-native is lighter. |

### Platform notes

- **macOS**: uses `WaitUntil` event loop control flow to avoid 100% CPU busy loops. Physical key
  fallback for empty `key_text` on winit.
- **Linux**: native Wayland/X11 via winit. PTYs come from `portable-pty`.
- **Windows**: wgpu DX12 backend. PTYs come from `portable-pty` (ConPTY).

## Crate dependency graph

```mermaid
flowchart TD
    subgraph F["Foundation — no internal deps"]
        theme["heca-theme<br/>themes + palettes + style vocabulary"]
        macros["heca-grid-ui-macros<br/>proc-macro"]
        view["heca-view<br/>declarative UI model"]
        reactive["heca-reactive<br/>live values"]
    end
    subgraph L1["Layer 1"]
        state["heca-state<br/>States + registry"] --> reactive
        core["heca-core<br/>layout engine + backends"] --> theme
        config["heca-config"] --> theme
        gridui["heca-grid-ui<br/>widget library"] --> core
        gridui --> theme
        gridui --> macros
        gridui --> reactive
    end
    subgraph L2["Layer 2"]
        realize["heca-view-realize<br/>realize() mapper"] --> view
        realize --> gridui
        realize --> reactive
    end
    subgraph L3["Layer 3"]
        renderer["heca-renderer<br/>GPU rasterizer"] --> core
        renderer --> config
        renderer --> gridui
        renderer -. dev .-> view
        renderer -. dev .-> realize
    end
    subgraph TOP["Binary"]
        heca["heca<br/>app"] --> core
        heca --> renderer
        heca --> config
        heca --> gridui
        heca --> view
        heca --> realize
        heca --> reactive
    end
```

Dashed edges are **dev-dependencies only** (used by `heca-renderer`'s `showcase`
example, not by the library or the app binary).

## Crate overview

| Crate | Role | Internal deps |
|---|---|---|
| `heca-core` | Layout engine (NIRI scrolling columns) + terminal/PTY backends | `heca-theme` (the style vocabulary it lays out with: `Padding`) |
| `heca-theme` | Theme types + bundled palettes | — (leaf) |
| `heca-grid-ui-macros` | Proc-macro (`prop`/`props`/`PropName`) | — (leaf) |
| `heca-view` | Dependency-free declarative UI model (`ViewNode`/`Intent`) | — (leaf) |
| `heca-reactive` | Live values: signals, memos, effects, batches and the scopes that free them | — (leaf) |
| `heca-state` | States — what the app knows — and the registry that changes them only by checked transactions | `heca-reactive` |
| `heca-config` | Config loading (settings / keys / appearance / programs) | `heca-theme` |
| `heca-grid-ui` | GPU-free, signal-driven widget library | `heca-core`, `heca-theme`, `heca-grid-ui-macros`, `heca-reactive` |
| `heca-view-realize` | `ViewNode` → live `heca-grid-ui` components | `heca-view`, `heca-grid-ui`, `heca-reactive` |
| `heca-renderer` | `wgpu` / `cosmic-text` GPU rasterizer | `heca-core`, `heca-config`, `heca-grid-ui` |
| `heca` | App binary (event loop, actions, chrome, RPC) | `heca-core`, `heca-renderer`, `heca-config`, `heca-grid-ui`, `heca-view`, `heca-view-realize`, `heca-reactive` |

## Per-crate internal structure

### `heca-core` (depends on `heca-theme`)
- `backend/` — `PaneBackend` trait; `terminal/` (`engine`, `osc`, `process`,
  `pty`), `fake`, `snapshot`
- `layout/` — `types`, `animation`, `column`, `scrolling`, `session`,
  `view_offset`, `workspace`
- `runtime.rs`

### `heca-theme` (leaf)
- `color` — `Color`
- `loader` — `load_theme` / `available_themes` / `config_dir`
- `theme` — `Theme`, `FrameStyle`, `GlowLevel`, `Intensity`, `Shadow`
- `padding` — `Padding`, the one four-side type (CSS `padding` and its longhands), read by
  `heca-config` and laid out by `heca-core`

### `heca-grid-ui-macros` (leaf)
- single `lib.rs` — derives for `prop` / `props` / `PropName`

### `heca-view` (leaf)
- `lib` — `ViewNode` / `WidgetId` / `PropValue` / `Intent` (deliberately
  serde-only, so plugins can describe UI without pulling in the renderer)
- `build` — builder helpers

### `heca-reactive` (leaf)
- `lib.rs` — `Signal` / `signal`, the read-only `ReadSignal`, `Memo`, `create_effect`,
  `batch`, `untrack`, `Scope` / `with_scope`, and `SignalUpdate` (an equal write wakes nobody).
  The one door to live values for every heca crate, and for extensions; the engine inside it,
  `floem_reactive`, is named nowhere else, so it can be replaced here alone.
- `keyed_vec/mod.rs` — `KeyedVec` / `ReadKeyedVec`: the one ordered list kept by key, each entry's
  values in a scope of their own, freed when the key leaves; `reconcile` makes it hold a wanted
  list by key — the one way a State's snapshot comes back and a live list of children follows its
  items.

### `heca-state` (depends on `heca-reactive`)
The contract is [state.md](state.md).
- `state.rs` — the `State` trait (its `name()`, `events()` and `schema_version()` are its own
  data, so one type can be many States; `ids`, `check`, `apply` returning the inverse,
  `event(op, inverse)`, `references` / `referencing` / `referenced`, `persisted` / `migrations`,
  `snapshot` / `restore`), `StateKey<S>`, `OpIds`, `Pending`, `ApplyError`, `StateEvent`, `Reference`,
  `OnRemove` and `Migration`.
- `registry/` — `mod.rs`: `Registry` (`register` — after the States it refers to —, `unregister`,
  `get`, `transact`: every operation's ids and rules checked before the first write, the data
  other States hold about removed parts cleared or the removal refused, everything applied in one
  batch, then the events raised), `Applied` and `EventSink`, the one door its committed events go
  out through; `erased.rs`: every State through one shape, so one transaction runs over States of
  different types; `errors.rs`: `RegisterError`, `UnregisterError`, `TransactionError`;
  `saving.rs`: `save` / `load` / `forget`, `Saved` (each persisted State's content with its
  version, plus the entries a load could not use, kept and written back), `LoadProblem`,
  `SaveProblem`.
- `name.rs` — `Name`, written in the code or read at runtime, and the one rule for a name.

### `heca-config`
- `appearance`, `color`, `confirm`, `font`, `keys`, `loader`, `programs`,
  `settings`, `theme` — re-exports `ConfigError`

### `heca-grid-ui`
Core modules:
- `component` (`Base`/`Component`), `layout` (`LayoutEngine`), `scene`
  (`DrawCommand`/`Scene`), `style`
- `event` / `pointer` / `focus` / `hint` / `nav` / `keymap` (DOM-shaped event
  model)
- `action` / `menu` / `search` / `drag/` / `effects` / `builders`
  (`EventExt`/`DragExt`/`HintExt`/…/`LayoutExt`/`Parent`/`StyleExt`)
- re-exports `heca_core::layout::*` and `heca_grid_ui_macros::*`

`widgets/` — ~55 generic widgets: `flex`, `surface`, `card`, `card_grid`,
`button`, `icon_button`, `icon`, `nf_icon`, `label`, `input`, `row`, `item`,
`item_group`, `select`, `choice`, `tabs`, `toggle`, `checkbox`, `overlay`,
`dialog`, `command_palette`, `context_menu`, `tooltip`, `toast`/`toast_stack`,
`badge`/`badge_button`, `tag`, `status_dot`, `separator`, `spinner`, `alert`,
`progress`, `gauge`, `grid`, `scroll_region`, `scroll_bar`, `dock_frame`,
`chrome_region`, `key_hint`/`key_hint_group`, `marker_group`, `rail_cell`,
`panel`, `pane`, `visibility`.

### `heca-view-realize`
- single `lib.rs` — `realize(&ViewNode) -> Box<dyn Component>`, one arm per
  `WidgetId`. This is the half of the declarative path that needs the widget
  library, which is why it lives here and not in `heca-view`.

### `heca-renderer`
- `primitive`, `text`, `atlas`, `font`, `scene`, `image`, `gradient`,
  `background`, `backdrop`, `blur`, `clip`, `composite`, `grid`, `terminal`,
  `input` (shared `winit` key adapter used by both the app and the showcase)

### `heca` (binary)
- `main.rs` + `app_state`, `actions`, `handlers`, `input`, `keymap`, `rpc`,
  `host`, `search_state`, `shortcut`
- `app/` — `registry`, `interaction` (Allow/Block policy), `focus`, `keyboard`,
  `events`, `mutations`, `pane_ops`, `selection`/`selection_model`, `render`,
  `lifecycle`, `startup`, `conflicts`, `keys_show`, `git_monitor`,
  `process_monitor`, `terminal_host`/`terminal_metrics`/`terminal_render`,
  `backend_factory`/`backend_store`
- `chrome/` — `mod` (chrome host), `state`, `signals`, `theme`, `overlay`,
  `layers`, `palette`, `pane_header`, `hint`, `focus`, `contribution`, `drag`,
  `events`, `context_menu`, `host`; plus `expose/` (`pane_card` → `column_card`
  → `workspace_row` → `expose_grid` + `model` + `testing`) and `pane/`
  (`shell` + `model` + `testing`)
- `mouse/` — `mod` (cursor shape, posting a drop's action), `tests`
- `providers/` — `actions`; `workspaces/` (`model`, `dock_view`, `column_group`,
  `workspace_frame`, `pane_row`, `drop`, `seams`, `testing`)
- `components/` — shared app components

## Dependency rules worth remembering

- **`heca` → `heca-grid-ui` is the only allowed direction.** A widget library
  constructor must never take a `ViewNode` (that lives in `heca-view`, above the
  library). `realize()` is the single bridge from declarative model to widgets.
- **`heca-view` is dependency-free** on purpose — a plugin describes UI by
  depending on it alone, never on `heca-grid-ui` or `heca-renderer`.
- **`taffy` (in `heca-grid-ui`) is component-internal layout only** — it never
  positions panes/columns. The NIRI scrolling engine in `heca-core` is the single
  source of truth for window layout.

---

## Input → Action → Registry data flow

Every user-initiated change to WM state funnels through **one door**. Keyboard,
mouse, RPC, and declarative (`ViewNode`/`Intent`) sources all resolve to an
`ActionRef` and then pass through `route_interaction` → `registry.execute`. A
handler never calls WM mutation directly except via `registry.execute` (registry
bypasses are bugs).

```mermaid
flowchart TD
    subgraph SRC["Input sources (all funnel in)"]
        kb["Keyboard\nwinit event → app/input.rs\nhandle_keyboard_input"]
        mo["Mouse\nheca/src/mouse/mod.rs → mouse/target.rs\nsurface_* handlers"]
        rpc["RPC\nheca/src/rpc.rs"]
        decl["Declarative\nheca-view Intent →\ndispatch_view_intent"]
    end

    subgraph RES["Resolution"]
        fs["focused_surface(state)\n(app/input.rs) → FocusedSurface\nLayer | Dock | Panes"]
        sa["surface_action()\n1. surface's [[keys.surface]]\n2. its kind floor (Escape)\n3. fall back to global map"]
        ar["ActionRef\nBuiltin(WmAction) | Dynamic(Intent)"]
    end

    subgraph DISP["Dispatch (single door)"]
        dar["dispatch_action_ref / dispatch_action\n(app/interaction/dispatch.rs)"]
        ri["route_interaction()\nActionPolicy + Domain → Allow | Block"]
        reg["ActionRegistry::execute / execute_dynamic\n(actions/registry.rs, keyed by discriminant / name)"]
    end

    hdl["Handlers (handlers/)\nbuilt by build_registry()\nWmAction → handle_*"]
    core["heca-core layout / heca state mutation"]

    kb --> fs
    mo --> dar
    rpc --> dar
    decl --> dar
    fs --> sa --> ar --> dar
    dar --> ri --> reg --> hdl --> core
```

Key facts (from the code):

- **`InputMode` drives keyboard** (`app/input.rs`): `Normal`, `Prefix` (tmux-style
  `ctrl+b` then key), `Mode{name}`, plus picker modes (`PaneSelect`, `PaneSwap`,
  `PaneTake`, `HintPick`, `WorkspacePick`, `ColumnPick`, `DockPick`, `Selection`,
  `Search`, `Chord`). Pickers resolve a letter to a `WmAction` and dispatch it.
- **A key acts on the surface in front of you** (`surface_action`, `app/input.rs`):
  nearest declaration wins — the focused surface's own `[[keys.surface]]` entry, then
  the floor its kind is guaranteed (`Layer` → `Escape` closes the layer; `Focus` →
  `Escape` releases the dock), then the global `[keys]` map. The panes declare
  nothing and have **no floor**, so unclaimed keys reach the program in the pane
  (vim keeps `Escape`).
- **`ActionRef` has two shapes**: `Builtin(WmAction)` (resolved at load via
  `build_action`/`action_from_name`) or `Dynamic(Intent)` (a name no built-in owns yet
  — e.g. a provider/plugin action resolved at press time). `register_dynamic`
  (`actions/registry.rs`) wires name-keyed handlers + metadata into the one `ActionCatalog`.
  A **native declaration** names its arguments, policy and handler once
  ([`ui-model.md` §3.6](ui-model.md#36-writing-state-an-action)); `clear_search_history` and
  `clear_search_ranking` are declared this way and have no `WmAction` variant.
- **Policy is separate from priority** (`app/interaction/policy.rs`): `action_policy()`
  returns one of 8 `ActionPolicy` variants (Global / AlwaysAllowed / TiledOnly /
  FocusedPaneLocal / KeyboardTerminal / WorkspaceLevel / SourceDependent / ContainerFocused), checked
  against the computed `Domain` (Tiled / Floating / Container / Overlay). The match is
  exhaustive — adding a `WmAction` variant won't compile until it is classified.
- **`build_registry` (`app/registry/actions.rs`)** registers every variant → its `handle_*`
  handler. Parameterized variants share one handler (it destructures the action).
- **Config is the single source of bindings**: `build_keymaps` (`app/registry/mod.rs`, one file per config table beside it)
  merges `keybindings.default.toml` + user `keybindings.toml` (deep-merge, arrays
  replaced wholesale), tracks conflicts, builds the reverse `BindingIndex`, and
  re-asserts the `Escape` floor on `focus`/`layer` modes.

## Chrome surface tree

Chrome is a **tree**, not a flat list. Paint order = pre-order over the tree =
lexicographic z-path. The model and the universal KeyHint resolver live in
`docs/surface-compositor.md`; the regions + mounted providers are owned by
`ChromeHost` (`chrome/docks/host/mod.rs`); the per-frame rendering is in `chrome/`
(`mod`, `overlay`, `layers`, `pane`/`expose`, `pane_header`, `palette`, `hint`).

```mermaid
flowchart TD
    root["root (LayerStack / SurfaceTree)"] --> bg["background  z0\nblurred gradient, passive, no targets"]
    root --> panes["panes container  (heca.panes surface)\ntiled panes; zoom = later sibling, not a level"]
    root --> sbL["left sidebar region  RegionId::LeftSidebar"]
    root --> sbR["right sidebar region  RegionId::RightSidebar"]
    root --> top["top bar region  RegionId::TopBar"]
    root --> bot["bottom bar region  RegionId::BottomBar"]
    root --> fl["floating panes  (base, above tiled)"]
    root --> exp["exposé  (context surface; sets current_index)"]
    exp --> cm["context menu  (modal child of opener)"]
    exp --> dlg["confirm / dialog  OverlayHost::open_modal  (Modal band)"]

    classDef base fill:#1b2b3a,stroke:#3a6ea5;
    classDef ctx fill:#3a1b2b,stroke:#a53a6e;
    class panes,sbL,sbR,top,bot,fl base;
    class exp,cm,dlg ctx;
```

Paint / interaction order (pre-order):
`bg < panes < sidebarL < sidebarR < top < bottom < floats < exposé < (context menu | dialog)`.

Composition rules (see `docs/surface-compositor.md`):

- **z is tree position — never a stored number.** A surface mounts as a child of its
  opener; `current_index` (active context) moves only on context surfaces (exposé /
  modal), never on zoom/scroll/DockView selection.
- **Occlusion is geometric**, decided by draw order + each surface's real laid-out
  bounds (its `occluder`) — not by a coarse level. A higher-z surface with an
  occluder covering a lower button hides it.
- **Buttons never declare a layer**; they inherit it from the surface they are
  mounted in, and get a `KeyHint` target automatically through `.on_hint` / the
  `ViewNode` `hint` event.
- **Regions host providers, not panes of chrome.** Each `RegionId` holds an ordered
  `Vec<MountedContribution>` (one per seated `Provider`), in the order they were added with
  `regions("sidebar.left").append(..)` / `.prepend(..)`. A dock that must sit elsewhere says
  `.order(..)` on the body it builds; how big it is, `.flex(n)` on the same body.
  A provider's **DockView selector** (`active_dock_view`) shows exactly one provider
  at a time (mutually exclusive — a selector, not a stack). Within a provider the
  tree is built from `heca-grid-ui` widgets; overlays/modals it opens are compositor
  children of the region.
- **Within-pane chrome** is composed, not painted: `pane_header` (config-driven
  `title_segments` + `title_actions` → buttons named in the `PaneButtons` registry, each tied to
  an action with an auto-derived tooltip + `prefix+/` hint) and the `expose` tree
  (`expose_grid → workspace_row → column_card → pane_card`) — all built from
  `heca-grid-ui` widgets, never hand-drawn in `paint`.
- **Overlays/modals** are realized either from native `heca-grid-ui` trees or from a
  `heca-view` `ViewNode` (through `heca-view-realize`), so plugin-described layers
  are painted, input-routed, and hintable for free (`docs/surface-compositor.md` §9).

---

## Design decisions

- **NIRI layout engine**: Horizontal scrolling columns, not BSP trees. Column widths are independent.
- **Separation of concerns**: Layout in `heca-core`, GPU in `heca-renderer`, orchestration in `heca`.
- **ActionRegistry**: All WM commands go through one dispatch point. Today that is centered on `WmAction`; the long-term direction is toward dynamic/string-based actions for pluggable chrome containers too.
- **KeymapRegistry**: Mode-specific keymaps. Modes are groups of bindings active until Esc/Enter.
- **Prefix mode**: Intentionally tmux-style to avoid conflicts with hosted applications.
- **PaneBackend trait**: All content sources (terminal, Neovim, browser) implement the same interface.
- **Sidebar shell vs container**: a **widget** is a component, placeable anywhere. A **container** (dock) holds widgets. A **sidebar** is a shell that hosts containers and knows almost nothing about them — *left and right are only positions*, and the same container behaves identically in either. What differs between the two sidebars is their content, not what they are. Placing a container is placing it: a second placement is one call (`WorkspacesContainerProvider::placed(id, region)`), not a second implementation, and the content comes from the shared store while state that is per placement — its scroll position — is keyed by mount id.
- **Containers share a region by fraction, never by fixed size**: a container declares its share of the region as a flex grow factor, defaulting to an equal share. One container takes the whole region, two take half each, `2.0` beside `1.0` takes two thirds, and `0.0` means content-sized. It is the region that applies the share, because a share only means something relative to siblings a container cannot see. A fraction survives a window resize; a pixel height does not. See [`widgets.md`](widgets.md#a-containers-share-of-its-region).
- **Scrolling is composed, not owned**: a scroll area *is* a container, so it is nested wherever content should scroll — including inside another container. Two containers in one sidebar scroll independently because each nests its own; the shell does not wrap them in a viewport, because a viewport measures content at its natural height and would leave the containers with no height to divide. Nesting decides which one acts: the innermost that can move on that axis, for the wheel and the keyboard alike. See [`widgets.md`](widgets.md#scrolling-is-composed--nest-a-scroll-area-where-the-scrolling-belongs).
- **Action reachability**: important actions should be reachable from mouse/UI, keybindings, and RPC when meaningful on those surfaces.
- **Surface compositor (layering)**: on-screen surfaces (background, panes, sidebar, floating panes, overlays/modals, future exposé) form a **tree** whose position defines z-order — no hardcoded levels. One uniform rule (context activation + geometric occlusion) decides what is interactive, starting with the universal KeyHint picker (`prefix+/`). See [`surface-compositor.md`](surface-compositor.md) — the contract for adding any new layer, surface, overlay, or button.

---

## The layout model (NIRI scrolling)

```
Session                          ← the CONTENT every window shares
├── workspaces: Vec<Workspace>   ← arranged VERTICALLY (discrete switching)
│   └── Workspace
│       ├── scrolling: ScrollingSpace   ← horizontal COLUMNS (continuous scroll)
│       │   ├── columns: Vec<Column>
│       │   │   ├── width: ColumnWidth  ← Proportion | Fixed
│       │   │   └── panes: Vec<Pane>    ← vertical stack within column
│       │   └── options: LayoutOptions
│       └── floating_panes: Vec<FloatingPane>
└── options: LayoutOptions

WindowView                       ← what ONE window sees of it (held by the client)
├── active_workspace             ← which workspace is shown
├── switch: WorkspaceSwitch      ← animated vertical transitions
├── viewport, scale              ← the window's size
└── scrolls: {WorkspaceId → ScrollView}
        ScrollView { offset: ViewOffset, active_column, area, scale }
                                 ← animated horizontal scroll + snap, per workspace
```

**Anything that needs both goes through one door** — `Layout` (reads) and `LayoutMut` (moves),
made with `session.through(&view)` / `session.through_mut(&mut view)`; in the app,
`state.layout()` / `state.layout_mut()` (and `state.workspace_mut(idx)` to hold one workspace across
statements). A caller says `layout.focus_right()` and the scroll that follows it moves in the
window that asked; nobody passes a view along. `WorkspaceRef` / `WorkspaceMut` and
`ScrollingRef` / `ScrollingMut` are the same idea one level down (`ws.scroll_mut().add_column(..)`).
Tests hold the pair with `heca_core::layout::testing` (`Windowed`, `Shown`, `Seen`). F012, decision
2c249a29: two windows on one session share the content and move independently.

### Layout Rules (from NIRI)

1. **Opening a new window does not affect sizes of existing windows.**
2. **The focused window does not move around on its own.**
3. **Column widths are NOT normalized** — each column keeps its own width; columns overflow the viewport (that's the point of scrolling).
4. **Only the active column's width changes on resize.** Other columns are untouched.
5. **Animations are driven by easing functions** (spring physics planned).

### Scrolling Model

| Axis | Container | Scroll Type | Mechanism |
|------|-----------|-------------|-----------|
| **Horizontal** | `ScrollingSpace.columns` | Continuous scroll + snap | `ScrollView.offset` (a `ViewOffset`, animated `f64`) |
| **Vertical** | `Session.workspaces` | Discrete switch + animation | `WindowView.switch` (a `WorkspaceSwitch`, animated index) |

---

## The z=0 background frost model (heca-owned, cross-platform)

Frosted-glass frost is **heca-owned**, not OS-dependent. heca renders a blurred
vertical gradient as the bottom-most (z=0) layer in `render_frame`, and panes
composite translucently over it. This is the canonical background; there is no
second background-tint layer and no OS-vibrancy blur dependency (vibrancy is an
optional platform backdrop material, `Vibrancy::None` by default — grill-me Q6:
try z=0 without macOS vibrancy first).

- **`BackgroundLayer`** (`heca-renderer/src/background.rs`) is a **heca-renderer
  GPU primitive**, headless and unit-testable like the rest of `heca-renderer`.
  It is **NOT a `heca-grid-ui` widget** — it owns GPU textures (`z0_tex` gradient
  render target + `cache_tex` blurred result) and a static cached blur. It
  recomputes only when dirty (resize or `set_params` change) and snapshots the
  blurred result into its own cache before returning, so the shared `state.blur`
  is free to be reused afterwards by the floating-pane frost pass.
- **Render order** (see `heca/src/app/render.rs`): `clear → z=0 blit (pre-stencil,
  `Backdrop::draw` fullscreen at `background_alpha()`,`stencil = None`) → tiled
  stencil → tiled content (translucent`surface_alpha`over z=0) → borders →
  floating blur capture → floating stencil → floating backdrop(1.0) + content →
  grid-ui chrome → present`. z=0 is pre-stencil so the tiled content-clip never
  clips the background.
- **Translucency channel (grill-me Q1, Option A):** theme `terminal_background`
  values are **opaque**; `[appearance.terminal] transparency` → `surface_alpha` is
  the **only** translucency channel. Never ship a theme `terminal_background` with alpha 0
  (the `latte` `#e6e9ef00` bug) — that bypasses the knob and re-introduces the
  "no blur/transparency" regression.
- **Removed knobs:** `terminal_blur`, `terminal_frost_color`, `terminal_frost_opacity()`,
  `effective_terminal_frost_color()` are gone. Tiled frost = z=0 showing through
  `surface_alpha`; use `background_blur` for frost strength. Floating panes keep
  `[appearance.terminal] floating_blur` + `floating_transparency`.
- **No hardcoded color/style (reinforced):** the gradient colors come from
  `Theme::effective_background_gradient_top/bottom()` (config → theme field →
  derived fallback), read at paint time — never literal `[f32;4]` in `render.rs`.
  This is the same rule as for `heca-grid-ui` widgets: every visual value reads
  from `heca-theme::Theme` / config, responds to `prefix+Shift+r` reload, and has
  no `Color::new(...)` / `with_alpha(28)` magic numbers in the app.

## Effect tokens — `glow_size` vs `intensity` (separate dimensions)

The two effect tokens are **independent**; do not conflate them:

- **`glow_size`** (`GlowLevel`: `none | thin | medium | large`) — the **sole
  owner of glow**: presence + halo radius (`radius_scale()`) + strength
  (`strength_scale()`, curve `0.0/0.5/1.0/1.6`). `MarkerGroup` reads
  `t.glow_size.strength_scale()` for its glow alpha; `PaintCx::scaled_glow`
  reads `glow_size.radius_scale()` for the halo size.
- **`intensity`** (`Intensity`: `off | low | medium | heavy`) — owns
  **scanline/CRT overlay opacity only** (`scanline_opacity()`). It does **not**
  affect glow. The older `Intensity::glow_scale()` was removed; the curve was
  preserved exactly by moving it onto `GlowLevel::strength_scale()` so
  MarkerGroup's glow strength is unchanged. `intensity` is tied to the
  compositor's z=0.5 CRT scanline overlay pass (Q2-extra in the compositor blur plan, kept
  in the planner on F005).

**A widget's own glow and border numbers are intended.** One halo does not suit every surface —
a dialog's would swallow a status dot or a 2 px bar — so each widget keeps its own measure (a
radius and a strength, a mark's border weight), tuned by eye, and `glow_size` scales it like any
other glow. They are marked `// Per-widget glow, intended` at the spot; do not report them as
hardcoded styling. Colour still comes from the theme, amount still goes through `glow_size`. Full
note: [`docs/widgets.md` → "Each widget's own glow and border"](widgets.md).

Both are `[appearance]`-overridable (`AppearanceConfig::effective_glow_size` /
`effective_intensity`; unset → theme wins, set → overrides) and applied at the
single choke point `chrome_gui_theme(state)` in `heca/src/chrome/window/theme.rs`.

---

## Project Structure

One crate per job. The folders below are the ones a change usually lands in; each has a `mod.rs`
that says what it holds.

```
heca/                          ← workspace root
├── AGENTS.md                  ← the agents' guide (worktrees, planner, how agents work)
├── README.md                  ← landing page: what heca is, install, first run, link to docs/
├── config.default.toml        ← default settings/appearance/font/program (embedded, single source)
├── keybindings.default.toml   ← default keybindings (embedded, single source)
├── scripts/lint-changed.sh    ← clippy / test only the crates you changed
├── heca/                      ← the app: event loop, AppState, actions, chrome, server/client
│   └── src/
│       ├── app/               ← the app's host wiring (registry setup: app/registry/actions/)
│       ├── app_state/         ← AppState (state.rs), InputMode (input_mode.rs), the layout door (layout_door.rs)
│       ├── input/             ← WmAction (action.rs), action_from_name (names.rs), build_action (build/)
│       ├── keymap.rs          ← KeymapRegistry, KeyCombo
│       ├── actions/           ← registry/ (what runs), catalog/ (what exists), builtins/ (one file per category)
│       ├── handlers/          ← action handlers, one file per thing they act on
│       ├── chrome/            ← bars/, docks/, input/, panes/, surfaces/, window/, state/, hint/ (see components.md)
│       ├── components/        ← compositions shared by a second surface
│       └── providers/         ← what a dock shows (the workspaces tree, …)
├── heca-core/                 ← layout engine + backends, no GPU (layout/, backend/, runtime/, agent/)
├── heca-renderer/             ← GPU rendering with wgpu; the showcase is in examples/showcase/
├── heca-config/               ← config loading (settings/, appearance/, keys.rs, font.rs, loader/)
├── heca-theme/                ← themes (theme/, loader.rs, themes/*.toml)
├── heca-grid-ui/              ← the widget library: GPU-free, signals + taffy (widgets/, component/, …)
├── heca-grid-ui-macros/       ← derive macros for heca-grid-ui
├── heca-view/                 ← ViewNode: a widget tree described as data
├── heca-view-realize/         ← realize(): ViewNode → live widgets
├── heca-reactive/             ← live values (signals, memos, effects, scopes), used by every crate
├── heca-state/                ← States and the registry: one owner per fact, changed by transactions
├── docs/                      ← all documentation; docs/README.md is the index (niri-wiki/ inside)
└── .planner/                  ← planner state (`/planner load`)
```

---

## Coding Conventions

### Do

- Use `f64` for all layout coordinates (logical pixels). Convert to `f32` only at the GPU render boundary.
- Put layout logic in `heca-core/src/layout/`. No GPU code in the core crate.
- Put GPU rendering in `heca-renderer/src/`. No layout logic in the renderer.
- Put input handling and WM actions in `heca/src/`. This is the orchestrator.
- Use `PaneBackend` trait for all pane content sources (terminal, neovim, browser).
- **Route ALL WM actions through `registry.execute()`**. Direct function calls are registry bypasses.
- Use `Animated<T>` for any value that should animate smoothly over time.
- Store column widths as `ColumnWidth::Proportion(f64)` or `ColumnWidth::Fixed(f64)`. NEVER normalize column widths.
- Store `working_area` in the layout engine; apply chrome offsets in the renderer.
- Treat the current workspace/sidebar tree as the future built-in `WorkspacesContainer`, not as the final definition of the Sidebar shell.
- Keep Sidebar-shell concerns separate from mounted-container concerns: shell = framing/visibility/collapsed mode; container = tree semantics, search, DnD, provider-specific actions.
- Design compatible container placement/move behavior as host-managed chrome behavior, not as container-internal DnD.
- Add `#[cfg(debug_assertions)]` for debug logging.
- Use `expect("descriptive message")` instead of `unwrap()` for initialization code.

### Don't

- **Do NOT add a second WM layout engine.** The NIRI-inspired scrolling-column engine is canonical for arranging panes/columns. (Note: `taffy` in `heca-grid-ui` is *component-internal* widget layout — a different altitude — and does not count; it never positions panes/columns.)
- **Do NOT store pixels in the content.** A column's width and a pane's height are derived from the content and the window's area when asked (`ScrollingRef::column_width`, `pane_heights`, `column_x`); nothing is cached, so nothing can be stale and two windows of different sizes can both be right.
- **Do NOT use BSP tree concepts** (split direction, child ratios, etc.). NIRI layout is a flat column list with vertical pane stacks.
- **Do NOT hardcode `ctrl=false` in prefix mode.** The prefix key is a mechanism, not a modifier eraser.
- **Do NOT add a webview.** All chrome renders via `wgpu` primitives.
- **Do NOT add tokio to the main event loop** without careful thought. winit events must not block. Use `pollster` for async init.
- **Do NOT create registry bypasses.** All focus/workspace/layout changes must go through `registry.execute()`.
- **Do NOT treat the current workspace tree as the final Sidebar abstraction.** The Sidebar should evolve into a shell/host; workspace tree behavior belongs to the built-in `WorkspacesContainer`.
- **Do NOT put provider-specific semantics in the Sidebar shell.** Expand/collapse rules, search, row actions, and pane DnD belong to the mounted container/provider, not the shell.
- **Do NOT model future plugins as native Rust dylibs by default.** Prefer a host-controlled WASM boundary for external chrome/container extensions.
- **Do NOT repeat yourself.** Prefer reusable components, modules, and functions. If you find yourself writing the same pattern multiple times (e.g., button rendering, hit testing, animation logic), extract it into a shared function or struct. Duplication breeds bugs and makes maintenance harder.

---

## Key NIRI References

**Read when:** working on the layout engine, `ViewOffset`, scrolling, workspaces, the exposé, or any
feature inspired by niri's scrollable-tiling model. Start at `niri-wiki/README.md`; the layout
internals are in `niri-wiki/architecture.md`.

- `docs/niri-wiki/` — Structured NIRI wiki documentation (architecture, config, usage, development)
- `docs/niri-wiki/architecture.md` — Full architecture reference (layout engine internals, data flow)
- `docs/niri-wiki/04-development/design-principles.md` — NIRI's 5 design principles
- `docs/niri-wiki/04-development/fractional-layout.md` — Physical pixel alignment strategy

### NIRI Terminology Mapping

| NIRI term | heca equivalent | Notes |
| ----------- | ---------------- | ------- |
| `Tile<W>` | `Pane` | Content leaf node |
| `Column<W>` | `Column` | Vertical stack of panes |
| `ScrollingSpace<W>` | `ScrollingSpace` | Horizontal column strip |
| `Workspace<W>` | `Workspace` | Contains scrolling + floating |
| `ViewOffset` | `ViewOffset` | Three-state horizontal scroll |
| `Layout<W>` | `Session` + `WindowView` | The `Session` holds the workspaces; each window's `WindowView` holds its workspace switch |
| `Monitor` | a window | Two windows can show one session; each moves on its own |
