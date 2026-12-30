# Actions

Every WM command in heca is an **action**. Actions are the core abstraction — everything from focusing a pane to resizing a column to spawning an application is an action.

## Action Types

**Unit actions** — Simple commands with no arguments:

- `focus_left`, `focus_right`, `split_horizontal`, `close`, `float`

**Parameterized actions** — Commands with arguments:

- `FocusPane { pane_id }` — Focus a specific pane by ID
- `FocusWorkspace { ws_idx }` — Focus a workspace by index
- `Swap { a_id, b_id }` — Swap two panes
- `Resize { target, amount, edge }` — Move a boundary of the focused column or pane. The target decides the axis; `edge` picks which of its two edges moves (default: the one it already owned)
- `SpawnCommand { command, kind, float, close_policy }` — Run an external command in a new pane

**Name-keyed actions** — contributed at **runtime** by a provider or plugin, identified by a stable
string id (`plugin.docker.restart`). They have no `WmAction` variant — the enum is closed — but they
are otherwise ordinary actions: same catalog, same metadata, same policy, same dispatch.

**Native declarations** — heca's own commands declared by name, with their arguments, policy and
handler in one place ([UI Model §3.6](ui-model.md#36-writing-state-an-action)). No `WmAction`
variant: the handler receives the window state and the checked arguments. `clear_search_history` and
`clear_search_ranking` are declared this way; the other categories migrate separately.

## Registry Dispatch

Every action goes through one dispatch door, whatever surface triggered it:

```
Keyboard  → KeyCombo → KeymapRegistry → ActionRef ─┐
Mouse/UI  → Intent {action, args} ─────────────────┤
RPC       → command ───────────────────────────────┤
                                                   ▼
                                          [interaction policy]
                                                   │
                        built-in ──► WmAction ──► native handler
                        name-keyed ─────────────► registered handler
```

A binding resolves to an `ActionRef`: a **built-in** is resolved when config loads (same cost and same
arg-parsing errors as before), while a **name-keyed** id is resolved at **press** time — because heca
reads your config before any provider has registered its actions.

This design means:

- Every action is traceable and hookable, and is judged by the same interaction policy
- Any action can be triggered **by name** — from a keybinding, a menu, a plugin, or RPC
- Arguments take one path: a menu item, an RPC call and a config binding construct the identical action
- Important capabilities should not be trapped behind one surface: when meaningful, the same action should be reachable from mouse/UI, keybindings, and RPC

## Creating Custom Actions

There are **two** ways to add an action, and which one you want depends on where the code lives.

- **A built-in action** — you're editing heca itself. It gets a `WmAction` variant and a native
  handler. This is the path for a new WM capability.
- **A name-keyed action** — a provider or (later) a WASM plugin contributes an action at **runtime**.
  `WmAction` is a closed enum, so it *cannot* get a variant; it is identified by a stable **string
  id** instead. This is the path for anything that isn't core heca.

Both end up equal citizens: same catalog, same metadata, same interaction policy, same single dispatch
door — so a menu item, a keybinding and an RPC call all reach either one identically.

### A. A built-in action (in-tree)

Say you want `my_custom_action`.

**1. Add the variant** — `heca/src/input/action/mod.rs`:

```rust
pub enum WmAction {
    // ... existing variants
    MyCustomAction,
}
```

**2. Give it a name.** A unit action goes in `action_from_name()`; one that takes arguments goes in
`build_action()` instead (that's what parses a binding's `args`, an `Intent`'s args, and RPC args —
one constructor for all three):

```rust
// unit:
"my_custom_action" => Some(WmAction::MyCustomAction),

// or parameterized, in build_action():
"my_custom_action" => Some(WmAction::MyCustomAction { amount: get_usize(args, "amount")? }),
```

**3. Classify it — `action_policy()` in `heca/src/app/interaction/policy.rs`.** This match is **exhaustive**:
if you skip this step, **it will not compile.** That is deliberate — it forces you to answer "should
this run while a floating pane owns the focus domain?"

```rust
WmAction::MyCustomAction => ActionPolicy::TiledOnly,
```

> ⚠️ `AlwaysAllowed` is a **misnomer** — the router *blocks* it when a floating pane is active.
> `Global` is the only policy that is truly always allowed. See
> [Interaction Policy](#interaction-policy) below.

**4. Write the handler** — in the file under `heca/src/handlers/` for what it acts on:

```rust
pub fn handle_my_custom_action(state: &mut AppState, _action: &WmAction) -> ActionResult {
    // Your logic here — only the action. The dispatcher asks for the frame, re-syncs focus and
    // refreshes what lists the session afterwards, for every action.
    Ok(())
}
```

**When it cannot do what it was asked, return the reason** — `Err(format!("no dock '{id}'"))` —
instead of logging it. `execute` says it once, whoever asked, and a script calling it over RPC is
answered `error: <action>: <reason>` rather than `ok`. Never `eprintln!` a failure in a handler.

**5. Register the handler** in `build_registry()` — `heca/src/app/registry/actions/mod.rs`:

```rust
registry.register(WmActionKind::MyCustomAction, handle_my_custom_action);
```

**6. Describe it** in the file for its category under `heca/src/actions/builtins/` (`pane.rs`, `layout.rs`, …) — the file is its category. This is what gives the action its
label, icon and category everywhere it is shown (context menu, tooltip, command palette), **and what
says which arguments it takes**:

```rust
ActionDescriptor {
    name: "my_custom_action",
    label: "My Custom Action",
    description: "What it does, in one line.",
    icon: Some(Glyph::Gear),   // any Glyph; None if it has no icon yet
    args: &[],                 // takes none — see below if it does
},
```

`args` has no default: a struct literal has to fill every field, so you cannot add an action without
answering the question. **Empty means it takes none**, and every argument handed to it is then an
argument nobody declared — which is reported, not ignored.

An action that reads arguments in `build_action()` declares each one here, in the same order:

```rust
args: &[
    ArgDescriptor::required("pane_id", ArgKind::Int, "The pane to act on."),
    ArgDescriptor::optional("focus_after", ArgKind::Bool, "Focus it afterwards. Default false."),
    // A vocabulary argument points at the list beside its own parser, never a copy of it:
    ArgDescriptor::required_enum("step", <FontZoomStep as EnumArg>::VALUES, "Which way to step."),
],
```

This is what makes a mistake audible. heca compares every call against this list — a `config.toml`
binding when config is read, an `Intent` when it is dispatched — and names what is wrong:

```
[heca] binding 'my_custom_action': unknown argument 'pane_di' — did you mean 'pane_id'?
[heca] binding 'my_custom_action': missing required argument 'pane_id'
[heca] binding 'my_custom_action' cannot be built and will do nothing when pressed
```

A missing required argument stops the action (nothing can build it). An unknown or malformed one
costs only itself: the rest of the call still stands. Three tests keep the declaration and the arm
that reads it in step, so a list that stops matching the code fails the build rather than misleading
someone later.

> **An action that requires an argument gets no default keybinding**, and cannot be reached from its
> bare name at all. A key supplies no pane id, so a name that needs one would have to guess — which
> heca used to do, answering `delete_workspace` with *workspace 0*. Bind such an action with an
> explicit `args` table (see [`[keys.mode]`](keybindings.md#3-a-mode--a-sub-keymap-behind-one-key)) or dispatch it from a menu, a plugin or RPC.

**7. Bind it by default** in **`keybindings.default.toml`** — *not* in Rust. The embedded default
files are the single source of truth for defaults; a default that lives only in code is invisible to
users:

```toml
[keys]
my_custom_action = "prefix+y"
```

**8. RPC parity is automatic.** The RPC looks every name up in the same catalog (step 6), so
`my_custom_action` — with its arguments positionally in declared order, or as `key=value` — works over
RPC the moment it is described. There is nothing to add in `heca/src/rpc.rs`.

**9. Optional — make it confirm first.** Destructive actions declare a `ConfirmSpec`, and *every*
surface that triggers them confirms identically, because the guard lives on the **action**, not the
call site. Users toggle it in the [`[confirm]`](configuration.md#confirmation-prompts) table.

### A native window command

Follow [UI Model §3.6](ui-model.md#36-writing-state-an-action) and
[`declare_search`](../heca/src/handlers/system.rs): `app.action(name)`, its label, description,
category, arguments and policy, then `.run(handler)`. The window supplies `Side::Client`; the catalog
reserves the name before any extension or dock registers. A value of the wrong type is refused
before the handler runs; an argument the command does not declare costs only itself, as above.

`clear_search_history` and `clear_search_ranking` take an optional text `scope`: omitted, every
search surface is cleared; given (an empty string included), only that scope. They keep their names,
their palette entries and custom keys, and have no default key and no confirmation. Removed with
them: the `WmAction`/`WmActionKind` variants `ClearSearchHistory` and `ClearSearchRanking` and the
handlers `handle_clear_search_history` and `handle_clear_search_ranking` — send the action names.

### B. A name-keyed action (provider / plugin)

Registered at runtime, identified by a **stable string id**. Because `WmAction` is closed, this is the
only way for code outside core heca to contribute an action.

Metadata and handler are registered together but stored apart, for a borrow reason rather than a
design one: a handler is `fn(&mut AppState, …)` and never receives the registry, so **metadata** must
be reachable from `AppState` (the `ActionCatalog`) while the **handler** table must be borrowable
alongside `&mut AppState` (the `ActionRegistry`).

```rust
use crate::actions::{register_dynamic, unregister_dynamic, ActionCategory, ActionMeta};
use crate::args::{ArgKind, ArgSpec};
use crate::app::interaction::ActionPolicy;
use crate::chrome::PropValue;
use heca_grid_ui::Glyph;
use std::rc::Rc;

// At mount:
let handle = register_dynamic(
    registry,   // &mut ActionRegistry
    catalog,    // &mut ActionCatalog
    ActionMeta::new("plugin.docker.restart")    // the id bindings / menus / RPC name
        .label("Restart Container")
        .description("Restart the selected Docker container.")
        .category(ActionCategory::System)
        .icon(Glyph::Play)
        .policy(ActionPolicy::Global)            // see below: the default is the cautious one
        .arg(ArgSpec {
            name: "container".into(),
            kind: ArgKind::Text,
            required: true,
            description: "Id of the container to restart.".into(),
            values: Vec::new(),
        }),
    // Receives the Intent, so its args arrive as plain data — no closure ever crosses a plugin
    // boundary. `&mut AppState` is the sanctioned write path for an action.
    Some(Rc::new(|state, intent| {
        let Some(PropValue::Text(container)) = intent.args.get("container") else {
            return;
        };
        restart_container(state, container);
        // No redraw here: the dispatcher asks for one after every action.
    })),
);

// At unmount — retires the handler AND the metadata:
unregister_dynamic(registry, catalog, &handle);
```

**Who keeps a name.** Built-ins and native commands are never replaced. A second declaration of the
same id by the same extension replaces the first and is reported; any other owner asking for a name
already taken is rejected and reported, and only an accepted declaration runs. A dock's actions are
registered for each placement and share the declaration of its first accepted placement; a move keeps
them, and removing the last placement retires them. `--dock` reaches only a placement that registered
the action.

`policy` **defaults to the cautious one**. A built-in is forced to classify itself by an exhaustive
match; a name-keyed action has no variant, so `ActionMeta::new` starts it at `AlwaysAllowed`, which is
refused while a floating pane is active: an author who forgot gets an action blocked where they can
see it, never one allowed everywhere. Say `.policy(ActionPolicy::Global)` for an app-level action with
no effect on the layout that must stay reachable there.

Actions appear in the Command Palette by default. On an action declaration from a provider
or extension, use `ActionMeta::new("demo.refresh_cache").show_in_palette(false)` to omit it
from the palette's action list and search. The id still works in intents, keybindings and RPC,
and remains discoverable via `list-actions` and `describe-action`.

Once registered, the id behaves like any other action. Bind it:

```toml
[keys]
"prefix+d" = "plugin.docker.restart"

# With arguments — use a mode binding (flat bindings take no args):
[[keys.mode.bindings]]
action = "plugin.docker.restart"
keys = "w"
args = { container = "web" }
```

**A binding to an action that doesn't exist yet is not an error.** heca reads your config *before* any
provider or plugin has registered, so a dynamic id simply cannot resolve at load; it resolves when the
key is actually pressed. The flip side is that a **typo in an action name** is not an error either —
it just never fires. If a binding seems dead, check the name.

A typo in an **argument** name is different: heca knows what each built-in action takes, so it says so
at startup rather than leaving you to work it out from a key that does nothing.

```
[heca] binding 'delete_workspace': unknown argument 'ws_idxx' — did you mean 'ws_idx'?
[heca] binding 'delete_workspace': missing required argument 'ws_idx'
[heca] binding 'delete_workspace' cannot be built and will do nothing when pressed
```

The `describe-action <name>` introspection command lists an action's arguments, their types and which
are required — including the ones a provider or plugin contributed. See
**[widgets.md → Discovering actions at runtime](widgets.md#discovering-actions-at-runtime--introspection)**.

**Running one over RPC — `action <name> [key=value …]`.** Every named built-in keeps its own RPC
spelling (`focus-left`, `resize target=column amount=-50`), but a component's or plugin's
declared action has no such spelling and never can: it is not a variant of any enum. The generic
verb takes any action **id** instead, so the whole catalog is reachable:

```
action workspaces.cursor_down          # a component's own verb
action close_pane_by_id pane_id=7      # a built-in, by id, with arguments
```

Arguments are judged against the action's declaration, so a misspelled one says so rather than
silently defaulting. A call is policy-routed exactly like a keypress — a `tiled_only` action is
refused while a floating pane owns the screen, and a component's cursor verb is refused unless that
dock holds the keyboard. And an action whose component is **not mounted** is reported as such rather
than answered with success.

**Passing `None` instead of a handler** registers a *declarative* action: it has an id, metadata and a
policy, and it appears in menus and introspection, but the host cannot run it — it is forwarded to its
owner across the plugin boundary (this is how WASM plugin actions will work).

For how a widget or a plugin's UI fires one of these, see
**[widgets.md → The other half of an `Intent`](widgets.md#the-other-half-of-an-intent--the-action-it-names)**.

## Rules for contributors — register through the registries, never hardcode

- **Every action goes through `ActionRegistry`** (`heca/src/actions/registry/mod.rs`): `registry.register(...)` +
  `registry.execute(...)`. **Registry bypasses are bugs.** No direct state mutation from input code.
- **Every keybinding goes through `KeymapRegistry`** (`heca/src/keymap.rs`) and is **configurable in
  `config.toml`** — never hardcode a key→behavior mapping in handlers. heca is tmux-like: bindings
  go through the prefix (see [keybindings.md](keybindings.md)).
- **EVERY setting → `config.default.toml`, EVERY keybound action → `keybindings.default.toml`.**
  These embedded files are the **single source of truth** for defaults. Adding a `SettingsConfig`
  field (`heca-config/src/settings/`) or a bound `WmAction` but **not** writing it into the
  matching default file is a **bug** — the default then lives only in code (`#[serde(default=…)]`),
  invisible and undiscoverable to the user. Whenever you add/rename a setting, add it (with a
  comment) under the right `[section]` in `config.default.toml`; whenever you add a keybound action,
  add its default in `keybindings.default.toml`. Parameterized, non-config-bindable actions (e.g.
  `SubmitOverlay`) are the only exception to the keybinding file. When in doubt, **audit** that every
  `SettingsConfig` field appears in `config.default.toml` and every default binding is present.
- Adding an action? Follow the **"Adding New Actions" checklist** (below) end to end — `WmAction`
  variant → `action_from_name` → priority → handler → `build_registry` → default binding → descriptor
  → **declared `args`**.
- Rule: a capability must be reachable from **mouse + keybinding/action + RPC**, never one surface only.

> If a change touches UI or input and you didn't open `docs/widgets.md`/the showcase, or didn't go
> through the registries, stop and redo it.

## Adding New Actions — the checklist

1. Add variant to `WmAction` in `heca/src/input/action/mod.rs`
2. Add string mapping in `action_from_name()` (`heca/src/input/names.rs`) — **only if the bare name says everything.** An action
   that needs a target does *not* belong there: it is built from its arguments in `build_action()`.
   Putting it in `action_from_name()` with placeholder fields means the name silently resolves to
   index 0, which is how a bare `delete_workspace` used to delete workspace 0.
3. Add builder support in `build_action()` (`heca/src/input/build/`) when the action is parameterized
4. Create handler in the matching file under `heca/src/handlers/` (the folder's `mod.rs` re-exports it)
5. Register in `build_registry()` in `heca/src/app/registry/actions/mod.rs`
6. Add default binding in `keybindings.default.toml` (the embedded default keymap). An action with a
   **required argument gets none** — a key cannot supply a pane id.
7. Add its descriptor to the file for its category under `heca/src/actions/builtins/` (the list order is the palette order)
7b. **Declare its arguments** in that descriptor's `args` — name, kind, required, and for a
   vocabulary argument the list from `EnumArg::VALUES` beside its own parser, never a copy. The field
   has no default, so you cannot skip the question; `args: &[]` means it genuinely takes none.
   This is what lets heca say *which* argument a caller got wrong instead of the call vanishing —
   and the tests `every_declared_argument_is_read_by_the_action`,
   `every_required_argument_is_actually_required` and `every_optional_argument_is_actually_optional`
   fail if the declaration and the `build_action()` arm disagree.
8. Nothing to add for RPC: `heca/src/rpc.rs` looks the name up in the `ActionCatalog`, so a described action is reachable by its name the moment it exists. Never add a per-command arm there.
8b. **Classify the interaction policy** in `action_policy()` (`heca/src/app/interaction/policy.rs`) — the match is exhaustive, so a new variant **won't compile** until you do. (`Global` = always allowed incl. floating; `AlwaysAllowed` is a misnomer — blocked when floating. See [Interaction Policy](#interaction-policy).)
8c. **If it's destructive, declare a confirm** as data on its `ActionMeta.confirm` (a `ConfirmSpec`), not at the call site — the central gate then confirms it on *every* surface. The toggle key is `ConfirmSpec.config_name` — a separate field, because one spec can govern several `WmAction` variants, though every built-in uses its own action name; users toggle it under `[confirm]`.
9. Make sure the capability is not trapped behind one surface: route it through the action model so it can be reached from mouse/UI, keyboard/action dispatch, and RPC whenever appropriate. Metadata is discoverable via RPC introspection (`list-actions` / `describe-action <name>`, `ActionCatalog::describe_all/describe`).
10. Document examples in `docs/keybindings.md` (and `docs/actions.md` if it changes how an action is added) and `keybindings.default.toml`

> A **name-keyed** action (contributed by a provider/plugin, no `WmAction` variant) skips steps 1–3 and 7: register it at runtime with `register_dynamic(registry, catalog, meta, handler)`. Full guide with examples: [B. A name-keyed action](#b-a-name-keyed-action-provider--plugin) above, and [`widgets.md` → "Registering a custom (name-keyed) action"](widgets.md#registering-a-custom-name-keyed-action).

For planned richer actions like `zoom_column`, `float_active_at`, and `spawn_pane`, prefer domain-friendly arguments over ad hoc strings. Example target shape:

```rust
WmAction::ZoomColumn
WmAction::FloatActiveAt { width: SizeSpec, height: SizeSpec }
WmAction::SpawnPane {
    kind: PaneKind,
    program: Option<String>,
    argv: Vec<String>,
    float: bool,
    width: Option<SizeSpec>,
    height: Option<SizeSpec>,
}
```

---

## Interaction Policy

Not every action is allowed in every context. heca tracks a per-workspace **focus domain** — `Tiled` (the scrolling column layout) or `Floating` (a detached floating pane is active) — and an interaction policy layer decides whether each action is allowed before it runs.

**When a floating pane is active**, most actions are blocked so the floating pane stays put and the tiled layout isn't disturbed. These still work while floating:

- **Pane-local actions** — `float` (toggle back to tiled), `close`, `rename`, and text selection.
- **Global app actions** — `reload_config` (hot-reload always works, even with a floating pane open).

Blocked while floating: focus/split/resize/swap/move, sidebar navigation, workspace switching, command palette, spawn, and pane select/swap overlays. The only ways to leave the floating domain are `prefix+f` (toggle float) or closing the floating pane.

**An overlay that covers the panes blocks the same things.** Whether an action may run is judged
against what owns the screen: a pane (`Tiled`), a floating pane (`Floating`), a **dock** holding the
keyboard (`Container`), or something **covering the tiled area** (`Overlay`) — a confirm dialog, or a
plugin panel that declared it obscures the panes. In that last one only truly global actions
(`reload_config`) get through, so nothing splits, zooms or closes a pane you cannot see. A focused
dock changes nothing about the app's own keys: `prefix+Enter` still splits the pane you last worked
in — what it adds is that a component's own cursor verbs (`r`, `x`, …) are reachable *only* while its
dock is being driven, from a key, the command palette or RPC alike.

**The action flow:**

```
Keyboard → KeyCombo → WmAction → dispatch_action() ──[policy]──► registry.execute() → handler
                                          └─ blocked → no-op
```

This policy layer is why `prefix+Shift+r` (reload config) hot-applies appearance/keymap/theme changes without a restart — `reload_config` is a **global** action that stays reachable even when a floating pane is active. (This was a real bug: reload used to be silently blocked while floating, so style only applied on a full restart.)

For the full policy table and how to classify a new action, see [Policy routing in detail](#policy-routing-in-detail-hecasrcappinteraction) below.

## The action system in detail

### Three-Layer Dispatch

```
Keyboard Input → KeyCombo → KeymapRegistry → WmAction → ActionRegistry → Handler
     │                                                            │
     │                                                            ├── handle_focus_pane()
     │                                                            ├── handle_swap_pane()
     │                                                            ├── handle_resize()
     │                                                            └── ...
     │
     └── Physical key normalization
         ├── macOS: Ctrl+letter → control char fallback
         ├── Shift+symbol → unshifted base key
         └── NamedKey mapping (Enter, Tab, ArrowLeft, ...)
```

### ActionRegistry (`heca/src/actions/registry/mod.rs`)

The central dispatch for all WM actions:

- **Register** a handler by the action's kind — no sample value: `registry.register(WmActionKind::FocusPane, handle_focus_pane)`. `WmActionKind` is derived from `WmAction` (one per variant, fields dropped).
- **Execute** an action: `registry.execute(&action, state)` — routes to the correct handler by `action.kind()`
- **Parameterized variants** share one handler — the handler destructures the action to get arguments

**Registry bypasses are bugs.** All WM state changes must go through `registry.execute()`. Direct calls like `focus_pane_by_id(state, id)` are only allowed inside handlers (as part of their implementation).

### KeymapRegistry (`heca/src/keymap.rs`)

Mode-specific keymap lookup (`bind` / `resolve`, per mode).

### Input Modes (`heca/src/app_state/input_mode.rs`)

The modes are listed, each with what it does, in `heca/src/app_state/input_mode.rs`.

**Mode triggers**: Config defines how to enter modes:

```toml
[[keys.mode]]
name = "resize"
trigger = "prefix+r"
sticky = true   # true = stay until Esc/Enter; false = one-shot (chord)
```

### KeyCombo (`heca/src/keymap.rs`)

```rust
pub struct KeyCombo {
    pub key: String,      // Normalized key name (lowercase, "enter", "arrowleft")
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub super_: bool,
}
```

- **Case-insensitive equality**: `"h"` matches `"H"`
- **Shift inference**: `"{"` parses as `"["` + `shift=true`
- **macOS physical key fallback**: When `key_text` is empty (Ctrl produces control char), physical key maps back to printable key
- **Named keys**: `Enter`, `Tab`, `Escape`, `ArrowLeft`, etc.

### Policy routing in detail (`heca/src/app/interaction/`)

Every user-initiated action that changes WM state flows through `dispatch_action()` — the single chokepoint that decides **Allow vs Block** based on the active **focus domain** (`Tiled`/`Floating`), input mode, and **interaction source**. Handler-to-handler calls bypass the router (`registry.execute()` directly); only user-initiated actions are policy-routed.

```
User input → InteractionIntent → route_interaction() → RouteDecision
                                                       ├─ Allow(intent) → registry.execute()
                                                       └─ Block          → silently discarded (debug log)
```

**Rule: every `WmAction` variant MUST be classified in `action_policy()`.** The match is exhaustive (no wildcard) and spot-checked by the `action_policy_classifies_these_as_documented` test (`app/interaction/tests/policy.rs`). Adding a `WmAction` without classifying it = compile error.

**Two axes, not one.** `ActionPolicy` says *what kind of act this is*; **`Domain`**
says *what owns the screen right now*. The domain has **four** states, computed in `domain_for()`
from the whole `AppState` and handed to the (still pure, still unit-tested) router:

| `Domain` | when |
| --- | --- |
| `Tiled` | a pane has the keyboard |
| `Floating` | a floating pane is active |
| `Container` | a **dock** has the keyboard (keyboard/provider sources; a mouse click is judged by what it landed on) |
| `Overlay` | a layer **covers the tiled area** — its node declares `lock` (`Base::lock`, read by `chrome/surfaces/layers/mod.rs`) |

`Overlay` permits **only** `Global`, which is what stops `prefix+Enter` adding a pane behind a
plugin's overlay — the plugin declares only that its overlay obscures the panes, never which actions
may run. It replaced a blunt "a modal blocks everything" check that sat *outside* the policy system
and could not see a non-modal overlay at all. `Container` permits everything `Tiled` does **plus**
`ContainerFocused`, so a focused dock never stops `prefix+Enter` splitting the pane you last worked
in.

**The 8 `ActionPolicy` variants** (and what they mean for the Floating domain):

| Policy | Tiled | Floating | Examples |
| -------- | ------- | ---------- | ---------- |
| `Global` | Allow | **Allow** | `ReloadConfig` — true app-level, no layout impact, must work even when floating |
| `AlwaysAllowed` | Allow | **Block** (current sources) | `CommandPalette`, `SpawnCommand` — app-level but layout-affecting |
| `TiledOnly` | Allow | Block | `Focus*`, `Split*`, `ZoomColumn`, `Resize*`, `Swap*`, `Move*`, `Sidebar*`, `PaneSelect/Swap/Take`, `FloatAt`, `RenameColumn`, `DeleteColumn`, collapse/expand workspace+column |
| `FocusedPaneLocal` | Allow | **Allow** | `Float`, `ClosePane`, `ClosePaneById`, `RenamePane`, `RenameTarget`, `TerminalRun`, `TerminalKill` — operate on the focused pane in either domain |
| `KeyboardTerminal` | Allow | **Allow** | `Scrollback*`, `Scroll*` (vertical), `Selection*` (`EnterSelectionMode`, `ClearSelection`, `CopySelection`, `PasteClipboard`, `BeginSelection`, `ToggleSelectionEndpoint`, `OpenLinkAtCaret`), `Search*`, `PaneTerminalFontZoom` — act on the terminal the keyboard is on; also allowed under an overlay when a terminal shown in it holds the keyboard |
| `WorkspaceLevel` | Allow | Block | `WorkspaceNext/Prev`, `FocusWorkspace`, `CreateWorkspace`, `RenameWorkspace`, `DeleteWorkspace` |
| `SourceDependent` | Allow | depends | `FocusPane` — allowed only if it targets the active floating pane |
| `ContainerFocused` | **Block** | Block | a component's own cursor verbs (`workspaces.delete_selected`, `rename_selected`, …) — allowed **only** in `Domain::Container`. This is what keeps "delete the row my cursor is on" out of the command palette and RPC while the dock is not being driven |

**Floating-domain policy:** when `FocusDomain::Floating` is active, only `FocusedPaneLocal` + `KeyboardTerminal` + `Global` actions pass from `Keyboard`/`MouseContent`/`MouseLeftSidebar`. Everything else is blocked. The only escape from floating is `prefix+f` (Float toggle) or `ClosePane`.

**`Global` vs `AlwaysAllowed` — do NOT conflate.** `AlwaysAllowed` is a misnomer: the router *blocks* it when floating. `Global` is the only policy that is truly always allowed. Use `Global` for app-level actions with **zero layout impact** that must stay reachable while floating (e.g. `ReloadConfig`). The hot-reload bug (config/style only applied on full restart, not on `prefix+Shift+r`, whenever a floating pane was active) was exactly `ReloadConfig` being mis-classified as `AlwaysAllowed` — fixed by moving it to `Global`.

**Interaction sources:** `Keyboard`, `MouseContent`, `MouseLeftSidebar`, `Provider` (future: `MouseRightSidebar`, `MouseTopMenu`, `MouseStatusBar`, `Rpc`). Source matters for `SourceDependent` actions and for future chrome sources that may allow `AlwaysAllowed` actions even while floating.

**Adding a new action — policy step (in addition to [Creating Custom Actions](#creating-custom-actions) above):**

1. Classify the variant in `action_policy()` under the right policy arm — choose carefully using the table above. When in doubt, ask: "should this work while a floating pane is active?" → if yes and it has no layout impact, `Global`; if yes and it's pane-local, `FocusedPaneLocal`; if no, `TiledOnly`/`WorkspaceLevel`/`AlwaysAllowed`.
2. If you introduce a **new `ActionPolicy` variant**, handle it in the exhaustive `match policy` in `route_action()`.
3. Add a spot-check assertion (`assert_eq!(action_policy(&WmAction::X), ActionPolicy::Y)`) and routing tests (tiled allows it, floating blocks/allows it as appropriate).


The intent-routing roadmap (Phase B/C) is tracked in the planner.

---

## Open a managed pane

`open_pane` uses the widget factory named by `factory`. Supply `args` as a typed property map
in an `Intent`, or a JSON object in an RPC line or keybinding. Omit it to use the factory's
defaults. Set `float=true` to use the default floating placement. The optional `placement`
map selects a workspace, column and insertion index, or positions the new column beside an
existing tiled pane.

Call this server-side action from keybindings, RPC, plugins or extensions. It is hidden from the
Command Palette's action list. Register a named action for a specific kind of content to offer it
in the palette. The widget factory validates its input before the pane is created.
See [Opening a managed pane](widgets.md#opening-a-managed-pane) for examples.

Use `factory=terminal.view` for a shell owned by the pane. Its optional text input `cwd` follows
the usual terminal path rules and defaults to the asking pane's working directory.
`split_horizontal` (normally `prefix+Enter`) opens this same factory at the default placement.

## Planned `spawn_pane` action contract

> ⚠️ **`spawn_pane` DOES NOT EXIST.** Nothing below this line is implemented — not the action, not
> `float_active_at`, not the `program` / `argv` / `width` / `height` arguments, and not the
> `browser` or `nvim_gui` pane kinds. A binding to an unknown action is not an error: it simply
> never fires, so copying one of these produces a key that silently does nothing.
>
> For registered widget content, use [`open_pane`](#open-a-managed-pane). For shell commands, use **`spawn_command`** (`command`, `kind`, `float`, `close_pane`,
> `keep_on_error`, `keep_on_success`, `cwd`) and **`[[keys.command]]`** — see
> [Keybindings that carry arguments](keybindings.md#2-a-key-that-carries-arguments--keysbind). This section is
> kept as the agreed design for the sized, multi-kind spawn.

The agreed future-ready action model is `spawn_pane`, designed for multiple pane kinds:

- `terminal`
- `browser`
- `nvim_gui`
- temporary/mock fallback while a backend is not implemented

Examples:

```toml
# Terminal-like pane, tiled
[[keys.bind]]
keys = "prefix+g"
action = "spawn_pane"
args = { kind = "terminal", program = "lazygit", argv = [] }

# Terminal-like pane, floating, centered, 800x400 px (a TOML number is pixels)
[[keys.bind]]
keys = "prefix+Shift+t"
action = "spawn_pane"
args = { kind = "terminal", program = "btm", argv = [], float = true, width = 800, height = 400 }

# Terminal-like pane, floating, centered, 800px x 400px with explicit px suffix
[[keys.bind]]
keys = "prefix+Shift+y"
action = "spawn_pane"
args = { kind = "terminal", program = "htop", argv = [], float = true, width = "800px", height = "400px" }

# Terminal-like pane, floating, centered, 80% of content area
[[keys.bind]]
keys = "prefix+Shift+v"
action = "spawn_pane"
args = { kind = "terminal", program = "nvim", argv = ["."], float = true, width = "80%", height = "80%" }

# Future browser pane
[[keys.bind]]
keys = "prefix+Shift+b"
action = "spawn_pane"
args = { kind = "browser", float = true, width = 1200, height = 800 }

# Future nvim GUI pane
[[keys.bind]]
keys = "prefix+Shift+n"
action = "spawn_pane"
args = { kind = "nvim_gui", float = true, width = 1000, height = 700 }

# Float the active pane using explicit geometry
[[keys.bind]]
keys = "prefix+Shift+f"
action = "float_active_at"
args = { width = "95%", height = "95%" }

# Zoom toggle on a normal binding
[[keys.bind]]
keys = "prefix+z"
action = "zoom_column"

# Same spawn ideas inside a mode
[[keys.mode]]
name = "spawn"
trigger = "prefix+s"
sticky = true

[[keys.mode.bindings]]
action = "spawn_pane"
keys = "g"
args = { kind = "terminal", program = "lazygit", argv = [] }

[[keys.mode.bindings]]
action = "spawn_pane"
keys = "n"
args = { kind = "terminal", program = "nvim", argv = ["."], float = true, width = "80%", height = "80%" }

[[keys.mode.bindings]]
action = "zoom_column"
keys = "z"
```

### Rules the planned contract keeps

- **Both** normal keybindings and mode bindings should support parameterized actions.
- Size parsing contract:
  - `800` → `800px`
  - `800px` → explicit pixels
  - `80%` → percentage of available content area
- Floating spawns should open **centered by default** when no `x/y` are provided.
- `spawn_pane` should be **future-ready by kind**:
  - `terminal`
  - `browser`
  - `nvim_gui`
  - temporary/mock fallback when a real backend is not implemented yet
- For terminal-like panes, use structured command fields:
  - `program = "nvim"`
  - `argv = ["."]`
  instead of shell-only strings.

## Float / unfloat contract

The agreed behavior for float toggling is:

- `prefix+f` remains the float/unfloat toggle
- if a pane was originally tiled, unfloat restores it to its original tiled position
- if a pane was spawned directly as floating with no original tiled slot, unfloat should place it into a **new column**
- `prefix+z` is reserved for **column zoom toggle**
