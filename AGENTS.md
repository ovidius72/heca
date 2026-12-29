# heca — Agent Guide

> How an agent works on heca: the skill, the pre-flight, worktrees, the planner, commits. What heca
> *is* and how its code is written lives in [`docs/`](docs/README.md) — one home, decision D26 in
> [`docs/ui-model.md`](docs/ui-model.md). This file only points there.

## ⭐ Read the skill first — every agent, every task

Before any work on UI, components, widgets, state, actions or extensions — and before proposing
any API — read the project skill **`.agents/skills/heca-develop/SKILL.md`** and its examples
(`references/example.md` in the same folder), and **`.agents/skills/rust-best-practices/SKILL.md`**
with its `references/` chapters. They say how to work on heca. Where this file
disagrees with it, the skill wins and the disagreement is reported.

---

---

## Where everything is

Read the page before touching what it covers. Each is the one place its subject is written down.

| before you… | read |
| --- | --- |
| design anything: views, state, actions, events, lifecycle | [`docs/ui-model.md`](docs/ui-model.md), [`docs/lifecycle.md`](docs/lifecycle.md) |
| listen to named window events | [`cx.on(["session.changed", "pane.status.changed"], handler)` in the component's own `on_mount`](docs/components.md#listening-to-named-window-events): any listed name, one callback per matching emission, one subscription until unmount. This is not a live-prop reaction. |
| observe a widget changing direct parent | [`cx.on("component.parent.changed", handler)`](docs/lifecycle.md#a-move-keeps-the-component): any mounted widget, no `key` required. Not a dock placement event or a lifecycle hook. |
| write or review a lifecycle hook or a lifetime-bound reaction (including C9) | **[D23: declare it inside the component's own lifecycle methods. No use-site prop, `.watch(..)` or two-argument `.on_change(..)`. Only the runtime invokes hooks.](docs/lifecycle.md#ownership-rule-d23)** |
| start a native app, mount its root or change how a host draws a frame | [`docs/ui-model.md` § 3.11](docs/ui-model.md#311-the-application-root-exists) |
| write a widget or a component — THE SYNTAX, THE EVENTS, the recipe | [`docs/components.md`](docs/components.md) |
| place a widget, component or tree builder in `<name>/mod.rs` | [UI Model §3.9](docs/ui-model.md#39-where-a-component-lives) and [D20 checks](docs/development.md#component-folders) |
| touch the widget model, `ViewNode`, input handling — RULE ZERO, the event traps | [`docs/widget-architecture.md`](docs/widget-architecture.md) |
| build any UI (the catalog; the thing you need usually exists) | [`docs/widgets.md`](docs/widgets.md) |
| arrange anything with more than one part | [`docs/layout.md`](docs/layout.md) |
| add a layer, surface, overlay, modal or a button on a new surface | [`docs/surface-compositor.md`](docs/surface-compositor.md) |
| touch pick letters, chrome buttons, tooltips | [`docs/hint-architecture.md`](docs/hint-architecture.md) |
| add or change an action, a policy, a registry entry | [`docs/actions.md`](docs/actions.md) |
| add or change a key, a mode, a prefix rule | [`docs/keybindings.md`](docs/keybindings.md) |
| add a setting, a program, a pane chip or button | [`docs/configuration.md`](docs/configuration.md) |
| touch the layout engine, frost, crate layout, conventions | [`docs/architecture.md`](docs/architecture.md), [`docs/niri-wiki/`](docs/niri-wiki/README.md) |
| build, lint, test, release | [`docs/development.md`](docs/development.md) |

The full index is [`docs/README.md`](docs/README.md).

---

## ⛔ STOP — read this before writing code (the mistakes that get work rejected)

These are made over and over. **Violating any = redo.** THE SYNTAX, THE EVENTS and the steps to build
a component are in [`docs/components.md`](docs/components.md) — read them first.

## ⭐ heca-pro builds on heca — keep its API compatible, and it follows the same syntax

heca-pro (the commercial edition, a separate repository) is built on top of heca through what
feature F012 "Ready for heca-pro" delivered: heca as a library and its extension entry point, the
server/client split and its wire protocol, sessions, the RPC line format, extension services and
the widgets.

- **A change to that surface is said, never silent.** Renaming or removing a public type, function
  or builder, changing an RPC line, a wire message or an event's shape removes the old form in the
  same change — no deprecated name is kept beside the new one — and the change says which names
  went, so heca-pro refactors when it moves its pin (D19 in docs/ui-model.md).
- **heca-pro follows the same syntax** ([`docs/components.md`](docs/components.md)): every widget and component it writes is declarative
  and nested in the same shape, and its own `AGENTS.md` states the same rule.

## THE PRE-FLIGHT — three answers and two rules, BEFORE the first line of code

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
     (`FolderLine`). Its `mod.rs` carries the widget-vs-component test.
   - **Surface-local components**, including [PaneCard](heca/src/chrome/surfaces/expose/pane_card/mod.rs),
     [PaneRow](heca/src/providers/workspaces/pane_row/mod.rs) and the
     [pane shell](heca/src/chrome/panes/pane/shell/mod.rs). Follow [§3.9](docs/ui-model.md#39-where-a-component-lives)
     when a second surface needs one.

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
   **file it in the planner**, not in a prose list: an "open gaps" section in a doc is how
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
   someone has to hold in their head to change it safely. **Aim under 600 lines; 800 is the hard stop —
   above 800, stop and agree a split** before adding to it (decision D20 in
   [`docs/ui-model.md`](docs/ui-model.md)). Those numbers come from this codebase,
   not from taste:
   components written to [the recipe](docs/components.md#how-to-structure-and-build-a-component--the-recipe-with-a-worked-example)
   land at 60–450 on their own (`chrome/surfaces/expose/` is 59 / 146 / 156 / 268 / 274 / 309 / 398 / 453,
   `chrome/panes/pane/` is 56 / 81 / 112), and a file above 800 is a file doing several jobs — a chrome
   file holding host logic and UI composition together is the same defect. Length is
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
   needed it first. This is ⭐⭐ RULE ZERO stated up front; [its section](docs/widget-architecture.md#8--rule-zero--a-capability-is-one-builder-on-the-widget) is the full form.

**The tell you are about to fail this**: you are writing `paint`, a measure, a hit-test, a scroll
offset, or an event-forwarding `match` inside a widget or the app. Every one of those is some
existing widget's job. Stop and answer the three questions.

## ⛔ `key` IS OPTIONAL. A WIDGET NEVER HAS TO BE NAMED

**Never gate a capability on `Base::key` being present**, and never add `.key("…")` at a call site so
that something *else* works. A widget that declares none still has an identity, derived from its
content. Any capability needing to know *which* widget takes the declared key when there is one and
the derived identity when there is not — one function, read by every side.

**Full rule, with the two capabilities that shipped broken this way and the code to copy:**
[`docs/widgets.md` → "`key` is OPTIONAL — never require one, and never gate on one"](docs/widgets.md).
It lives there because it is a rule for **anyone building on the library**, not only for agents.

## No "for now" fixes left behind

- Do **not** land temporary workarounds, degraded fallbacks, or "we'll fix this later" code as the final state of a task.
- If a bug needs a real architectural fix, implement that fix in the same task before closing it.
- If work truly cannot be completed in the task, record the follow-up in the planner — proposed to Antonio first (pre-flight question 3) — **before** stopping. Untracked cleanup debt is a bug.

## ⛔ A test heca you start, you stop — every time, the same turn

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

## Release

A new version is published **only** by pushing a tag `vX.Y.Z` equal to the workspace version in
`Cargo.toml`; nothing else makes a release. The workflow and the steps are in
[`docs/development.md` § Releasing](docs/development.md#releasing).

---

## Planning

Outstanding work lives in **the planner** (single source of truth). See it for priorities and status.

**When Antonio agrees to a signature or contract, record it immediately as an Accepted
Decision in the canonical planner.** Update the existing decision if it covers the same
contract. Preserve the exact author-facing call, its behaviour and the scope of the agreement;
distinguish what is accepted from what is implemented. A checklist, chat or handoff is not a
substitute. On resuming, read the decision before proposing or implementing a different form.

**Never add a feature, phase or task without asking Antonio first** — see the pre-flight, question 3.

---

## Workflow Rules for Future Phases

- Before starting a new phase, use the `/grill-me` skill to acquire as much information as possible and have a clear plan.
- At the end of tasks, wait for user approval before committing and creating a PR.
- When the session is about to run out of tokens (70/80%), write a detailed handoff with all information for restart without losing context.

### One task, one worktree

Each task is done in its **own git worktree**, in its own folder, branched from `main` — never in the main checkout and never reusing another task's worktree. The folder and the branch carry the **same name**: `heca-<phase>-<task>` — the phase's three digits and the task number, e.g. `heca-045-575` for `P045(F006)/T575`.

1. **New task** → from `main`, run in the main checkout:
   `git worktree add -b heca-045-575 ../heca-045-575 main`.
2. **Work only in that worktree.** The **planner is the one in the main checkout**
   (its `.planner/` folder): every planner call reads and writes that one, never a copy
   inside the worktree. A worktree carries its own checkout of `.planner/` — it is never the
   authority, and it is never edited.
3. **When the work is done, stop.** Do **not** commit, do **not** push, do **not** open a PR. Report
   what changed and wait for Antonio's review and check.
4. **Only after his OK** → commit, push, open the PR.
5. **After the PR is merged** → remove the worktree and its folder
   (`git worktree remove ../heca-045-575`) and delete the merged branch.
6. Never leave a finished task's worktree or merged branch lying around — a stale worktree is how
   state and `.planner` edits get confused across tasks.

---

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
3. Check `heca/src/input/` and `heca-config/src/keys.rs` for keybinding concerns.
4. Check `heca/src/app/registry/actions/` for registry setup and bypasses.
5. Run `cargo check -p <crate>` before and after changes — the project must compile.

### When Writing Code

1. Use the NIRI layout engine, not BSP.
2. Use `Rectangle` from `heca-core/src/layout/types.rs` for geometry.
3. **Every WM action goes through `registry.execute()`** — no direct function calls in event handlers.
4. Add new keybindings to both `keybindings.default.toml` (defaults) and `heca/src/input/` (the action enum and its name / argument builders); every keybinding and theme variable must be configurable from `config.toml`/`keybindings.toml`.
5. Test prefix mode: verify both plain key and Ctrl-modified key bindings work.
6. Do NOT remove or refactor layout code without consulting `docs/niri-wiki/`.
7. **NEVER add `#[allow(dead_code)]` without a clear reason.** Remove dead code instead. If a lint must be suppressed, add a `//` comment explaining why right above the attribute.
8. **After every task, run `./scripts/lint-changed.sh` (clippy on the crates you touched) and `./scripts/lint-changed.sh test`, and fix all warnings.** Never lint every crate: it costs 20+ minutes (see [`docs/development.md` § Commands](docs/development.md#commands)). This holds for every agent, whatever tool it runs in.
9. **Load `.agents/skills/rust-best-practices/SKILL.md` (at the repository root) and its `references/` chapters and run a formal review against its rules before EVERY commit.** This is non-negotiable. Then run clippy, then commit. Never skip this.

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

Rules:
- For codebase questions, first run `graphify query "<question>"` when graphify-out/graph.json exists. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
