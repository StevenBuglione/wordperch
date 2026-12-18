import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
# The plugin kit (#110, #269): `tools/plugin-kit/new` scaffolds a WebAssembly plugin of each kind that builds and passes
# `wordperch-plugin check` as generated.
#
# The scaffolding tests run anywhere with Python. The build test asks Nix for `.#plugin-kit-templates`, which scaffolds
# each template inside the Nix sandbox, offline, then runs its rustfmt, clippy and tests, builds it for
# wasm32-unknown-unknown with the toolchain the plugin fixtures use (plain nixpkgs' rustc and LLD), packs it and checks
# the package. It is skipped where Nix isn't installed.
import json
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
NEW = ROOT / "tools/plugin-kit/new"
KINDS = ("library", "provider", "assistant")


class Scaffold(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="wordperch-plugin-kit-")
        self.addCleanup(temp.cleanup)
        self.root = pathlib.Path(temp.name)
        (self.root / "plugins").mkdir()
        shutil.copy(ROOT / "plugins/Cargo.toml", self.root / "plugins/Cargo.toml")

    def new(self, *args):
        return subprocess.run([sys.executable, str(NEW), *args, "--root", str(self.root)],
                              capture_output=True, text=True, timeout=60)

    def members(self):
        text = (self.root / "plugins/Cargo.toml").read_text()
        return re.findall(r'"([^"]+)"', re.search(r"^members = \[(.*)\]$", text, re.MULTILINE)[1])

    def test_each_kind_fills_every_token_and_joins_the_workspace(self):
        before = self.members()
        for kind in KINDS:
            made = self.new(kind, f"my-{kind}", "--label", f"My {kind.title()}")
            self.assertEqual(made.returncode, 0, made.stderr)
            folder = self.root / "plugins" / f"my-{kind}"
            files = sorted(str(p.relative_to(folder)) for p in folder.rglob("*") if p.is_file())
            self.assertIn("AGENTS.md", files)
            self.assertIn("Cargo.toml", files)
            self.assertIn("src/lib.rs", files)
            for name in files:
                text = (folder / name).read_text()
                self.assertNotRegex(text, r"__[A-Za-z_]+__", f"{kind}/{name}")
            manifest = json.loads((folder / "plugin.json").read_text())
            self.assertEqual((manifest["id"], manifest["name"], manifest["api"]), (f"my-{kind}", f"My {kind.title()}", 2))
            self.assertNotIn("main", manifest)
            self.assertIn(f'name = "my-{kind}"', (folder / "Cargo.toml").read_text())
        self.assertEqual(self.members(), before + [f"my-{kind}" for kind in KINDS])

    def test_a_folder_a_glob_covers_is_not_listed_twice(self):
        before = self.members()
        made = self.new("library", "glob-covered", "--into", "plugins/samples-rs")
        self.assertEqual(made.returncode, 0, made.stderr)
        self.assertTrue((self.root / "plugins/samples-rs/glob-covered/plugin.json").is_file())
        self.assertEqual(self.members(), before)
        nested = self.new("library", "nested", "--into", "plugins/mine/samples-rs")
        self.assertEqual(nested.returncode, 0, nested.stderr)
        self.assertEqual(self.members(), before + ["mine/samples-rs/nested"])

    def test_the_kit_refuses_what_would_break_the_build(self):
        self.assertEqual(self.new("library", "my-library").returncode, 0)
        before = (self.root / "plugins/Cargo.toml").read_text()
        for args in (["library", "my-library"], ["library", "My_Library"], ["widget", "my-widget"],
                     ["library", "a"], ["library", "trailing-"], ["library", "two--dashes"],
                     ["library", "a" * 41], ["library", "std"], ["library", "wordperch-plugin"],
                     ["library", "ok-name", "--into", "../elsewhere"], ["library", "ok-name", "--into", "apps"],
                     ["library", "ok-name", "--label", 'Say "hi"'], ["library", "ok-name", "--label", "{braces}"]):
            refused = self.new(*args)
            self.assertNotEqual(refused.returncode, 0, args)
        self.assertFalse((self.root / "plugins/ok-name").exists())
        self.assertFalse((self.root / "elsewhere").exists())
        self.assertEqual((self.root / "plugins/Cargo.toml").read_text(), before)

    def test_no_register_leaves_the_workspace_alone(self):
        before = (self.root / "plugins/Cargo.toml").read_text()
        self.assertEqual(self.new("assistant", "scratch-copy", "--no-register").returncode, 0)
        self.assertEqual((self.root / "plugins/Cargo.toml").read_text(), before)


class Guides(unittest.TestCase):
    def test_every_kind_has_a_guide_for_agents(self):
        for kind in KINDS:
            text = (ROOT / f"tools/plugin-kit/templates/{kind}/AGENTS.md").read_text()
            for section in ("## What runs today", "## Build, pack and check", "## Forbidden", "## Sign and install",
                            "## Checklist"):
                self.assertIn(section, text, f"{kind}: {section}")
            self.assertNotIn("gradlew", text, kind)
            self.assertNotIn(".jar", text, kind)


@unittest.skipUnless(shutil.which("nix"), "Nix builds the templates with the plugin fixtures' toolchain")
class TemplatesBuild(unittest.TestCase):
    def test_every_template_builds_packs_and_passes_the_check(self):
        flake = subprocess.run([str(ROOT / "tools/dev/rust-flake"), "plugins"], capture_output=True, text=True,
                               check=True, timeout=300).stdout.strip()
        built = subprocess.run(["nix", "build", "--no-link", "--print-out-paths", f"{flake}#plugin-kit-templates"],
                               capture_output=True, text=True, timeout=3600)
        self.assertEqual(built.returncode, 0, built.stderr[-4000:])
        out = pathlib.Path(built.stdout.strip().splitlines()[-1])
        packages = sorted(p.name for p in out.glob("*.wasm"))
        expected = sorted(f"{name}.wasm" for kind in KINDS
                          for name in (f"kit-{kind}", f"{kind[0]}-abcdefghij-klmnopqrst-uvwxyzabcd-efghi"))
        self.assertEqual(packages, expected)
        for package in out.glob("*.wasm"):
            self.assertEqual(package.read_bytes()[:8], b"\0asm\x0d\x00\x01\x00", f"{package.name} is a component")


if __name__ == "__main__":
    unittest.main()
