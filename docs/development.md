# Developing heca — running, testing and tuning

Run these commands from the repository root. There is one base application and two development
programs, each serving a different purpose:

| Program | Command | What it runs |
| --- | --- | --- |
| **Heca** | `cargo run -p heca` | The base application: workspaces, columns, panes and terminals. |
| **Extension example** | `cargo run -p heca --example extend_heca` | Heca with example contributions: a **Notes** dock with a terminal in the right sidebar, actions and a named layer. These additions belong to the example. |
| **Widget showcase** | `cargo run -p heca-renderer --example showcase` | An interactive gallery of the UI library's widgets and compositions. |

The base program calls `heca::Root::new("heca").render(heca::WorkspaceApp::new())`. The extension
example registers its contributions first, then renders the same workspace. Its source and usage are in
[`heca/examples/extend_heca/main.rs`](../heca/examples/extend_heca/main.rs) and
[Building on Heca](extending-heca.md). The showcase source is
[`heca-renderer/examples/showcase/main.rs`](../heca-renderer/examples/showcase/main.rs). To add a
demo, put one `#[heca_grid_ui::view]` in its own `page/<name>/mod.rs` and add it to the
[catalog](../heca-renderer/examples/showcase/page/catalog/mod.rs). The same D20 check applies
to nested demo components. A helper that holds only data need not be a View.

## Component folders

[D20](ui-model.md#39-where-a-component-lives) applies to whole changed Rust files, even a pure
rename. `component-in-own-folder` requires `<name>/mod.rs` for each widget, View and function
that builds a tree. `one-component-per-module` catches a second component in the same file.
Both checks cover existing definitions, including a test helper that becomes production code.
Test-only components are exempt. A `// syntax-ok:` comment only applies to line rules.

Run `./scripts/lint-changed.sh syntax main` for the branch and
`python3 scripts/test_syntax_git.py` for the Git fixtures. The catalog is generated from
the builders. Run `python3 scripts/widget-props.py` to refresh it and add `--check` to verify it.

New files have an 800-line limit, including tests. A file
already over the limit at the merge base cannot grow. If additions leave such a file above
800 lines, the gate reports its first added line for review even when deletions offset the
additions. The baseline keeps this notice non-blocking. Agree the split before adding code
to an oversized file, as required by [D20](ui-model.md).

The [widget reference](widgets.md) documents the builders. Run
`cargo test -p heca-renderer --example showcase`
to check the catalog at different window sizes and exercise its controls.

## Manual app tests without attaching to the usual server

The base application and extension example accept `--standalone`:

```bash
# Base application, in a session that ends when its window closes
cargo run -p heca -- --standalone

# Extension example, including its right-sidebar terminal
cargo run -p heca --example extend_heca -- --standalone
```

The `--` separates Cargo's options from arguments passed to the program. Standalone mode does
not attach to the background server; see [Sessions — detach and reattach](sessions.md)
for normal server-backed use.

The catalog opens at the top. In the chrome examples, click the source-control dock, pane B,
or the second marker group to preview its navigation outline; none claims a cursor at startup.

For UI changes, test the affected widgets in the showcase and check the base application's
behavior. For Provider, dock, layer or extension API changes, also run the extension example.
Check input, focus, scrolling, resizing and opening/closing the affected surfaces. Record manual
runtime results alongside automated test results.

Cargo discovers these programs from the package manifests and example sources. When adding or
renaming a runnable program, update this table and its linked usage guide.

## Coding standard and principles

Code reusability and splitting principles guide how you break software into small, independent
pieces. The core goal is to write modular logic that is easy to maintain, test, and reuse without
creating messy dependencies.

**Core code reusability principles**

- **DRY (Don't Repeat Yourself):** keep a single source of truth for every piece of knowledge or
  logic. Avoid copying and pasting identical code blocks.
- **Composition over inheritance:** build complex behavior by combining small, distinct objects or
  functions rather than creating deep class hierarchies.

**Code splitting and modularity principles**

- **Single Responsibility Principle (SRP):** give each function, class, or module one clear job so
  it has only one reason to change.
- **Separation of concerns:** divide your program into distinct layers, such as user interface,
  business logic, and data storage.
- **Interface segregation:** create small, targeted interfaces so that components only depend on
  the specific methods they actually use.

**Strategies for effective splitting**

- **Split action from context:** separate core operations from connection states, parameters, or
  environment configurations.
- **Split action from state:** separate functions that modify data states from functions that only
  read or use the state.
- **Keep boundaries clear:** modules communicate through well-defined inputs and outputs rather
  than sharing global variables.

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
# `--workspace` here costs 20+ minutes. EVERY AGENT: never run clippy/test/doc/build/check on the
# whole workspace (`--workspace`, `--all`, or no `-p` at the root) — use these, or cargo with -p.
./scripts/lint-changed.sh              # clippy the changed crates
./scripts/lint-changed.sh test         # test the changed crates
./scripts/lint-changed.sh clippy main  # diff against a different base
./scripts/lint-changed.sh syntax       # THE SYNTAX on the lines your branch adds (clippy runs it first)
DRY_RUN=1 ./scripts/lint-changed.sh    # print the crate list, run nothing

# Docs -- before opening a PR: a broken or private doc link fails `cargo doc` (denied in the root
# Cargo.toml). Private items too, so a link in a private item's comment is checked like any other.
# CI runs it on every crate; before pushing, run it on the crates you touched.
cargo doc -p <crate> --no-deps --document-private-items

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

## Continuous integration

Every pull request, and every push to `main`, runs [`.github/workflows/ci.yml`](../.github/workflows/ci.yml)
on Linux, macOS and Windows. Each system runs, with the Rust version pinned in
[`rust-toolchain.toml`](../rust-toolchain.toml):

```bash
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo doc --workspace --no-deps --document-private-items
cargo test --workspace
```

A warning fails the build. One system failing does not stop the other two. To reproduce a run
locally, use those same three commands. They build the whole workspace and take a long time, so
day to day scope cargo to the crates you changed, for example `./scripts/lint-changed.sh` and
`./scripts/lint-changed.sh test`. An agent's cargo hook (`.claude/hooks/cargo-scope.sh`) refuses an unscoped
run; the full one, before opening a pull request and only when Antonio asked for it, is prefixed
with `HECA_FULL_WORKSPACE=1`.

## Releasing

A release is made **only** by pushing a version tag: `vX.Y.Z`, equal to the workspace version in
`Cargo.toml`. A pre-release takes a **number** after the dash — `v0.1.0-1`, not `v0.1.0-rc1` —
because the Windows installer accepts nothing else; it needs that exact version in `Cargo.toml` too.

```bash
git tag v0.1.0
git push origin v0.1.0
```

[`.github/workflows/release.yml`](../.github/workflows/release.yml) then checks the tag against
`Cargo.toml` (and stops if they differ), builds heca for macOS (Apple Silicon and Intel), Linux and
Windows, makes the installers with [cargo-packager](https://github.com/crabnebula-dev/cargo-packager)
— `.dmg` and `.app`, `.deb` and `.AppImage`, `.msi` — and an archive per system with the program,
the licences and the README, and publishes them all in a GitHub Release with the notes in
[`.github/release-notes.md`](../.github/release-notes.md). A tag with a `-` is published as a
pre-release. The installer settings are in `heca/Cargo.toml` under `[package.metadata.packager]`.

To try the installers locally (macOS shown):

```bash
cargo install cargo-packager --locked
cargo build -p heca --release
cargo packager -p heca --release -f app,dmg -o dist
```



For tuning the render path, run heca with `HECA_FRAME_TIMES` set (any value):

```sh
HECA_FRAME_TIMES=1 cargo run --release -p heca
```

Every 120 frames that drew, it prints one line on stderr — the average time `render_frame` took on the
CPU and the average number of render passes it began:

```text
[frame-times] 120 frames: 1.84 ms CPU, 9.0 render passes per frame (GPU time is not measured)
```

It is CPU time only: the GPU runs after the frame is submitted, so work moved from the CPU to the GPU
looks like a win here. Off unless the variable is set.

To find **why a saved agent did not come back**, set `HECA_LOG_SESSIONS=1`. On the way out heca
prints, for each terminal, what it writes down — the agent it reported (driver and conversation id),
what it was launched with, whether a program was running — and on the way back what each one was
brought back as:

```sh
HECA_LOG_SESSIONS=1 ./target/debug/heca --standalone 2>> sessions.log
```

To find **which step is slow** — a single long frame, or a server turn that stalls typing — set
`HECA_SLOW_MS` to a threshold in milliseconds. Every timed step that takes at least that long prints
one line on stderr, with the seconds since start; inner steps come before the outer ones that contain
them:

```sh
HECA_SLOW_MS=8 cargo run --release -p heca -- --standalone 2> slow.log
```

```text
[slow]    12.004s    18.8 ms  frame.chrome_layout
[slow]    12.004s    44.7 ms  frame.paint_window
```

Steps are named by where they run: `frame.*` (drawing), `client.*` (the window's event loop),
`wait.*` (the window's turn between events: ticks, focus, polling the terminals),
`server.*` and `session.*` (the server's turn). Use `--standalone` to see the server's steps: a
background server writes its output nowhere. Add a step with `let _slow = slow_steps::step("name");`
(`heca/src/slow_steps.rs`). `HECA_FRAME_REASONS=1` prints why each frame was asked for, on the same
stream. Off unless the variable is set.
