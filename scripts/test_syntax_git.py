"""Integration checks for D20 against real Git history. Run with python3 scripts/test_syntax_git.py."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


GATE = Path(__file__).resolve().with_name("syntax-check.py")


class SyntaxGit(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.repo = Path(directory.name)
        # A caller running inside a hook can have a different index or repository selected.
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.git("init", "-q", "-b", "main")

    def git(self, *args):
        subprocess.run(["git", "-c", "core.hooksPath=" + os.devnull, *args],
                       env=self.env, cwd=self.repo, check=True)

    def baseline(self):
        self.git("add", ".")
        self.git("-c", "user.name=D20", "-c", "user.email=tests@example.invalid",
                 "commit", "-qm", "base", "--allow-empty", "--no-gpg-sign")

    def check_gate(self, *args, status=0):
        result = subprocess.run([sys.executable, str(GATE), "--repo", str(self.repo), *args],
                                env=self.env, capture_output=True, text=True)
        log = result.stdout + result.stderr
        self.assertEqual(result.returncode, status, log)
        return log

    def test_production_after_test_module_is_still_checked(self):
        self.baseline()
        for module in ('mod tests;', 'mod tests {\nconst END: &str = r#"}"#;\n#[deprecated] fn old() {}\n}'):
            code = '#[cfg(test)]\n' + module + '\n#[deprecated] fn production() {}\n'
            (self.repo / "example.rs").write_text(code)
            log = self.check_gate(status=1)
            self.assertIn("fn production", log)
            self.assertNotIn("fn old", log)

    def test_missing_base_stops_the_check(self):
        self.baseline()
        self.assertIn("merge-base", self.check_gate("--base", "missing", status=1))

    def test_catalog_declares_widgets_but_does_not_define_them(self):
        self.baseline()
        catalog = self.repo / "ui/src/widgets"
        catalog.mkdir(parents=True)
        (catalog / "mod.rs").write_text("impl Component for Alert {}")
        self.assertIn("[view-module]", self.check_gate(status=1))

    def test_parent_reexports_preserve_the_existing_native_widget(self):
        catalog = self.repo / "ui/src/widgets"
        catalog.mkdir(parents=True)
        (catalog / "mod.rs").write_text("mod alert; pub use alert::Alert;")
        widget = catalog / "alert.rs"
        widget.write_text("pub struct Alert; impl Component for Alert {}")
        self.baseline()
        for target in ("super::Alert", "crate::widgets::Alert", "crate::widgets::alert::Alert"):
            widget.write_text("pub struct Alert; impl Component for " + target + " {}")
            self.check_gate()

    def test_historical_limit_uses_git_lines_and_literal_paths(self):
        names = ["à b.rs"]
        if os.name == "posix":
            names.extend(["tab\t.rs", "cr\r.rs", "lf\n.rs", 'quote".rs'])
        for name in names:
            (self.repo / name).write_text("// before\n" * 801)
        self.baseline()
        for name in names:
            (self.repo / name).write_text('const MSG: &str = "a\u2028b";\n' + "// before\n" * 800)
        log = self.check_gate()
        self.assertEqual(log.count("[D20 baseline]"), len(names), log)
        with (self.repo / names[0]).open("a") as out:
            out.write("// another line\n")
        self.assertIn("[file-length]", self.check_gate(status=1))


if __name__ == "__main__":
    unittest.main()
