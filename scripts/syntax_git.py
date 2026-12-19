"""Git input for THE SYNTAX: merge-base blobs, worktree files and addition locations."""

import ast
import io
import re
import subprocess
from pathlib import Path


def git(repo, *args):
    try:
        return subprocess.check_output(["git", "-C", str(repo), *args]).decode(errors="surrogateescape")
    except subprocess.CalledProcessError as error:
        raise SystemExit(f"THE SYNTAX: cannot run git {' '.join(args)}") from error


def merge_base(repo, base):
    """No branch tip or empty diff can stand in for the common ancestor."""
    return git(repo, "merge-base", "HEAD", base).strip()


def physical_lines(source):
    """Only LF divides Git lines, including when a string contains a Unicode separator."""
    if not source:
        return []
    return source.removesuffix("\n").split("\n")


def source_text(path):
    return path.read_bytes().decode(errors="replace")


def git_paths(repo, command, *args):
    """Preserve filenames literally, including whitespace and non-ASCII characters."""
    return filter(None, git(repo, command, "-z", *args).split("\0"))


def added_lines(repo, base, spec="*.rs"):
    """`{path: {line number: text}}` for every line added since `base`, staged or not, plus every
    line of a file git does not track yet. `spec` is the git pathspec of the files looked at."""
    diff = git(repo, "-c", "core.quotePath=false", "diff", "-U0", "--no-color",
               "--dst-prefix=b/", "--no-ext-diff", base, "--", spec)
    found = {}
    path, line = None, 0
    for raw in diff.split("\n"):
        if raw.startswith("diff --git "):
            path, line = None, 0
        elif not line and raw.startswith("+++ "):
            # Git still C-quotes tabs, quotes and newlines with core.quotePath=false.
            name = raw[4:].removesuffix("\t")
            if name.startswith('"'):
                name = ast.literal_eval(name)
            path = name[2:] if name.startswith("b/") else None
        elif raw.startswith("@@"):
            line = int(re.search(r"\+(\d+)", raw).group(1))
        elif path and raw.startswith("+"):
            found.setdefault(path, {})[line] = raw[1:]
            line += 1
        elif path and raw.startswith(" "):
            line += 1
    for path in git_paths(repo, "ls-files", "--others", "--exclude-standard", "--", spec):
        try:
            text = physical_lines(source_text(Path(repo) / path))
        except (OSError, UnicodeDecodeError):
            continue
        found[path] = {n: t for n, t in enumerate(text, start=1)}
    return found


def baseline_sources(repo, revision):
    """Read Rust blobs once, by object ID. Paths can contain spaces, tabs or newlines."""
    entries = []
    for entry in git_paths(repo, "ls-tree", "-r", revision):
        meta, path = entry.split("\t", 1)
        mode, kind, oid = meta.split()
        if path.endswith(".rs") and kind == "blob" and mode.startswith("100"):
            entries.append((path, oid))
    batch = "".join(oid + "\n" for _, oid in entries).encode()
    blobs = io.BytesIO(subprocess.check_output(
        ["git", "-C", str(repo), "cat-file", "--batch"], input=batch))
    for path, _ in entries:
        size = int(blobs.readline().split()[-1])
        yield path, blobs.read(size).decode(errors="replace")
        blobs.read(1)  # Git separates blobs with a newline.


def rust_sources(repo):
    for path in git_paths(repo, "ls-files", "--cached", "--others", "--exclude-standard", "--", "*.rs"):
        try:
            yield path, source_text(Path(repo) / path)
        except OSError:
            continue
