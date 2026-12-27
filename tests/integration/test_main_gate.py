"""Exercise gate selection in local Git repositories, without a builder or household."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]


class MainGateTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        base = Path(scratch.name)
        self.source = base / "source"
        self.home = base / "cache" / "wordperch"
        self.gate = self.home / "main-gate"
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update(XDG_CACHE_HOME=str(base / "cache"), MAIN_GATE_MIN_FREE_GB="0",
                        GIT_AUTHOR_NAME="Fixture", GIT_AUTHOR_EMAIL="fixture@example.test",
                        GIT_COMMITTER_NAME="Fixture", GIT_COMMITTER_EMAIL="fixture@example.test")
        for path in (self.source, self.gate):
            path.mkdir(parents=True)
            self.git(path, "init", "--quiet", "--initial-branch=main")
            self.git(path, "remote", "add", "origin", str(self.source))
        self.write("apps/flutter/pubspec.lock", "fixture")
        self.write("tools/dev/flutter-gate", (ROOT / "tools/dev/flutter-gate").read_text())
        self.write("tools/dev/remote", """#!/usr/bin/env bash
set -eu
if [[ "$*" == 'run fixture -- tools/dev/rust-gate coverage' ]]; then shift 3; exec "$@"; fi
[[ "$*" == 'run fixture --back apps/flutter/build/reader -- '* ]]
shift 5
echo "$*" >>../commands
if [[ ${SIMULATE:-} == truncated ]]; then echo "BUILD SUCCESSFUL"; exit 0; fi
if [[ ${SIMULATE:-} == full ]]; then
  "$@"
  echo "remote: couldn't copy apps/flutter/build/reader back: no space on this computer" >&2
  exit 1
fi
exec "$@"
""")
        # The Rust checks and the conformance suite (tools/dev/rust-gate [conformance]).
        self.write("tools/dev/rust-gate", """#!/usr/bin/env bash
set -eu
echo "rust${1:+-$1}" >>../steps
if [[ ${SIMULATE:-} == rust${1:+-$1} ]]; then exit 1; fi
if [[ ${1:-} == coverage ]]; then
  case ${SIMULATE:-} in
    no-nix) echo 'COVERAGE NOT MEASURED: this machine has no Nix' ;;
    silent) ;;
    *) echo 'coverage: 33 crates at or above their floors' ;;
  esac
fi
""")
        # The tests outside Cargo and Flutter: on the builder, and in the gate's own clone.
        self.write("tools/dev/test-files", """#!/usr/bin/env bash
set -eu
# --app-browser --reader: this one can run its browser tests in two parts.
name=files${2:-}
echo "$name" >>../steps
if [[ ${SIMULATE:-} == "$name" ]]; then exit 1; fi
""")
        for stage, output in (("review", ""), ("reader", "reader/main.dart.js"), ("native", "native/android/reader.apk")):
            self.write("tools/dev/flutter-" + stage, f"""#!/usr/bin/env bash
set -eu
echo '{stage}' >>../steps
if [[ ${{SIMULATE:-}} == {stage} ]]; then exit 1; fi
if [[ -n '{output}' && ${{SIMULATE:-}} != missing-{stage} ]]; then
  file='apps/flutter/build/{output}'
  mkdir -p "$(dirname "$file")"
  echo fixture >"$file"
fi
""")

    def git(self, folder, *args):
        return subprocess.check_output(["git", *args], cwd=folder, env=self.env, text=True).strip()

    def write(self, relative, contents):
        path = self.source / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(contents)
        if relative.startswith("tools/"):
            path.chmod(0o755)

    def commit(self):
        self.git(self.source, "add", "--all", ".")
        self.git(self.source, "commit", "--quiet", "--allow-empty", "-m", "test: gate fixture")
        return self.git(self.source, "rev-parse", "HEAD")

    def gate_once(self, mode=""):
        return subprocess.run([ROOT / "tools/dev/main-gate", "--once", "fixture"], cwd=self.source,
                              env=dict(self.env, SIMULATE=mode), timeout=20, capture_output=True, text=True)

    def gate_commit(self, revision, mode=""):
        return subprocess.run([ROOT / "tools/dev/main-gate", "--commit", revision, "fixture"], cwd=self.source,
                              env=dict(self.env, SIMULATE=mode), timeout=20, capture_output=True, text=True)

    def verify(self, mode="", expected="PASS"):
        revision = self.commit()
        self.gate_once(mode).check_returncode()
        line = (self.home / "main-gate.log").read_text().splitlines()[-1]
        self.assertEqual([expected, revision], line.split()[:2], mode)

    def test_each_commit_runs_the_flutter_gate(self):
        self.verify()
        # A builder might retain files from an older checkout; only tracked source selects the checks.
        stale = self.gate / "apps/retired-client/build.gradle.kts"
        stale.parent.mkdir(parents=True, exist_ok=True)
        stale.write_text("old checkout")
        self.verify()
        self.assertEqual((self.home / "commands").read_text().splitlines(), ["tools/dev/flutter-gate"] * 2)
        # flutter-gate runs its checks as parallel lanes, so each run's steps come in any order.
        steps = (self.home / "steps").read_text().splitlines()
        run = sorted(["rust-conformance-build", "rust-check-lints", "rust-check-tests", "rust-ship", "review", "native", "reader",
                      "rust-conformance-run", "rust-perf-run", "rust-large-run", "rust-server-run", "files",
                      "files--app-browser", "files--reader", "files--clone"])
        self.assertEqual([sorted(steps[:len(run)]), sorted(steps[len(run):])], [run, run])

    def test_a_commit_is_checked_before_it_becomes_main_and_not_again_afterwards(self):
        self.commit()
        self.git(self.source, "checkout", "--quiet", "-b", "next")
        ready = self.commit()
        self.gate_commit(ready).check_returncode()
        log = self.home / "main-gate.log"
        self.assertEqual(["PASS", ready], log.read_text().split()[:2])
        self.git(self.source, "checkout", "--quiet", "main")
        self.git(self.source, "merge", "--quiet", "--ff-only", "next")
        self.gate_once().check_returncode()
        self.assertEqual(1, len(log.read_text().splitlines()))
        self.assertEqual(["tools/dev/flutter-gate"], (self.home / "commands").read_text().splitlines())

    def test_a_failure_before_the_push_is_recorded(self):
        self.commit()
        self.git(self.source, "checkout", "--quiet", "-b", "next")
        broken = self.commit()
        self.gate_commit(broken, "review").check_returncode()
        self.assertEqual(["FAIL", broken], (self.home / "main-gate.log").read_text().split()[:2])

    def test_a_commit_that_could_not_be_pushed_is_not_checked(self):
        behind = self.commit()
        self.commit()
        for revision, words in ((behind, "doesn't contain main"), ("nowhere", "no such commit")):
            result = self.gate_commit(revision)
            self.assertEqual(2, result.returncode)
            self.assertIn(words, result.stderr)
        self.assertFalse((self.home / "main-gate.log").exists())

    def test_a_commit_without_the_flutter_checks_stops_the_gate(self):
        (self.source / "apps/flutter/pubspec.lock").unlink()
        self.commit()
        result = self.gate_once()
        self.assertEqual(1, result.returncode)
        self.assertIn("no client checks available", result.stderr)
        self.assertFalse((self.home / "main-gate.log").exists())
        self.assertFalse((self.home / "commands").exists())

    def test_failed_or_missing_client_checks_fail_the_commit(self):
        for failure in ("truncated", "missing-reader", "missing-native"):
            with self.subTest(failure=failure):
                self.verify(failure, "FAIL")

    def test_the_log_names_the_lane_that_failed(self):
        for failure, lane in {"rust-check-lints": "lints", "rust-check-tests": "rust", "rust-ship": "ship",
                              "rust-server-run": "server", "rust-conformance-run": "compare", "rust-perf-run": "perf",
                              "rust-large-run": "perf", "review": "flutter", "native": "android", "files": "files",
                              "files--clone": "clone", "files--app-browser": "browser",
                              "files--reader": "browser",
                              # The lanes that need what was never made fail with the one that should have made it.
                              "reader": "reader server compare perf",
                              "rust-conformance-build": "build rust server compare perf"}.items():
            with self.subTest(failure=failure):
                self.verify(failure, "FAIL")
                self.assertTrue(self.last_line().endswith(f"| {lane}"), self.last_line())

    def test_a_failure_hides_nothing_that_can_still_run(self):
        needs_reader = {"rust-conformance-run", "rust-perf-run", "rust-large-run", "rust-server-run", "files--reader"}
        needs_binaries = needs_reader - {"files--reader"} | {"rust-check-tests"}
        lanes = {"rust-conformance-build", "rust-check-lints", "rust-check-tests", "rust-ship", "review", "native", "reader",
                 "files", "files--app-browser"} | needs_reader
        self.assertEqual(lanes, self.steps_of("", "PASS") - {"files--clone"})
        for failure in sorted(lanes - {"files--app-browser", "files--reader"}):
            never = {"reader": needs_reader, "rust-conformance-build": needs_binaries}.get(failure, set())
            with self.subTest(failure=failure):
                ran = self.steps_of(failure, "FAIL")
                self.assertEqual(lanes - never - {"files--reader"}, ran - {"files--clone", "files--reader"})

    def steps_of(self, failure, expected):
        (self.home / "steps").unlink(missing_ok=True)
        self.verify(failure, expected)
        return set((self.home / "steps").read_text().splitlines())

    def coverage_runs(self):
        return (self.home / "steps").read_text().splitlines().count("rust-coverage")

    def last_line(self):
        return (self.home / "main-gate.log").read_text().splitlines()[-1]

    def test_the_coverage_floors_are_checked_once_a_day(self):
        self.write("tools/dev/coverage", "")
        self.verify()
        self.verify()
        self.assertEqual(1, self.coverage_runs())
        yesterday = (self.home / "main-gate-coverage").stat().st_mtime - 25 * 3600
        os.utime(self.home / "main-gate-coverage", (yesterday, yesterday))
        self.verify()
        self.assertEqual(2, self.coverage_runs())

    def test_a_coverage_drop_fails_each_commit_until_the_floors_hold(self):
        self.write("tools/dev/coverage", "")
        for _ in range(2):
            self.verify("rust-coverage", "FAIL")
            self.assertTrue(self.last_line().endswith("| coverage"))
        self.verify("silent", "FAIL")
        self.assertEqual(3, self.coverage_runs())
        self.verify()
        self.verify()
        self.assertEqual(4, self.coverage_runs())

    def test_coverage_waits_for_a_commit_that_passes_and_a_machine_that_measures(self):
        self.write("tools/dev/coverage", "")
        self.verify("review", "FAIL")
        self.assertEqual(0, self.coverage_runs())
        self.verify("no-nix")
        self.verify()
        self.assertEqual(2, self.coverage_runs())

    def test_a_full_disk_at_the_last_copy_is_named(self):
        self.verify("full", "FAIL")
        line = (self.home / "main-gate.log").read_text().splitlines()[-1]
        self.assertTrue(line.endswith("| no space on this computer"), line)

    def test_nothing_starts_without_room_on_this_computer(self):
        self.commit()
        self.env["MAIN_GATE_MIN_FREE_GB"] = str(10**9)
        result = self.gate_once()
        self.assertEqual(1, result.returncode)
        self.assertRegex(result.stderr, r"no space on this computer: \d+ GB free in .*, and the gate needs 1000000000 GB")
        self.assertFalse((self.home / "commands").exists())
        self.assertFalse((self.home / "main-gate.log").exists(), "the commit is still to be checked")
        self.env["MAIN_GATE_MIN_FREE_GB"] = "0"
        self.verify()

    def test_a_commit_from_before_the_test_files_check_still_passes_its_own_gate(self):
        (self.source / "tools/dev/test-files").unlink()
        gate = self.source / "tools/dev/flutter-gate"
        gate.write_text(gate.read_text().replace('lane files "tools/dev/test-files run"', "lane files true"))
        self.verify()

    def test_a_commit_whose_browser_tests_are_one_part_still_runs_them_all(self):
        old = self.source / "tools/dev/test-files"
        old.write_text(old.read_text().replace("# --app-browser --reader: this one can run its browser tests in two parts.\n", ""))
        self.verify()
        steps = (self.home / "steps").read_text().splitlines()
        self.assertEqual(["files--browser"], [step for step in steps if "browser" in step or "reader" in step and "files" in step])
        self.verify("files--browser", "FAIL")
        self.assertTrue(self.last_line().endswith("| browser"))

    def test_a_previous_build_cannot_supply_the_artifacts(self):
        self.verify()
        self.verify("missing-reader", "FAIL")
        self.verify("missing-native", "FAIL")

    def test_flutter_gate_takes_no_arguments(self):
        result = subprocess.run([ROOT / "tools/dev/flutter-gate", "--fast"],
                                capture_output=True, text=True, timeout=20)
        self.assertEqual(2, result.returncode)
        self.assertIn("usage: tools/dev/flutter-gate", result.stderr)
