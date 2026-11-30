# heca — Agent Guide

> Everything an AI coding agent needs to work effectively on the heca project.

---

## CODING STANDARD AND PRINCIPLES TO FOLLOW WHEN WRITING CODE

Code reusability and splitting principles guide how you break software into small, independent pieces. The core goal is to write modular logic that is easy to maintain, test, and reuse without creating messy dependencies.Core Code Reusability PrinciplesDRY (Don't Repeat Yourself): Keep a single source of truth for every piece of knowledge or logic. Avoid copying and pasting identical code blocks.The Rule of Three: Wait until you repeat a piece of code three times before you try to abstract it. Premature abstraction adds unwanted complexity.Composition over Inheritance: Build complex behavior by combining small, distinct objects or functions rather than creating deep class hierarchies.Code Splitting and Modularity PrinciplesSingle Responsibility Principle (SRP): Give each function, class, or module one clear job so it has only one reason to change.Separation of Concerns: Divide your program into distinct layers, such as user interface, business logic, and data storage.Interface Segregation: Create small, targeted interfaces so that components only depend on the specific methods they actually use.Strategies for Effective SplittingSplit Action from Context: Separate core operations from connection states, parameters, or environment configurations.Split Action from State: Separate functions that modify data states from functions that only read or use the state.Keep Boundaries Clear: Ensure modules communicate through well-defined inputs and outputs rather than sharing global variables.

## ⛔ STOP — read this before writing code (the mistakes that get work rejected)

These are made over and over. **Violating any = redo.**

### ⭐ THE SYNTAX — every widget and component is written like this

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
ZERO); never work around it. Real examples: [`docs/layout.md` § The one rule](docs/layout.md),
[`docs/widgets.md` → Grid](docs/widgets.md#grid).


**Checked by a machine, on the lines you add.** `scripts/syntax-check.py` reads the lines a branch
adds (old code never blocks a new change) and fails on what it can see: a child found by position,
another widget's style written by hand, an effect wiring one value into another, a size written as
a number (zero excepted), a colour written by hand. It runs first in `./scripts/lint-changed.sh`,
on every pull request in CI, and when an agent's turn ends (`.claude/hooks/syntax-stop.sh`: the turn
does not end until the lines are fixed). Tests, the theme and the library's own machinery (builders,
layout, reactive, scene, style) are not checked. A deliberate exception says why, on the line:
`// syntax-ok: <reason>`. It does not see everything — a value copied by hand into a signal, say —
so the rule above still stands; the check only makes sure the visible breaks never reach review.
### ⭐ THE EVENTS — one way to listen, everywhere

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

### ⭐ HOW TO BUILD A COMPONENT — the steps, every time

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
       .gap(Spacing::Xs)
       .child([dot.area("status"), name.area("handle"), program.area("program"), details.area("details")])
   ```

3. **The parts are the small widgets**: `Label`, `Icon`, `StatusDot`, `Badge`, `Button`, `Input`.
   **Never use a ready-made composite as the layout** because it happens to show text — `ItemGroup`,
   `Tag`, `Card`, `Select` are complete widgets with their own look. Use one only when it is exactly
   the thing in the design, and say why.
4. **Nothing written by hand.** Text size is a variant (`WidgetSize::Caption`), space is a theme step
   (`Spacing::Xs`), colour comes from the theme. No background, alpha, radius, padding or pixel number
   at the call site. A look two places need (the pane card) is a variant or builder in
   `heca-grid-ui`, never a copy.
5. **Look like the closest existing surface** and reuse its pieces — the workspaces dock for a dock
   (`DockFrame` per group, `Badge` count), its pane row for a row.
6. **See it running before calling it done.** A green test proves the words, not the look.

### ⭐ heca-pro builds on heca — keep its API compatible, and it follows the same syntax

heca-pro (the commercial edition, a separate repository) is built on top of heca through what
feature F012 "Ready for heca-pro" delivered: heca as a library and its extension entry point, the
server/client split and its wire protocol, sessions, the RPC line format, extension services and
the widgets.

- **That surface stays compatible.** A change that would break heca-pro's code or its connection to
  a heca server — renaming or removing a public type, function or builder, changing an RPC line, a
  wire message or an event's shape — is not made silently. Add the new form beside the old one, say
  which is deprecated, and agree the removal with Antonio and heca-pro first.
- **heca-pro follows the same syntax** (above): every widget and component it writes is declarative
  and nested in the same shape, and its own `AGENTS.md` states the same rule.

### 0. THE PRE-FLIGHT — three answers and two rules, BEFORE the first line of code

Not a mindset. Three questions with written answers, in the task or the PR body. No answer = you are
reinventing something, and it will be rejected.

1. **Which existing widget / function / action does this?** Name it. `Item` is a row with a leading
   and a trailing slot. `Row` is the selection shell. `ScrollRegion` owns scrolling and its window.
   `Input` owns text editing and its shortcuts. `Label` owns text. Search `docs/widgets.md` and run
   the showcase — do not go by memory, including your own from earlier in the session.

   **Search all THREE inventories, every time — the catalog is bigger than the library:**
   - **`docs/widgets.md`** — every `heca-grid-ui` widget, with a table of contents. Read the
     entry, not the name: `Tag` is not "a label", it is a **multi-segment chip** (icon + text per
     segment, divider between) — which is exactly a pane's title bar, already used there and in
     the showcase.
   - **`heca/src/components/`** — app-side compositions shared by a second surface
     (`FolderLine`, `PaneName`). Its `mod.rs` carries the widget-vs-component test.
   - **`heca/src/chrome/<group>/<surface>/`** — components still living beside their only surface
     (`surfaces/expose/pane_card.rs`, `providers/workspaces/pane_row.rs`, `panes/pane/shell.rs`). A component is
     born next to its surface and moves up the day a **second** caller wants it.

   **Then compose, the way HTML or React is written** — elements nested in elements, each sizing
   and spacing itself:

   ```
   Flex::row().justify(SpaceBetween)
       .child( Tag …title segments… )
       .child( Flex::row().gap(..) …IconButtons… )
   ```

   A bespoke tree that hand-positions its parts, hand-picks its font, or re-implements what a
   widget already does is the thing this question exists to prevent. **Reaching for the piece you
   already have is not a nicety — it is the difference between one shape and two that drift.**
2. **If none exists — which planner task covers it?** Search the planner (`planner-task-list`,
   grep the phases) for the *pieces*, not just the feature you were asked for. Quote the id. Half of
   what looks unbuilt is already planned, sometimes with the design decided in a task of its own —
   `NfIcon` was planned long before it was built, with the font choice already settled elsewhere.
3. **If neither — it is a proposal, not a commit.** Say what and why, get the OK, then build it. And
   **file it in the planner**, not in a prose list: this file's own "open gaps" section is how
   `Label` truncation stayed open long enough for FOUR separate hand-rolled truncations to be
   written around it. A gap in a doc is never scheduled. A gap in the planner gets done.

   ⛔ **Filing is not yours to decide — ASK FIRST, every time.** Creating a feature, a phase or a
   task puts work on the board and moves what else gets done; that is the maintainer's call, and
   "the planner is where gaps belong" is about *where* agreed work is written down, never a licence
   to write it there yourself. This applies most to the tempting case: a real defect you tripped
   over while doing something else. **Propose it** — what it is, what it costs, what it blocks, and
   which task, phase or feature you think it should become — **and agree it together before
   creating anything.** The same holds for editing a feature's or phase's scope, or for
   re-prioritising anything. What you may do without asking is keep the task you are *already
   working on* honest: its own description, its checklist, its status.

**And two rules that hold whatever those answers were:**

1. **One file, one thing — and the line count is the smoke alarm, not the rule.** A file is what
   someone has to hold in their head to change it safely. **Aim under 400 lines; stay under 800 —
   above 800, stop and agree a split** before adding to it. Those numbers come from this codebase,
   not from taste:
   components written to § 0b-bis land at 150–450 on their own (`chrome/surfaces/expose/` is 149 / 282 /
   327 / 374 / 433, `chrome/panes/pane/` is 39 / 60 / 152 / 200), and every file above 800 here is a file
   doing several jobs — `terminal_render.rs` (1700) interleaves the pane shell with the GPU passes,
   and a chrome file holding host logic and UI composition together is the same defect. Length is
   what makes you look; **the defect is always the second job**, and no line limit catches a
   250-line file that mixes host wiring with a component. This applies to code you are only
   passing through: when you meet an oversized file while fixing something else, **say so and
   agree the split first** — a large file quietly reorganised is a diff nobody can review.
2. ⛔ **THE FIX IS ALWAYS CENTRALIZED. NEVER HARDCODED. ALWAYS COMPOSED AND REUSABLE.**

   This is not a question to weigh up, and there is no "where does this one belong" to decide.
   Centralized is the answer, every time, before the first line. If the centralized version looks
   too big, that is the work — it is not a reason to write the local one.

   **The test is not "did I put it in the library".** It is:

   > **Will any other developer or agent ever have to know this problem exists?**

   If yes, the fix is in the wrong place, however central the file looks. A rule a caller has to
   remember is the bug, even when it is written down once. Code that sits in a library and still
   has to be repeated by the next person who composes something is a call-site fix wearing a
   library's address.

   **The tells you are writing the local version — stop at any one of them:**
   - You are typing the same method, field or block into a **second** type. Three copies is not a
     pattern to extend; it is the framework telling you the capability is missing. **Count them
     before writing the next one** (`grep -rn "<the pattern>" src/`), because the count changes
     what you build.
   - You are reaching for a number, a key, a flag or an id at the place that *consumes* it.
   - The fix works for the thing in front of you and the next widget of a different shape would
     need its own version.
   - You are about to ask permission to change a shared type. Centralizing IS the standing
     decision; asking is a slower way of not doing it. Do it, then say what changed.

   **Then build it once**, composed from what exists — Flex, Grid, Surface, the widgets in
   `docs/widgets.md` — with every size a share and no pixel constants. And a capability must be
   reachable from all three surfaces — the app, a plugin, and RPC — never trapped in the one that
   needed it first. This is ⭐⭐ RULE ZERO stated up front; that section is the full form.

**The tell you are about to fail this**: you are writing `paint`, a measure, a hit-test, a scroll
offset, or an event-forwarding `match` inside a widget or the app. Every one of those is some
existing widget's job. Stop and answer the three questions.

### 0a. ⛔ `key` IS OPTIONAL. A WIDGET NEVER HAS TO BE NAMED

**Never gate a capability on `Base::key` being present**, and never add `.key("…")` at a call site so
that something *else* works. A widget that declares none still has an identity, derived from its
content. Any capability needing to know *which* widget takes the declared key when there is one and
the derived identity when there is not — one function, read by every side.

**Full rule, with the two capabilities that shipped broken this way and the code to copy:**
[`docs/widgets.md` → "`key` is OPTIONAL — never require one, and never gate on one"](docs/widgets.md).
It lives there because it is a rule for **anyone building on the library**, not only for agents.

### 0b. WIDGET vs COMPONENT — where a thing lives, and how it is built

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
heca/src/chrome/<group>/<surface>/  ← the surface's own components, one file each
├── mod.rs                            host wiring (the part that needs `AppState`)
├── model.rs                          the surface's data, reduced from the session
└── <thing>_card.rs, <thing>_row.rs   the components
```

**`chrome/` is grouped by job, and nothing sits loose in it but `mod.rs`.** A new file goes in the
group whose job it does: `docks/` (placing and running docks), `input/` (a gesture becoming an
action), `panes/` (what is drawn for the session), `surfaces/` (what is drawn over the panes),
`window/` (the window tree, scene and theme), `state/` (the shared chrome state), `hint/` (pick
letters). A module with more than one file is a folder with a `mod.rs` — never a `name.rs` beside a
`name/`.

It moves up to **`heca/src/components/`** the day a **second** surface needs it —
DRY applied when the duplication is real, not when it is predicted. Until something is shared, a
global folder only puts distance between a component and its only caller.

**How to actually build one is § 0b-bis below** — the recipe, with the exposé worked through it.

**A surface is components, never one function that draws a picture.** Each takes properties, events
and callbacks and encapsulates its own logic — React's shape, Flutter/SwiftUI's spelling. **Never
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

#### How composition works in each place — this is the part that gets guessed wrong

- **Inside grid-ui: real children, in Rust.** Every widget owns `Base.children`, and the framework
  walks them — `LayoutEngine` lays out, paint recurses, events capture/bubble. `Dialog` is built this
  way; `Select` and `Tabs` were refactored onto composed `Choice` children. So a composed widget is
  `Flex::column().child(Input::new()).child(ScrollRegion::new()…)` — **nothing is hand-painted, and
  `ViewNode` is neither needed nor available**: `heca-view-realize` depends on `heca-grid-ui`, so the
  reverse is a dependency cycle.
- **`ViewNode` is for describing a tree as DATA** — plugins, config, RPC — and `realize()` turns it
  into widgets *above* the library. An app-level component may build itself either way: directly from
  widgets, or by describing a `ViewNode` and realizing it. Both are fine; hand-painting is not.

#### How to write a component

1. **Signature: plain data + the seams it binds.** `Intent` / `ChromeIntentEmitter`, `&mut BuildCx`
   (drag, hints, signals), an action **name**, a theme. **Never `&AppState`** — it needs a window, so
   it cannot exist in a test, and a component that takes it is a component nobody can test. Same
   split that made `route_in_domain`, `cursor_follow` and `resolve_context_for` testable.
2. **Return a `Component`** (`impl Component` / `WidgetModel`) built from library widgets. No `paint`,
   no measure, no hit-test, no scroll offset — those belong to the widget that owns them.
3. **Name the action, never the styling.** The icon comes from `ActionCatalog::icon`, the shortcut
   from `ActionShortcuts`, the tooltip from `action_tooltip`, every colour/size from the `Theme`.
4. **Register host ids through `BuildCx`** — drag ids, hint ids, signals — so they stay monotonic and
   are released with the tree that made them.
5. **One unit test per component**, headless, asserting the built tree or the painted scene — not a
   flag. Pattern: `providers/mod.rs::the_shared_context_carries_nothing_of_one_components_domain`
   (build through `ChromeCtx::for_build`, assert children + what the registries received), or
   `heca-grid-ui/tests/phase_a.rs` (paint into a `Scene`, assert `DrawCommand`s).

#### How to use one

Import it from its surface's module (`crate::chrome::<group>::<surface>`), or from `crate::components` once it
is shared. **Never re-compose the same shape inline** in `chrome/`, a provider, the sidebar or a
plugin — that is how one row shape became unreachable outside the file that drew it. Need a
variation? Add a builder to the component. Copying it is the bug this rule exists to stop.

**The second caller is the move.** When a shape is wanted by a surface that does not own it, that is
the moment it goes to `heca/src/components/` — not a moment earlier, and never by copying it.

### 0b-bis. HOW TO STRUCTURE AND BUILD A COMPONENT — the recipe, with a worked example

§ 0b says *what* a component is and *where* it lives. This says **how to build one**. It is a
recipe: follow it in order. The worked example throughout is the **exposé**
(`heca/src/chrome/surfaces/expose/`) — the first surface built this way and the one to read
if a rule below is unclear.

**A surface is a folder, not a function.** One file per component, smallest first, exactly the way a
React app splits a screen:

```text
heca/src/chrome/<group>/<surface>/
├── mod.rs            host wiring — the ONLY file that may touch AppState
├── model.rs          the session reduced to plain data
├── <leaf>_card.rs    the smallest piece            (expose: pane_card.rs)
├── <group>_card.rs   … composed of the leaf        (expose: column_card.rs)
├── <row>.rs          … composed of the group       (expose: workspace_row.rs)
├── <surface>_grid.rs … composed of the rows        (expose: expose_grid.rs)
└── testing.rs        #[cfg(test)] shared fixtures
```

#### 1. Split by what each piece OWNS — never by size

Give every question exactly one owner, and write the owner down. The exposé's split:

| component | owns | owns **nothing** about |
| --- | --- | --- |
| `PaneCard` | what a card *is*: name, cursor/focus state, delete letters, activate | where it goes, how big it is |
| `ColumnCard` | the panes' **vertical** shares | its own width |
| `WorkspaceRow` | the columns' **horizontal** shares, the floats' rects | its own height |
| `ExposeGrid` | the rows' shares of the map, the cursor | anything inside a row |

A wrong answer is then findable in one file. The failure this replaces is a 400-line `map()` that
owned *every* term at once — and was wrong seven times, each time about a different one.

#### 2. Properties are struct fields; the constructor is a struct literal

```rust
PaneCard { pane_id, name, active, ws_idx, col_idx, next, theme, cb }.build()
```

Flutter/SwiftUI named parameters, in Rust's spelling. **Not** a function of many positional
arguments — `providers/workspaces/pane_card()` is the counter-example at eleven of them, where no
call site can be read without counting.

#### 3. The seams travel as ONE group

Every app concept the surface binds — an `Intent`, an action **name**, a dismissal — goes in a
single struct built once, and every component takes `&` it:

```rust
pub(crate) struct ExposeCallbacks { choose, delete, cursor_to, dismiss, keys }
pub(super) fn callbacks(emit: ChromeIntentEmitter, keys: …) -> ExposeCallbacks
```

That function is what a **test** calls to get the app's edges and nothing else, which is why the
seams must not be threaded one argument at a time.

#### 4. Never `&AppState`, anywhere but `mod.rs`

It needs a window, so a component that takes it is a component nobody can test. `mod.rs` gathers
(`register`) and hands plain data down; everything below it is testable headless. This is the single
rule that decides whether the surface can be checked without the maintainer photographing the app.

#### 5. Return the concrete widget when the parent still has to size it

```rust
impl PaneCard  { fn build(self) -> (Row, GridCell) }      // the parent gives it a share or a rect
impl ColumnCard{ fn build(self) -> (Flex, Vec<GridCell>) }
```

`Box<dyn Component>` has no builders left, so a boxed return forces the child to size itself — which
is how a component starts computing geometry. Box only at the top, where nothing sizes it further.

A component that produces **navigable cells** hands them back beside its widget (`Vec<GridCell>`)
rather than reaching into a registry — see ⭐⭐ RULE ZERO.

#### 6. Sizes are shares; the PARENT sizes the CHILD

`Length::Percent` of one shared denominator, or a `grow` weight. Never a model number times a scale of
your own (§ 0b). Two traps, both real:

- **`grow` alone always fills.** That is what flex-grow *means*: it distributes free space. "A share
  of the widest sibling" is a **percentage**, against one denominator chosen at the top.
- **A gap is added OUTSIDE a percentage.** Siblings whose widths are percentages summing to 100%
  overflow by exactly their gaps, so air between them belongs in their **padding** (inside the
  border box). Between `grow` siblings a gap is exact, because grow divides what is left after it.
- The share idiom is `grow(w) + height/width(Px(0.0)) + shrink(1.0)` — CSS `flex: 1 1 0`. Write it
  once, in `mod.rs`, and let every component call it (`expose::share_v`).

#### 7. One headless test per component — plus the box test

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

#### 8. It moves to `heca/src/components/` on the SECOND caller

A move, never a copy. See § 0b.

### 0c. THE EVENT SYSTEM IS DOM-SHAPED. Read this before you write ANY input handling

**Every agent forgets this and re-invents it.** It is capture → target → bubble, exactly like a
browser. `heca-grid-ui/src/component/dispatch.rs` (`dispatch` / `deliver` / `deliver_to_path`) is the whole
of it; `tests/pointer_routing.rs` + `tests/pointer_delivery.rs` hold it.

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

### 0d. ⭐ THE FIRST RULE — a component owns its own input

**Put it anywhere. Handle nothing.**

A widget or component handles its own mouse, hover, selection, scrolling and keys **internally**.
Whoever places it constructs it, puts it in the tree, and writes no routing, no hit-testing, no
surface registration and no ordering.

```rust
let demo = heca::extension("demo");   // the program says who it is, once
Overlay::new().blocking(false).child(
    Pane::new("editor").child(demo.terminal("shell"))
)
```

That must work — in a dock, in an overlay, in a plugin's panel — with the terminal still selecting
text, reporting mouse to its PTY, scrolling its scrollback and answering `prefix+/`. **If placing a
component requires the host to teach it anything, the component is not finished.**

Every widget and component, present and future. It is not advice.

**The three questions, and they are always the same three:**

1. *"How do I put this on screen?"* → Place it in the tree. Do not register it.
2. *"How do I make it receive clicks?"* → You don't. The tree walk delivers them.
3. *"How do I stop clicks reaching what's behind?"* → `blocking(true)` swallows; `blocking(false)`
   lets presses beside it fall through. A property, not a mechanism you build.

If your answer to any of them involves the host, a registry, an id you keep, or a function added
beside an existing one — **stop.** You are about to build the second path this project forbids.

⚠️ **THE CODE DOES NOT MATCH THIS YET.** There are two places a thing on screen can live: the
retained chrome tree, and a separate layer registry that stores parent links and re-derives nesting
every frame. The input walk reads only the first. That is why a notification toast received no mouse
events at all, and why `prefix+/` once lettered only the toast and nothing else.

**`P097(F003)` removes it.** Until then, read
[`docs/surface-compositor.md`](docs/surface-compositor.md) — **required** — before adding any layer,
surface, overlay, modal, exposé, or a button on a new surface. It says what is true today, what is
being removed, and which path to use meanwhile. **Do not add a per-surface dispatch function:** there
are already 16 and they are being deleted.

### 1. UI work → use the existing `heca-grid-ui` widgets. They exist. There is a showcase

- **Before building ANY UI**, look at what already exists:
  - **Laying things out:** [`docs/layout.md`](docs/layout.md) — Grid, Flex, Surface, sizes, spaces,
    alignment and shares, in the spellings the builders actually take. **Read it before arranging
    anything with more than one part.**
  - **Widget catalog + recipes:** [`docs/widgets.md`](docs/widgets.md) (every widget + a "Drag and drop" section + patterns).
  - **Layering / overlays / KeyHint visibility:** [`docs/surface-compositor.md`](docs/surface-compositor.md) — the surface-tree model that decides which layers/buttons are interactive, and [`docs/overlay-design.md`](docs/overlay-design.md). **Required reading before adding any layer, surface, overlay/modal, exposé, or a button on a new surface.**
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
  (never name a widget for workspace/column/pane). Full rule: **§ "Creating new widgets"** below.

#### Searching, filtering or ranking a list → `heca_grid_ui::search`. Do NOT write a matcher

- **There is exactly one matcher in this workspace** (`heca-grid-ui/src/search.rs`) and there must
  stay one. Fuzzy matching, smart-case, ranking by past use and query history all live there; a
  widget **embeds a `SearchModel`** the way anything that needs to scroll nests a `ScrollRegion`.
  Full reference: [`docs/widgets.md` → Search](docs/widgets.md#search--matching-ranking-by-use-and-query-history).
- Four calls, and a consumer implements none of them: `rank` (filter + order), `handle` (the whole
  of history navigation — a widget that walks a history itself has copied it), `query_changed`,
  `record_run`.
- **Never call save.** `SearchStore::revision()` moves on every `record_run` and the host writes
  from `search_state::persist_if_changed`. A consumer that had to remember would eventually forget,
  and nothing would report it.
- **Pass your own scope name** (`"command"` is the palette's). Scopes keep separate histories and
  rankings, and they are keyed in the persisted file — so a new surface is data, not a migration.
- **Draw the highlight with [`Label::marks`](docs/widgets.md#label)**, fed from `Ranked::hits`.
  Painting matched characters by hand is what the palette did for months; it drifts from the cut and
  the reflow the moment either changes.
- The history keys are shared vocabulary — `menu_history_up` / `menu_history_down` in
  `[keys.widgets]`, not one widget's binding.

#### FUNDAMENTAL — the styling/layout contract (violating any of these = redo)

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

### 2. Behavior/keys → register through the registries. NEVER hardcode

- **Every action goes through `ActionRegistry`** (`heca/src/actions/registry/mod.rs`): `registry.register(...)` +
  `registry.execute(...)`. **Registry bypasses are bugs.** No direct state mutation from input code.
- **Every keybinding goes through `KeymapRegistry`** (`heca/src/keymap.rs`) and is **configurable in
  `config.toml`** — never hardcode a key→behavior mapping in handlers. heca is tmux-like: bindings
  go through the prefix (see § Keybinding Style).
- **EVERY setting → `config.default.toml`, EVERY keybound action → `keybindings.default.toml`.**
  These embedded files are the **single source of truth** for defaults. Adding a `SettingsConfig`
  field (`heca-config/src/settings.rs`) or a bound `WmAction` but **not** writing it into the
  matching default file is a **bug** — the default then lives only in code (`#[serde(default=…)]`),
  invisible and undiscoverable to the user. Whenever you add/rename a setting, add it (with a
  comment) under the right `[section]` in `config.default.toml`; whenever you add a keybound action,
  add its default in `keybindings.default.toml`. Parameterized, non-config-bindable actions (e.g.
  `SubmitOverlay`) are the only exception to the keybinding file. When in doubt, **audit** that every
  `SettingsConfig` field appears in `config.default.toml` and every default binding is present.
- Adding an action? Follow the **"Adding New Actions" checklist** (§ below) end to end — `WmAction`
  variant → `action_from_name` → priority → handler → `build_registry` → default binding → descriptor
  → **declared `args`**.
- Rule: a capability must be reachable from **mouse + keybinding/action + RPC**, never one surface only.

> If a change touches UI or input and you didn't open `docs/widgets.md`/the showcase, or didn't go
> through the registries, stop and redo it.

### 3. No "for now" fixes left behind

- Do **not** land temporary workarounds, degraded fallbacks, or "we'll fix this later" code as the final state of a task.
- If a bug needs a real architectural fix, implement that fix in the same task before closing it.
- If work truly cannot be completed in the task, record the follow-up explicitly in the repo's tracked plan/task files **before** stopping. Untracked cleanup debt is a bug.

### 4. ⛔ A test heca you start, you stop — every time, the same turn

A test run of heca (a build of your branch, or a packaged test `.app`, with its own `HECA_DATA_DIR`)
starts a **server that outlives its window**. Closing the window does not stop it. Left running, it
keeps its programs and terminals alive for days: on 2026-11-30 seventeen forgotten test servers from
different agents were found running at once, one of them restarted after it had been stopped.

- When the check is done — or before you launch the next build — stop **both** the window and its
  server: `HECA_DATA_DIR=<that folder> <that binary> --kill-server`, then end the window process.
- Confirm nothing of it is left: `heca --servers` (or `pgrep -fl "<that binary>"`) must not list it.
- Never stop the user's own server (`default`, the installed `heca.app`) to clean up a test.
- If the user is still trying the build, stop it as soon as they say they are done.

---

## What This Is

**heca** is a native, GPU-accelerated tiling workspace compositor for developers. Think tmux meets NIRI meets Neovide — but rendered in a single GPU window via `wgpu` and `cosmic-text`, not in a terminal.

### Core Value

A keyboard-native workspace where every tool lives in a tiled, floating, or scratchpad pane — all rendered in one GPU-accelerated window, fully restorable across sessions.

### Key Differentiators

| Feature | Why It Matters |
| --------- | --------------- |
| GPU-native text rendering | Sharp fonts, ligatures, smooth animations. Terminal emulators can't match this. |
| Single-frame compositing | All panes + chrome render in one GPU pass. No window seams between panes. |
| NIRI-inspired scrolling columns | Horizontal scrollable columns (not BSP tree). View offset animates when switching focus. |
| tmux-style prefix bindings | `Ctrl+B → key` avoids conflicts with hosted terminal applications. |
| Cross-platform from day one | Linux, macOS, Windows. All GPU via wgpu. |
| Registry-based action dispatch | Every WM action goes through `ActionRegistry` — traceable, hookable, scriptable. |
| Config reload at runtime | `prefix+Shift+r` reloads keymaps, themes, settings without restart. |

---

## Architecture (NIRI Scrolling Layout)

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

### Keybinding Style (tmux-style prefix)

```
Ctrl+B → h / ←    Focus column left (animated scroll)
Ctrl+B → l / →    Focus column right (animated scroll)
Ctrl+B → j / ↓    Focus pane down
Ctrl+B → k / ↑    Focus pane up
Ctrl+B → Enter Split horizontal (new column to the right)
Ctrl+B → v    Split vertical (new pane in current column)
Ctrl+B → x    Close active pane
Ctrl+B → f    Toggle pane floating
Ctrl+B → q    Quick-select pane (overlay letters, all workspaces)
Ctrl+B → Shift+q  Quick-swap pane (stay at current position)
Ctrl+B → m    Swap and focus (follow to destination)
Ctrl+B → =    Increase column width
Ctrl+B → -    Decrease column width
Ctrl+B → [    Move pane to column left
Ctrl+B → ]    Move pane to column right
Ctrl+B → e    Enter sidebar navigation mode
Ctrl+B → w    Create workspace + pane
Ctrl+B → Shift+w  Rename workspace
Ctrl+B → Shift+c  Rename active column
Ctrl+B → Ctrl+c   Move pane to picked column (overlay letters)
Ctrl+B → $    Rename active pane/tab
Ctrl+B → i    Toggle focus (local, same workspace)
Ctrl+B → Shift+i  Toggle focus (global, cross-workspace)
Ctrl+B → b    Toggle left sidebar
Ctrl+B → r    Enter resize mode (sticky)
Ctrl+B → Shift+r  Reload config at runtime
Ctrl+B → p    Command palette (backend ready, UI pending)
```

**Key rules:**

- **A key acts on the surface in front of you**. Three surfaces, front to back — a
  **layer** (the exposé, a modal, a menu, a plugin's), a focused **dock**, and `heca.panes` (the
  scrolling area) — and exactly one holds the keyboard. One resolution order, for every key:

  > a dock's **reserved way-out key** → the focused widget and its ancestors (**the tree**) → the
  > surface's own `[[keys.surface]]` entry → the rest of its **floor** → the global `[keys]` map →
  > then swallowed (layer, dock) or sent to the pane (`heca.panes`).

  That is the DOM's order: a key goes to the focused widget first and bubbles up, and the surface's
  keys are its handlers on the way — they act on what the tree did not take, so a program in a docked
  terminal gets its PageUp and the sidebar's `j`/`k` (which a `Row` does not take) still reach the
  dock. The one exception is the key that leaves the dock, answered before the tree like a browser's
  reserved shortcuts, so a terminal that eats every key cannot trap you
  (`input/surface.rs::way_out_action`). A layer is in the tree and is offered the key first.

  Nearest declaration wins, so a surface key shadows a global one. **Every panel always has a way
  out, and by default it is `Escape`.** The floors are the `[[keys.mode]]` blocks `layer`
  (`close_overlay`: a layer closes itself) and `focus` (`unfocus_dock`: a dock hands the keyboard
  back), each shipped bound to `Escape` in `keybindings.default.toml` and **movable**: bind the
  action to another key and give `Escape` up with `unbind = ["Escape"]` in the same block. What is
  guaranteed is that a floor is never left with no key — in the floor or behind the prefix; a
  config that does is refused for that floor, `Escape` is put back and the start-up report says so
  (`registry::floors::assert_way_out`). That is also why `Escape` must **never** be a global
  binding — a global one outranks all three at once, which is exactly how `close_overlay` came to
  eat it while a dock was focused, closing nothing because no overlay was up — and **the panes
  have no floor**, so `Escape` reaches the program in the pane and vim still works. With the dock's
  `Escape` given up it falls to whatever inside the dock holds the keyboard, like any unclaimed
  key. The rule lives in `app/input/surface.rs::surface_action` (pure, unit-tested) with
  `focused_surface` reducing `AppState` to it.
- **The sidebar's own keys are SETTLED — do not casually re-decide them.**
  - Sidebar navigation is **selection-driven**.
  - `j`/`k` and `Up`/`Down` move the sidebar cursor **only**. Main scrolling/focus state does
    **not** auto-follow it.
  - `h`/`l` and `Left`/`Right` are tree-navigation keys on structural rows.
  - Activating a pane / floating-pane leaf (`Enter`, `Right`, `l`, or a second click) focuses the
    leaf and hands the keyboard back to it. `Space` **peeks** — it focuses the pane and keeps the
    keyboard on the container.
  - `Esc` exits the sidebar and focuses contextual content.
  - Mutation keys are sidebar-only.
  - Global prefix collapse actions act on the **active main-view state**, never on the sidebar
    selection.
  - A sidebar collapse is a **UI-tree** collapse, never a compositor/layout one.
  - Expand / collapse / toggle should exist as explicit action families for RPC, even when only the
    toggle gets a default binding.
- Prefix mode is intentional (like tmux), NOT a bug. This avoids conflicts with hosted apps.
- The prefix key is **configurable** via `prefix = "ctrl+b"` in config.toml.
- All keybingings should be configurable in config.toml.
- All actions should be registered in the action registry and accessible with keybindings and from the RPC.
- Important app-wide rule: actions must not be trapped behind a single input surface. Design app features so they are reachable through mouse/UI, keyboard via actions/keybindings, and RPC whenever they are meaningful on those surfaces. Example: moving a container from the left sidebar to the right sidebar must be doable by mouse interaction, by keybinding via an action, and by RPC.
- Actions can be assigned to more keys in config.toml.
- No harcoded keybinging or color, style and theme related data must be defined in the code. They must be configurable in config.toml.
- In Normal mode, all key events are forwarded to the focused backend (terminal/nvim).
- Only the prefix key and explicitly bound keys trigger WM actions.
- **Prefix timeout:** auto-exits Prefix mode after 500ms of inactivity.
- **Pane letter limit:** PaneSelect/Swap modes use a-z, A-Z (52 unique labels). Sessions with >52 panes/columns fall back to sidebar navigation.
- **Actions** should not be harcode. ActionRegistry should be used to register new actions (`registry.register`) and execute them (`registry.execute`).

---

## Action System Architecture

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

```rust
pub struct ActionRegistry {
    handlers: HashMap<WmActionKind, ActionHandler>,
}

type ActionHandler = fn(&mut AppState, &WmAction) -> ActionResult;   // Result<(), String>: a failure returns its reason
```

- **Register** a handler by the action's kind — no sample value: `registry.register(WmActionKind::FocusPane, handle_focus_pane)`. `WmActionKind` is derived from `WmAction` (one per variant, fields dropped).
- **Execute** an action: `registry.execute(&action, state)` — routes to the correct handler by `action.kind()`
- **Parameterized variants** share one handler — the handler destructures the action to get arguments

**Registry bypasses are bugs.** All WM state changes must go through `registry.execute()`. Direct calls like `focus_pane_by_id(state, id)` are only allowed inside handlers (as part of their implementation).

### KeymapRegistry (`heca/src/keymap.rs`)

Mode-specific keymap lookup:

```rust
pub struct KeymapRegistry {
    keymaps: HashMap<String, HashMap<KeyCombo, WmAction>>,
}
```

- **Bind**: `keymap.bind("normal", combo, action)`
- **Resolve**: `keymap.resolve("normal", &combo)` → `Option<&WmAction>`
- **Modes**: `"normal"` (prefix bindings), `"global"` (direct bindings), `"sidebar"` (sidebar nav), custom mode names

### WmAction Enum (`heca/src/input/action.rs`)

```rust
pub enum WmAction {
    // Unit actions (no arguments)
    FocusLeft, FocusRight, FocusUp, FocusDown,
    SplitHorizontal, SplitVertical,
    ClosePane, Float, PaneSelect, SwapPane, SwapAndFocusPane,
    CreateWorkspace, RenameWorkspace, RenamePane,
    SidebarLeft, SidebarRight, SidebarFocus,
    CommandPalette, ReloadConfig, ...

    // Parameterized actions (arguments)
    FocusPane { pane_id: u64 },
    FocusWorkspace { ws_idx: usize },
    Swap { a_id: u64, b_id: u64 },
    Move { pane_id: u64, target_col: usize },
    Resize { target: ResizeTarget, axis: ResizeAxis, amount: f64 },
    ResizeTo { target: ResizeTarget, width: f64, height: f64 },
    FloatAt { pane_id: u64, x: f64, y: f64, width: f64, height: f64 },
    ClosePaneById { pane_id: u64 },
    RenameTarget { pane_id: u64, name: String },
    SpawnCommand { command: String },
}
```

### Input Modes (`heca/src/app_state/input_mode.rs`)

```rust
pub enum InputMode {
    Normal,           // Forward keys to terminal, prefix triggers prefix mode
    Prefix,           // Waiting for action key after prefix
    PaneSelect { candidates: Vec<(char, u64)> },  // Quick-select overlay
    PaneSwap { candidates: Vec<(char, u64)>, focus_after: bool },  // Quick-swap overlay
    // (No sidebar mode: a container's keyboard focus is a CONTAINER ID in the chrome store,
    //  not an input mode — see § 2.10/2.11 of docs/chrome-and-ui.md.)
    Rename { target, buffer },  // Text input for renaming
    Chord { sequence },  // Multi-key chord (e.g., w → digit)
    Mode { name },     // Custom mode (resize, etc.)
}
```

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

### Interaction Policy (`heca/src/app/interaction.rs`)

Every user-initiated action that changes WM state flows through `dispatch_action()` — the single chokepoint that decides **Allow vs Block** based on the active **focus domain** (`Tiled`/`Floating`), input mode, and **interaction source**. Handler-to-handler calls bypass the router (`registry.execute()` directly); only user-initiated actions are policy-routed.

```
User input → InteractionIntent → route_interaction() → RouteDecision
                                                       ├─ Allow(intent) → registry.execute()
                                                       └─ Block          → silently discarded (debug log)
```

**Rule: every `WmAction` variant MUST be classified in `action_policy()`.** The match is exhaustive (no wildcard) and verified by the `action_policy_covers_all_variants` test. Adding a `WmAction` without classifying it = compile error.

**Two axes, not one.** `ActionPolicy` says *what kind of act this is*; **`Domain`**
says *what owns the screen right now*. The domain has **four** states, computed in `domain_for()`
from the whole `AppState` and handed to the (still pure, still unit-tested) router:

| `Domain` | when |
| --- | --- |
| `Tiled` | a pane has the keyboard |
| `Floating` | a floating pane is active |
| `Container` | a **dock** has the keyboard (keyboard/provider sources; a mouse click is judged by what it landed on) |
| `Overlay` | a layer **covers the tiled area** — `DynamicLayer::lock` |

`Overlay` permits **only** `Global`, which is what stops `prefix+Enter` adding a pane behind a
plugin's overlay — the plugin declares only that its overlay obscures the panes, never which actions
may run. It replaced a blunt "a modal blocks everything" check that sat *outside* the policy system
and could not see a non-modal overlay at all. `Container` permits everything `Tiled` does **plus**
`ContainerFocused`, so a focused dock never stops `prefix+Enter` splitting the pane you last worked
in.

**The 7 `ActionPolicy` variants** (and what they mean for the Floating domain):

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

**Interaction sources:** `Keyboard`, `MouseContent`, `MouseLeftSidebar` (future: `MouseRightSidebar`, `MouseTopMenu`, `MouseStatusBar`, `Rpc`). Source matters for `SourceDependent` actions and for future chrome sources that may allow `AlwaysAllowed` actions even while floating.

**Adding a new action — policy step (in addition to the "Adding New Actions" checklist above):**

1. Classify the variant in `action_policy()` under the right policy arm — choose carefully using the table above. When in doubt, ask: "should this work while a floating pane is active?" → if yes and it has no layout impact, `Global`; if yes and it's pane-local, `FocusedPaneLocal`; if no, `TiledOnly`/`WorkspaceLevel`/`AlwaysAllowed`.
2. If you introduce a **new `ActionPolicy` variant**, handle it in the exhaustive `match policy` in `route_action()`.
3. Add a spot-check assertion (`assert_eq!(action_policy(&WmAction::X), ActionPolicy::Y)`) and routing tests (tiled allows it, floating blocks/allows it as appropriate).


The intent-routing roadmap (Phase B/C) is tracked in the planner.

---

## Config System (`heca-config/src/theme.rs`)

### Config File Format

```toml
# ~/.config/heca/config.toml

prefix = "ctrl+a"   # Prefix key (default: "ctrl+b")
theme = "mocha"     # Theme name

[settings]
window_width = 1280
window_height = 800
mouse = true
focus_follows_mouse = true
auto_scroll_edge = true
interactive_move_modifier = "Super"

[keys]
# Prefix bindings (checked in Prefix mode)
focus_left = ["prefix+h", "prefix+ArrowLeft"]
focus_right = ["prefix+l", "prefix+ArrowRight"]
focus_up = ["prefix+k", "prefix+ArrowUp"]
focus_down = ["prefix+j", "prefix+ArrowDown"]
# ...

# Global bindings (checked in Normal mode, before terminal forwarding)
Alt+Enter = "spawn_terminal"

# Multiple bindings
focus_left = ["prefix+h", "prefix+ArrowLeft"]

# Unbind defaults
[keys.unbind]
"prefix+f" = true

# Spawn external commands
[[keys.command]]
keys = "prefix+g"
command = "lazygit"

# Custom modes
[[keys.mode]]
name = "resize"
trigger = "prefix+r"
sticky = true

[[keys.mode.bindings]]
action = "resize"
keys = "h"
args = { target = "column", axis = "x", amount = "-50" }
```

### Program Catalog

- Foreground-program presentation uses canonical `[program.<id>]` entries with
  optional raw-process aliases via `processes = [...]`.
- `icon` values in the program catalog are semantic Phosphor icon names
  (`terminal`, `file_code`, `folder_open`, `git_branch`, …), not raw glyph strings.
- Built-in catalog defaults live in `config.default.toml` `[program]` (the single
  source — `ProgramsConfig::default()` parses it); if you change them, update
  `docs/configuration.md` ("Process Catalog") in the same patch.
- Users remove a built-in program mapping with `disabled = true`. Do not invent
  empty-string semantics for inherited defaults.

### Pane Info Bar (segments + action buttons)

Each pane renders an in-pane **info bar**: ordered **segments** (left, "what the
pane is") and **action buttons** (right). Both are driven by config lists under
`[appearance.pane]` — `title_segments` and `title_actions` (fields of
`PaneAppearance`). Order in the list = render order. Empty list hides that side;
both empty ⇒ no bar and no reserved space. User-facing list of supported values
lives in `docs/configuration.md` ("Pane Info Bar"); keep it in sync when you change the enums.

Both are **named, not typed**: `title_segments` (chips) and `title_actions` (buttons) are lists of
names, and which names exist is a registry in `heca/src/chrome/panes/pane_items/` (F012/T520) — heca's own
and any a program built on heca adds (`demo.pane_button("show_notes")`, `demo.pane_chip("status", ..)`).
An addition is a default: it shows while the list is still heca's own, and once the user writes
their own list only their list counts (an omitted one is said once). The rules for turning a list of
names into items are written once, in `pane_items/listing.rs`.

How another crate adds any of this: [`docs/extending-heca.md`](docs/extending-heca.md).

The sidebar's pane row is the third kind: the view lists `[appearance.sidebar] pane_<view>_view` and
`pane_current_view` (`title`, `cwd`, `git`, `agent`, `agent_session`, and any `demo.pane_line(..)`
adds). A card follows the view and the focus and rebuilds its own lines. A line is a self-contained widget that subscribes to its pane's facts and
rewrites itself in place (`heca/src/providers/workspaces/row_lines.rs`); registering one is the same
`PaneLineDef` heca's own two use.

**To add a new chip:** register it in `builtin_chips()` (`heca/src/chrome/panes/pane_items/chips.rs`) — a
name, and a function of `PaneFacts` (plain data about the pane; add a named field there if it needs
one) returning a `PaneChip` or `None`. A chip with no data for a pane must return `None` (no empty
pill). A chip whose text is a path says `Fit::PathLeft` so it is what gives way when the bar is
narrow. Then update `docs/configuration.md` (supported-chips table) + `config.default.toml`.

**To add a new button:**

1. Register it in `builtin_buttons()` (`heca/src/chrome/panes/pane_items/buttons.rs`) → a name, the
   action name its tooltip/danger read, its words, the catalog action its icon comes from, and what a
   click sends. Reuse an **existing** `WmAction` (e.g. `Float` → `WmAction::Float`, `zoom` →
   `WmAction::ZoomColumn`); do not invent a parallel code path. The tooltip (and its keybind) is then
   automatic — see **§ Chrome buttons** below. No new keymap entry needed if the action already has
   a binding. (A button for an action a program built on heca declared needs none of this: it is
   `demo.pane_button("short")`, and the action says everything else.)
2. Steps 3–4 below.

3. Per the action checklist, the action must already be reachable from keyboard +
   RPC; the button just adds the mouse/UI path.
4. Update the showcase pane-header demo + `docs/widgets.md` (grid-ui rule),
   `docs/configuration.md` (supported-actions table), and `config.default.toml`.

### Chrome buttons → action, tooltip, KeyHint (centralized — do NOT hand-roll)

Every clickable chrome button is tied to the **`WmAction` it triggers**, and both
its tooltip and its `prefix+/` hint are derived **from that action** — a caller (or
plugin) never picks a shortcut string, hardcodes the leader symbol, or hand-builds a
tip. This is the one pattern; follow it for any new button.

> **Which hints are actually shown** is decided by the layered **surface compositor**, not
> per-feature: a button inherits its layer from the surface it lives in, and one uniform
> rule (context activation + geometric occlusion, no hardcoded z) picks the visible set.
> **Read [`docs/surface-compositor.md`](docs/surface-compositor.md) before adding any new
> layer, surface, overlay/modal, or a button on a new surface.** Never add a bespoke
> visibility filter — model the surface instead.

**1. Tooltip with the live keybinding — `action_tooltip(...)`** (`heca/src/chrome/panes/pane_header/shortcuts.rs`):

```rust
row = row.child(action_tooltip(button, action_name, label, &state.action_shortcuts));
```

- `action_name` is the action's **config name** (`"close"`, `"sidebar_left"`, …) — the
  canonical identity. The emitted `WmAction` may be a button-only variant
  (`ClosePaneById`, `AddPaneToColumn`) that isn't itself bound, so the *name* is the key.
- `ActionShortcuts` (on `AppState`, built at load **and** reload from
  `ActionShortcuts::from_config`) resolves the shortcut once per config via
  `shortcut::shortcut_for_action(name, user, defaults)`. That reads the **user's real
  binding when overridden** (falling back to the bundled default only when the user
  hasn't rebound it), supports **multiple** bindings (joined ` / `), and renders the
  leader through `shortcut::PREFIX_SYMBOL` (`λ`) — **never** a literal symbol, never
  the macOS `⌃⌥⇧⌘` form. Rebinding in `config.toml` + reload updates every tooltip.
- Result: `tip = "<label>  <shortcut(s)>"`, or the label alone when unbound.

**2. The pick (vimium-style `prefix+/`)** — declare **what a pick does** on the widget
itself. One line, no id, no registry, **no wrapper**:

```rust
let fire = crate::chrome::fires(pane_row_press(pane_id), emit);   // the click
let hint = crate::chrome::fires(row_hint(pane_key(pane_id)), emit); // the pick
Row::new().on_click(move |_| fire()).on_hint(hint)
```

Inside a seated dock it is shorter still: name the action, and heca addresses it to the dock
(`EventExt::on_dispatch` on the wrapper round every dock) —
`Row::new().on_press(pane_row_press(pane_id)).on_hint(row_hint(pane_key(pane_id)))`. The
`Intent` goes out exactly as `fires` / `picks` would send it; a plugin writes the same line.

⛔ **Do not wrap it in `KeyHint` to do this.** A wrapper round a widget that is already
actionable is a **second pick target**: the wrapper declares, the widget inside is
actionable, so a picker offers two letters where the author wrote one. It also hides the
widget's `key` one level in, so anything looking the widget up by name finds an anonymous
wrapper — which is how every pane came to be rebuilt every frame. `KeyHint` is only for a
region that is **not** a widget you can put a builder on, such as a boxed `WidgetModel`
whose type is unknown. Which to reach for, with a symptom→cause table:
[`docs/hint-architecture.md` § 5a](docs/hint-architecture.md).

The slot is `Base::hint`, universal, and so is the **builder**: `on_hint` is on
`HintExt`, so every widget takes one and `KeyHint` stays what it
always was — an optional decorator for a region that is not a widget you can put a
builder on. Being pickable is **not** what it turns on: anything actionable already
wears a letter, and this says a pick does something *other* than a click.
The framework collects the declarations out of the laid-out tree
(`heca_grid_ui::collect_hints`) and runs one (`fire_hint`). Nothing is registered, so
nothing has to be un-registered when a tree rebuilds; a candidate is a
`chrome::HintTarget` (which tree + the path in it), valid for exactly as long as the
letters are up. The pick path is `handle_hint_pick` → `chrome::active_hint_targets`
(eligibility, once) and `chrome::paint_hint_letters` (live bounds, every frame); both
walk the chrome tree, every `state.pane_headers` tree and every visible layer. See
`sidebar_toggle_button` for a complete example (tooltip + hint together, declared on the
`IconButton` itself).

- **A pick is not a click.** They are different gestures and a region may answer them
  differently: a sidebar row activates the pane and *leaves* on a click, and stays in the
  dock on a hint (`workspaces.peek_selected`, aimed at a row by its `key` argument).
  Pointing one intent at both is what made `prefix+/` walk out of the sidebar. Declare
  the same closure for both only when they genuinely are the same act (a header button).
- **Active-targeted buttons must focus first.** A pane button whose action acts on the
  *focused* pane (zoom/float — no pane id in the `WmAction`) emits a `FocusPane` before
  its action — the events are queued and processed in order, so it lands on this pane.
  Pane-parameterized actions (close/move/split carry the pane) just use `ActivateAction`.
- **The declarative half is the same declaration.** A described node binds a `hint`
  event to an `Intent` (`ViewNode::on_hint`), defaulting to its `press` — so every
  actionable described node is reachable by letter with nothing written, and a plugin's
  row gets the identical picker. On **every** kind.
- **A surface owns a picker with one string, described or not**.
  `KeyHintGroup::open("mypanel.pick")` natively, `"props": {"open": …}` in a
  described tree, and `[[keys.surface]] pick = "s"` binds the key to that name. The
  widget owns its open signal and the keyboard it holds; a caller that assembles those
  by hand owns a rule it can get half right. `on_action(name, intent)` is on the SDK's
  shared builder trait for the same reason it is on `EventExt`: **any** node may
  declare a verb, and whichever one is on screen answers it.
- **The button set is a dynamic vector, never a hardcoded switch.** Pane-header buttons
  come from `pane_header_buttons(content, ctx) -> Vec<PaneHeaderButton>` (config's
  `[pane] title_actions` today; the documented **plugin seam** appends there later). The
  build loop only reads the descriptor fields (glyph / action name / `WmAction` / focus),
  so config-added, config-hidden, and future plugin-added buttons are tooltip'd + hinted
  automatically. Do **not** re-introduce a per-action `match` in the render loop.

### Planned parameterized binding contract

When implementing richer spawning / geometry-aware bindings, keep these rules:

- **Both** normal keybindings and mode bindings should support parameterized actions.
- Keep simple flat bindings for unit actions:

```toml
[keys]
focus_left = "prefix+h"
float = "prefix+f"
```

- Add `[[keys.bind]]` for parameterized non-mode bindings:

```toml
[[keys.bind]]
keys = "prefix+z"
action = "zoom_column"

[[keys.bind]]
keys = "prefix+g"
action = "spawn_pane"
args = { kind = "terminal", program = "nvim", argv = ["."], float = true, width = "80%", height = "80%" }

[[keys.bind]]
keys = "prefix+Shift+b"
action = "spawn_pane"
args = { kind = "browser", float = true, width = "1200", height = "800" }

[[keys.bind]]
keys = "prefix+Shift+f"
action = "float_active_at"
args = { width = "95%", height = "95%" }
```

- Mode bindings should keep using `[[keys.mode.bindings]]` with `args`:

```toml
[[keys.mode]]
name = "spawn"
trigger = "prefix+s"
sticky = true

[[keys.mode.bindings]]
action = "spawn_pane"
keys = "n"
args = { kind = "terminal", program = "nvim", argv = ["."], float = true, width = "800", height = "400" }
```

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

### Config Loading

Defaults are the **embedded** `config.default.toml` (settings/appearance/font/
program) + `keybindings.default.toml` (keys) — the single source of truth, parsed
at every startup (`heca-config/src/loader.rs`). User files are deep-merged on top:

1. Embedded defaults (`config.default.toml` ⊕ `keybindings.default.toml`)
2. `~/.config/heca/config.toml` (user general config, optional)
3. `~/.config/heca/keybindings.toml` (user keybindings, optional)

Deep-merge rules: tables merge **per-key** (a partial user file overrides only the
values it sets and keeps every other default); scalars and **arrays are replaced**
wholesale (so a user `[[keys.command]]`/`[[keys.mode]]` list replaces the default
list). `keys.unbind` removes specific bindings. The three built-in modes
(resize/sidebar/selection) are **always merged back** by name in the app layer
(`build_modes`), so defining your own mode never drops sidebar/selection nav.
`prefix+Shift+r` reloads both files at runtime.

### Unbinding Keybindings

To remove a default binding, add it to `[keys.unbind]`:

```toml
[keys.unbind]
"prefix+f" = true        # Remove float toggle
"prefix+q" = true        # Remove pane select
"prefix+Shift+q" = true  # Remove swap pane
```

**How it works:**

- During config loading, all defaults are bound first
- Then `[keys.unbind]` entries are processed
- `keymap.unbind("normal", &combo)` removes the binding from the normal mode keymap
- If the combo was also bound in global mode, it is removed from there too
- The action itself still exists — you can rebind it to a different combo

**Use cases:**

- Free up a key for a custom binding
- Disable features you don't use
- Resolve conflicts between default and custom bindings

### Config Reload

`WmAction::ReloadConfig` triggers `reload_config()` on `HecaApp`:

- Rebuilds keymaps from config file
- Reloads theme
- Updates settings (mouse, focus_follows_mouse, etc.)
- Does NOT restart the app

---

## Stack

The technology stack — windowing, GPU, text, terminal emulation, the PTY, config — is written down
once, in [`docs/architecture.md` → Technology](docs/architecture.md#technology), together with the
technologies that were ruled out and why. Do not restate it here: a second copy is how this file
came to name a terminal library heca never used. Crate versions and the pinned wezterm revision are
in the `Cargo.toml` files.

### z=0 background frost model (heca-owned, cross-platform)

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
  `terminal_floating_blur` + `terminal_floating_transparency`.
- **No hardcoded color/style (reinforced):** the gradient colors come from
  `Theme::effective_background_gradient_top/bottom()` (config → theme field →
  derived fallback), read at paint time — never literal `[f32;4]` in `render.rs`.
  This is the same rule as for `heca-grid-ui` widgets: every visual value reads
  from `heca-theme::Theme` / config, responds to `prefix+Shift+r` reload, and has
  no `Color::new(...)` / `with_alpha(28)` magic numbers in the app.

### Effect tokens — `glow_size` vs `intensity` (separate dimensions)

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
  compositor's z=0.5 CRT scanline overlay pass (Q2-extra in
  `compositor-blur-refactor-plan.md`).

**A widget's own glow and border numbers are intended.** One halo does not suit every surface —
a dialog's would swallow a status dot or a 2 px bar — so each widget keeps its own measure (a
radius and a strength, a mark's border weight), tuned by eye, and `glow_size` scales it like any
other glow. They are marked `// Per-widget glow, intended` at the spot; do not report them as
hardcoded styling. Colour still comes from the theme, amount still goes through `glow_size`. Full
note: [`docs/widgets.md` → "Each widget's own glow and border"](docs/widgets.md).

Both are `[appearance]`-overridable (`AppearanceConfig::effective_glow_size` /
`effective_intensity`; unset → theme wins, set → overrides) and applied at the
single choke point `chrome_gui_theme(state)` in `heca/src/chrome/window/theme.rs`.

---

## heca-grid-ui — Grid UI Component Library

> Widget catalog: [`docs/widgets.md`](docs/widgets.md). Outstanding work is in the planner.

`heca-grid-ui` is a **GPU-free, signal-driven, composable component library** that gives heca a *Tron/GridCN* visual identity (glow, corner brackets, scanlines, HUD typography). It is a *component framework*, not a theme.

### Rules

- **No GPU in `heca-grid-ui`.** It emits a `Scene` (a `DrawCommand` display list); `heca-renderer` rasterizes it. `heca-grid-ui` must NOT depend on `wgpu`, `winit`, or `heca-renderer`. Same boundary as `heca-core` — headless and unit-testable.
- **Composition, not inheritance.** Every component embeds a `Base` struct and implements the `Component` trait. "Extends base" = embed `Base` + impl trait, with builder-style styling.
- **Reactivity** via `floem_reactive`, hidden behind the `heca_grid_ui::reactive` facade — component code never names the dependency (swappable).
- **Component layout** via `taffy` (Flexbox/Grid/Block). This is *intra-component* layout (widgets inside a sidebar/panel/pane). It is **NOT** a second WM layout engine — `taffy` never positions panes or columns; the niri scrolling engine remains canonical for that.
- **Coordinates**: `Scene` carries `f32` logical pixels; the renderer scales to physical by `scale_factor` (HiDPI crispness preserved at the GPU boundary).
- The existing chrome becomes a **consumer** of `heca-grid-ui`; over time this should evolve toward a pluggable chrome host with left/right/top/bottom regions.
- Important separation: the `Sidebar` in `heca-grid-ui` is a **shell/layout widget**, while the current workspace tree should evolve into a built-in `WorkspacesContainer` mounted inside that shell.

### ⭐⭐ RULE ZERO — A CAPABILITY IS ONE BUILDER ON THE WIDGET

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
pre-register, and a `pub(crate)` enum (`InteractionIntent`, `heca/src/app/interaction.rs`). **A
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
  in the widget. See the `⛔ SETTLED` note on `Base::one_click_target` and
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

### ⭐ THE WIDGET ARCHITECTURE — `ViewNode` + composition (READ FIRST; applies to EVERY widget change)

**heca's UI is a declarative, compositional tree — the same shape SwiftUI/Flutter use — and this is the target architecture for EVERY widget.** Two layers, one shape:

- **`ViewNode`** (`heca-view/src/node.rs`) — the **serializable declarative model**: `ViewNode { kind: WidgetKind, props: Map<name, PropValue>, events: { press|change → Intent }, children: Vec<ViewNode> }`. `WidgetKind` is the **closed vocabulary of the WHOLE library** (containers `VStack`/`HStack`/`Row`/`Grid`/`Card`/`Scroll`/`Panel`/`Surface`/`Overlay`/`ItemGroup`/`DockFrame`/`MarkerGroup`; leaves `Label`/`Button`/`IconButton`/`Badge`/`BadgeButton`/`Tag`/`Icon`/`Input`/`Select`/`Toggle`/`Checkbox`/`StatusDot`/`Gauge`/`ScrollBar`/`Alert`/`Toast`/`RailCell`/`Item`/`Tabs`). **Styling IS a prop** — the `Theme` gives the default and code may override it with a string; the old "styling is not a prop" rule is dead. See [`docs/plugins.md`](docs/plugins.md). **Behaviour is an `Intent`** (action id + args) — never a closure — so it serializes for native code, RPC, and WASM plugins alike.
- **`realize(&ViewNode, …) -> Box<dyn Component>`** (`heca-view-realize/src/lib.rs`) — the recursive host mapper: build the `heca-grid-ui` widget for `kind`, resolve props against `Theme`, wire events to intents, recurse `children`, attach via `.child(...)`. It **translates**; it never re-implements layout/paint/focus.

**THE RULE (mandatory, every task): a widget's content is COMPOSED from child components — the very tree `realize` produces — never hand-drawn in `paint`.** A widget draws its own *chrome* (background/border/glow/focus ring, from `Theme`); its *content* (labels, icons, rows) must be child `Component`s laid out by the engine, so that:

- it is **realizable via `ViewNode`** (a `WidgetKind` + props + events + a `realize` arm), and
- it is **extended by composition, not rewrite** — a new affordance (e.g. a button's accelerator = an `Icon(CaretUp) + Label`) is a **child/slot**, not a hand-positioned `cx.icon`/`cx.text` call.

**When you touch a widget, you MUST refactor it toward this.** Any leaf that hand-draws its content (e.g. `Button` drawing its label text directly, so it can't hold an `Icon`) is a **refactor target**: make it compose its content as children (a content slot: leading / label / trailing, like `Item` already does) before adding to it. Do not bolt a hand-drawn extra onto a hand-drawn widget — that is the anti-pattern this rule exists to kill. Extending the vocabulary (a new `WidgetKind`, a new prop) is **host-side** work (widget + `realize` arm + showcase + `docs/widgets.md`); plugins only *compose* existing kinds.

#### ⛔ SETTLED — never re-derive or re-propose these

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
| Can a widget constructor take a `ViewNode` — `Button::new(ViewNode)`? | **NO — impossible.** `ViewNode` lives in `heca-view`, which `heca-grid-ui` does not depend on; the library cannot see it. |
| Then move `ViewNode` down into the library? | **NO.** `ViewNode` **cannot carry closures or signals** (it must serialize for WASM). The native chrome depends on both — `.on_click(move \|_\| …)`, `row.state().set(true)`, `label.text_signal().set(…)` — which update **in place, with no rebuild**. Routing all native UI through `ViewNode` turns every state change into a full rebuild and fights the reactive chrome store. **The library keeps its builder API.** |
| Is `realize` the only `ViewNode`→widget path? | **YES.** One bridge (`heca-view-realize`). |
| Do widgets hold children, or hand-draw content? | **CHILDREN.** Hand-drawn content is a refactor target (THE RULE above). |
| What type is a slot / child? | **`impl Component`** — any widget. **Never** narrow it to a closed `Icon\|Label` enum. |
| How does a **realized** subtree enter a widget? | **Through the slot's own builder** — `.child(..)`, `Dialog::body(..)`, `DockFrame::header(..)`. They take `impl IntoComponent`, which covers a widget and a `Box<dyn Component>` alike, and hand an already-boxed subtree through rather than boxing it twice. **The sixteen `*_boxed` twins are DELETED; do not add a seventeenth.** A new slot takes `impl IntoComponent` — that is the whole rule. |
| How does behaviour cross the plugin boundary? | As an **`Intent`** (action id + args), never a callback. Click, KeyHint pick, and RPC all fire the same intent. |
| Is styling a prop? | **YES.** The `Theme` gives the default; code may override it with a string (`"#ff8800"` or a theme name like `"muted"`). Set nothing and you follow the theme, which is what most widgets should do — a literal colour will not follow a theme reload, and that is the author's trade to make. **The old rule ("NO — the host resolves the pixels") is dead; do not restore it.** `Visual` (fill, border, glow, radius, font size) serializes and merges through the same generic path as `Layout`; a token name resolves against the theme the tree is built with, and a theme reload rebuilds the trees, so the token follows. `border` and `glow` are **structs**, so a scalar property value could not carry them however serde was derived — `PropValue::Map` carries a named group of values, and a colour nested in one is still a theme token. Nothing tested that gap, so nothing failed while it was open: **adding serde to a type is not the same as being able to author it — check the value channel.** Full model: [`docs/plugins.md`](docs/plugins.md). |

**Both authoring paths converge on the same retained tree — that is the whole point:**

```rust
// Declarative (plugins, RPC, modal/menu bodies) — arbitrary tree, arbitrary depth:
ViewNode::new(WidgetKind::Button)
    .prop("variant", PropValue::Variant(ViewVariant::Destructive))
    .on_press(Intent::new("confirm_ok"))
    .child(ViewNode::new(WidgetKind::HStack)
        .child(ViewNode::new(WidgetKind::Icon).prop("icon", PropValue::Glyph("trash".into())))
        .child(ViewNode::new(WidgetKind::Label).text("Delete")))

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
  `Scroll`, `Drop`, `Focus`, `Mount`, … **A widget never hit-tests a pointer event, and never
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
- Full model: [`docs/widgets.md` → the event model](docs/widgets.md); the rules are held by
  `heca-grid-ui/tests/pointer_routing.rs` and `tests/pointer_delivery.rs`.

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
- Full model: [`docs/widgets.md` → Menus](docs/widgets.md).

**Genuinely OPEN (the live design space):** a typed builder SDK over `ViewNode`; and `Label`
truncation/ellipsis + wrapping (a long label overflows its box today).

**SETTLED since (do not re-open):**

- **`realize` coverage is COMPLETE.** Every `WidgetKind` maps to a live widget, and a test
  (`every_widget_kind_realizes_to_a_live_widget_except_the_host_only_ones`) walks `WidgetKind::ALL`
  and fails if one doesn't — so a new kind cannot silently render an empty container. Do **not**
  re-derive "which kinds are missing"; the answer is none.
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
- **A widget whose state is a live host signal is HOST-ONLY** — static serializable data cannot
  drive a signal, so a declarative one would be a dead control. `ScrollBar` is the case (plugins use
  `Scroll`); it also applies to individual builders, e.g. `DockFrame::rail(..)`.

Background reading (the rules above are self-contained — you do **not** need these to avoid the
mistakes): `docs/widget-architecture.md` (same content, with rationale); `docs/plugins.md` (everything a plugin author writes); `docs/chrome-and-ui.md` §2.6.2 + §2.7.2 (the chrome's own architecture); `docs/widgets.md` → "Declarative UI model (`ViewNode`)".

---

### Creating new widgets / components (MANDATORY — read before adding ANY UI element)

Any new visual or interactive element belongs in **`heca-grid-ui` as a proper widget** — **never** as ad-hoc inline composition in the app (`heca/src/chrome/`, a provider, …) with hardcoded sizes/colors/alphas. **Plan the widget, build it in `heca-grid-ui`, integrate it into the catalog — then have the app compose it.** It must also follow **THE WIDGET ARCHITECTURE** above — composed content, `ViewNode`-realizable, refactor-toward-composition when touched.

A new widget **MUST**:

- **Be domain-neutral / GENERIC.** `heca-grid-ui` widgets must **never** encode an app domain — never name or couple a widget to `workspace`/`column`/`pane` (nor `docker`/`agent`/`git`). They are generic primitives (frames, groups, rows, rails, marker bars, target hints, regions); the **domain meaning is applied app-side** by the mounted container/provider. The chrome regions (left/right/top/bottom) host *generic containers* — `WorkspacesContainer` today, but also Docker instances, AI agents, git status, notes, plugin-defined containers (see `docs/chrome-and-ui.md`). So a widget built to render the workspace "columns" must be a **generic grouping/marker primitive that ANY container can reuse** — e.g. not `ColumnGroup`, but a generic `MarkerGroup`/`RailGroup` whose left bar + target-hint mean nothing in particular until a container gives them meaning. The existing widgets model this: `DockFrame`/`ItemGroup`/`Row`/`RailCell`/`ChromeRegion`/`KeyHint` are all domain-free. **Read how they are built — and run the live showcase (`cargo run -p heca-renderer --example showcase`, `heca-renderer/examples/showcase/main.rs`) — before adding a new one** (it demonstrates the widgets + chrome recipes to take inspiration from).
- **Embed `Base` and implement `Component`** (+ builder traits `LayoutExt`/`StyleExt`/`Parent` as appropriate). This gives it — for free and uniformly with every other widget — `visible`/`disabled`/`focused`/`focus_visible`, `bounds` (so hit-testing + event dispatch work), `tab_index`, children, `mark_needs_paint`, and `tick(dt)` animation. Inline `Flex`+`Surface` blobs inherit **none** of this.
- **Read ALL styling from the `Theme` (read at paint via `cx.theme()`) — hardcode nothing.** Colors, font family/size, border width, radius, glow, and transparency come from theme tokens, **not** literal `Color::new(...)` / `with_alpha(28)` / `Length::Px(3.0)` magic numbers in the app. Core project rule (see "No hardcoded color/style/theme" above): widgets must respond to `config.toml`, runtime theme reload (`prefix+Shift+r`), font changes, and the `[appearance]` transparency settings.
- **Drive state styling from the theme**: active/inactive border + color, border width, radius, hover/press/focus — all from theme tokens, so behaviour is consistent across the library.
- **Be planned + integrated**: export in `widgets/mod.rs`, add to the catalog in this file + `docs/widgets.md`, and add unit tests. No one-off escape hatches bolted on under deadline — if a variant is needed, design it as a proper, documented, theme-driven widget option.

#### Documentation is MANDATORY — update **both**, in the same change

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
- a **runnable declarative example** — the `ViewNode` form a plugin/RPC would author (`WidgetKind`
  - props + `children` + `Intent`s), including which props `realize` reads and any **precedence**
  rules (e.g. a Button's `children` win over its `text`/`icon` sugar);
- how to **compose/extend** it (what may go inside it, and what the widget owns vs. what the caller
  provides).

Keep the two in sync (cross-reference them). This is in addition to the showcase-demo requirement
above. A widget landed with thin docs, or documented for only one audience, is unfinished work.

The app side (`heca/src/chrome/`, the providers) must **only compose existing widgets and project app state into them** — it must not invent visual primitives or hardcode styling inline.

**Why this is non-negotiable (a real mistake, and it shipped):** the sidebar column "marker bar" + pane cards were built as inline `Flex`/`Surface` composition in the app's chrome with hardcoded widths/alphas/colors (e.g. `Surface::new().width(Length::Px(3.0))…with_alpha(90)`, `theme.accent.with_alpha(28)`). Result: they do **not** inherit `Base` props, do **not** read font/theme/colors from config, **ignore** the `[appearance]` transparency, and have **no** consistent active/inactive border/width/radius — silently breaking theming, font changes, and transparency, and bloating the codebase with un-reusable, untested one-offs. Always build the widget properly in `heca-grid-ui` instead. The ad-hoc `.frameless()` added to `DockFrame` is the kind of unplanned escape-hatch to avoid; widget options must be deliberate + theme-driven.

### Using the widgets

**Live showcase: [`heca-renderer/examples/showcase/main.rs`](heca-renderer/examples/showcase/main.rs)** — run `cargo run -p heca-renderer --example showcase`. It exercises **every** widget (and chrome recipes: the EXPLORER `DockFrame`→`ItemGroup` tree, PANES cards, the `ChromeRegion` sidebar shell, `RailCell`/`KeyHint` rail, command palette, toasts) with real interaction. **Always look at the showcase first** — both to see how to *use* a widget and to take inspiration / copy patterns when building a new one. **Full per-widget API reference + examples: [`docs/widgets.md`](docs/widgets.md)** — read it before using the library. Quick orientation:

- Import via `use heca_grid_ui::prelude::*;` (widgets, builder traits, `Theme`, `Color`, signals, events).
- Build a retained tree (`Flex`/`Card`/`Button`/…), then each frame: `LayoutEngine::new().compute(&mut root, size)` → paint into a `Scene` with `PaintCx` → `heca_renderer::scene::enqueue_scene(grid, text, &scene)`.
- Widgets opt into builder methods via marker traits: **`LayoutExt`** (`.width/.height/.padding/.gap/.justify/.align/.grow/.disabled/.tab_index`), **`StyleExt`** (surfaces only: `.background/.border/.glow/.radius`), **`Parent`** (`.child`).
- **Change widgets report via callbacks**, not return values: `.on_change(|action: Action| …)` carrying `Action::value("<name>-change", SignalData::…)` (`toggle-change`/Bool, `checkbox-change`/Bool, `input-change`/String, `tab-change`/Usize). Buttons use `.on_click(|_| …)`.
- **`Base.disabled`** (dim+inert+unfocusable) and **`Base.tab_index`** are common to all widgets. Focus via one `FocusManager` (Tab/Shift+Tab, click-focus, `deliver_key`). Animations via `tick(dt) -> bool`.

**Catalog (implemented):** layout `Flex`/`Container`, `Surface`, `Card`, `Panel` (titled section), `Row` (clickable/selectable), `Item`, `ItemGroup`, `Grid`, `DockFrame`, `ChromeRegion`, `ScrollRegion`, `List` (a long list that builds only what is on screen, with a keyboard selection: `List::new(items).render_item(..).selected(..).on_choose(..)`); wrappers `KeyHint` (pick keycap), `FocusScope` (a whole area's keyboard focus: gates its subtree's keys + draws the ring), `Visibility`; text `Label`; interactive `Button` (6 variants × 3 sizes), `Toggle`, `Checkbox` (optional clickable label), `Input` (full keyboard/selection model), `Tabs`, `Select`; overlays `Overlay` (base layer; blocking = a layer property), `Dialog`, `CommandPalette`, `ContextMenu`, `Tooltip`, `ToastStack`; display `Badge`, `Tag`, `Keycap`, `StatusDot`, `Separator`, `Spinner`, `Alert`, `ProgressBar`, `Gauge`. Foundations: `Base`, `Component`, `Theme`/`Intensity`, `Color`, `Action`/`SignalData`, `GridKey`/`Modifiers`/`Event`, `FocusManager`, `Flash`, `Scene`/`DrawCommand`/`PaintCx`, and **`animation/`** — how a surface arrives and leaves: the `Animate` TRAIT (the extension point), the `Animation` vocabulary a caller NAMES (`Animation::Fade` / `ZoomFade` / `Animation::of(mine)`), `AnimationFrame`, `Presence` (an OPTIONAL animation plus the open/leave rules), and `Fade`/`Zoom`/`Sequence`/`ZoomFade` one per file. `Overlay::animation(Animation)` is the one builder, native and declarative alike; what opens a surface is one builder on every surface, `.open(signal | "action.name")` (docs/widgets.md → *Opening and closing a surface*); the commands are `show()`/`close()`/`toggle()`, and a mounted surface is driven by its host (`LayerRegistry::show` → `root.show()`), never by itself.

### Gotchas

- **Format with `cargo fmt`** (scoped: `cargo fmt -p <crate>`; check with `./scripts/lint-changed.sh fmt`).
  The style is `rustfmt.toml`, for the toolchain `rust-toolchain.toml` pins, and CI fails on a file
  formatted any other way. Never hand-format to taste.
- **Renderer text API**: `TextRenderer::queue_text(text, x, y, size, color)` positions at a top-left point (used across the app); `queue_text_in_box(text, x, y, w, h, size, color, bold, align)` centers within a box (used by the grid scene). Don't conflate them.
- **Never hard-code font family/size** — read them from the dedicated `[font]` config (`state.font_config.family.ui_normal()` / `state.font_config.size.ui`), not the color `Theme` (fonts are system-local, not theme-portable — see `compositor-04c`). `normal` is optional: omitting it falls back to the surface-correct embedded font (`ui_normal()` → Geist Mono, `terminal_normal()` → Maple Mono Normal NF).

### Extra dependencies (in `heca-grid-ui` only)

| Crate | Purpose |
|-------|---------|
| `floem_reactive` | Fine-grained signals/memos/effects (behind facade). |
| `taffy` | Flexbox/Grid/Block component layout. |

---

## Project Structure

One crate per job. The folders below are the ones a change usually lands in; each has a `mod.rs`
that says what it holds.

```
heca/                          ← workspace root
├── AGENTS.md                  ← this file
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
│       ├── chrome/            ← docks/, input/, panes/, surfaces/, window/, state/, hint/ (see § 0b)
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
├── docs/                      ← all documentation; docs/README.md is the index (niri-wiki/ inside)
└── .planner/                  ← planner state (`/planner load`)
```

---

## Available Skills

### niri reference (`docs/niri-wiki/`)

**Read when:** working on the layout engine, `ViewOffset`, scrolling, workspaces, the exposé, or any
feature inspired by niri's scrollable-tiling model. Start at `docs/niri-wiki/README.md`; the layout
internals are in `docs/niri-wiki/architecture.md`.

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

- **Do NOT add a second WM layout engine.** The NIRI-inspired scrolling-column engine is canonical for arranging panes/columns. Old BSP code in `heca-core/src/pane.rs` is kept for reference only — do not wire it in. (Note: `taffy` in `heca-grid-ui` is *component-internal* widget layout — a different altitude — and does not count; it never positions panes/columns.)
- **Do NOT store pixels in the content.** A column's width and a pane's height are derived from the content and the window's area when asked (`ScrollingRef::column_width`, `pane_heights`, `column_x`); nothing is cached, so nothing can be stale and two windows of different sizes can both be right.
- **Do NOT use BSP tree concepts** (split direction, child ratios, etc.). NIRI layout is a flat column list with vertical pane stacks.
- **Do NOT hardcode `ctrl=false` in prefix mode.** The prefix key is a mechanism, not a modifier eraser.
- **Do NOT use the old `Rect` type** from `heca-core/src/types.rs`. Use `Rectangle` from `heca-core/src/layout/types.rs` for new code.
- **Do NOT add a webview.** All chrome renders via `wgpu` primitives.
- **Do NOT add tokio to the main event loop** without careful thought. winit events must not block. Use `pollster` for async init.
- **Do NOT create registry bypasses.** All focus/workspace/layout changes must go through `registry.execute()`.
- **Do NOT treat the current workspace tree as the final Sidebar abstraction.** The Sidebar should evolve into a shell/host; workspace tree behavior belongs to the built-in `WorkspacesContainer`.
- **Do NOT put provider-specific semantics in the Sidebar shell.** Expand/collapse rules, search, row actions, and pane DnD belong to the mounted container/provider, not the shell.
- **Do NOT model future plugins as native Rust dylibs by default.** Prefer a host-controlled WASM boundary for external chrome/container extensions.
- **Do NOT repeat yourself.** Prefer reusable components, modules, and functions. If you find yourself writing the same pattern multiple times (e.g., button rendering, hit testing, animation logic), extract it into a shared function or struct. Duplication breeds bugs and makes maintenance harder.

### Prefix Mode Design Rules

The project deliberately uses tmux-style prefix architecture (`Ctrl+B → key`). This is NOT a bug to be fixed. However:

- ✅ Pass real modifier state (`state.modifiers.control_key()`) in prefix mode — don't hardcode `false`.
- ✅ Add a prefix timeout (~500ms) so the user can't get stuck in prefix mode.
- ✅ Make the prefix key configurable (via `prefix = "ctrl+b"` in config).
- ✅ Forward the literal configured prefix key on double-press (e.g. `Ctrl+B Ctrl+B` → `Ctrl+B`, `Ctrl+A Ctrl+A` → `Ctrl+A`).
- ❌ Do not eliminate prefix mode — it prevents conflicts with hosted terminal apps.
- ❌ Do not make prefix mode modeless — that defeats the purpose.
- ❌ Do not forget that Ctrl-modified bindings (`Ctrl+h`, `Ctrl+]`) should work after prefix.

### Keybinding System Rules

- `WmAction` enum: one variant per action. Add new variants as needed.
- `action_from_name()`: maps config string names to actions. Keep in sync.
- `resolve()`: case-insensitive key matching, modifier-exact. Physical key fallback for macOS.
- **All WM state changes go through `registry.execute()`** — no direct `focus_pane_by_id()` calls outside handlers.
- **No hardcoded feature keys in input handlers.** Any user-triggerable keyboard behavior must go through:
  - `WmAction`
  - `ActionRegistry`
  - `KeymapRegistry`
  - config-driven bindings (`[keys]` or `[[keys.mode.bindings]]`)
- This includes mode-local behavior such as selection, resize, sidebar navigation, pane manipulation, and future browser / Neovim GUI interactions.
- The only acceptable hardcoded keys in mode handlers are universal control keys:
  - `Esc`
  - `Enter`
  - the configured prefix key
  - raw text-entry primitives for explicit text-input modes
- Do not match raw feature keys like `h/j/k/l`, arrows, `y`, `p`, etc. inside mode handlers unless they are resolved through the mode keymap and action system.
- Important app-wide rule: design actions so they are reachable through mouse/UI, keyboard/action dispatch, and RPC whenever that capability makes sense on those surfaces.
- Default keybindings live in `keybindings.default.toml` (embedded single source): add new bindings here.
- **Every action without required arguments ships with a key** — a direct one or a **key sequence**
  after the prefix (`"prefix+Ctrl+s r"`: a space means "then"). Group related actions under one
  leading key (sessions `prefix+Ctrl+s …`) instead of hunting for free single keys. Sequences wait
  `prefix_timeout_ms` for the next key, as neovim's `timeoutlen`; see `docs/keybindings.md`.

### Adding New Actions

1. Add variant to `WmAction` in `heca/src/input/action.rs`
2. Add string mapping in `action_from_name()` (`heca/src/input/names.rs`) — **only if the bare name says everything.** An action
   that needs a target does *not* belong there: it is built from its arguments in `build_action()`.
   Putting it in `action_from_name()` with placeholder fields means the name silently resolves to
   index 0, which is how a bare `delete_workspace` used to delete workspace 0.
3. Add builder support in `build_action()` (`heca/src/input/build.rs`) when the action is parameterized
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
8b. **Classify the interaction policy** in `action_policy()` (`heca/src/app/interaction.rs`) — the match is exhaustive, so a new variant **won't compile** until you do. (`Global` = always allowed incl. floating; `AlwaysAllowed` is a misnomer — blocked when floating. See § Interaction Policy.)
8c. **If it's destructive, declare a confirm** as data on its `ActionMeta.confirm` (a `ConfirmSpec`), not at the call site — the central gate then confirms it on *every* surface. The toggle key is `ConfirmSpec.config_name` — a separate field, because one spec can govern several `WmAction` variants, though every built-in uses its own action name; users toggle it under `[confirm]`.
9. Make sure the capability is not trapped behind one surface: route it through the action model so it can be reached from mouse/UI, keyboard/action dispatch, and RPC whenever appropriate. Metadata is discoverable via RPC introspection (`list-actions` / `describe-action <name>`, `ActionCatalog::describe_all/describe`).
10. Document examples in `docs/keybindings.md` (and `docs/actions.md` if it changes how an action is added) and `keybindings.default.toml`

> A **name-keyed** action (contributed by a provider/plugin, no `WmAction` variant) skips steps 1–3 and 7: register it at runtime with `register_dynamic(registry, catalog, meta, handler)`. Full guide with examples: `docs/widgets.md` → "Registering a custom (name-keyed) action".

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

Behavior contract for float/unfloat:

- `prefix+f` stays the float toggle
- if a pane was originally tiled, unfloat restores it
- if it was spawned directly as floating with no original slot, unfloat should place it into a **new column**
- `prefix+z` should be reserved for column zoom toggle, not float/unfloat

---

## Release

A new version is published **only** by pushing a tag `vX.Y.Z` equal to the workspace version in
`Cargo.toml`; nothing else makes a release. The workflow and the steps are in
[`docs/development.md` § Releasing](docs/development.md).

## Commands

```bash
# Build
cargo build
cargo build --release

# Check (no codegen, fast)
cargo check

# Run
cargo run -p heca

# Test
cargo test
cargo test -p heca-core
cargo test -p heca-renderer

# Lint (before committing) -- SCOPED to the crates you actually touched.
# `--workspace` here costs 20+ minutes. Use this instead. `.claude/hooks/cargo-scope.sh` refuses
# clippy/test/doc/build/check on the whole workspace (`--workspace`, or no `-p` at the root).
./scripts/lint-changed.sh              # clippy the changed crates
./scripts/lint-changed.sh test         # test the changed crates
./scripts/lint-changed.sh clippy main  # diff against a different base
./scripts/lint-changed.sh syntax       # THE SYNTAX on the lines your branch adds (clippy runs it first)
DRY_RUN=1 ./scripts/lint-changed.sh    # print the crate list, run nothing

# Docs -- before opening a PR: a broken or private doc link fails the build. Private items too,
# so a link in a private item's comment is checked like any other.
cargo doc --workspace --no-deps --document-private-items

# Fix auto-fixable issues -- scoped to the crate you touched
cargo clippy --fix -p <crate> --all-targets --all-features

# Watch (auto-rebuild on changes)
cargo watch -x check
```

### Builds are disk-bound here. Do not reach for `--workspace` by reflex

Two things make this workspace slow, and neither is CPU:

1. **Stale object files.** Incremental dev builds split each crate into 256
   codegen units, and cargo never garbage-collects the objects left behind by
   earlier builds. They had reached **946,549 `.o` files / 68 GB**, at which
   point a scoped *no-op* `cargo check` measured `real 13.7s` against only
   `user 1.6s / sys 2.0s` -- ten seconds of pure I/O, stat-ing a million files
   before compiling anything. 12 cores sat idle. The root `Cargo.toml` now sets
   `incremental = false` and `debug = "line-tables-only"` to stop the pile-up.
   If `target/` climbs back into the tens of GB, `cargo clean` is the fix.

2. **Two cargo processes on one target dir.** Cargo takes an exclusive lock on
   `target/`. A second `cargo test --workspace` does not run in parallel -- it
   *blocks*, silently, for as long as the first one takes. One such orphan sat
   14 minutes at 0.3s of CPU. Before launching a long build, check nothing else
   is already running:

   ```bash
   pgrep -fl "cargo (test|clippy|build)"
   ```

`scripts/lint-changed.sh` maps changed files to workspace members via
`cargo metadata` and passes `-p` for only those. It escalates to the full
workspace when `Cargo.toml`, `Cargo.lock`, or the toolchain file changes, and
ignores paths that belong to no crate (`docs/`, `.planner/`).

---

## Planning

Outstanding work lives in **the planner** (single source of truth). See it for priorities and status.

**Never add a feature, phase or task without asking Antonio first** — see § 0, point 3.

---

## Known Issues (from code review)

See `niri-compatibility-review.md` for full details. Key issues:

| ID | Issue | Severity | Status |
| ---- | ------- | ---------- | -------- |
| K1 | Prefix mode hardcodes `ctrl=false` | Critical | ✅ **FIXED** — passes real modifier state |
| K2 | Prefix key not configurable | High | ✅ **FIXED** — `prefix = "ctrl+b"` in config |
| K3 | No prefix timeout | Medium | ✅ **FIXED** — 500ms auto-exit |
| K4 | Shift+special-char bindings fail on some layouts | High | ✅ **FIXED** — `KeyCombo::parse()` maps shifted symbols |
| K5 | Registry bypasses (direct function calls) | High | ✅ **FIXED** — all routing through `registry.execute()` |
| L2 | Proportion widths not persistent | High | Open |
| L4 | Focus up/down conflated with workspace switch | Medium | ✅ **FIXED** — `j/k` stay within workspace; `u/d` switch |
| L6 | Tabbed display, maximize, fullscreen dead code | Medium | Open |
| N1 | PaneSelect/Swap limited to 52 labels | Low | By design — use sidebar for >52 panes |

---

## Key NIRI References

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
| `Layout<W>` | `Session` | Top-level with overview + workspace switch |
| `ViewOffset` | `ViewOffset` | Three-state horizontal scroll |
| `Monitor` | (not implemented) | heca is single-window; monitor = output is future |

---

## Workflow Rules for Future Phases

- Before starting a new phase, use the `/grill-me` skill to acquire as much information as possible and have a clear plan.
- At the end of tasks, wait for user approval before committing and creating a PR.
- When the session is about to run out of tokens (70/80%), write a detailed handoff with all information for restart without losing context.

### One task, one worktree

Each task is done in its **own git worktree**, in its own folder, branched from `main` — never in the main checkout and never reusing another task's worktree. The folder and the branch carry the **same name**: `heca-<phase>-<task>` — the phase's three digits and the task number, e.g. `heca-045-575` for `P045(F006)/T575`.

1. **New task** → from `main`, run in the main checkout:
   `git worktree add -b heca-045-575 ../heca-045-575 main`.
2. **Work only in that worktree.** The **planner is the one in the main checkout**,
   `/Users/antonio/projects/heca/.planner`: every planner call reads and writes that one, never a copy
   inside the worktree. A worktree carries its own checkout of `.planner/` — it is never the
   authority, and it is never edited.
3. **When the work is done, stop.** Do **not** commit, do **not** push, do **not** open a PR. Report
   what changed and wait for Antonio's review and check.
4. **Only after his OK** → commit, push, open the PR.
5. **After the PR is merged** → remove the worktree and its folder
   (`git worktree remove ../heca-045-575`) and delete the merged branch.
6. Never leave a finished task's worktree or merged branch lying around — a stale worktree is how
   state and `.planner` edits get confused across tasks.

## Agent Rules

### Workflow / Step Control

1. Before each step or sub-step, explicitly verify what has already been done, what will change next, and why.
2. Before making changes, state the next action and the validation you will run after it.
3. Do not start a new phase or major sub-phase until the current one is clearly complete and the user has approved the next step.
4. Before any new phase or major sub-phase, use the `/grill-me` skill first.
5. Double-check all details before updating checklists, handoffs, commits, or PRs.

### When Reading Code

1. Read `docs/architecture.md` for context first, and load the planner (`/planner load`) for what is being worked on.
2. Read `docs/niri-wiki/` when working on layout features.
3. Check `heca/src/input/` and `heca-config/src/theme.rs` for keybinding concerns.
4. Check `heca/src/app/registry/actions/` for registry setup and bypasses.
5. Run `cargo check` before and after changes — the project must compile.

### When Writing Code

1. Use the NIRI layout engine, not BSP (`pane.rs` is dead reference code).
2. Always use `Rectangle` from `layout/types.rs`, not `Rect` from `types.rs`.
3. **Every WM action goes through `registry.execute()`** — no direct function calls in event handlers.
4. Add new keybindings to both `keybindings.default.toml` (defaults) and `heca/src/input/` (the action enum and its name / argument builders); every keybinding and theme variable must be configurable from `config.toml`/`keybindings.toml`.
5. Test prefix mode: verify both plain key and Ctrl-modified key bindings work.
6. Do NOT remove or refactor layout code without consulting `docs/niri-wiki/`.
7. **NEVER add `#[allow(dead_code)]` without a clear reason.** Remove dead code instead. If a lint must be suppressed, add a `//` comment explaining why right above the attribute.
8. **After every task, run `./scripts/lint-changed.sh` (clippy on the crates you touched) and `./scripts/lint-changed.sh test`, and fix all warnings.** Never lint every crate: it costs 20+ minutes and `.claude/hooks/cargo-scope.sh` refuses it (see § Commands).
9. **Load `/Users/antonio/.agents/skills/rust/SKILL.md` and run a formal review against its rules before EVERY commit.** This is non-negotiable. Then run clippy, then commit. Never skip this.

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

Rules:
- For codebase questions, first run `graphify query "<question>"` when graphify-out/graph.json exists. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
