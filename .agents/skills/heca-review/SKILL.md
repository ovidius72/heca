---
name: heca-review
description: Review Heca changes for correctness, Rust quality, DRY, SOLID, architectural boundaries, THE SYNTAX and the UI Model. Use for /review, /code-review, @review, worktree and PR reviews, after fixes and before commits, task completion or publication.
---

# Heca review

**Require full compliance with every applicable gate.** DRY, SOLID, Heca architecture,
THE SYNTAX and the UI Model are independent blockers. A single confirmed violation prevents
approval regardless of severity, test results or syntax-check exemptions. Missing evidence
keeps the review open.

Use Antonio's exact review instructions alongside this skill. Report conflicts before relying
on a result. A review-only request leaves the candidate unchanged. Review in the current
workflow unless a separate reviewer is requested. For a requested independent review, give
the reviewer the verified candidate, base, this skill and the original instructions verbatim.
Identify who performed each review. Never present self-review as independent or start nested
reviews. An interrupted or partial review cannot establish a pass.

## Review cycle

Use at most **five full passes** per cycle. A pass starts with a specific candidate and
ends with an attestation. Respect any shorter user limit. If changes occur during a pass,
invalidate its conformance result. After each authorized correction or implementation,
restart at step 1 on the new candidate. Stop at the limit and report outstanding work.

1. **Establish intent.** Verify the Git root, branch, worktree, HEAD and requested task.
   Read the root and nearest applicable AGENTS.md in full. Read the current task, checklist,
   owning phase, feature, dependencies, Project Guidelines and accepted decisions from the
   canonical planner in the main checkout. Respect planner activation rules. If task context
   is unavailable, state the gap, review the available diff and flag any unverifiable criteria.
   Never take ownership of a task just to review it.
2. **Load the contracts.** Follow [AGENTS.md](../../../AGENTS.md). Read
   [heca-develop](../heca-develop/SKILL.md), its [examples](../heca-develop/references/example.md),
   [rust-best-practices](../rust-best-practices/SKILL.md) and all nine chapters under
   [references](../rust-best-practices/references/). Read [architecture](../../../docs/architecture.md),
   the entire [UI Model](../../../docs/ui-model.md), [lifecycle](../../../docs/lifecycle.md)
   and the applicable linked documents in full, including the task's cited contracts.
   Check the version in the candidate against the agreed reference. Distinguish implemented
   APIs, decided targets and illustrative examples. Within the same review, reuse complete
   readings only after verifying unchanged content and when the applicable instructions allow.
   A new reviewer must establish its own coverage. Disclose missing or partial reads immediately.
3. **Inventory before judging.** Follow the file checklist below. Announce the actual scope,
   totals and exclusions. If the task is Rust work and only planner files appear, reconcile
   the task with `git worktree list --porcelain` and the PR head. Never approve the wrong tree.
4. **Review every change.** Group paths by capability. Inspect all gates, including deletions,
   unchanged consumers, shared wiring and similar implementations. Keep going after a finding.
   Report each group's coverage and findings. Reconcile the checklist and attest before fixing.
   Only fix when authorized. Respect approval rules for APIs, oversized files and planner scope.
5. **Verify after a clean code review.** Run the applicable checks below. Read their output.
   Record failures and missing evidence separately. If a correction is authorized and a pass
   remains, fix the root cause and repeat the cycle.
6. **Challenge the result.** After checks pass, reread the rules and candidate with fresh eyes.
   Try to disprove correctness through real entry points, old callers and data, interrupted
   operations, teardown, repeated updates and interactions across modules. Record the paths,
   assumptions and counterexamples examined. New findings or gaps keep the review open.
7. **Finish.** Recheck the base, head, index and working-tree contents against the reviewed
   snapshot, including new files. Confirm the proposed publication contains only reviewed
   material. A pass grants no permission to edit, commit, push, open a PR or close a task.

## File-by-file coverage

- For a PR verify the actual target and exact head commits. Use their merge base as
  `base` and the PR head as `head`. Inventory with
  `git diff --name-only --no-renames -z "$base" "$head" --`. Keep unrelated local edits separate.
- For local work verify the agreed base, normally the merge base with the target. Include
  committed, staged and unstaged work with `git diff --name-only --no-renames -z "$base" --`.
  Union this with
  `git diff --cached --name-only --no-renames -z HEAD --` and
  `git diff --name-only --no-renames -z --` so edits that cancel across layers remain visible.
  Inspect each layer separately. Add individual
  `git ls-files --others --exclude-standard -z` paths. Deduplicate using NUL-safe handling.
  Preserve both sides of renames. Record content fingerprints as well as paths.
- Keep one entry per path with capability, status and evidence. Read every changed hunk,
  the full contents of new text files and relevant surrounding code and consumers. Inspect
  generated artifacts, lockfiles, binaries, assets and migrations for origin, reproducibility
  or intended effect. Record exclusions with reasons. A truncated read, filename match or
  green test leaves the path pending. Retrieve missing sections in bounded reads.
- After each group report pass number, group and overall reviewed/remaining counts, and
  findings. A reviewed path can have findings. Retain the checklist in the review record.
  Reconcile it against Git and list every pending path and missing item before the verdict.
  A scoped follow-up may establish a fix within scope only. Never extrapolate it to the PR.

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

## Verification

Follow [development](../../../docs/development.md) and the current repository commands.
Verify the actual crate list and diff base, including untracked work. A no-op command
cannot certify uncovered code. Preserve unrelated work and use an isolated copy for
destructive experiments or mutation checks during a read-only review.

- Check `git diff --check` against the reviewed endpoints. Run scoped `cargo check -p <crate>`
  before and after authorized changes. After formal review run `./scripts/lint-changed.sh fmt "$base"`,
  `./scripts/lint-changed.sh clippy "$base"` (includes THE SYNTAX) and
  `./scripts/lint-changed.sh test "$base"`. Verify macOS and Windows lint evidence, doctests,
  and applicable integration, contract, architecture, headless scene and rendered checks.
- For new regressions show that restoring the defect fails the test, then restore and verify
  the reviewed content. Test pick-by-letter for actionable changes. Exercise real callers.
- Respect launch permissions and safety constraints. Isolate test config, data and sockets.
  Stop only the test instance and its server, and verify cleanup. If a required native,
  platform or other check cannot run, report it as unverified.

## Attestation

Head each report `Pass N/5`. Give the reviewed base and candidate identifiers, scope,
coverage by capability, exclusions and pending paths. Include a filled matrix with one row
per gate, result, evidence and remaining gap. Justify each inapplicable gate. List findings
by severity with `file:line`, rule, trigger, impact and owner of the fix. Separate questions
and unrelated legacy issues. Include commands, results, challenge evidence and any independent
review log. Report the verdict in the conversation.

- **Incomplete** when coverage or required evidence is missing, even with confirmed findings.
- **Changes required** when confirmed violations block a completed step.
- **Pass** only for the unchanged candidate after full coverage, all applicable checks and
  the final challenge with no outstanding findings.
