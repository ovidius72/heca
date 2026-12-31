# Building a component — the recipe

How to put something on screen in heca: which widget to reach for, where a component lives, how it
is split, sized and tested. The model it serves — components with `render()`, `AppStore`, actions by
name — is [`ui-model.md`](ui-model.md); where this page and that one disagree, `ui-model.md` wins,
and the difference is reported. The widget catalog is [`widgets.md`](widgets.md); arranging parts
is [`layout.md`](layout.md).


## ⭐ THE SYNTAX — every widget and component is written like this (today's code)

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
need cannot be written in this shape, the library is missing a builder — propose it ([⭐⭐ RULE
ZERO](widget-architecture.md#8--rule-zero--a-capability-is-one-builder-on-the-widget)); never work around it. Real examples: [`layout.md` § The one rule](layout.md),
[`widgets.md` → Grid](widgets.md#grid).


**Automatic checks.** `scripts/syntax-check.py` checks [D20 on whole changed files](development.md#component-folders).
On added lines it also catches a child found by position, a style or size written by hand
and a value read once where it must be followed.
**`scripts/syntax-check.py --rules` prints every rule, what it catches and how to fix it**, from the
same list the check runs, so the list is never out of date. It runs first in
`./scripts/lint-changed.sh` and on every pull request in CI. **Every agent runs it before reporting
work as done**, in the folder it works in (a worktree, not the main checkout):
`./scripts/lint-changed.sh syntax`, and fixes what it finds first. Line rules have individual
scopes. A deliberate exception to a line rule says why with `// syntax-ok: <reason>` on the
line or in the comment just above it. A reason may take several lines, with no code between
the reason and the line it excuses; a rule that sees a whole call takes a reason on any line of
that call. The checker
does not see everything — a value copied by hand into a signal, say —
so the rule above still stands; the check only makes sure the visible breaks never reach review. **A new or
renamed API arrives with the rules that stop its wrong use**, in the same piece of work: the check
recognises names, so it only keeps up if it grows with the code.

For a reusable component, put that expression in its `View::render`; the library calls it.
See [How to write a component](#how-to-write-a-component).

## ⭐ THE EVENTS — one way to listen, everywhere

A state change is heard with one line, the same in heca's own components, in an extension and in a
plugin (WASM included):

```rust
cx.on("pane.cwd.changed", |ev| …)        // a component or provider, in a window
rooms.on("session.changed", |rooms, cx, ev| …)   // an extension's service, on the server
// a plugin: the same on("name", …) through the event bridge (F003/T79)
```

`"*"` listens for every event. Names are dotted (`pane.status.changed`, `session.changed`). Where
changes are rare and a listener wants them together, one event carries a `kind` saying what happened
(`session.changed`: `created` · `renamed` · `terminated` · `restarted` · `deleted`) and the data a
listener needs. Each event is raised from ONE place, and the scripts' stream (`heca rpc --events`)
carries the same event. **Never** a signal, a polling loop, a dedicated trait method or a
per-consumer callback in its place; a change nobody can listen to is not done. (Project decision
f639e662; the contract is P054(F006)'s "Pane runtime state", section 0.1.)

### Listening to named window events

The component subscribes in **its own** `on_mount`. One `cx.on` call takes one filter and
returns one `ChromeSubscription`. All three forms use the same window event bus:

| Filter | Deliver to the callback |
| --- | --- |
| `cx.on("session.changed", handler)` | Each `session.changed` emission |
| `cx.on(["session.changed", "pane.status.changed"], handler)` | Each emission matching **any** name in the array |
| `cx.on("*", handler)` | Every event published on this window's bus |

For example, inside the component's `#[lifecycle] impl`:

```rust
fn on_mount(&self, cx: &MountCx) -> ChromeSubscription {
    cx.on(["session.changed", "pane.status.changed"], |event| {
        println!("{}", event.name());
    })
}
```

The callback receives the event that actually happened, **once per matching emission**.
Listing a name twice does not double delivery; emitting that event twice does deliver twice,
even if the displayed value stays the same. Return the subscription from `on_mount`: hiding
the instance keeps it listening; removing it releases the whole subscription after `on_unmount`.
The parent only places the component. This listens to **published events**, not to changes of
an arbitrary live prop. To act on the latter, use
[`cx.effect(&self.file, Initial::Run, handler)`](lifecycle.md#reacting-to-a-value-while-mounted)
in the owner's `on_mount`; to display it, pass it straight to the widget.

[`component.parent.changed`](lifecycle.md#a-move-keeps-the-component) reports a transfer of a
mounted instance, with its previous and current direct parents. Listen via this same `cx.on`.
A callback can drop a subscription and install another, for example to stop listening to the
old parent. The new listener starts with the next emission. Events raised by a callback are
delivered in order after the current emission finishes.

## The steps, every time

The same steps heca-pro follows (its AGENTS.md, "How to build a component"). In order, every time:

1. **Draw it first as grid areas** — the parts and where they sit, like CSS `grid-template-areas`.
   A room member:

   ```text
   status  handle   program
   .       details  details
   ```

2. **Build it with `Grid`** when it has more than one part, **`Flex`** for a row or column of like
   things. Each part says its own area (`.area("handle")`); columns are tracks (`"auto 1fr auto"`).

   ```rust
   Grid::new()
       .template_column("auto 1fr auto")
       .template_area(["status handle program", ". details details"])
       .gap(Spacing::S1)
       .child(dot.area("status"))
       .child(name.area("handle"))
       .child(program.area("program"))
       .child(details.area("details"))
   ```

3. **The parts are the small widgets**: `Label`, `Icon`, `StatusDot`, `Badge`, `Button`, `Input`.
   **Never use a ready-made composite as the layout** because it happens to show text — `ItemGroup`,
   `Tag`, `Card`, `Select` are complete widgets with their own look. Use one only when it is exactly
   the thing in the design, and say why.
4. **Nothing written by hand.** Text size is a variant (`WidgetSize::Caption`), space is a theme step
   (`Spacing::S1`), colour comes from the theme. No background, alpha, radius, padding or pixel number
   at the call site. A look two places need (the pane card) is a variant or builder in
   `heca-grid-ui`, never a copy.
5. **Look like the closest existing surface** and reuse its pieces — the workspaces dock for a dock
   (`DockFrame` per group, `Badge` count), its pane row for a row.
6. **See it running before calling it done.** A green test proves the words, not the look.

## Widget or component — where a thing lives, and how it is built

**Widget** — `heca-grid-ui`. Primitive, generic, self-contained, complete on its own: `Input`,
`Label`, `Item`, `Row`, `ItemGroup`, `ScrollRegion`, `Choice`, `Button`, `Icon`, `KeyHint`. Put it in
a tree and it works, with **no host wiring**. A UI library also ships composed ones — `Dialog`,
`Select`, `ContextMenu`, `CommandPalette` — so the test is capability, not size:
**if it can be built inside grid-ui, it belongs in grid-ui.**

**Component** — a composition of widgets that **also binds an app concept**: an `Intent`, an action
**name**, a drag id, a chrome signal, a row's `key`. That binding is the *only* thing
that justifies leaving the library. A composition that binds none of them is a widget in the wrong
crate — move it down, don't keep it up here.

**Where a component lives — beside the surface that uses it**:

```
heca/src/chrome/<group>/<surface>/  ← the surface's own components, one folder each
├── mod.rs                surface controller and module declarations
├── model.rs              the surface's data, reduced from the session
└── <thing>_row/mod.rs    the component's type and its render impl
```

**`chrome/` is grouped by job, and nothing sits loose in it but `mod.rs`.** A new file goes in the
group whose job it does: `bars/` (the top and bottom bars), `docks/` (placing and running docks), `input/` (a gesture becoming an
action), `panes/` (what is drawn for the session), `surfaces/` (what is drawn over the panes),
`window/` (the window tree, scene and theme), `state/` (the shared chrome state), `hint/` (pick
letters). [UI Model §3.9](ui-model.md#39-where-a-component-lives) requires `<name>/mod.rs`
for every widget, component and tree builder. Keep private helpers beside it. Give a nested
component its own subfolder.

It moves up to **`heca/src/components/`** the day a **second** surface needs it —
DRY applied when the duplication is real, not when it is predicted. Until something is shared, a
global folder only puts distance between a component and its only caller.

**How to actually build one is the recipe below** — the recipe, with the exposé worked through it.

**A surface is components, never one function that draws a picture.** Each takes properties and
named intents and handles input on its own widgets. **Never
`&AppState`**: it needs a window, so a component that takes it is a component nobody can test.

⚠️ **Sizes are SHARES, never computed pixels.** The moment a composition multiplies model numbers by
a scale of its own it has taken over the layout engine's job — and then it owns every term: the
window, the overlay margin, the panel padding, the gaps, the row count, each row's height, the scroll
centring. Miss one and everything is wrong by exactly that term. The exposé did this and took **seven
attempts, six of them wrong, each missing a different term** — and since nothing was a component,
nothing had a headless test, so the only way to see any of it was to photograph the running app.
Express it as `Length::Percent` of a shared denominator and `grow` weights, and taffy answers it exactly
at every window size. (`grow` alone always fills its container — that is what flex-grow *means*, so
"a share of the widest sibling" is a percentage, not a grow weight.)

### How composition works in each place — this is the part that gets guessed wrong

- **Inside grid-ui: real children, in Rust.** Every widget owns `Base.children`, and the framework
  walks them — `LayoutEngine` lays out, paint recurses, events capture/bubble. `Dialog` is built this
  way; `Select` and `Tabs` were refactored onto composed `Choice` children. So a composed widget is
  `Flex::column().child(Input::new()).child(ScrollRegion::new()…)` — **nothing is hand-painted, and
  `ViewNode` is neither needed nor available**: `heca-view-realize` depends on `heca-grid-ui`, so the
  reverse is a dependency cycle.
- **`ViewNode` is for describing a tree as DATA** — plugins, config, RPC — and `realize()` turns it
  into widgets *above* the library. An app-level component may build itself either way: directly from
  widgets, or by describing a `ViewNode` and realizing it. Both are fine; hand-painting is not.

### How to write a component

A component that composes existing widgets needs **properties and a `View` implementation**.
The controller supplies data (fixed or live) and, for behaviour, named `Intent`s. It does not
give the component `AppState`, a registry or a build context. For example, a preview of editable text:

```rust
// preview/mod.rs
use heca_grid_ui::{Component, Label, builders::LiveValue, component::View};

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub struct Preview {
    text: LiveValue<String>,
}

impl View for Preview {
    fn render(&self) -> impl Component {
        Label::new(self.text.clone())
    }
}
```

`#[view]` generates `Preview::new(text)`; `#[optional]` fields get builders instead of required
constructor arguments. `render` returns an owned tree without `Box`, `dyn` or an explicit lifetime.
The label follows the value in place. If the **preview itself** must subscribe while mounted,
put `#[heca_grid_ui::lifecycle]` on an inherent `impl Preview`, not on its label.
**The parent places `Preview`; it neither calls its hooks nor supplies handlers for them.**
See the [lifecycle contract and subscription example](lifecycle.md#ownership-rule-d23). For a lower-level primitive that embeds
`Base`, see [Building a custom widget](widgets.md#building-a-custom-widget).

### How to use one

The component's `mod.rs` **implements** it; its parent's `mod.rs` can **export** it. For a
shared `Preview`, `components/mod.rs` declares `mod preview; pub use preview::Preview;`.
Another surface imports the type and places it like any widget:

```rust
use crate::components::Preview;
use heca_grid_ui::prelude::*;
use heca_reactive::signal;

let text = signal(String::from("Ready"));
Flex::column()
    .child(Input::new().value(text))
    .child(Preview::new(text))
```

No registration or hand-written `render()` call. To offer it to other crates, re-export the
type from `lib.rs` as well. [`FolderLine`](../heca/src/components/folder_line/mod.rs) is a real
example: extensions import `heca::FolderLine`, not its private implementation path.

**The second caller is the move.** When a shape is wanted by a surface that does not own it, that is
the moment it goes to `heca/src/components/` — not a moment earlier, and never by copying it.

## How to structure and build a component — the recipe, with a worked example

The section above says *what* a component is and *where* it lives. This says **how to build one**. It is a
recipe: follow it in order. The worked example throughout is the **exposé**
(`heca/src/chrome/surfaces/expose/`) — the first surface built this way and the one to read
if a rule below is unclear.

**Give each surface a folder.** Build its components in their own subfolders, smallest first.

```text
heca/src/chrome/<group>/<surface>/
├── mod.rs            host wiring — the ONLY file that may touch AppState
├── model.rs          the session reduced to plain data
├── <leaf>_card/mod.rs    the smallest piece
├── <group>_card/mod.rs   … composed of the leaf
├── <row>/mod.rs          … composed of the group
├── <surface>_grid/mod.rs … composed of the rows
└── testing.rs        #[cfg(test)] shared fixtures
```

### 1. Split by what each piece OWNS — never by size

Give every question exactly one owner, and write the owner down. The exposé's split:

| component | owns | owns **nothing** about |
| --- | --- | --- |
| `PaneCard` | what a card *is*: name, cursor/focus state, delete letters, activate | where it goes, how big it is |
| `ColumnCard` | the panes' **vertical** shares | its own width |
| `WorkspaceRow` | the columns' **horizontal** shares, the floats' rects | its own height |
| `ExposeGrid` | the rows' shares of the map, the cursor | anything inside a row |

A wrong answer is then findable in one file. The failure this replaces is a 400-line `map()` that
owned *every* term at once — and was wrong seven times, each time about a different one.

### 2. Properties are fields; construction is `Name::new(required)` plus builders

Use the [Preview example](#how-to-write-a-component). Older surfaces still use struct literals
and `.build()`; that is migration work, not the API to copy for a new `View`.

### 3. Bind behaviour by name

Pass the action a component may send as an `Intent` and attach it to the widget that answers the
gesture. The surface controller owns app-specific state and routing, not a row's properties.

### 4. Only the surface controller reads `AppState`

The surface controller gathers the data and hands properties down. A component's file is also
named `mod.rs`; that does not make it the controller. Its `View` can be mounted in a headless test
without a window or `AppState`.

### 5. The parent places the child

`render(&self) -> impl Component` describes the child's content. The parent can still write
`.child(Preview::new(text).area("preview"))`: it places the mounted component without knowing
which concrete widget `Preview` renders. Neither side boxes the result.

### 6. Sizes are shares; the PARENT sizes the CHILD

`Length::Percent` of one shared denominator, or a `grow` weight. Never a model number times a scale of
your own (see "Sizes are SHARES" above). Two traps, both real:

- **`grow` alone always fills.** That is what flex-grow *means*: it distributes free space. "A share
  of the widest sibling" is a **percentage**, against one denominator chosen at the top.
- **A gap is added OUTSIDE a percentage.** Siblings whose widths are percentages summing to 100%
  overflow by exactly their gaps, so air between them belongs in their **padding** (inside the
  border box). Between `grow` siblings a gap is exact, because grow divides what is left after it.
- The share idiom is `grow(w) + height/width(Px(0.0)) + shrink(1.0)` — CSS `flex: 1 1 0`.

### 7. One headless test per component — plus the box test

Per component: it renders what it was given, and it answers what it binds. For anything sized by
shares, add the test the shares exist for: **lay it out in a box and assert it never exceeds it**,
at several sizes and child counts. In the exposé that is
`the_whole_map_never_exceeds_the_box_it_is_given` — the one assertion that would have caught all
seven failures. Fixtures live in `testing.rs` so each test reads as its assertion, not its setup.

**Then break the thing the test protects, on purpose, and check the test goes red.** Put the bug
back in — change the number, delete the line, return the wrong branch — run the test, see it fail,
then undo it. A test that still passes while the bug is present proves nothing, and you will not
find that out by reading it. Three tests in this codebase passed with their own fix deleted, and one
did not exist until breaking the code showed there was nothing watching it. Copy the file before you
break it; never `git checkout --` a file you have uncommitted work in.

### 8. It moves to `heca/src/components/` on the SECOND caller

A move, never a copy. See "Widget or component" above.

## UI work → use the existing `heca-grid-ui` widgets. They exist. There is a showcase

- **Before building ANY UI**, look at what already exists:
  - **Laying things out:** [`docs/layout.md`](layout.md) — Grid, Flex, Surface, sizes, spaces,
    alignment and shares, in the spellings the builders actually take. **Read it before arranging
    anything with more than one part.**
  - **Widget catalog + recipes:** [`docs/widgets.md`](widgets.md) (every widget + a "Drag and drop" section + patterns).
  - **Layering / overlays / KeyHint visibility:** [`docs/surface-compositor.md`](surface-compositor.md) — the surface-tree model that decides which layers/buttons are interactive, and [`docs/overlay-design.md`](overlay-design.md). **Required reading before adding any layer, surface, overlay/modal, exposé, or a button on a new surface.**
  - **The living reference:** run the showcase — `cargo run -p heca-renderer --example showcase` —
    it exercises **every** widget + chrome recipes. Look at it before hand-rolling anything.
  - Widgets available today (non-exhaustive): `Flex`, `Surface`, `Row`, `Item`, `ItemGroup`,
    `DockFrame`, `MarkerGroup`, `ChromeRegion`, `RailCell`, `KeyHint`, `FocusScope`, `Grid`, `Icon`, `Badge`, `Tag`, `Button`,
    `Label`, `Input` (single- or multi-line), `Line`, `TreeLayout`, `MessageList`, `Resizable`, `Select`, `Choice`, `Tile`, `Avatar`, `Overlay`, `Dialog`, `CommandPalette`, `Toast`, `Tabs`, `Pane`, …
    (There is **no `Modal` widget** — it was deleted; `Overlay` is the base overlay layer
    (blocking = a layer property) and `Dialog` — which composes it — is the confirm/modal widget;
    the app builds one from a `ModalSpec` via `OverlayHost::open_modal`. The app-side `ModalSpec` /
    `ModalResult` / `ModalAction` types and the `Modal` layer *band* are still real.)
- **New UI = a proper, GENERIC, theme-driven `heca-grid-ui` widget** — embed `Base`, impl
  `Component` + builder traits, read **ALL** styling from `Theme` (colors/font/radius/border).
  **NEVER** ad-hoc inline `Flex`/`Surface` with hardcoded sizes/colors in the app. Domain-neutral
  (never name a widget for workspace/column/pane). Full rule: **"Creating new widgets"** below.

### Searching, filtering or ranking a list → `heca_grid_ui::search`. Do NOT write a matcher

- **There is exactly one matcher in this workspace** (`heca-grid-ui/src/search/`) and there must
  stay one. Fuzzy matching, smart-case, ranking by past use and query history all live there; a
  widget **embeds a `SearchModel`** the way anything that needs to scroll nests a `ScrollRegion`.
  Full reference: [`docs/widgets.md` → Search](widgets.md#search--matching-ranking-by-use-and-query-history).
- Four calls, and a consumer implements none of them: `rank` (filter + order), `handle` (the whole
  of history navigation — a widget that walks a history itself has copied it), `query_changed`,
  `record_run`.
- **Never call save.** `SearchStore::revision()` moves on every `record_run` and the host writes
  from `search_state::persist_if_changed`. A consumer that had to remember would eventually forget,
  and nothing would report it.
- **Pass your own scope name** (`"command"` is the palette's). Scopes keep separate histories and
  rankings, and they are keyed in the persisted file — so a new surface is data, not a migration.
- **Draw the highlight with [`Label::marks`](widgets.md#label)**, fed from `Ranked::hits`.
  Painting matched characters by hand is what the palette did for months; it drifts from the cut and
  the reflow the moment either changes.
- The history keys are shared vocabulary — `menu_history_up` / `menu_history_down` in
  `[keys.widgets]`, not one widget's binding.

### FUNDAMENTAL — the styling/layout contract (violating any of these = redo)

- **Don't invent widgets.** Use the library widgets. Never hand-roll UI in the app.
- **Only library-provided values.** No hardcoded size/padding/alpha/color/spacing **anywhere** —
  every value comes from the `Theme` or a widget **variant**. Magic numbers are a bug.
- **The caller only picks a semantic variant; the widget owns its styling.** e.g.
  `IconButton::new(icon).size(WidgetSize::Small)` — the widget derives icon px, padding, cell from
  the theme font internally. Widgets **must expose methods/properties for their variants**.
- **No calculations on size / layout / position / style — not in call sites, not in `paint`.**
  The **parent (`Flex`) handles positioning/layout**; the **widget handles its own styling**. No
  `header_icon_size(font)` / `padding_xy(font*0.5, …)` math at call sites or in rendering.
- **The library is fixed ONLY on a proposal the maintainer reviews and accepts.** If a widget/theme
  lacks a variant, token, or method you need, do **NOT** hand-calculate a workaround and do **NOT**
  change `heca-grid-ui` unilaterally — **propose** the addition (what + why), get the OK, then
  implement. Track pending gaps in the planner.

## Creating new widgets / components (MANDATORY — read before adding ANY UI element)

Any new visual or interactive element belongs in **`heca-grid-ui` as a proper widget** — **never** as ad-hoc inline composition in the app (`heca/src/chrome/`, a provider, …) with hardcoded sizes/colors/alphas. **Plan the widget, build it in `heca-grid-ui`, integrate it into the catalog — then have the app compose it.** It must also follow **[the widget architecture](widget-architecture.md#10-viewnode--composition--the-rule-for-every-widget-change)** — composed content, `ViewNode`-realizable, refactor-toward-composition when touched.

A new widget **MUST**:

- **Be domain-neutral / GENERIC.** `heca-grid-ui` widgets must **never** encode an app domain — never name or couple a widget to `workspace`/`column`/`pane` (nor `docker`/`agent`/`git`). They are generic primitives (frames, groups, rows, rails, marker bars, target hints, regions); the **domain meaning is applied app-side** by the mounted container/provider. The chrome regions (left/right/top/bottom) host *generic containers* — `WorkspacesContainer` today, but also Docker instances, AI agents, git status, notes, plugin-defined containers (see `docs/chrome-and-ui.md`). So a widget built to render the workspace "columns" must be a **generic grouping/marker primitive that ANY container can reuse** — e.g. not `ColumnGroup`, but a generic `MarkerGroup`/`RailGroup` whose left bar + target-hint mean nothing in particular until a container gives them meaning. The existing widgets model this: `DockFrame`/`ItemGroup`/`Row`/`RailCell`/`ChromeRegion`/`KeyHint` are all domain-free. **Read how they are built — and run the live showcase (`cargo run -p heca-renderer --example showcase`, `heca-renderer/examples/showcase/main.rs`) — before adding a new one** (it demonstrates the widgets + chrome recipes to take inspiration from).
- **Embed `Base` and implement `Component`** (+ `StyleExt` if it is a surface, `Parent` if it holds children; the layout builders, `LayoutExt`, are on every widget already). This gives it — for free and uniformly with every other widget — `visible`/`disabled`/`focused`/`focus_visible`, `bounds` (so hit-testing + event dispatch work), `tab_index`, children, `mark_needs_paint`, and the per-frame walk (`FrameWalk`: presence, library motion, children and their wake deadlines). Compositions built from `Flex` and `Surface` already participate in this walk.
- **Read ALL styling from the `Theme` (read at paint via `cx.theme()`) — hardcode nothing.** Colors, font family/size, border width, radius, glow, and transparency come from theme tokens, **not** literal `Color::new(...)` / `with_alpha(28)` / `Length::Px(3.0)` magic numbers in the app. Core project rule (see [keybindings.md → Rules for heca's own keys](keybindings.md#rules-for-hecas-own-keys-for-developers): nothing colour-, style- or theme-related is defined in code): widgets must respond to `config.toml`, runtime theme reload (`prefix+Shift+r`), font changes, and the `[appearance]` transparency settings.
- **Drive state styling from the theme**: active/inactive border + color, border width, radius, hover/press/focus — all from theme tokens, so behaviour is consistent across the library.
- **Be planned + integrated**: export in `widgets/mod.rs`, add to the catalog in [`widgets.md`](widgets.md), and add unit tests. No one-off escape hatches bolted on under deadline — if a variant is needed, design it as a proper, documented, theme-driven widget option.

### Documentation is MANDATORY — update **both**, in the same change

Whenever you fix, create, update, or extend a widget **or the declarative UI model** (`ViewNode`,
props, `Intent`s), you MUST update **both** of these (not one or the other):

1. **Rustdoc — mandatory and complete.** Full in-code doc comments on the type / fields / methods.
   This is the authoritative in-code reference; **never reduce it to a bare pointer.**
2. **`docs/widgets.md` — supplementary human documentation.** The reader-friendly catalog entry.

**Both must be EXHAUSTIVE, and both must carry CODE EXAMPLES for BOTH audiences.** A widget's entry
is incomplete — and the task is not done — unless it documents:

- **every** builder / property / event / signal accessor it exposes (not a subset, not "the main
  ones"), what each does, and its default;
- a **runnable native example** — the Rust builder API (`Button::destructive("Delete").icon(Glyph::Trash)`);
- a **runnable declarative example** — the `ViewNode` form a plugin/RPC would author (`WidgetId`
  - props + `children` + `Intent`s), including which props `realize` reads and any **precedence**
  rules (e.g. a Button's `children` win over its `text`/`icon` sugar);
- how to **compose/extend** it (what may go inside it, and what the widget owns vs. what the caller
  provides).

Keep the two in sync (cross-reference them). This is in addition to the showcase-demo requirement
above. A widget landed with thin docs, or documented for only one audience, is unfinished work.

The app side (`heca/src/chrome/`, the providers) must **only compose existing widgets and project app state into them** — it must not invent visual primitives or hardcode styling inline.

**Why this is non-negotiable (a real mistake, and it shipped):** the sidebar column "marker bar" + pane cards were built as inline `Flex`/`Surface` composition in the app's chrome with hardcoded widths/alphas/colors (e.g. `Surface::new().width(Length::Px(3.0))…with_alpha(90)`, `theme.accent.with_alpha(28)`). Result: they do **not** inherit `Base` props, do **not** read font/theme/colors from config, **ignore** the `[appearance]` transparency, and have **no** consistent active/inactive border/width/radius — silently breaking theming, font changes, and transparency, and bloating the codebase with un-reusable, untested one-offs. Always build the widget properly in `heca-grid-ui` instead. The ad-hoc `.frameless()` added to `DockFrame` is the kind of unplanned escape-hatch to avoid; widget options must be deliberate + theme-driven.

## Using the widgets

**Live showcase: [`heca-renderer/examples/showcase/main.rs`](../heca-renderer/examples/showcase/main.rs)** — run `cargo run -p heca-renderer --example showcase`. It exercises **every** widget (and chrome recipes: the EXPLORER `DockFrame`→`ItemGroup` tree, PANES cards, the `ChromeRegion` sidebar shell, `RailCell`/`KeyHint` rail, command palette, toasts) with real interaction. **Always look at the showcase first** — both to see how to *use* a widget and to take inspiration / copy patterns when building a new one. **Full per-widget API reference + examples: [`docs/widgets.md`](widgets.md)** — read it before using the library. **Every space, size, radius, line width and text size a widget uses is a named step: [`docs/design-system.md`](design-system.md)** lists them all — widget code names a step, never a number. Quick orientation:

- Import via `use heca_grid_ui::prelude::*;` (widgets, builder traits, `Theme`, `Color`, events) and live values from `heca_reactive` (`signal`, `Signal`, `SignalGet`, `SignalUpdate`).
- A native program calls `heca::Root::new(title).render(App::new())`. Its views compose the tree;
  the window runtime handles input, measurement, painting and frame scheduling.
- Every widget gets the **`LayoutExt`** builders (such as `.width/.height/.padding/.gap/.grow`).
  Implement **`StyleExt`** for a styled surface and **`Parent`** for a widget that exposes `.child`.
- **A value the user changes is the caller's** (React's controlled and uncontrolled values): `.value(signal)` is shared both ways, `.value(fixed)` is shown as given, `.default_value(v)` is where the widget starts before keeping its own, and `.on_change(|v| …)` hears the user's change with the typed value (`Toggle`/`Checkbox` a `bool`, `Input` a `String`, `Select`/`Tabs` the chosen option, `ScrollBar` an `f32`). See [Controlled and uncontrolled values](widgets.md#controlled-and-uncontrolled-values). Buttons use `.on_click(|_| …)`.
- **`Base.disabled`** (dim+inert+unfocusable) and **`Base.tab_index`** are common to all widgets. Focus via one `FocusManager` (Tab/Shift+Tab, click-focus); every event goes in through `heca_grid_ui::dispatch`. Time (animations, timers) is the library's: a widget writes no per-frame code.

**Catalog (implemented):** layout `Flex`, `Surface`, `Card`, `Panel` (titled section), `Row` (clickable/selectable; `RowVariant::List` is a list's row), `ItemGroup`, `Grid`, `DockFrame`, `ChromeRegion`, `ScrollRegion`, `List` (a long list that builds only what is on screen, with a keyboard selection: `List::new(items).render_item(..).selected(..).on_choose(..)`); wrappers `KeyHint` (pick keycap), `FocusScope` (a whole area's keyboard focus: gates its subtree's keys + draws the ring), `Visibility`; text `Label`; interactive `Button` (6 variants × 3 sizes), `Toggle`, `Checkbox` (optional clickable label), `Input` (full keyboard/selection model), `Tabs`, `Select`; overlays `Overlay` (base layer; blocking = a layer property), `Dialog`, `CommandPalette`, `ContextMenu`, `Tooltip`, `ToastStack`; display `Badge`, `Tag`, `Keycap`, `StatusDot`, `Separator`, `Spinner`, `Alert`, `ProgressBar`, `Gauge`. Foundations: `Base`, `Component`, `Theme`/`Intensity`, `Color`, `GridKey`/`Modifiers`/`Event`, `FocusManager`, `FlashHandle`, `Scene`/`DrawCommand`/`PaintCx`, and **`animation/`** — how a surface arrives and leaves: the `Animate` TRAIT (the extension point), the `Animation` vocabulary a caller NAMES (`Animation::Fade` / `ZoomFade` / `Animation::of(mine)`), `AnimationFrame`, `Presence` (an OPTIONAL animation plus the open/leave rules), and `Fade`/`Zoom`/`Sequence`/`ZoomFade` one per file. `Overlay::animation(Animation)` is the one builder, native and declarative alike; what opens a surface is one builder on every surface, `.open(signal | "action.name")` (docs/widgets.md → *Opening and closing a surface*); the commands are `show()`/`close()`/`toggle()`, and a mounted surface is driven by its host (`LayerRegistry::show` → `root.show()`), never by itself.

## Gotchas

- **Format with `cargo fmt`** (scoped: `cargo fmt -p <crate>`; check with `./scripts/lint-changed.sh fmt`).
  The style is `rustfmt.toml`, for the toolchain `rust-toolchain.toml` pins, and CI fails on a file
  formatted any other way. Never hand-format to taste.
- **Renderer text API**: `TextRenderer::queue_text(text, x, y, size, color)` positions at a top-left point (used across the app); `queue_text_in_box(text, x, y, w, h, size, color, bold, align)` centers within a box (used by the grid scene). Don't conflate them.
- **Never hard-code font family/size** — read them from the dedicated `[font]` config (`state.font_config.family.ui_normal()` / `state.font_config.size.ui`), not the color `Theme` (fonts are system-local, not theme-portable — see `compositor-04c`). `normal` is optional: omitting it falls back to the surface-correct embedded font (`ui_normal()` → Geist Mono, `terminal_normal()` → Maple Mono Normal NF).
