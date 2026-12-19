#!/usr/bin/env bash
# Run clippy (or test) only on the workspace members that actually changed.
#
#   scripts/lint-changed.sh              # clippy the changed crates
#   scripts/lint-changed.sh test         # test the changed crates
#   scripts/lint-changed.sh fmt          # check formatting of the changed crates
#   scripts/lint-changed.sh clippy main  # diff against a different base
#   scripts/lint-changed.sh syntax       # THE SYNTAX on the added lines only
#
# `clippy` (the default) runs THE SYNTAX check first: a line that breaks it fails the gate before
# clippy is even asked — see scripts/syntax-check.py.
#
# Falls back to the whole workspace only if it cannot work out the base.
set -euo pipefail
cd "$(dirname "$0")/.."

CMD="${1:-clippy}"
BASE="${2:-main}"

# **THE SYNTAX, before anything else.** THE SYNTAX (docs/components.md) was a rule a reader had to remember, and the
# same breaks kept coming back in review — a style written by hand, a child found by position, an
# effect wiring one value into another. A rule a reader has to remember is the bug; this makes the
# gate say it. Only the lines a branch adds are checked, so old code never blocks a new change.
if [ "$CMD" = "syntax" ] || [ "$CMD" = "clippy" ]; then
  echo "==> scripts/syntax-check.py --base $BASE"
  if [ -z "${DRY_RUN:-}" ]; then
    python3 scripts/syntax-check.py --base "$BASE" || exit 1
    # Each widget's constructors and properties in docs/widgets.md are written from its code; a
    # builder added, renamed or removed without rewriting them fails here.
    python3 scripts/widget-props.py --check || exit 1
  fi
  [ "$CMD" = "syntax" ] && exit 0
fi

# Every path git reports as touched: committed since the merge-base, staged,
# and unstaged. A crate counts as changed if any of them lands inside it.
changed_paths() {
  local mb
  if mb=$(git merge-base HEAD "$BASE" 2>/dev/null); then
    git diff --name-only "$mb"...HEAD
  fi
  git diff --name-only HEAD
  git diff --name-only --cached
  git ls-files --others --exclude-standard
}

# name<TAB>relative-dir<TAB>doctests for each workspace member, longest dir first so that a
# nested member wins over its parent.
members=$(cargo metadata --no-deps --format-version 1 \
  | python3 -c '
import json, os, sys
root = os.getcwd()
for pkg in json.load(sys.stdin)["packages"]:
    d = os.path.relpath(os.path.dirname(pkg["manifest_path"]), root)
    docs = any(t["doctest"] for t in pkg["targets"])
    print(pkg["name"], d, int(docs), sep=chr(9))
' | awk -F'\t' '{print length($2)"\t"$0}' | sort -rn | cut -f2-)

pkgs=$(changed_paths | sort -u | while read -r f; do
  [ -n "$f" ] || continue
  while IFS=$'\t' read -r name dir _; do
    if [ "$dir" = "." ] || [ "${f#"$dir"/}" != "$f" ]; then
      echo "$name"; break
    fi
  done <<< "$members"
done | sort -u)

# A change to the root manifest or a lockfile affects everything.
all_changed=$(changed_paths | sort -u)
if grep -qE '^(Cargo\.toml|Cargo\.lock|rust-toolchain.*)$' <<< "$all_changed"; then
  echo "root manifest changed -> whole workspace"
  pkgs=$(cut -f1 <<< "$members" | sort -u)
fi

if [ -z "$pkgs" ]; then
  echo "no workspace crate changed against '$BASE' -- nothing to do."
  exit 0
fi

args=(); while read -r p; do args+=(-p "$p"); done <<< "$pkgs"

# `--all-targets` covers lib, bins, tests, benches and examples -- but NOT doctests. So for years
# this gate ran none of them: every `///` example in the workspace was unverified, including the
# runnable native + declarative examples docs/components.md makes mandatory for every widget. Found when a
# broken one passed this gate four times in a row.
#
# Doctests need their own invocation, so `test` is two runs and the exit code is the worse of them.
if [ "$CMD" = "test" ]; then
  # Determine doctest eligibility from Cargo itself. Diagnostic text can also
  # come from a failing test and must never turn a failure into success.
  docs=()
  while IFS=$'\t' read -r name _ enabled; do
    if [ "$enabled" = 1 ] && grep -Fxq -- "$name" <<< "$pkgs"; then
      docs+=(-p "$name")
    fi
  done <<< "$members"
  echo "==> cargo test ${args[*]} --all-targets"
  if [ "${#docs[@]}" -ne 0 ]; then
    echo "==> cargo test ${docs[*]} --doc"
  fi
  [ -n "${DRY_RUN:-}" ] && exit 0
  targets=0
  cargo test "${args[@]}" --all-targets || targets=$?
  doc=0
  if [ "${#docs[@]}" -ne 0 ]; then
    cargo test "${docs[@]}" --doc || doc=$?
  fi
  [ $targets -ne 0 ] && exit $targets
  exit $doc
fi

# **Formatting is asked of the CRATE, never of a file.**
#
# `rustfmt <file>` treats that file as its own root, and `rustfmt <crate root>` follows every `mod`
# and formats the whole crate — and the two do not agree. Checking files one at a time said this
# workspace was clean while `rustfmt lib.rs` rewrote 83 of them, all of it trailing commas and line
# wrapping inside test modules. `cargo fmt` asks the crate, which is the answer that counts.
#
# It was also simply missing: this gate ran clippy and tests and never once looked at formatting,
# which is why nobody knew the two answers differed.
if [ "$CMD" = "fmt" ]; then
  echo "==> cargo fmt ${args[*]} --check"
  [ -n "${DRY_RUN:-}" ] && exit 0
  exec cargo fmt "${args[@]}" --check
fi

# **A warning fails the gate.**
#
# It used to print them and exit 0, so "clean" meant whatever the reader had grepped for — and a
# dead constant sat in `chrome/mod.rs` through a green run because the eye that checked was looking
# for `error`. docs/development.md already said to grep for `warning:` as well; a rule a reader has to
# remember is the bug. `-D warnings` makes the exit code say it.
#
# Nothing is allowed through: the one warning this workspace used to carry (a complex type in
# `toast/stack.rs`) was given a name instead of an exemption.
echo "==> cargo $CMD ${args[*]} --all-targets -- -D warnings"
[ -n "${DRY_RUN:-}" ] && exit 0
exec cargo "$CMD" "${args[@]}" --all-targets -- -D warnings
