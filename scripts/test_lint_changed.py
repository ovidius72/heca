"""Verify suite selection and failure reporting without building the workspace."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


class ChangedTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.pop("DRY_RUN", None)
        self.env["PATH"] = str(self.root) + os.pathsep + self.env["PATH"]
        scripts = self.root / "scripts"
        scripts.mkdir()
        shutil.copy(Path(__file__).with_name("lint-changed.sh"), scripts)
        subprocess.run(["git", "init", "-q", "-b", "main"], cwd=self.root, env=self.env, check=True)
        subprocess.run(["git", "-c", "core.hooksPath=" + os.devnull, "-c", "user.name=Tests",
                        "-c", "user.email=tests@example.invalid", "commit", "-qm", "base",
                        "--allow-empty", "--no-gpg-sign"], cwd=self.root, env=self.env, check=True)
        cargo = self.root / "cargo"
        cargo.write_text("""#!/bin/bash
case "$1" in
  metadata) echo "$METADATA" ;;
  test)
    echo "suite $*"
    if [[ "${!#}" == --doc ]]; then
      echo "error: no library targets found in package example"
      exit "$DOC"
    fi
    exit "$TARGETS" ;;
esac
""")
        cargo.chmod(0o755)
        self.env["METADATA"] = json.dumps({"packages": [
            {"name": name, "manifest_path": str(self.root / name / "Cargo.toml"),
             "targets": [{"doctest": name == "library"}]} for name in ("library", "binary")
        ]})

    def check_suites(self, packages, targets, doc, expected):
        for name in packages:
            (self.root / name).mkdir(exist_ok=True)
            (self.root / name / "changed.rs").touch()
        result = subprocess.run(["bash", "scripts/lint-changed.sh", "test"], cwd=self.root,
                                env=dict(self.env, TARGETS=str(targets), DOC=str(doc)),
                                text=True, capture_output=True)
        log = result.stdout + result.stderr
        self.assertEqual(result.returncode, expected, log)
        return [s for s in log.splitlines() if s.startswith("suite ")]

    def test_binary_alone_has_no_doctests(self):
        self.assertEqual(self.check_suites(["binary"], 0, 101, 0),
                         ["suite test -p binary --all-targets"])

    def test_a_failed_target_still_runs_doctests(self):
        self.assertEqual(self.check_suites(["library", "binary"], 7, 101, 7),
                         ["suite test -p binary -p library --all-targets",
                          "suite test -p library --doc"])

    def test_doctest_diagnostic_never_overrides_failure(self):
        self.check_suites(["library"], 0, 101, 101)


if __name__ == "__main__":
    unittest.main()
