# P045(F006) — cold-start context for an agent who knows nothing of heca

Written 2026-11-30 at the end of T575 (the bars; PR #376, merged). This file is the extended part of
the P045 handoff. **Everything marked "verify" is a fact that was true on 2026-11-30 and can have
changed: check it before trusting it** (main's commit, the worktree list, the open tasks, line
numbers — they drift).

## 1. READ FIRST, in this order (mandatory, not optional)

1. The planner guide: `/planner load` (or `planner-load`), then `.planner/SKILL.md`. The project
   context it delivers includes the Project Guidelines and the Worktree Lifecycle.
2. **`AGENTS.md`, in full.** It is the operating guide for every agent, and § 0 (the part that gets
   work rejected) says: the pre-flight (which existing widget does this → which planner task covers
   it → else it is a proposal), THE SYNTAX (declarative nested builders, no hand-written styles,
   sizes, colours or child positions), THE EVENTS (`cx.on("name", …)`), the DOM-shaped input model
   (capture → target → bubble; a widget never hit-tests), "a component owns its own input", Rule
   Zero (write the line a plugin author would type; a registry, an id or a crate-private type means
   the API is missing), widget vs component, the "Adding New Actions" checklist, the one-task-one-
   worktree rule and "Agent Rules" (load the Rust review before every commit).
3. `CLAUDE.md` (project): the syntax and the events again, plus the graphify note (`graphify-out/` is
   generated and git-ignored: `graphify update .` once, then `graphify query "<question>"` before
   grepping raw files).
4. `docs/layout.md` before arranging anything with more than one part (Grid with a track template;
   Flex for like things; sizes, spaces, order, shares, the traps).
5. `docs/widgets.md` is a ~580 KB catalog: search it by heading before building ANY UI (Tag, Surface,
   StatusDot, DotStrip, Separator, Grid, Flex, "Providers and regions", "Bars and bar items"), and
   `heca/src/components/` and `heca/src/chrome/<group>/<surface>/` (the pre-flight's three
   inventories).
6. `docs/extending-heca.md` (how another crate adds to heca; the "doors" table) and, before any
   layer, overlay, modal or button on a new surface, `docs/surface-compositor.md`.
7. Before a commit: the Rust review the guide names (`/Users/antonio/.agents/skills/rust/SKILL.md`
   and the `rust-best-practices` skill) — unwrap/expect only in tests, no `allow` without a reason,
   `pub(crate)` over `pub`, doc comments, no TODO without a reference.

## 2. How Antonio works (his rules; some live only in an agent's private memory)

- **Chat in Italian**, code, commits, docs and planner text in English. Component names stay English
  in Italian text (overlay, toast, tooltip, baseline). Short, plain words, the answer in the first
  line; no "you're right", no apologies, no listing past mistakes. End each reply with a "Per te:"
  line (the one thing he has to decide, or "Niente per te.").
- **A question gets its answer BEFORE any tool call**, and the work waits for his next word. He once
  wrote "ohhh rispondi prima di scrivere". A bare observation is not a command either.
- **Never invent, never claim what you did not run.** Say what is verified, what is not, and how. He
  asks "are you sure?" and expects the check to have been done already.
- **Measure, do not guess.** For a visual complaint read the screenshot's pixels (PIL) or print the
  real layout numbers; three guesses of the scale were wrong in T575. He sends 2x (retina)
  screenshots; heights and widths in code are logical px.
- **He drives the GUI.** Launching heca steals his focus; an agent that launched it in the
  background saw it panic at start ("a delegate was not configured on the application", winit,
  macOS; cause never established). Ask first. He runs `cargo run -p heca` and sends screenshots.
- **Never create a planner feature/phase/task unasked**: propose it in one line, create it after his
  yes. Keeping the task you are working on honest (description, checklist, status) needs no asking.
- **Commit and PR only on his word.** One task = one worktree = one branch = one PR; a defect found
  mid-task is fixed in that task's worktree, not filed as a new task. PR only when the task's
  checklist is complete. He commits the planner changes in the main checkout himself; never
  `session.move` into a worktree (the planner is the one in `/Users/antonio/projects/heca/.planner`).
  After a merge: remove the worktree and the merged branch; touch no other worktree.
- **No session link and no archaeology** in commits or PR bodies: say what changed.
- **Library gaps are proposed, not worked around**; a fix is made where no other developer ever has
  to know the problem exists. Colours and spacing come from the theme (`Spacing::Xs/Sm`, theme
  tokens), sizes are shares; no pixel constants. A cleanup never changes the look without asking.
- **Verify by running, and break the test on purpose** to see it go red (copy the file first; never
  `git checkout --` a file with uncommitted work).
- Scope cargo: `./scripts/lint-changed.sh` (clippy + THE SYNTAX), `./scripts/lint-changed.sh test`,
  `./scripts/lint-changed.sh fmt`; never `--workspace`; one cargo at a time (it locks `target/`).

## 3. The open tasks of P045 — one paragraph each (read each task in full before starting it)

**T145 — pick a column by letter as the SUBJECT of an action (priority 1).** A column can already be
picked as a DESTINATION: `move_pane_to_column_pick` (heca/src/actions/builtins/layout.rs), which
opens `InputMode::ColumnPick` (app_state/input_mode.rs) and is handled in handlers/pick/mod.rs;
candidates come from `collect_column_candidates` (app/selection.rs). Column actions
(`move_column`, `swap_columns`, `move_column_to_workspace`) take indices only. Left: let the user
press a key, see a letter on every column, pick one, then (for swap/move) pick the second. **Rule:
do NOT add another `InputMode` variant**; the task says to build on the single picker of
"Step 8 — one picker, not seven" (status planned when this was written; the task text names it
P094(F011)/T457 — verify), because a picker is a widget (a `KeyHintGroup` over the column widgets)
and its continuation belongs to the caller. First step: read that task and AGENTS § 0c/0d and
docs/hint-architecture.md, then ask Antonio whether T145 waits for it or goes with it. Check: he
drives it (key → letters → pick → columns swap; Esc cancels; same look and placement as pane picks).

**T519 — all text from a per-language file (priority 7).** Not started (no `heca-text` crate exists
yet; none of its 7 checklist items is ticked). Proposal in the task, NOT agreed: embedded `en`, other
languages as files, key lookup (`action.close.label`), fallback to English reported once, a test that
fails on a missing or unused key; actions first, then confirm words, then every other surface. The
first checklist item is to agree the open questions with Antonio: file format, text with values and
plurals, user overrides, whether CLI messages are in scope. **Texts added by T575 that this task must
move** (they are English fallback today): the tooltips in chrome/bars/builtin/{status_line,version,
workspace_name,window_title,column_dots,sidebar_toggle}.rs ("Panes in this workspace", "The focused
pane", "What the keyboard is doing", "The version of heca", "The workspace this window shows",
"This window", "The window this one follows", the columns tooltip) and the labels/descriptions of
`bar.add` / `bar.move` / `bar.remove` in actions/builtins/chrome.rs. The task says 158 built-ins;
there are more now — recount.

**T528 — where the user puts a dock is saved across runs, and can be reset (priority 8).** Built and
verified in the task: mouse move of docks (dock header grip; `dock_drop_action` in
chrome/docks/drop.rs → `ReorderContainerBefore/After`, `MoveContainerToRegion`) and the first region
from `[[docks]]` (`ChromeHost::mount_pending`, chrome/docks/host/placing.rs). Left: SAVE the placement
(region, order, share per dock identity `name`+`id`) with the one machine-state helper
`heca_config::state_file::{data_path, write_json}` (schema version, atomic write, never fails on a
missing or broken file), precedence saved → `[[docks]]` → `regions(..)`, a reset action (and RPC),
tests (move → restart-equivalent → same place), Antonio drives it. Keep the file's shape ready for
per-window placement (F012/P104). T564 plans to reuse the same store: build one, not two. Note: RPC
changes to bar items (T575) are kept only until a restart; if bars should persist, that is the same
store, not a new one — ask first.

**T538 — every built-in action gives back its catalog name (priority 12).** Today
`confirm_owner_name` (heca/src/handlers/confirm.rs) hand-maps a raw `WmAction` to its confirm owner
— a second table beside the catalog. Fix at the source: each `WmAction` returns its catalog name (the
reverse of `action_from_name` in crate::input), so built-ins resolve like named/extension actions and
`confirm_owner_name` is deleted; a test that every catalogued action round-trips name → action →
name (break it by removing one arm). **New wrinkle from T575:** `bar.add` and `bar.move` both build
the SAME variant (`WmAction::PlaceBarItem`, input/build/chrome.rs), so the reverse mapping has no
single name for it and a round-trip test will fail. Decide with Antonio: one canonical name, or two
variants. Edge cases already in the task: actions with arguments, extension actions (`<ext>.<short>`).

**T564 — resizable sidebars (priority 14).** Verify first: the task (2026-11-17) says nothing calls
`set_left_size` / `set_right_size` after startup; today only the config RELOAD does (heca/src/lib.rs,
it resets them to the configured width). Still true: no drag, no resize-mode target (`ResizeTarget`
has only Column and Pane, input/vocabulary.rs), no Splitter between a sidebar and the scrolling area
(the Splitter widget is used only for column and pane dividers). Plan in the task: ONE region-resize
door (a `region` target on `resize`, or a new action — decide, no second path) used by mouse, resize
mode and RPC, reporting through `set_left_size`/`set_right_size` so `RegionSizeChanged` fires; the
mouse side reuses the `Splitter` widget on the sidebar's inner edge (never a hand-written hit test);
clamp to `MIN/MAX_SIDEBAR_WIDTH`; persist with T528's store; fix docs/chrome-and-ui.md (~line 63 says
a region is resizable — false) and document keys. Checks: headless tests, Antonio's eye check.

**T596 — bar.list (priority 16, new).** `heca rpc bar.list bar=…` → JSON, one entry per item
including hidden ones: `{id, bar, side, position, order, flex, shown}`. Blocker: an action can only
answer ok or an error (`ActionResult = Result<(), String>`); a window must answer an RPC with data,
and the bars' items live only in a window. Check P107(F006) (UI inspector + JSON inspection over the
RPC connection) first — it may plan that channel; one door, no second path beside `list-actions`.
`BarHost::list` was removed as dead code; its first version is in commit db31255c (listed only shown
items).

## 4. The bars (T575) — where the code and its tests are

- Code: `heca/src/chrome/bars/{item.rs, door.rs, host/mod.rs, builtin/*.rs}` (BarItem, `bars()`,
  BarHost, heca's items), `chrome/window/scene/bar.rs` (the shell), `chrome/window/bar_state.rs`
  (the per-frame mirror: status, workspace name, title/follow, column window),
  `chrome/state/bars.rs` (BarState signals), `handlers/bars.rs` + `actions/builtins/chrome.rs`
  (`bar.*` verbs), `heca-config/src/bars.rs` (`[[bar_items]]`). Library: `heca-grid-ui` widgets
  `dot_strip.rs`, `status_dot.rs`, `surface.rs`, `component/model.rs`, `builders/live_value.rs`.
- Tests: BarHost behaviour in `bars/host/tests.rs`; the compile-fail "a dock is not a bar item"
  doctest in `bars/door.rs` (`cargo test -p heca --doc -- bars`); the shell in
  `scene/tests/mod.rs` (helper `built_bar`; toggle identity, status follows, colours, a chip's
  distances from the bar's edges, the frame stays still, the bar never exceeds its box);
  `window/bar_state.rs` (column window in fractional units); `grid-ui/tests/display.rs` (DotStrip,
  Dim, Active, outlined); `scene/tests/regions.rs` (docks share a region); `docks/host/
  region_list_tests.rs` (a dock entry naming a bar); `heca/tests/public_authoring.rs` (every
  exported widget needs an external construction example — a new widget fails it).
- Run: `./scripts/lint-changed.sh`, `./scripts/lint-changed.sh test`, and a scoped doc check
  `cargo doc -p heca -p heca-grid-ui --no-deps --document-private-items` (broken links in
  heca-grid-ui `command_palette` and `message_list` are older than T575 and fail `-D warnings`).
- The full text of T575 (interface, what was built, library pieces, decisions) is
  `.planner/docs/t575-bars.md`.

## 5. Open proposals (NOT filed — need Antonio's yes)

A pane gap that applies only BETWEEN panes, like CSS grid (not at the outer edges): heca-core
scrolling lays columns from y = gaps and shortens them by 2·gaps (`laid_out_columns`,
`pane_heights`, `LayoutOptions.gaps`, `effective_pane_gap`), and the sidebar shell has its own
`padding(look.gap)` (`[appearance.sidebar] gap`, default 12); then an explicit window padding would
be needed. It would remove the air above the bottom bar's chips. Also open for him: removing the
empty `ChromeSignals` (a public-API change through `BuildCx`).
