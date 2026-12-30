---
name: heca-develop
description: How to work on heca and on programs built on it (such as heca-pro) — how to design and write UI, components, widgets, state, actions and extensions so they stay declarative, reusable and consistent, and how to prove the work is done. Use this skill before writing, changing or reviewing any UI, component, widget, state, action or extension code, before proposing any API or design, and whenever a task touches how something is shown, how state is read or changed, or how a feature is reached from the keyboard — even when the request does not mention components or architecture.
---

# How to work on heca

**Before writing code, read `references/example.md`** in this skill: examples of how code is
structured. They are examples of the shape, not existing code.

## Report every inconsistency, the moment you meet it

The codebase is moving to one model. Every place that does not follow it is a trap for the next
person, and a workaround hides it for good. So when anything — code, docs, a widget, a test, the way
an extension uses heca — does not follow the rules below, tell the maintainer at once: what is
wrong, where, and the fix that removes the whole class of problem. Do not work around it, do not
leave it for later, do not fix it quietly in a different shape.

## Blocking gates

Use these as review questions against the current contracts. Cite the applicable decision,
document or implementation for each finding.

| Gate | Evidence to require |
| --- | --- |
| DRY | Identify the owner of every invariant, conversion, validator, reaction and fixture. Search the widget catalog, shared components and surface-local components. Reject copied workarounds, parallel paths and rules each caller must remember. Check tests for duplicated setup and assertions that merely reproduce the implementation. |
| SOLID | Check one responsibility per module, composition, substitutable implementations, narrow interfaces and dependency direction. Reject unrelated changes, unused helpers, dead production paths, awkward signatures concealing mixed ownership, and production code reachable only from tests. |
| Heca architecture and vertical slice | Trace each capability end to end from its real entry points through owners, adapters and observable results. Inspect imports and placement manually. Enforce crate responsibilities, one controller per surface, reusable widgets in grid-ui, local components beside their surface and shared components on second use. Check D20, one widget or component per `<name>/mod.rs`, private files beside it, aim under 600 lines, agree a split before adding above 800. Vertical Slice describes the trace here. Require a specific feature-folder layout only where the project explicitly mandates it. |
| THE SYNTAX | Inspect the actual author-facing call against [components](../../../docs/components.md), [widgets](../../../docs/widgets.md) and [layout](../../../docs/layout.md). Require declarative nesting, simple DOM-like names, required props once, optional typed builders, the same fixed/live shape, Grid for parts and Flex for like items. Reject positional child lookup, hand-styling, magic sizes, copied layout, manual routing, hit-testing or painting in compositions. Distinguish library machinery from public API. |
| UI Model | Trace ownership and updates using the checks below. Treat manual checks as mandatory even when the syntax checker passes. |
| Rust and correctness | Apply the Rust chapters to ownership, cloning, dispatch, failure propagation, unsafe boundaries, Send/Sync, complexity, allocations, lint suppressions and documentation. Verify valid, invalid, empty and boundary inputs, retries, cancellation, concurrent updates, recovery and idempotency. Flag stale allowances and Clippy design issues. |
| Access and data | Check trust boundaries, plugin and RPC input, permissions, session isolation, secrets, persistence, migration order and existing data. Verify sensitive writes, attribution, partial failure and recovery where applicable. |
| Contracts and integration | Verify actual registry, config, CLI, native extension, plugin and RPC paths. Compare native and described creation and updates, including reserved fields. Check generated metadata and consumers. Apply D19 to renames and replacements, migrate Heca callers, list removed names and heca-pro pin migration impact. Check approval for new contracts and matching syntax rules. |
| UX and verification | Check focus, accessibility, keyboard and pointer parity, pick letters, loading, empty and error states, relevant themes, sizes and clipping. Require evidence for each applicable check below. |

### UI Model checks

- **Construction and state.** Verify runtime-owned `View::render()` once per mount. Pass live
  values through without reading or snapshotting them during construction. Trace controlled
  writes to the caller, local state to its owner, and structural changes to retained children.
  Check granular invalidation, shared derived values and unexpected quadratic work.
- **Lifecycle.** Apply D23 and D24. Check who declares and invokes hooks. Reject lifetime-bound
  reactions installed in constructors or by a parent. Trace mount, appearance, disappearance,
  removal, queued work, guard release and remount. A move preserves identity and state.
  Verify behavior without an explicit key. Distinguish user edits from mounted effects.
- **Events.** Apply [widget architecture](../../../docs/widget-architecture.md) and the relevant
  action and keybinding contracts. Trace capture, target, bubble, focus and handled events.
  Check named events at their single source, action registration, policy and dispatch.
  Distinguish public events from property subscriptions.
- **Time and layout.** Trace frame ownership, timers and animations through the library.
  Check idle, hidden, clipped, closing and removed instances, legitimate future deadlines,
  focus restoration and multi-window effects. Reject per-widget polling or a busy redraw loop.

## Before writing anything

1. **Find what exists and name what you will reuse.** Search the widget catalog, the shared
   components and the components beside the surface you are touching. What you are about to write
   usually exists; writing it again creates a second path that will drift.
2. **Read the project's UI model and widget catalog** for the concrete names. This skill gives the
   way of working; the documentation gives the APIs.
3. **Never write code against an API that is not in the code.** If the model names something that
   is missing, report the gap and use what exists.
4. **Compare every proposal with the DOM, Flutter and SwiftUI**, and use their declarative shape.
   Write the comparison in the proposal — it is how a wrong shape is caught before it is built.
5. **Agree the contract before the code**, for any new API. Commit only on the maintainer's word.

## How UI is written

- **Declarative and nested, in one expression.** Arrange with containers: a row or column for a list
  of like things; a grid with named tracks for anything made of parts.
- **A component shows; it never reads app state.** It receives values — fixed or live — and the
  actions it may send, through its properties. Then it works anywhere: in heca, in an extension, in
  a plugin, in a test without a window.
- **The library builds a component, once.** Changes reach it through live values, not through a
  rebuild. A shape that changes (a list, a part that comes and goes) uses the library's live
  builders, which keep the children that stay. Never read a live value while building; hand it on.
- **One controller per surface reads state** and passes it down as values. Nothing else reads it.
- **A widget takes its state from its caller and writes it back** when the user acts. Never write
  into a widget from outside, and never report a change through a callback carrying a type tag.
- **The layout engine places everything.** Sizes are shares and theme steps; colours, numbers and
  keys come from the theme and the config. Never compute positions or sizes by hand.
- **Never find a child by its position, and never read data by index where a name belongs.**
- **No per-frame code in a widget, no polling, no state copied into the tree every frame.** A value
  that changes notifies whoever follows it.

## State and actions

- **App state lives in one store of live values**, read-only from outside. Read it in a surface's
  controller, or anywhere outside the tree, the same way.
- **State changes only through actions, by name.** Each action is declared once — name, label,
  arguments, policy, handler — and the same path serves the app, extensions, plugins, keys, menus,
  the palette and scripts. An unknown name is never dropped in silence: an error on the command
  line, a notification in the GUI.
- **One way to listen to a change**: a named event, the same everywhere.
- **Before proposing a lifecycle API or value reaction**, apply [D23, including C9](../../../docs/lifecycle.md#ownership-rule-d23). The component owns the behaviour inside its lifecycle methods; never suggest a prop, `.watch(..)` or another use-site builder for it. A control reporting a user edit is a different contract.
- Check **who writes the proposed line** before checking its name or Rust signature. If the parent would write the child's lifetime-bound behaviour, reject the design. If a checklist or an old handoff suggests otherwise, flag the stale text and follow D23; do not ask the maintainer to decide it again.

## No hand-rolled copies, no duplication

- A second copy of something means a capability is missing. Put it once, at the centre, so nobody
  else ever has to know the problem existed.
- Never add a second path beside an existing one.
- A component a second surface needs is moved to the shared place and imported — never copied.
- App concepts never enter the widget library, and a public API must be one a plugin could use.

## Keyboard first

Everything you can act on is reachable by a pick letter, and every picker keeps working. Every
change that touches something actionable is tested by picking it by letter.

## Where code lives

- One module per component, importable by others.
- A surface is a folder: its controller, and one module per component, smallest first.
- Shared components live in one shared place; widgets live in the widget library.
- Files aim under 600 lines; 800 is the hard stop. Above it, agree the split before adding anything.

## Programs built on heca

They pin a heca version. A public change removes the old form in the same change — never a
deprecated name kept beside the new one — and says which names went, so they refactor when they
move their pin.

## Reasoning

- Read the code or the docs before answering, and say which. Do not answer from memory.
- Do not stop at the first cause: look for the same shape elsewhere and report it.
- Write plainly, and keep API names as they are written in the code.
- Never put absolute paths, worktree names or branch names in anything others read.

## Done means

- tests for the change, each sabotaged: break the code, see the test fail, restore it
- lints clean on macOS and Windows for every crate touched; the syntax check and formatting clean
- docs updated where the change shows
- a pick-by-letter test where something actionable changed
- a new or renamed API arrives with the syntax-check rules that stop its wrong use, in the same
  piece of work — the check recognises names, so it only keeps up if it grows with the code
- the change seen running in a test instance with its own data folder, and that instance stopped
  right after
- every inconsistency met on the way reported, with a proposal
