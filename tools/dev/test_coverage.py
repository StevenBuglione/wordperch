#!/usr/bin/env python3
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
FLOORS = "tools/dev/coverage-baseline.json"


class CoverageCase(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()
        for name, layer in {"study": "domain", "study-api": "api", "folders-api": "api", "store": "platform"}.items():
            manifest = self.root / "crates" / name / "Cargo.toml"
            manifest.parent.mkdir(parents=True)
            manifest.write_text(f'[package]\nname = "wordperch-{name}"\n[package.metadata.wordperch]\nlayer = "{layer}"\n')
        self.floors({"study": 80, "study-api": 50})

    def floors(self, floors):
        path = self.root / FLOORS
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(floors))

    def report(self, *flags, **covered):
        """Each file has 100 lines, `covered` of them run."""
        files = {"crates/study/src/a.rs": covered.get("study", 80), "crates/study/src/deep/b.rs": covered.get("study", 80),
                 "crates/study-api/src/lib.rs": covered.get("api", 50), "crates/store/src/lib.rs": 0,
                 "crates/study/build.rs": 0, "tools/board/src/main.rs": 0}
        files = {name: count for name, count in files.items() if count is not None}
        report = self.root / "report.json"
        report.write_text(json.dumps({"data": [{"files": [
            {"filename": str(self.root / name), "summary": {"lines": {"count": 100, "covered": count}}}
            for name, count in files.items()]}]}))
        return subprocess.run([sys.executable, str(TOOLS / "coverage"), str(report), "--root", str(self.root), *flags],
                              capture_output=True, text=True, timeout=20)

    def assert_fails(self, result, message):
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(message, result.stderr)

    def test_crates_at_their_floors_pass_and_other_files_do_not_count(self):
        result = self.report()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("2 crates at or above their floors", result.stdout)

    def test_a_crate_below_its_floor_fails(self):
        self.assert_fails(self.report(study=79), "study: 158 of 200 lines covered, 79.00%, below its floor of 80%")

    def test_a_crate_without_a_floor_fails(self):
        self.floors({"study": 80})
        self.assert_fails(self.report(), "study-api: has no floor")

    def test_a_floor_nothing_was_measured_for_fails(self):
        self.assert_fails(self.report(api=None), "study-api: has a floor but nothing was measured")

    def test_a_floor_for_a_crate_that_is_gone_fails(self):
        self.floors({"study": 80, "study-api": 50, "old": 90})
        self.assert_fails(self.report(), "old: has a floor but is no longer a domain or api crate")

    def test_raise_lifts_floors_adds_new_ones_and_lowers_none(self):
        self.floors({"study": 80, "old": 90})
        result = self.report("--raise", study=91, api=33)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads((self.root / FLOORS).read_text()), {"study": 91, "study-api": 33})
        self.assert_fails(self.report("--raise", study=70, api=33), "study: 140 of 200")
        self.assertEqual(json.loads((self.root / FLOORS).read_text()), {"study": 91, "study-api": 33})


class RatchetCase(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        (self.root / "tools/dev").mkdir(parents=True)
        self.write({"study": 80, "study-api": 50})
        self.git("init", "-q")
        self.git("add", ".")
        self.git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "commit", "-qm", "floors")

    def git(self, *args):
        subprocess.run(["git", "-c", "core.hooksPath=/dev/null", *args], cwd=self.root, check=True, timeout=20)

    def write(self, floors):
        (self.root / FLOORS).write_text(json.dumps(floors))

    def ratchet(self):
        return subprocess.run([sys.executable, str(TOOLS / "ratchet"), "HEAD"], cwd=self.root,
                              capture_output=True, text=True, timeout=20)

    def test_a_floor_may_rise_and_a_new_crate_may_join(self):
        self.write({"study": 95, "study-api": 50, "folders": 12})
        self.assertEqual(self.ratchet().returncode, 0)

    def test_a_floor_may_not_fall(self):
        self.write({"study": 79, "study-api": 99})
        result = self.ratchet()
        self.assertEqual(result.returncode, 1)
        self.assertIn(f"{FLOORS}: study: 80 -> 79", result.stderr)


class GateCase(unittest.TestCase):
    """The gate's own script, with a `cargo` that builds nothing and reports what the test asks for."""

    def gate(self, *args, tools=True, covered=100, rustup=False, tests=0):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        home = Path(folder.name)
        floors = json.loads((TOOLS / "coverage-baseline.json").read_text())
        report = home / "report.json"
        report.write_text(json.dumps({"data": [{"files": [
            {"filename": str(TOOLS.parents[1] / "crates" / name / "src/lib.rs"),
             "summary": {"lines": {"count": 100, "covered": covered}}} for name in floors]}]}))
        cargo = home / "bin/cargo"
        cargo.parent.mkdir()
        cargo.write_text(f"""#!/usr/bin/env bash
case "$*" in
  metadata*) echo '{{"packages": []}}' ;;
  "llvm-cov --version") exit {0 if tools else 101} ;;
  "llvm-cov report"*) cp {report} "${{@: -1}}" ;;
  "llvm-cov nextest"*) echo COUNTED; exit {tests} ;;
esac
""")
        cargo.chmod(0o755)
        stable = re.search(r'rust-bin\.stable\."([0-9.]+)"', (TOOLS.parents[1] / "flake.nix").read_text())[1]
        env = {**os.environ, "PATH": f"{cargo.parent}:{os.environ['PATH']}", "RUST_BUILD_ROOT": str(home / "rust"),
               "WORDPERCH_RUST": "rustup" if rustup else "", "WORDPERCH_RUST_STABLE": stable, "WORDPERCH_RUST_SHELL": "ci"}
        return subprocess.run([str(TOOLS / "rust-gate"), "coverage", *args], env=env, capture_output=True, text=True,
                              timeout=60)

    def test_the_gate_passes_with_every_crate_covered(self):
        result = self.gate()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("COUNTED", result.stdout)

    def test_the_gate_fails_when_crates_drop_below_their_floors(self):
        result = self.gate(covered=0)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("below its floor", result.stderr)

    def test_a_failed_test_is_named_and_the_floors_are_still_checked(self):
        result = self.gate(tests=100)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("some tests failed", result.stdout)
        self.assertIn("below its floor", self.gate(tests=100, covered=0).stderr)

    def test_a_build_that_fails_fails_the_gate(self):
        result = self.gate(tests=101)
        self.assertEqual(result.returncode, 101)
        self.assertNotIn("at or above", result.stdout)

    def test_the_gate_fails_when_the_tools_are_missing(self):
        result = self.gate(tools=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("cargo-llvm-cov is missing", result.stderr)

    def test_only_a_machine_without_nix_may_skip_and_it_says_so(self):
        result = self.gate(rustup=True)
        self.assertNotIn("COUNTED", result.stdout)
        if Path("/nix/store").is_dir():
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("coverage needs the Nix shell", result.stderr)
        else:
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("COVERAGE NOT MEASURED", result.stdout)

    def test_raising_floors_without_nix_fails(self):
        self.assertNotEqual(self.gate("--raise", rustup=True).returncode, 0)


if __name__ == "__main__":
    unittest.main()
