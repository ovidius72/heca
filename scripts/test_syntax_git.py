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

    def test_wrapper_constructors_take_properties_only(self):
        self.baseline()
        source = self.repo / "example.rs"
        source.write_text(
            'let _ = Tooltip::from("Title").child(content);\n'
            "let _ = FocusScope::new().child(content);\n"
            "let _ = KeyHint::new(\n).child(content);\n"
            "let _ = Resizable::new().child(content);\n"
        )
        self.check_gate()
        source.write_text(
            'let _ = Tooltip::new(content, "Title");\n'
            "let _ = FocusScope::new(content);\n"
            "let _ = KeyHintGroup::new\n(\n    content,\n);\n"
            "let _ = Resizable::new(content);\n"
        )
        self.assertEqual(
            self.check_gate(status=1).count("[wrapper-constructor-child]"), 4
        )

    def test_a_reason_on_the_line_excuses_a_rule_that_spans_lines(self):
        self.baseline()
        source = self.repo / "example.rs"
        source.write_text(
            'let _ = Tooltip::new(content, "Title"); // syntax-ok: shows the old form\n'
            "let _ = KeyHintGroup::new // syntax-ok: shows the old form\n(\n    content,\n);\n"
            "let _ = FocusScope::new(\n    content, // syntax-ok: shows the old form\n);\n"
            'let _ = Tooltip::new(\n    content,\n    "Title", // syntax-ok: shows the old form\n);\n'
        )
        self.check_gate()
        source.write_text(
            source.read_text().replace(" // syntax-ok: shows the old form", "", 1)
        )
        self.assertEqual(
            self.check_gate(status=1).count("[wrapper-constructor-child]"), 1
        )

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
        self.assertIn("[component-in-own-folder]", self.check_gate(status=1))

    def test_existing_flat_widgets_and_reexports_still_need_a_folder(self):
        catalog = self.repo / "ui/src/widgets"
        catalog.mkdir(parents=True)
        (catalog / "mod.rs").write_text("mod alert; pub use alert::Alert;")
        widget = catalog / "alert.rs"
        widget.write_text("pub struct Alert; impl Component for Alert {}")
        self.baseline()
        for target in ("super::Alert", "crate::widgets::Alert", "crate::widgets::alert::Alert"):
            widget.write_text("pub struct Alert; impl Component for " + target + " {}")
            self.assertIn("[component-in-own-folder]", self.check_gate(status=1))
        (catalog / "alert").mkdir()
        widget.rename(catalog / "alert/mod.rs")
        self.check_gate()

    def test_test_only_modules_do_not_hide_production_siblings(self):
        self.baseline()
        src = self.repo / "ui/src"
        src.mkdir(parents=True)
        (src / "lib.rs").write_text(
            "// #[cfg(test)] mod visible;\n"
            "mod visible;\n"
            "mod nested { #[cfg(test)] mod visible; }\n"
            "#[cfg( test )] pub(crate) mod fixtures;\n")
        for path in ("visible.rs", "nested/visible.rs", "fixtures/mod.rs", "fixtures/one.rs",
                     "fixtures/more/two.rs", "tests.rs", "tests/demo.rs", "demo_tests.rs"):
            file = src / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text("impl View for Card {}")
        (src / "only.rs").write_text("#![cfg(test)]\nimpl View for Only {}")
        for args in ((), ("--all", ".")):
            log = self.check_gate(*args, status=1)
            self.assertEqual(log.count("[component-in-own-folder]"), 1, log)
            self.assertIn("ui/src/visible.rs:1:", log)

    def test_integration_modules_stay_test_only_until_reached_from_production(self):
        self.baseline()
        cases = self.repo / "ui/tests/example"
        cases.mkdir(parents=True)
        (cases / "main.rs").write_text('#[path = "support.rs"] mod support;')
        (cases / "support.rs").write_text("mod nested; impl View for Helper {}")
        (cases / "nested.rs").write_text("impl View for Child {}")
        src = self.repo / "ui/src"
        src.mkdir()
        (src / "lib.rs").write_text("#[cfg(test)] mod isolated;")
        (src / "isolated.rs").write_text("mod details;")
        (src / "isolated").mkdir()
        (src / "isolated/details.rs").write_text("impl View for OnlyInTests {}")
        self.check_gate("--all", ".")
        (src / "lib.rs").write_text(
            '#[cfg(test)] mod isolated;\n#[path = "../tests/example/support.rs"] #[doc="production"] pub mod support;')
        log = self.check_gate("--all", ".", status=1)
        self.assertEqual(log.count("[component-in-own-folder]"), 2, log)
        self.assertIn("ui/tests/example/support.rs", log)
        self.assertIn("ui/tests/example/nested.rs", log)

    def test_path_aliases_have_their_own_directory_and_guard(self):
        self.baseline()
        src = self.repo / "ui/src"
        (src / "pane").mkdir(parents=True)
        (src / "pane.rs").write_text("pub mod entry_tests;")
        for parent in (src, src / "pane"):
            (parent / "entry_tests.rs").write_text("impl View for Entry {}")
        for guard, count in (("#[cfg(test)]", 1), ("", 2)):
            (src / "lib.rs").write_text(
                f'pub mod pane; {guard} #[path="pane.rs"] pub mod alias;')
            log = self.check_gate(status=1)
            self.assertEqual(log.count("[component-in-own-folder]"), count, log)
            self.assertIn("ui/src/pane/entry_tests.rs", log)

    def test_an_integration_import_does_not_hide_the_library(self):
        self.baseline()
        crate = self.repo / "ui"
        (crate / "tests").mkdir(parents=True)
        (crate / "src").mkdir()
        (crate / "src/lib.rs").write_text("impl View for Entry {}")
        (crate / "tests/sample.rs").write_text('#[path="../src/lib.rs"] mod sample;')
        self.assertIn("ui/src/lib.rs", self.check_gate(status=1))

    def test_an_integration_import_does_not_hide_binary_roots(self):
        self.baseline()
        crate = self.repo / "ui"
        (crate / "tests").mkdir(parents=True)
        paths = ["src/main.rs", "src/bin/main.rs", "src/bin/demo.rs", "src/bin/tool/main.rs",
                 "examples/main.rs", "examples/demo.rs", "examples/tool/main.rs"]
        for index, name in enumerate(paths):
            file = crate / name
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text("impl View for Entry {}")
            (crate / "tests" / f"case{index}.rs").write_text(f'#[path="../{name}"] mod imported;')
        log = self.check_gate(status=1)
        for name in paths:
            self.assertIn(f"ui/{name}:1:", log)

    def test_test_only_paths_can_use_crate_filenames(self):
        self.baseline()
        src = self.repo / "ui/src"
        (src / "fixtures").mkdir(parents=True)
        for name in ("lib", "main"):
            (src / "fixtures" / f"{name}.rs").write_text("impl View for Example {}")
        (src / "lib.rs").write_text(
            '#[cfg(test)] #[path="fixtures/lib.rs"] mod library;\n'
            '#[cfg(test)] #[path="fixtures/main.rs"] mod binary;')
        self.check_gate("--all", ".")

    def test_redirected_inline_module_resolves_nested_children(self):
        self.baseline()
        src = self.repo / "ui/src"
        (src / "cards").mkdir(parents=True)
        (src / "lib.rs").write_text('#[path="cards"] mod inline {mod nested_tests;}')
        (src / "cards/nested_tests.rs").write_text("impl View for Card {}")
        self.assertIn("ui/src/cards/nested_tests.rs", self.check_gate(status=1))

    def test_nested_cfg_and_raw_module_names(self):
        self.baseline()
        src = self.repo / "ui/src"
        src.mkdir(parents=True)
        (src / "lib.rs").write_text(
            "#[cfg(all(not(windows), test))] mod helper;\n"
            "#[cfg(any(test, windows))] mod r#tools_tests;")
        (src / "helper.rs").write_text("impl View for Internal {}")
        (src / "tools_tests.rs").write_text("impl View for Public {}")
        log = self.check_gate(status=1)
        self.assertEqual(log.count("[component-in-own-folder]"), 1, log)
        self.assertIn("ui/src/tools_tests.rs", log)

    def test_tree_builder_fails_on_a_pure_rename_even_with_a_line_excuse(self):
        folder = self.repo / "ui/src/card"
        folder.mkdir(parents=True)
        (folder / "mod.rs").write_text(
            "// syntax-ok: line rules cannot override D20\n"
            "fn card() -> impl Component { make_card() }\n")
        self.baseline()
        self.git("mv", "ui/src/card/mod.rs", "ui/src/card.rs")
        self.assertIn("ui/src/card.rs:2: [component-in-own-folder]", self.check_gate(status=1))

    def test_test_module_also_reached_from_production(self):
        src = self.repo / "ui/src"
        src.mkdir(parents=True)
        lib = src / "lib.rs"
        lib.write_text("#[cfg(test)] mod shared;\n#[cfg(test)] mod screen;\n")
        for module in ("shared", "screen"):
            (src / f"{module}.rs").write_text("impl View for Info {}")
        self.baseline()
        self.check_gate("--all", ".")
        # Neither component changes. A second target and a non-test declaration
        # in the original target now make each of them production code.
        (src / "main.rs").write_text("mod shared;\nfn main() {}")
        lib.write_text(lib.read_text() + "#[cfg(not(test))] mod screen;\n")
        for args in ((), ("--all", ".")):
            log = self.check_gate(*args, status=1)
            for module in ("shared", "screen"):
                self.assertIn(f"ui/src/{module}.rs:1: [component-in-own-folder]", log)

    def test_inner_test_attribute_does_not_consume_a_following_view(self):
        self.baseline()
        (self.repo / "page.rs").write_text(
            "mod fixtures { #![cfg(test)] impl View for Dummy {} }\n"
            "impl View for Page {}\n")
        log = self.check_gate(status=1)
        self.assertIn("page.rs:2: [component-in-own-folder]", log)
        self.assertNotIn("[one-component-per-module]", log)

    def hook_sources(self):
        widgets = self.repo / "heca-grid-ui/src/widgets"
        def hook(name):
            return (f"impl Component for {name} {{\n"
                    '    fn overlay_active(&self) -> bool {\n'
                    '        self.matches("}")\n    }\n}\n')

        for name in ("One", "Two", "Three", "Four"):
            folder = widgets / name.lower()
            folder.mkdir(parents=True)
            widget = folder / "mod.rs"
            widget.write_text(f"pub struct {name};\n" + ("" if name == "Four" else hook(name)))
        widget = widgets / "four/mod.rs"
        source = widget.with_name("component.rs")
        source.write_text(hook("Four"))
        self.baseline()
        return source, widget, hook("Four")

    def test_repeated_hook_still_fails_after_moving_into_mod_rs(self):
        source, widget, code = self.hook_sources()
        source.unlink()
        definition = widget.read_text()
        widget.write_text(definition + code)
        log = self.check_gate(status=1)
        self.assertIn("four/mod.rs:3: [missing-library-capability]", log)
        self.assertEqual(self.check_gate("--all", ".", status=1).count("[missing-library-capability]"), 4)
        for changed in (code.replace('"}"', '"{"'), code.replace("Four", "Five"),
                        "use crate::other::Widget as Four;\n" + code):
            widget.write_text(changed)
            self.assertIn("[missing-library-capability]", self.check_gate(status=1))

    def test_copy_and_new_folder_still_count_as_new_hooks(self):
        source, widget, code = self.hook_sources()
        widget.write_text(widget.read_text() + code)
        self.assertIn("[missing-library-capability]", self.check_gate(status=1))
        source.unlink()
        other = widget.parent.with_name("other") / "mod.rs"
        other.parent.mkdir()
        widget.rename(other)
        self.assertIn("[missing-library-capability]", self.check_gate(status=1))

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
