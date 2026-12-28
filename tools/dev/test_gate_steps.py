import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests

import os
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
STAND_IN = """#!/bin/bash
said="${0##*/} $*"
echo "$said" >>"$STEPS"
[[ -z $FAILS || $said != *"$FAILS"* ]]
"""
LINTS = ["fmt --all", "xtask comments", "ratchet", "xtask contract", "xtask dart", "xtask cards", "xtask sql-check",
         "server_texts.py", "xtask lints", "deny --locked", "deny --manifest-path", "test --manifest-path", "advisories",
         "wordperch-address-tests", "build --check", "test_plugin_kit.py", "hakari verify"]
TESTS = ["nextest run", "test --workspace --doc", "test_storage_servers.py"]
APP = ["catalog check", "flutter_catalog.py --check", "unused_texts.py", "format", "dart-lints", "layers.dart",
       "glass.dart", "symbols.dart", "spoken.dart", "haptics.dart", "scrolls.dart", "leaving.dart", "flutter-tests"]


class GateSteps(unittest.TestCase):
    """One failed step of a gate's lane doesn't keep the others from running."""

    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = pathlib.Path(self.temporary.name) / "tree"
        self.programs = pathlib.Path(self.temporary.name) / "bin"
        self.steps = pathlib.Path(self.temporary.name) / "steps"
        for name in ("rust-gate", "flutter-review"):
            self.place(self.root / "tools/dev" / name, (ROOT / "tools/dev" / name).read_text())
        for name in ("tools/dev/ratchet", "programs/address/advisories", "plugins/fixtures/build"):
            self.place(self.root / name, STAND_IN)
        for name in ("rust-prune", "rust-flake"):
            self.place(self.root / "tools/dev" / name, "#!/bin/bash\n")
        self.place(self.root / "tools/dev/rust-claim", 'claim() { mkdir -p "$2"; }\n')
        for name in ("lib", "tool", "test"):
            (self.root / "apps/flutter" / name).mkdir(parents=True)
        for name in ("cargo", "nix", "python3", "flutter", "dart"):
            self.place(self.programs / name, STAND_IN)

    def place(self, path, contents):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(contents)
        path.chmod(0o755)

    def run_steps(self, command, fails=""):
        self.steps.write_text("")
        build = self.root / "target/build"
        shutil.rmtree(build, ignore_errors=True)
        env = {**os.environ, "PATH": f"{self.programs}:{os.environ['PATH']}", "STEPS": str(self.steps), "FAILS": fails,
               "WORDPERCH_RUST_SHELL": "ci", "RUST_BUILD_ROOT": str(build)}
        result = subprocess.run([self.root / "tools/dev" / command[0], command[1]], env=env, timeout=30,
                                capture_output=True, text=True)
        return result, self.steps.read_text()

    def test_every_step_has_its_turn(self):
        for command, steps in ((("rust-gate", "check-lints"), LINTS), (("rust-gate", "check-tests"), TESTS),
                               (("flutter-review", "check"), APP)):
            result, ran = self.run_steps(command)
            self.assertEqual(0, result.returncode, result.stderr)
            self.assertNotIn("failed", result.stderr)
            for step in steps:
                self.assertIn(step, ran, command)
            for fails in steps:
                with self.subTest(command=command, fails=fails):
                    result, after = self.run_steps(command, fails)
                    self.assertEqual(1, result.returncode, result.stderr)
                    self.assertEqual(ran, after)
                    self.assertRegex(result.stderr, r"(rust-gate: failed steps|flutter-review: failed): \S+")
                    self.assertEqual(1, len(re.findall("failed", result.stderr)), result.stderr)


if __name__ == "__main__":
    unittest.main()
