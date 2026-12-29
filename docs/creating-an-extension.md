# Creating an extension — start from the starter kit

*A step-by-step guide. The reference for every door an extension has is
[extending-heca.md](extending-heca.md); how state works is [state.md](state.md); every widget and its
properties is [widgets.md](widgets.md).*

An **extension** is a Rust program built on heca: it says who it is, adds what it wants through the
doors heca already has, and renders `WorkspaceApp` through the same native root as plain heca. heca-pro is one. Nothing
an extension adds is special: heca's own docks, bars and overlays are added the same way.

## 1. Copy the starter kit

The folder [`examples/extension-starter/`](../examples/extension-starter/) is a working extension that
adds one thing of each kind. Copy it into your own repository and rename it:

```text
my-extension/
├── Cargo.toml                       heca from git, at a pinned commit
├── config/
│   ├── config.default.toml          your settings' defaults
│   └── keybindings.default.toml     your keys' defaults
└── src/
    ├── main.rs                      who it is, and the order things are registered
    ├── actions.rs                   what can be done, by name
    ├── dock/mod.rs                  a dock in a sidebar
    ├── bar/
    │   ├── mod.rs                   registers the bar items
    │   ├── greeting/mod.rs          the top bar item
    │   └── panel_button/mod.rs      the bottom bar item
    ├── overlay/mod.rs               a surface over the window
    └── panes.rs                     a button, a chip and a line on every pane
```

In `Cargo.toml`, replace the `path = "../../heca"` dependencies with heca from git at a pinned commit
(the lines are in the file as comments). Pin a commit, never a branch: heca removes old names in the
same change that renames them, and you move to a new commit when you are ready.

Run it with `cargo run`. Inside heca's own repository it is `cargo run -p heca-extension-starter`.

## 2. Say who it is

```rust
let starter = heca::extension("starter");
let root = heca::Root::new("Starter").config(heca::RootConfig::new().extension_defaults(
    &starter,
    include_str!("../config/config.default.toml"),
    include_str!("../config/keybindings.default.toml"),
));
```

- The name (`starter`) prefixes everything it registers: `starter.toggle_panel`, `starter.panel`,
  `starter.notes`. Pick one that is yours.
- Its defaults sit between heca's defaults and the user's own `config.toml` / `keybindings.toml`,
  so the user changes your keys and settings the same way as heca's (`heca --show-keys` lists them).
- Register contributions **before** `root.render(heca::WorkspaceApp::new())`: they are queued and applied as heca starts.

## 3. Where things go

```mermaid
flowchart TB
    subgraph Window["the heca window"]
        top["top bar — bars('bar.top').start / center / end"]
        subgraph Middle[" "]
            left["left sidebar<br/>regions('sidebar.left').append(dock)"]
            panes["panes — pane_button / pane_chip on every pane header"]
            right["right sidebar<br/>regions('sidebar.right').append(dock)"]
        end
        bottom["bottom bar — bars('bar.bottom').start / center / end"]
    end
    over["overlay over everything<br/>ext.layer('panel').view(..), opened by name"]
    act["actions by name — palette, keys, buttons, scripts<br/>ext.action('toggle_panel').run(..)"]
    act --> over
    left --- card["sidebar card of each pane — pane_line"]
```

| to add | call | file in the kit |
|---|---|---|
| an action | `starter.action("toggle_panel").label(..).run(\|cx, args\| ..)` | `actions.rs` |
| a default key for it | `"starter.toggle_panel" = "prefix+Shift+s"` in `keybindings.default.toml` | `config/` |
| a dock in a sidebar | `regions("sidebar.left").append(\|\| Notes::new(..))` — a `Provider` | [`dock/mod.rs`][dock] |
| the same dock in the other sidebar | a second `Notes::new(..)` with its own id | [`dock/mod.rs`][dock] |
| a bar item | `bars("bar.top").end(\|\| Greeting)` — a `BarItem` (`start` / `center` / `end`) | [`bar/mod.rs`](../examples/extension-starter/src/bar/mod.rs) |
| an overlay | `starter.layer("panel").view(\|cx\| Overlay::new()..)`, opened with `toggle_layer name=starter.panel` | [`overlay/mod.rs`](../examples/extension-starter/src/overlay/mod.rs) |
| a letter in the `prefix+/` picker | `.on_press(Intent::new("starter.toggle_panel"))` on any widget | [`dock/mod.rs`][dock] |
| a button on every pane header | `starter.pane_button("toggle_panel")` — icon, words and tooltip from the action | `panes.rs` |
| a chip in every pane title | `starter.pane_chip("folder", \|facts\| ..)` | `panes.rs` |
| a line on every pane's sidebar card | `starter.pane_line("folder", \|facts\| ..)` | `panes.rs` |
| a terminal of its own | `starter.terminal("shell").title(..).header(true)` — the same shell each time | [`dock/mod.rs`][dock] |
| listen for a change | `ctx.on("pane.cwd.changed", \|ev\| ..)` — THE EVENTS | [`dock/mod.rs`][dock] |
| something that runs inside the server | `starter.service("name", factory)` | see [A service inside the server](extending-heca.md#a-service-inside-the-server) |

[dock]: ../examples/extension-starter/src/dock/mod.rs

Follow [D20](ui-model.md#39-where-a-component-lives) for new items. Each gets its own folder,
as in [Greeting](../examples/extension-starter/src/bar/greeting/mod.rs) and
[PanelButton](../examples/extension-starter/src/bar/panel_button/mod.rs).

Where a dock or a bar item ends up is **the user's** choice (`[[docks]]`, `[[bar_items]]` in
`config.toml`); the lines in your code are only the default.

## 4. Build the UI the heca way

Everything you build is written the way heca writes its own — read
[THE SYNTAX](components.md) before the first line:

```rust
Grid::new()
    .template_row("auto auto 1fr")        // more than one part: a Grid with a track template
    .gap(Spacing::S2)                     // a step of the spacing scale, never a number
    .child(Label::new("Hello from the starter"))
    .child(
        Button::from("Open the panel")
            .on_press(Intent::new("starter.toggle_panel")),                     // click and keyboard
    )
    .child(starter.terminal("shell").title("Starter shell").header(true))
```

- Never a number for a space or a size: name a step (`Spacing::S2`, `"2"`), so a theme retunes it.
- Never find a child by position, never rebuild a widget to change one property: give it a value
  that changes and it follows by itself.
- Change state only through actions by name; read it as live values ([state.md](state.md)).
- Search [widgets.md](widgets.md) before building anything: what you need usually exists, with its
  constructors and properties listed under its name.

## 5. Check it

- `cargo clippy -- -D warnings` and your tests.
- Open heca, press `prefix+Shift+s`: the overlay opens; `Escape` closes it.
- The dock appears in both sidebars; `prefix+/` shows a letter on its button.
- The top bar ends with "starter"; the bottom bar starts with "Panel".

## 6. When heca changes

heca removes an old name in the same change that renames it, and says which names went. Before
moving your pin to a newer commit, read what changed and fix your code in one go; heca-pro keeps its
own list in `docs/heca-ui-model-migration.md` as an example of how.
