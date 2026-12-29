"""Check the generated catalog through its CLI, with no writes to the real catalog."""

from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


class WidgetProps(unittest.TestCase):
    def test_nested_widget_and_private_builders_share_one_table(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            scripts = root / "scripts"
            scripts.mkdir()
            for name in ("widget-props.py", "syntax_rust.py"):
                shutil.copy(Path(__file__).with_name(name), scripts)
            widget = root / "heca-grid-ui/src/widgets/toast/stack"
            widget.mkdir(parents=True)
            module = widget / "mod.rs"
            module.write_text(
                "pub struct ToastStack;\nmod builders;\n#[cfg(test)] mod fixtures;\n"
                "impl ToastStack {\n    pub fn new() -> Self { Self }\n}\n")
            (widget / "fixtures.rs").write_text(
                "impl ToastStack {\n    pub fn external_helper(self) -> Self { self }\n}\n")
            (widget / "builders.rs").write_text(
                "#[cfg(test)] mod tests;\n"
                "#[heca_grid_ui_macros::props]\nimpl ToastStack {\n"
                "    /// Keep a visible stack.\n"
                '    #[heca_grid_ui_macros::host_only(\n        "contains ] and }"\n    )]\n'
                "    pub fn gap(self, gap: Space) -> Self { self }\n"
                "    #[cfg(test)]\n    pub fn helper(self) -> Self { self }\n"
                "}\n")
            page = root / "docs/widgets.md"
            page.parent.mkdir()
            page.write_text("## ToastStack\n")
            command = [sys.executable, "-B", str(scripts / "widget-props.py")]
            subprocess.run(command, check=True)
            catalog = page.read_text()
            self.assertEqual(catalog.count("<!-- props:ToastStack "), 1)
            self.assertIn("`new()`", catalog)
            self.assertIn("| `.gap(gap)` | Keep a visible stack. |", catalog)
            self.assertNotIn("helper", catalog)
            subprocess.run([*command, "--check"], check=True)
            subprocess.run(command, check=True)
            self.assertEqual(page.read_text(), catalog)

            # Only the declaration changes. The same file now contributes to the public API.
            module.write_text(module.read_text().replace("#[cfg(test)] mod fixtures;", "mod fixtures;"))
            stale = subprocess.run([*command, "--check"], capture_output=True, text=True)
            self.assertEqual(stale.returncode, 1)
            self.assertIn("differs from its code", stale.stderr)
            subprocess.run(command, check=True)
            self.assertIn("external_helper()", page.read_text())
            subprocess.run([*command, "--check"], check=True)


if __name__ == "__main__":
    unittest.main()
