import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
# The plugin kit (#110, #269, #309): `wordperch-plugin new` makes a WebAssembly plugin of each kind, in this repository or
# anywhere else, and as generated it passes its own tests, the SDK's contract tests and the server's package rules.
#
# Refusals and explanations are tested with the command itself (plugins/sdk/cli/tests). The first class runs the wrapper
# in tools/plugin-kit. The build test asks Nix for `.#plugin-kit-templates`, which does everything offline in the Nix
# sandbox: plugins in the guests' workspace, and plugins made by an outside author who has only the packaged SDK crates.
# Both are skipped where Nix isn't installed.
import json
import os
import pwd
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
NEW = ROOT / "tools/plugin-kit/new"
TEMPLATES = ROOT / "plugins/sdk/cli/templates"
KINDS = sorted(path.parent.name for path in TEMPLATES.glob("*/kind.json"))
HOME = pathlib.Path(pwd.getpwuid(os.getuid()).pw_dir)
SETTING = re.compile(r"^([a-z_-]+) = (.*)$", re.MULTILINE)


def cargo_folders():
    """The crates and settings Cargo needs, which the sealed home hides. They hold no accounts or keys."""
    cache, config = HOME / ".cache", HOME / ".config"
    return {**os.environ, "CARGO_HOME": os.environ.get("CARGO_HOME", str(HOME / ".cargo")), "CARGO_NET_OFFLINE": "true",
            "XDG_CACHE_HOME": str(cache), "XDG_CONFIG_HOME": str(config)}


@unittest.skipUnless(shutil.which("nix") or os.environ.get("WORDPERCH_RUST_SHELL"), "the development shell builds the command")
class Scaffold(unittest.TestCase):
    def test_the_offline_shelf_needs_a_matching_pin_and_every_object(self):
        with tempfile.TemporaryDirectory(prefix="wordperch-shelf-") as temporary:
            root = pathlib.Path(temporary)
            source = ROOT / "plugins/shelf"
            archive, restored = root / "archive", root / "restored"
            cargo = "cargo" if os.environ.get("WORDPERCH_RUST_SHELL") else ROOT / "tools/dev/cargo"

            def shelf(*args):
                return subprocess.run(
                    [cargo, "run", "--quiet", "--locked", "--manifest-path", ROOT / "plugins/Cargo.toml",
                     "--bin", "wordperch-plugin", "--", "shelf", *args],
                    capture_output=True, text=True, timeout=900, env=cargo_folders())

            result = shelf("snapshot", source, "a" * 40, "b" * 64, archive)
            self.assertEqual(result.returncode, 0, result.stderr)
            pin = result.stdout.strip()
            self.assertRegex(pin, "^[0-9a-f]{64}$")
            self.assertNotEqual(shelf("restore", archive, "0" * 64, restored).returncode, 0)
            self.assertFalse(restored.exists())
            result = shelf("restore", archive, pin, restored)
            self.assertEqual(result.returncode, 0, result.stderr)
            files = json.loads((archive / "shelf.lock").read_text())["files"]
            for name in files:
                self.assertEqual((source / name).read_bytes(), (restored / name).read_bytes(), name)
            changed = archive / "objects" / files["wikipedia.wasm"]
            changed.write_bytes(b"changed")
            self.assertNotEqual(shelf("restore", archive, pin, root / "bad").returncode, 0)
            self.assertFalse((root / "bad").exists())
            changed.unlink()
            self.assertNotEqual(shelf("restore", archive, pin, root / "lost").returncode, 0)
            self.assertFalse((root / "lost").exists())
            self.assertEqual((source / "wikipedia.wasm").read_bytes(), (restored / "wikipedia.wasm").read_bytes())

    def test_the_wrapper_makes_a_plugin_that_joins_the_workspace(self):
        with tempfile.TemporaryDirectory(prefix="wordperch-plugin-kit-") as temporary:
            root = pathlib.Path(temporary)
            (root / "plugins").mkdir()
            shutil.copy(ROOT / "plugins/Cargo.toml", root / "plugins/Cargo.toml")

            def new(*args):
                return subprocess.run([str(NEW), *args, "--workspace", temporary], capture_output=True, text=True,
                                      timeout=900, env=cargo_folders())

            made = new("library", "my-library", "--label", "My Books")
            self.assertEqual(made.returncode, 0, made.stderr)
            manifest = json.loads((root / "plugins/my-library/plugin.json").read_text())
            self.assertEqual((manifest["id"], manifest["name"], manifest["api"]), ("my-library", "My Books", 2))
            self.assertIn('"my-library"]', (root / "plugins/Cargo.toml").read_text())
            again = new("library", "my-library")
            self.assertNotEqual(again.returncode, 0)
            self.assertIn("already exists", again.stderr)
            unknown = new("widget", "my-widget")
            self.assertNotEqual(unknown.returncode, 0)
            for kind in KINDS:
                self.assertIn(kind, unknown.stderr)


class ReviewedCollection(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.folder = pathlib.Path(scratch.name)
        source = ROOT / "plugins"
        self.shelf = self.folder / "shelf"
        shutil.copytree(source / "shelf", self.shelf)
        shutil.copyfile(source / "shelf.lock", self.folder / "shelf.lock")
        self.ledger = self.folder / "fixtures/SHA256SUMS"
        self.ledger.parent.mkdir()
        shutil.copyfile(source / "fixtures/SHA256SUMS", self.ledger)

    def verify(self, expected_error=None):
        result = subprocess.run([ROOT / "tools/plugin-kit/check-shelf", self.folder], text=True, capture_output=True)
        if expected_error:
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(expected_error, result.stderr)
        else:
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_host_and_collection_must_approve_the_same_packages_once(self):
        self.verify()
        text = self.ledger.read_text()
        line = next(line for line in text.splitlines() if "  ../shelf/" in line)
        self.ledger.write_text("0" * 64 + line[64:] + "\n" + text)
        self.verify("Host approval list differs")

    def test_no_extra_or_substituted_objects(self):
        extra = self.shelf / "unknown.wasm"
        extra.touch()
        self.verify("Unexpected or missing file")
        extra.unlink()
        target = self.shelf / "wikipedia.wasm"
        target.write_bytes(b"changed")
        self.verify("Wrong digest")
        target.unlink()
        target.symlink_to(ROOT / "plugins/shelf/wikipedia.wasm")
        self.verify("wikipedia.wasm")

    def test_a_package_from_another_revision_names_its_source(self):
        lock = self.folder / "shelf.lock"
        good = json.loads(lock.read_text())
        name, made = next(iter(good["apart"].items()))
        for apart, error in (
            ({name: made | {"revision": "main"}}, "Missing collection revision"),
            ({name: {"revision": made["revision"]}}, "Unrecognized source"),
            ({"unknown.wasm": made}, "A source for a package that isn't here"),
        ):
            lock.write_text(json.dumps(good | {"apart": apart}))
            self.verify(error)

    def test_changed_metadata_is_also_rejected(self):
        (self.shelf / "blocked.json").write_bytes(b"[]")
        self.verify("Wrong digest")


class Guides(unittest.TestCase):
    def test_every_kind_has_a_guide_for_agents(self):
        self.assertTrue(KINDS)
        for kind in KINDS:
            text = (TEMPLATES / kind / "AGENTS.md").read_text()
            for section in ("## What runs today", "## Build, pack and check", "## Forbidden", "## Sign and install",
                            "## Checklist"):
                self.assertIn(section, text, f"{kind}: {section}")
            self.assertNotIn(".jar", text, kind)

    def test_plugins_made_elsewhere_keep_this_repositorys_format_and_limits(self):
        self.assertEqual((TEMPLATES / "shared/rustfmt.toml").read_text(), (ROOT / "rustfmt.toml").read_text())
        ours = dict(SETTING.findall((ROOT / "clippy.toml").read_text()))
        theirs = dict(SETTING.findall((TEMPLATES / "shared/clippy.toml").read_text()))
        self.assertEqual(set(ours) - set(theirs), {"doc-valid-idents"})
        self.assertEqual(theirs, {name: ours[name] for name in theirs})


@unittest.skipUnless(shutil.which("nix"), "Nix builds the plugins with the plugin fixtures' toolchain")
class TemplatesBuild(unittest.TestCase):
    def test_every_kind_works_inside_and_outside_the_repository(self):
        flake = subprocess.run([str(ROOT / "tools/dev/rust-flake"), "plugins"], capture_output=True, text=True,
                               check=True, timeout=300).stdout.strip()
        built = subprocess.run(["nix", "build", "--no-link", "--print-out-paths", f"{flake}#plugin-kit-templates"],
                               capture_output=True, text=True, timeout=3600)
        self.assertEqual(built.returncode, 0, built.stderr[-4000:])
        out = pathlib.Path(built.stdout.strip().splitlines()[-1])
        members = sorted(f"{name}.wasm" for kind in KINDS
                         for name in (f"kit-{kind}", f"{kind[0]}{kind[-1]}-abcdefghij-klmnopqrst-uvwxyzabcd-efgh"))
        self.assertEqual(sorted(p.name for p in (out / "member").iterdir()), members)
        self.assertEqual(sorted(p.name for p in (out / "alone").iterdir()), [f"alone-{kind}.wasm" for kind in KINDS])
        for package in out.glob("*/*.wasm"):
            self.assertEqual(package.read_bytes()[:8], b"\0asm\x0d\x00\x01\x00", f"{package.name} is a component")
        broken = (out / "broken.txt").read_text()
        self.assertIn("The reading-aloud contract isn't kept: voices() returned no voice", broken)
        self.assertIn("What to change: Return at least one voice.", broken)


if __name__ == "__main__":
    unittest.main()
