# State — where heca keeps what it knows, and how everyone reads and changes it

*The contract for decision D8 in [ui-model.md](ui-model.md), agreed in P114(F013)/T598. Each part is
marked **[exists]** (in the code today) or **[decided]** (agreed, being built). Read this before
adding anything that the app must remember, show in more than one place, or let a script, an
extension or a plugin see.*

## The rule in one paragraph

Every piece of state has **one owner and one home**: a *State*, declared by name. Its value is made
of **live values** — read it and you follow it; when it changes, what reads it updates by itself.
**Nobody writes a State directly.** Everyone — heca's own code, an extension, a plugin, a key, a
script — sends an **action by name**; the server runs the action, which produces **operations** on
the State; the server applies them and sends them to every window, and each window applies the same
operations to its own copy. One way to read, one way to write, the same for every author.

```mermaid
flowchart LR
    subgraph Senders["who asks for a change"]
        btn["a button / a key / the palette"]
        ext["an extension"]
        plg["a plugin (WASM)"]
        rpc["a script (heca rpc)"]
    end
    subgraph Server["server — the true value"]
        act["action handler<br/>(by name)"]
        reg["registry<br/>check ids · one transaction<br/>apply · inverse"]
        st[("State<br/>live values")]
        ev["event<br/>pane.cwd.changed …"]
    end
    subgraph Window["each window — a copy"]
        cp[("same State<br/>same apply")]
        ui["widgets<br/>follow the values"]
        view["window view<br/>focus · scroll · animation"]
    end
    btn & ext & plg & rpc -->|"Intent by name"| act
    act -->|"operations"| reg --> st
    reg --> ev
    reg -->|"Ops {state, seq, ops}"| cp --> ui
    view --> ui
    ev -->|"heca rpc --events"| rpc
```

## Server and windows

heca runs as two kinds of process, each on one thread:

| | what it holds | who changes it |
|---|---|---|
| **the server** | the true value of every State; outlives windows | its action handlers, and only them |
| **a window** | a copy of each State it is allowed to see, plus its own *window view* | the operations the server sends it |

- **What is shared** lives in a State: workspaces, columns, panes, floating panes, widths and
  heights as shares, user-given names; each pane's runtime facts (folder, process, status, title,
  git, agent report, flash); the sessions.
- **What belongs to one window** is never shared: which workspace it shows, the focused column and
  pane, the scroll offset, the window size, animations, a drag in progress. It lives in that
  window's view and costs no message.
- **Applying is pure.** An operation changes a State the same way on the server and in every window:
  it never reads the clock, the window size or an animation. So every copy reaches the same value.
- **On the wire** a window receives `Ops { state, seq, ops }`. A whole snapshot travels only when a
  window attaches, when it missed a message (a gap in `seq`), or when applying failed — and it is
  merged into what the window already has by id (`State::restore`, the same path as a load), so
  nothing on screen is rebuilt. [decided]
- **A window sees only what it may**: each State says what one window is shown (for the layout, the
  session it is attached to). Two windows on different sessions never receive each other's
  operations. [decided]
- **Versions**: each State has a schema version. A window and a server that disagree on one are told
  so once ("heca was updated while its server was running: restart heca") — never a loop. [decided]

One change, from the click to every window:

```mermaid
sequenceDiagram
    participant W1 as window 1
    participant S as server
    participant W2 as window 2
    W1->>S: Intent "close_pane" pane_id=7
    S->>S: handler → operations
    S->>S: registry: check ids, apply as one transaction
    S-->>S: event pane.removed (scripts, services)
    S->>W1: Ops { layout, seq 42, [PaneRemoved 7] }
    S->>W2: Ops { layout, seq 42, [PaneRemoved 7] }
    W1->>W1: same apply → the pane's widget unmounts
    W2->>W2: same apply → the pane's widget unmounts
```

When a window misses a message, or a window attaches:

```mermaid
sequenceDiagram
    participant S as server
    participant W as window
    S->>W: Ops { layout, seq 43 }
    Note over W: holds seq 41: 42 is missing
    W->>S: resync layout
    S->>W: snapshot of layout (what this window may see)
    W->>W: merge by id — kept items keep their widgets,<br/>only what differs changes
    S->>W: Ops { layout, seq 44 } …
```

Today [exists]: the server sends every window the whole session on every change *and* the changes
(`heca/src/server/session/publish.rs`); the window rebuilds its copy each time
(`heca/src/app_state/client_updates.rs`). That double path is what this contract removes.

## Live values — `heca-reactive`

The values everything is made of live in one small crate that every other heca crate can use.
[exists, being finished]

```rust
use heca_reactive::{SignalGet, SignalUpdate, create_memo, signal};

let count = signal(1);                          // a live value
let double = create_memo(move |_| count.get() * 2);   // derived, recomputed only when count changes
count.set(4);                                   // writing the same value again wakes nobody
assert_eq!(double.get(), 8);
```

- `batch(|| …)` makes several writes one change: readers run once, after the last.
- A **Scope** is where values are made and when they are freed: every column, pane or list item has
  its own, disposed when it is removed, so a long session does not grow.
- A State's readers get **read-only** values: there is no `set` outside the State's own `apply`.
- Values belong to the thread that made them; another thread sends a message instead.

## A State

```rust
pub trait State: 'static {
    type Op;        // what can happen to it — plain, serialisable data
    type Id;        // how its parts are named (a column id, a room id…) — serialisable
    type Content;   // its plain, serialisable form, for snapshots and saving

    fn name(&self) -> Name;              // "layout", "chat.unread" — read once, at registration
    fn events(&self) -> Vec<Name>;       // every event it raises — read once, at registration
    fn schema_version(&self) -> u32;     // counts up from 1
    fn persisted(&self) -> bool;         // saved with the session — read once, at registration
    /// One step for each older version: `Migration::up_from(1, |content| …)` — on the content
    /// written as data, so the old types never need keeping.
    fn migrations(&self) -> Vec<Migration>;
    /// The States whose parts it holds data about — read once, at registration.
    fn references(&self) -> Vec<Reference>;
    /// The operations that drop its data about the part `id` of `target`.
    fn referencing(&self, target: &Name, id: &serde_json::Value) -> Vec<Self::Op>;
    /// Every part of `target` it holds data about — asked after a load.
    fn referenced(&self, target: &Name) -> Vec<serde_json::Value>;

    /// The ids `op` names, creates and removes — checked by the registry, in one place.
    fn ids(op: &Self::Op) -> OpIds<Self::Id>;
    /// Its own rules for `op`, against the value before the transaction; earlier operations of the
    /// same transaction reach it only through their ids (`pending`).
    fn check(&self, op: &Self::Op, pending: &Pending<'_, Self>) -> Result<(), ApplyError>;
    /// Change; return the operation that undoes it. Runs only after `ids` and `check` passed.
    fn apply(&mut self, op: &Self::Op) -> Result<Self::Op, ApplyError>;
    fn contains(&self, id: &Self::Id) -> bool;
    /// The event `op` raises, with its inverse — which holds what a removal took away.
    fn event(&self, op: &Self::Op, inverse: &Self::Op) -> StateEvent;
    fn snapshot(&self) -> Self::Content;
    /// Hold `content`, keeping every part it already has by id (`KeyedVec::reconcile`): the one
    /// way saved content comes back and a window catches up with a snapshot.
    fn restore(&mut self, content: Self::Content) -> Result<(), ApplyError>;
}
```

[exists] in the `heca-state` crate, with the `Registry`. The name, the events and the schema version
are the State's own data, not constants of its type, so one type can be many States: every plugin
State is the one generic `DescribedState` under the name its description gives. A `Name` is written
in the code (`Name::of("layout")`) or read at runtime, and two names with the same words are the
same name. Native code reaches a State with a typed key — `StateKey::new("layout")` — and the
registry checks at registration that the key names that State. The shape generalises the extension
`Service` that exists today (`heca/src/entry/service/mod.rs`), so there is one mechanism, not two.

What the registry does for every State, so no State repeats it:

- **Ids are checked in one place**: an operation that names or removes a missing id, or creates one
  that already exists, is refused. The check runs over the whole transaction, so an operation sees
  what the earlier ones created and removed: "insert column C, then move a pane into C" passes,
  "remove X, then rename X" is refused. [exists]
- **One action is one transaction**, the whole change or nothing. Every operation's ids and rules
  (`check`) are checked **before the first is written**, so a refused transaction changes nothing
  and wakes nobody — a live value that was written and put back would still wake its readers, so
  nothing is written until everything has passed. Then the operations apply in one batch, and
  readers wake once, after the last. An `apply` that fails after its checks passed is a defect in
  that State: the operations before it are undone with their inverses, so the value is as it was,
  but they were written, so its readers may run once — in that case only. Only a complete
  transaction is sent to windows. [exists]
- **Positions are given by reference, never by number**: "insert after column X", not "at 3".
- **References across States are declared**: a State holding data about another State's parts says
  so (`references`: `Reference::to("layout", OnRemove::Clear)`), and says which of its operations
  drop its data about one of those parts (`referencing`). When a transaction removes such a part,
  the registry asks every State holding data about it — once each, with every part removed in the
  States it refers to — and either joins their clearing operations to the same transaction
  (`OnRemove::Clear`), checked like any other, or refuses the whole transaction while data is there
  (`OnRemove::Refuse`). It follows the chain: clearing a pin in `chat.pinned` that `chat.notes`
  refers to clears the note too. A part removed and brought back in the same transaction was never
  gone, and the data about it stays. The clearing runs in the order the parts were removed, so it is
  the same on every run. Nobody listens for "column removed" by hand. [exists]
  - **Targets are registered first.** A State is registered after every State it refers to — an
    extension's States after heca's — and is refused otherwise; a State naming itself is refused
    (ties between the parts of one State belong in its own `apply`); a State others refer to is
    unregistered only after them. So the references can never form a loop, and the registration
    order is the order the registry walks them in.
  - What happened is told per State: a transaction that cleared other States' data hands back what
    undoes each (`Applied::undo` for its own State, `Applied::undo_of(&KEY)` for each cleared one,
    in the order `Applied::cleared` gives).
  - A refusal says who refused: `TransactionError::Refused { state, at, error }` (an operation of
    `state`, its own or a clearing one), `TransactionError::Referenced { state, target, id }` (the
    data `state` holds about `id` of `target` refuses the removal), `TransactionError::Defect { state,
    at, error, undone }` (an operation failed after its checks — a defect in `state`; every State is
    put back, unless `undone` is false).
- **Events** — every operation of a committed transaction raises its event (`State::event`), in
  order, into the one `EventSink` the registry is given; a refused or undone transaction raises
  none, and an event its State did not declare is refused out loud. The sink is where the server's
  `on(..)` and `heca rpc --events` are plugged in (THE EVENTS), so there is one door. Event names are
  owned by P115(F013)/T605. [exists — the server's door is plugged in with the wire step]
- **Saving**: a State says whether it is saved (`persisted`), its schema version, and one step for
  each older version (`migrations`); a saved State missing or repeating a step is refused at
  registration, so content of any older version always reaches the current one. `Registry::save`
  gives every persisted State's content with its version, as data — where and when it is written is
  the server's. `Registry::load` takes each entry to its State's version and **restores it into the
  registered State by id** (`restore`): a part kept stays, with whoever follows it, only what differs
  is written, so loading what a State already holds wakes nobody. It is the same path a window takes
  to catch up with a snapshot. [exists]
  - **Nothing is dropped silently.** An entry no registered State has (an extension not installed,
    a heca without it), one written by a newer version, or one that does not make its State — a
    step, its content or the State's `restore` refuses it — is reported, its State stays exactly as
    it was before the load (it is put back from its own content if the restore failed halfway), and
    the entry is **kept word for word and written back by every save**. A kept entry whose State is
    registered later is loaded then. When a local edit displaces an unread snapshot and the
    recovery entry is already occupied, `kept[name].additional` preserves the displaced version
    and content. Saving the same snapshot again adds no copy. `Registry::forget(name)` removes
    all recovery versions of that State.
  - **References are checked after a load**: data a State holds about a part its target does not
    have (the target's entry was broken, the file was edited) is cleared by the State's own
    operations (`OnRemove::Clear`), or the State refusing to lose it (`OnRemove::Refuse`) goes back
    as it was and its entry is kept.
  - **A load is heard**: each State restored raises `<state>.restored` (the registry declares it
    for every persisted State, beside the State's own events — `Registry::events_of`), and data
    cleared by the reference check raises the clearing operations' own events — for a State not in
    the file too. Raised once the whole load is done. (`<state>.restored` is a name for the event
    list to take in.)

One action, one transaction — the whole change or nothing:

```mermaid
flowchart TD
    a["action 'split' → operations<br/>1. ColumnInserted after X<br/>2. PaneMoved to the new column"]
    a --> c{"registry: every id<br/>exists / is new?"}
    c -- no --> refuse["refused: nothing changed,<br/>nobody woken"]
    c -- yes --> b["batch: apply 1, apply 2<br/>(each returns its inverse)"]
    b --> ok{"all applied?"}
    ok -- yes --> send["readers woken once<br/>Ops sent to windows<br/>events raised"]
    ok -- "no, 2 failed" --> undo["apply the inverse of 1<br/>inside the same batch"]
    undo --> none["nothing changed, nobody woken,<br/>nothing sent"]
```

A State made of live values, as each window holds it (the layout):

```mermaid
flowchart TD
    L["layout<br/>KeyedVec of workspaces"] --> W1["workspace w1<br/>name: Signal"]
    W1 --> C1["column c1<br/>width: Signal (share)"]
    W1 --> C2["column c2<br/>width: Signal (share)"]
    C1 --> P1["pane p1<br/>height: Signal (share)"]
    C1 --> P2["pane p2"]
    C2 --> P3["pane p3"]
    C1 -. "ColumnResized c1" .-> R["only c1's width wakes:<br/>c1 and the columns after it move<br/>(their x is derived), nothing else"]
```

References across States — an extension's data that depends on heca's:

```mermaid
flowchart LR
    subgraph heca
        col["layout: column c2"]
    end
    subgraph chat["extension 'chat'"]
        pin["chat.pinned: c2 → room 'general'<br/>references layout.column (Clear)"]
    end
    col -.->|"declared reference"| pin
    rm["ColumnRemoved c2"] --> col
    rm -->|"same transaction"| clr["chat.pinned: entry c2 removed"]
```

### Who owns what

| fact | State | saved |
|---|---|---|
| workspaces, columns, panes, floats; order; widths and heights as shares; zoom; user-given names | `layout` | yes |
| each pane's folder, process, status, title, git, agent report, flash | `panes.runtime` | no |
| the sessions: list, names, state | `sessions` | yes |
| shown workspace, focus, scroll, window size, animation, drag | the window's view (not a State) | no |

One fact, one row. A new fact goes into the State that owns that kind of fact, or into a new State
— never into a second place.

## Reading state

The same read everywhere: a live value, never a snapshot taken once.

```rust
// heca's own code and a native extension — the surface's controller reads, its components take values
let layout = heca::store().get(LAYOUT);                 // typed key: a wrong type does not compile
Flex::row().child(layout.columns().keyed(|c| c.id, ColumnShell::new))   // rows kept by id

// listen for a change instead of showing it
cx.on("pane.cwd.changed", |ev| …);                     // a component or provider, in a window
rooms.on("session.changed", |rooms, cx, ev| …);         // an extension's service, on the server

// a plugin (WASM)
on("chat.unread.changed", |ev| …);                      // through the event bridge

// a script
// heca rpc --events
```

Components never call `store()`: the surface's controller does, and hands values to its components
(D5, D13). The syntax check refuses `store()` anywhere else. [decided]

```mermaid
flowchart LR
    store[("store()<br/>read-only live values")] --> ctl["the surface's controller<br/>(a dock, the window root, a bar)"]
    ctl -->|"values as props"| comp1["component"]
    ctl -->|"values as props"| comp2["component"]
    comp1 --> wid["widgets<br/>follow the values"]
    comp2 --> wid
    comp1 -.->|"never"| store
```

## Changing state

Always an action by name. The same action can be sent from a button, a key, the palette, a script or
another extension.

```rust
// from a widget
Button::from("Close").on_click(|ev| ev.dispatch(Intent::new("close_pane").arg("pane_id", id)))
```

```toml
# from a key (keybindings.toml)
[keys]
"prefix+x" = "close_pane"
```

```sh
# from a script
heca rpc close_pane pane_id=7
```

The action's handler runs on the server and returns operations; the registry checks them, applies
them as one transaction, sends them to the windows and raises their events.

## Adding state

### In heca (a new feature)

1. Find the State that owns this kind of fact (the table above). If it fits, add the field and, if
   it needs one, an operation to that State's `Op` — the compiler then makes `apply` handle it.
2. If it is a new kind of fact, declare a new State in the module that owns the feature:

```rust
pub struct Bookmarks { items: KeyedVec<BookmarkId, Bookmark> }   // made of live values
pub enum BookmarkOp {
    Added { after: Option<BookmarkId>, bookmark: BookmarkContent },
    Removed { id: BookmarkId },
}
pub const BOOKMARKS: StateKey<Bookmarks> = StateKey::new("bookmarks");
impl State for Bookmarks {
    type Op = BookmarkOp;
    type Id = BookmarkId;
    type Content = BookmarksContent;
    fn name(&self) -> Name { BOOKMARKS.name().clone() }
    fn events(&self) -> Vec<Name> { vec![Name::of("bookmark.changed")] }
    fn schema_version(&self) -> u32 { 1 }
    fn ids(op: &BookmarkOp) -> OpIds<BookmarkId> { … }       // Added: names `after`, creates its id
    fn check(&self, op: &BookmarkOp, pending: &Pending<'_, Self>) -> Result<(), ApplyError> { … }
    fn apply(&mut self, op: &BookmarkOp) -> Result<BookmarkOp, ApplyError> { … }  // returns the inverse
    fn event(&self, op: &BookmarkOp, inverse: &BookmarkOp) -> StateEvent { … }
    fn persisted(&self) -> bool { true }
    fn migrations(&self) -> Vec<Migration> { Vec::new() }        // version 1: nothing older
    fn restore(&mut self, content: BookmarksContent) -> Result<(), ApplyError> {
        self.items                                               // kept by id, never rebuilt
            .reconcile(content.items, Bookmark::new, Bookmark::set)
            .map_err(|refused| ApplyError::Content(refused.to_string()))
    }
    …
}
```

3. Declare the actions that change it, each returning operations.
4. Write the tests every State gets: the same operations give the same value on two copies; each
   operation followed by its inverse gives back the value it started from; a failed transaction
   leaves nothing changed and wakes nobody; restoring its own snapshot wakes nobody; content saved
   by every older version loads.

The layout's operations are a fixed set owned by heca (add, remove, move, resize, rename for
workspaces, columns, panes and floats). Every layout action — split, take, float, swap — is a
sequence of them. A new way of laying out (a pinned column) is added in heca, because the engine's
rules about geometry, focus and scrolling need one owner.

### In a native extension (Rust, like heca-pro)

The same trait, the same registry, the same reads and writes — an extension declares its own State
in its own namespace:

```rust
let chat = heca::extension("chat");
pub const UNREAD: StateKey<Unread> = StateKey::new("chat.unread");
chat.state::<Unread>();                                   // registered once, before heca::run
chat.action("mark_read").run(|cx, intent| {
    Ok(vec![UnreadOp::Cleared { room: intent.text("room_id")? }])
});
```

Underneath, a State is registered with `Registry::register(&KEY, state)` — after heca's States, when
it refers to them — changed with `Registry::transact(&KEY, ops)`, and taken out with
`Registry::unregister(&KEY)` [exists]. The extension-facing calls above (`chat.state::<…>()`, an
action returning operations) are the intended shape over them; their names are fixed when the
registry is wired into the server and the app (the AppStore step), and this page is updated then. What is decided: an extension's data about heca's things (a column it pins, a
pane it watches) is its own State keyed by heca's ids, with the reference declared, and it never adds
operations to heca's States. [decided]

### In a plugin (WASM)

A plugin cannot implement a Rust trait, so it **describes** its State and heca runs it through one
generic State (`DescribedState`) on the same path — same checks, transactions, wire and events.
[decided]

```json
{
  "state": "chat.unread",
  "schema_version": 1,
  "persisted": false,
  "model": {
    "rooms": { "list": true, "id": "room_id",
               "item": { "room_id": "string", "name": "string", "count": "integer" } }
  },
  "events": { "Set rooms.count": "chat.unread.changed" }
}
```

Its operations are four, the same for every plugin: **Set** a value, **Insert** an item after
another, **Remove** an item, **Move** an item after another. Its action handlers run on the server
and return them:

```rust
#[action("chat.mark_read")]
fn mark_read(args: Args) -> Ops {
    Ops::new("chat.unread").set(("rooms", args.text("room_id"), "count"), 0)
}
```

The server checks them against the schema, the plugin's own namespace (a plugin writes only its
own States) and the size and rate limits, then applies them like any other.

```mermaid
flowchart LR
    desc["plugin description<br/>JSON Schema of chat.unread"] --> ds["DescribedState<br/>(one generic State in heca)"]
    trig["button / key / network event"] -->|"Intent chat.mark_read"| wasm["plugin handler (WASM)<br/>runs on the server"]
    wasm -->|"Set rooms.general.count = 0"| chk{"schema · namespace ·<br/>limits"}
    chk -- ok --> reg["registry: same transaction,<br/>wire and events as native"] --> ds
    chk -- no --> err["error, nothing changed"]
    reg -->|"chat.unread.changed"| any["any listener:<br/>plugin, extension, script"]
``` When a plugin is unloaded
its States are removed: readers see that the value is gone, never a stale one.

## What is not allowed

- Writing a State from outside its `apply` — there is no `set` on what `store()` hands out.
- Keeping a fact in two places, or copying a State into another value each frame.
- Reading `store()` inside a component.
- Index positions in operations; reading the clock or the window size inside `apply`.
- A plugin writing another owner's State.

## Counterparts

| here | elsewhere |
|---|---|
| actions by name, applied by the server | Redux actions and reducers; The Elm Architecture |
| operations with `seq`, snapshot on attach or gap | Phoenix LiveView diffs; Figma / Linear multiplayer; Automerge / Yjs (one writer, so no merging) |
| a State made of live values | SolidJS `createStore`; SwiftUI `@Observable`; Flutter `ChangeNotifier` |
| lists kept by id | Solid `<For>`; React `key`; SwiftUI `ForEach(id:)` |
| schema version and migration | Room / Core Data migrations; protobuf versions |
