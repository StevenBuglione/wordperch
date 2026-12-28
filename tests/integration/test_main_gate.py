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
        inventory = base / "machines.toml"
        inventory.write_text('[machines.fixture]\nroles = ["build"]\n[machines.phones]\nroles = ["ios"]\n'
                             '[machines.second]\nroles = ["build"]\n')
        self.env.update(XDG_CACHE_HOME=str(base / "cache"), MAIN_GATE_MIN_FREE_GB="0", WORDPERCH_MACHINES=str(inventory),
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
if [[ ${3:-} == --first ]]; then
  echo "$2" >>../first
  set -- "${@:1:2}" "${@:4}"
fi
# "--bring": what these runs make is already here.
kept=()
while [[ $# -gt 0 && $1 != -- ]]; do
  if [[ $1 == --bring ]]; then echo "$2" >>../brought; shift 2; else kept+=("$1"); shift; fi
done
set -- "${kept[@]}" "$@"
if [[ "$*" == 'run '*' -- tools/dev/flutter-review tests '* ]]; then
  echo "$2 ${*:6}" >>../halves
  if [[ $2 == second ]]; then
    case ${SECOND:-} in
      unreachable) exit 255 ;;
      full) exec sleep 60 ;;
      lost) shift 3; "$@"; exit 255 ;;
    esac
  fi
  shift 3; exec env HALF=1 "$@"
fi
if [[ "$*" == 'run fixture -- tools/dev/rust-gate coverage' ]]; then shift 3; exec "$@"; fi
if [[ "$*" == 'run fixture -- tools/dev/rust-gate pages-daily'* ]]; then shift 3; exec "$@"; fi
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
if [[ ${1:-} == ship && -n ${SLOW:-} ]]; then sleep "$SLOW"; echo shipped >>../steps; fi
if [[ ${1:-} == perf-run ]]; then echo 'perf-compare: counted'; fi
if [[ ${1:-} == pages-daily ]]; then
  echo "${*:2}" >>../pages
  case ${SIMULATE:-} in
    pages-lost) exit 1 ;;
    pages-*) echo "test-files: failed: tests/integration/flutter_${SIMULATE#pages-}.py" >&2; exit 1 ;;
  esac
fi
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
# The gate must ask for every check, or one that can't run on its computer would be passed over.
if [[ $name == files--reader && ${3:-} != "--every" ]]; then exit 1; fi
if [[ ${SIMULATE:-} == "$name" ]]; then exit 1; fi
""")
        for stage, output in (("review", ""), ("reader", "reader/main.dart.js"), ("native", "native/android/reader.apk")):
            self.write("tools/dev/flutter-" + stage, f"""#!/usr/bin/env bash
set -eu
if [[ '{stage}' == review && ${{SIMULATE:-}} != no-reports ]]; then
  mkdir -p apps/flutter/build/test-reports
  if [[ $1 == tests ]]; then name=7; else name=1; fi
  git rev-parse HEAD >"apps/flutter/build/test-reports/$name.json.gz"
fi
if [[ '{stage}' == review && $1 == tests ]]; then
  echo "flutter-review: the app's tests, here: ${{*:2}}"
  if [[ ${{SECOND:-}} == broken ]]; then
    echo "  group 5: test/a_test.dart: sinks" >&2
    echo 'flutter-review: failed: tools/dev/flutter-tests' >&2
    exit 1
  fi
  echo "flutter-tests: 20 tests in ${{THEIRS:-4}} of 10 files, in 4 groups"
  exit 0
fi
echo '{stage}' >>../steps
[[ '{stage}' != review || "$*" != *--part* ]] || echo "flutter-tests: 30 tests in 6 of 10 files, in 5 groups"
if [[ ${{SIMULATE:-}} == {stage}* ]]; then
  echo 'flutter-review: failed: python3 "$root/tools/dev/flutter-tests"'
  [[ $SIMULATE != *-format ]] || echo "flutter-review: failed: dart format --output=none --set-exit-if-changed lib"
  exit 1
fi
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

    def test_a_word_that_names_no_builder_starts_nothing(self):
        self.commit()
        for word, inventory in (("status", None), ("phones", None), ("fixture", "gone.toml")):
            env = dict(self.env, **({"WORDPERCH_MACHINES": inventory} if inventory else {}))
            result = subprocess.run([ROOT / "tools/dev/main-gate", word], cwd=self.source, env=env, timeout=20,
                                    capture_output=True, text=True)
            self.assertEqual(2, result.returncode, result.stderr)
            self.assertIn(f"{word} isn't a builder in", result.stderr)
            self.assertIn("nothing was started", result.stderr)
        self.assertFalse((self.home / "steps").exists() or (self.home / "main-gate.log").exists())

    def gate_commit(self, revision, mode=""):
        return subprocess.run([ROOT / "tools/dev/main-gate", "--commit", revision, "fixture"], cwd=self.source,
                              env=dict(self.env, SIMULATE=mode), timeout=20, capture_output=True, text=True)

    def gate_again(self, revision, mode=""):
        """Repeats what failed, and says which steps ran for it."""
        (self.home / "steps").unlink(missing_ok=True)
        result = subprocess.run([ROOT / "tools/dev/main-gate", "--again", "--commit", revision, "fixture"], cwd=self.source,
                                env=dict(self.env, SIMULATE=mode), timeout=20, capture_output=True, text=True)
        steps = self.home / "steps"
        return result, sorted(steps.read_text().splitlines()) if steps.exists() else []

    def failed_once(self, mode):
        self.verify(mode, "FAIL")
        return self.git(self.source, "rev-parse", "HEAD")

    def refuses(self, revision, words):
        before = (self.home / "main-gate.log").read_text() if (self.home / "main-gate.log").exists() else ""
        result, steps = self.gate_again(revision)
        self.assertEqual((2, []), (result.returncode, steps), result.stderr)
        self.assertIn(words, result.stderr)
        after = (self.home / "main-gate.log").read_text() if before else ""
        self.assertEqual(before, after)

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
                      "rust-conformance-run", "rust-perf-run", "rust-large-run", "rust-server-run", "rust-pages-run", "files",
                      "files--app-browser", "files--reader", "files--clone"])
        self.assertEqual([sorted(steps[:len(run)]), sorted(steps[len(run):])], [run, run])

    def test_the_speed_is_counted_once_all_else_has_ended(self):
        self.env["SLOW"] = "1.5"
        self.verify()
        steps = (self.home / "steps").read_text().splitlines()
        self.assertLess(steps.index("shipped"), steps.index("rust-perf-run"), steps)
        printed = (self.home / f"main-gate-{self.git(self.source, 'rev-parse', 'HEAD')[:8]}.out").read_text()
        self.assertEqual(1, printed.count("perf-compare: counted\n"), printed)
        self.assertLess(printed.index("lane large took"), printed.index("perf-compare: counted"))

    def reports(self):
        return {path.name[len("main-gate-"):-len(".reports")]: {each.name: each.read_text().strip() for each in path.iterdir()}
                for path in self.home.glob("main-gate-*.reports")}

    def test_the_last_ten_runs_keep_the_reports_of_the_apps_tests(self):
        self.env["MAIN_GATE_HELPER"] = "second"
        self.verify("review", "FAIL")
        first = self.git(self.source, "rev-parse", "HEAD")
        self.assertEqual({first[:8]: {name: first for name in ("1.json.gz", "7.json.gz")}}, self.reports())
        self.verify("no-reports")
        self.assertEqual([first[:8]], list(self.reports()), "a run without reports keeps no older one as its own")
        for age in range(1, 11):
            older = self.home / f"main-gate-older{age:03}.reports"
            older.mkdir()
            os.utime(older, (10**9 - age, 10**9 - age))
        self.verify()
        second = self.git(self.source, "rev-parse", "HEAD")
        self.assertEqual({first[:8], second[:8], *(f"older{age:03}" for age in range(1, 9))}, set(self.reports()))
        self.assertEqual({"apps/flutter/build/test-reports"}, set((self.home / "brought").read_text().split()))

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
                named = {"missing-reader": "| reader", "missing-native": "| android"}.get(failure, "| ")
                self.assertTrue(self.last_line().endswith(named), self.last_line())

    def test_the_log_names_the_lane_that_failed(self):
        for failure, lane in {"rust-check-lints": "lints", "rust-check-tests": "rust", "rust-ship": "ship",
                              "rust-server-run": "server", "rust-conformance-run": "compare", "rust-pages-run": "pages", "rust-perf-run": "perf",
                              "rust-large-run": "large", "review": "flutter", "native": "android", "files": "files",
                              "files--clone": "clone", "files--app-browser": "browser",
                              "files--reader": "browser",
                              # The lanes that need what was never made fail with the one that should have made it.
                              "reader": "reader server compare pages large perf",
                              "rust-conformance-build": "build rust server compare pages large perf"}.items():
            with self.subTest(failure=failure):
                self.verify(failure, "FAIL")
                self.assertTrue(self.last_line().endswith(f"| {lane}"), self.last_line())

    def test_a_failure_hides_nothing_that_can_still_run(self):
        needs_reader = {"rust-conformance-run", "rust-perf-run", "rust-large-run", "rust-server-run", "rust-pages-run",
                        "files--reader"}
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

    def test_a_repeat_runs_what_failed_and_what_had_no_turn(self):
        makes = ["rust-conformance-build"]
        opened = ["reader", "files--reader"]
        for mode, ran, repeated in (
            ("rust-conformance-run", [*makes, *opened, "rust-conformance-run"], "compare browser"),
            ("rust-check-tests", [*makes, *opened, "rust-check-tests"], "rust browser"),
            ("rust-large-run", [*makes, *opened, "rust-large-run"], "large browser"),
            ("rust-perf-run", [*makes, *opened, "rust-perf-run"], "perf browser"),
            ("review", ["review", *opened], "flutter browser"),
            ("files", ["files", *opened], "files browser"),
            ("files--clone", ["files--clone"], "clone"),
            ("files--app-browser", ["files--app-browser"], "browser"),
            ("files--reader", opened, "browser"),
        ):
            with self.subTest(mode=mode):
                revision = self.failed_once(mode)
                first = self.last_line()
                failed = first.rsplit(" | ", 1)[1]
                result, steps = self.gate_again(revision)
                self.assertEqual((0, sorted(ran)), (result.returncode, steps), result.stderr)
                last = self.last_line()
                self.assertEqual(["PASS", revision], last.split()[:2])
                self.assertTrue(last.endswith(f" | repeated: {repeated} | first run {first.split()[2]} failed: {failed}"), last)
                self.assertIn(first, (self.home / "main-gate.log").read_text().splitlines())
                for kept in ("out", "again.out"):
                    self.assertTrue((self.home / f"main-gate-{revision[:8]}.{kept}").exists(), kept)
                self.gate_once().check_returncode()
                self.assertEqual(last, self.last_line(), "main isn't checked again after it")

    def test_a_repeat_measures_coverage_when_it_is_due(self):
        self.write("tools/dev/coverage", "")
        for mode, ran in (("rust-conformance-run", "compare browser coverage"), ("rust-coverage", "coverage")):
            with self.subTest(mode=mode):
                (self.home / "main-gate-coverage").unlink(missing_ok=True)
                _, steps = self.gate_again(self.failed_once(mode))
                self.assertIn("rust-coverage", steps)
                self.assertIn(f"| repeated: {ran} | first run ", self.last_line())

    def test_a_repeat_that_fails_says_so_and_is_the_last(self):
        revision = self.failed_once("rust-conformance-run")
        first = (self.home / f"main-gate-{revision[:8]}.out").read_text()
        self.gate_again(revision, "rust-conformance-run")
        self.assertEqual(["FAIL", revision], self.last_line().split()[:2])
        self.assertRegex(self.last_line(), r"\| compare, repeated: compare browser \| first run \S+ failed: compare$")
        self.assertEqual(first, (self.home / f"main-gate-{revision[:8]}.out").read_text())
        self.refuses(revision, "repeated once already")

    def test_a_repeat_that_ends_early_is_not_a_pass(self):
        self.gate_again(self.failed_once("rust-conformance-run"), "truncated")
        self.assertEqual("FAIL", self.last_line().split()[0])

    def test_what_no_busy_machine_causes_is_never_repeated(self):
        for mode, words in (("rust-check-lints", "its lints failed"), ("review-format", "more than the app's tests failed"),
                            ("rust-ship", "its ship lane failed"), ("native", "its android lane failed"),
                            ("missing-native", "its android lane failed"), ("reader", "its reader lane failed"),
                            ("rust-conformance-build", "its build lane failed")):
            with self.subTest(mode=mode):
                self.refuses(self.failed_once(mode), words)

    def test_only_a_named_failure_of_exactly_that_commit_is_repeated(self):
        revision = self.commit()
        self.refuses(revision, "no record")
        self.verify()
        self.refuses(self.git(self.source, "rev-parse", "HEAD"), "isn't a failure")
        self.refuses(self.failed_once("truncated"), "names no lane")
        self.refuses(self.failed_once("full"), "names no lane but")
        broken = self.failed_once("rust-conformance-run")
        self.refuses(self.commit(), "no record")
        self.verify()
        self.gate_again(broken)[0].check_returncode()
        self.assertEqual(["PASS", broken], self.last_line().split()[:2])
        lost = self.failed_once("rust-conformance-run")
        (self.home / f"main-gate-{lost[:8]}.out").unlink()
        self.refuses(lost, "output of its first run is gone")

    def test_a_commit_whose_gate_cannot_run_single_lanes_is_not_repeated(self):
        gate = self.source / "tools/dev/flutter-gate"
        gate.write_text(gate.read_text().replace("--only LANE", "--one LANE"))
        self.refuses(self.failed_once("rust-conformance-run"), "can't run single lanes yet")

    def test_a_repeat_needs_its_commit(self):
        for words in (["--again"], ["--again", "--once"], ["--again", "fixture"]):
            result = subprocess.run([ROOT / "tools/dev/main-gate", *words], cwd=self.source, env=self.env, timeout=20,
                                    capture_output=True, text=True)
            self.assertEqual(2, result.returncode)
            self.assertIn("--again needs --commit", result.stderr)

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

    def daily_pages(self):
        """Gives the commit two page checks for once a day. Returns what each run of them was asked for."""
        self.write("tests/gate.toml", 'daily = ["tests/integration/flutter_tide.py", "tests/integration/flutter_lamp.py"]\n')
        for name in ("tide", "lamp"):
            self.write(f"tests/integration/flutter_{name}.py", "")
        return lambda: (self.home / "pages").read_text().splitlines()

    def a_day_passes(self):
        yesterday = (self.home / "main-gate-pages").stat().st_mtime - 25 * 3600
        os.utime(self.home / "main-gate-pages", (yesterday, yesterday))

    def test_the_daily_pages_run_once_a_day_on_a_commit_that_passed(self):
        asked = self.daily_pages()
        self.verify("rust-conformance-run", "FAIL")
        self.assertFalse((self.home / "pages").exists())
        self.verify()
        self.verify()
        self.assertEqual([""], asked())
        self.assertTrue(self.last_line().endswith("| "), self.last_line())
        self.a_day_passes()
        self.verify()
        self.assertEqual(["", ""], asked())

    def test_a_daily_page_that_fails_is_told_until_it_passes_and_holds_up_nothing(self):
        asked = self.daily_pages()
        tide = "tests/integration/flutter_tide.py"
        self.commit()
        told = self.gate_once("pages-tide")
        self.assertIn(f"BUT daily pages failed: {tide}", told.stderr)
        self.assertTrue(self.last_line().startswith("PASS ") and self.last_line().endswith(f"| daily pages failed: {tide}"))
        self.verify("pages-tide")
        self.assertTrue(self.last_line().endswith(f"| daily pages failed: {tide}"))
        self.verify()
        self.assertTrue(self.last_line().endswith("| "), self.last_line())
        self.verify()
        self.assertEqual(["", tide, tide], asked())

    def test_repeating_a_failed_page_does_not_put_off_the_whole_list(self):
        asked = self.daily_pages()
        self.verify("pages-tide")
        self.a_day_passes()
        self.verify("pages-lamp")
        self.verify()
        self.assertEqual(["", "", "tests/integration/flutter_lamp.py"], asked())
        self.a_day_passes()
        (self.source / "tests/integration/flutter_lamp.py").unlink()
        self.verify()
        self.assertEqual("", asked()[-1])

    def test_daily_pages_that_never_ran_to_their_end_stay_due(self):
        asked = self.daily_pages()
        self.verify("pages-lost")
        self.assertTrue(self.last_line().endswith("| daily pages failed: they did not run to their end"))
        self.verify()
        self.assertEqual(["", ""], asked())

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

    def shared(self, second="", expected="PASS", mode="", **said):
        """One commit's check with a second machine. Returns who ran which half, and the last line of the log."""
        self.write("tools/dev/flutter-tests", "# knows --part\n")
        (self.home / "halves").unlink(missing_ok=True)
        self.env.update(MAIN_GATE_HELPER="second", SECOND=second, **said)
        self.verify(mode, expected)
        halves = self.home / "halves"
        return halves.read_text().splitlines() if halves.exists() else [], self.last_line()

    THEIRS = "second --groups 8 --part 7-8 --jobs 12 --none-skipped"

    def test_a_second_machine_runs_half_of_the_apps_tests(self):
        halves, line = self.shared()
        self.assertEqual([self.THEIRS], halves)
        self.assertTrue(line.endswith("| "), line)
        self.assertEqual("tools/dev/flutter-gate --part 1-6/8", (self.home / "commands").read_text().strip())
        self.assertEqual(["fixture", "second"], sorted((self.home / "first").read_text().split()), "both go before other jobs")

    def test_a_failure_in_either_half_fails_the_commit_and_can_be_repeated_whole(self):
        for second, mode in (("broken", ""), ("", "review")):
            with self.subTest(second=second, mode=mode):
                halves, line = self.shared(second, "FAIL", mode)
                self.assertEqual([self.THEIRS], halves, "a failed test isn't an unfinished half")
                self.assertTrue(line.endswith("| flutter"), line)
                revision = self.git(self.source, "rev-parse", "HEAD")
                told = (self.home / f"main-gate-{revision[:8]}.out").read_text()
                self.assertEqual(second == "broken",
                                 f"failed in groups 7-8 on second, at {revision[:9]}" in told and "test/a_test.dart: sinks" in told)
                result, steps = self.gate_again(self.git(self.source, "rev-parse", "HEAD"))
                self.assertEqual((0, ["files--reader", "reader", "review"]), (result.returncode, steps), result.stderr)
                self.assertEqual("PASS", self.last_line().split()[0])
                self.assertEqual("tools/dev/flutter-gate --only flutter reader",
                                 (self.home / "commands").read_text().splitlines()[-1])

    def test_the_first_machine_runs_what_the_second_did_not_finish(self):
        for second in ("unreachable", "full", "lost"):
            with self.subTest(second=second):
                halves, line = self.shared(second)
                self.assertEqual([self.THEIRS, self.THEIRS.replace("second", "fixture")], halves)
                self.assertTrue(line.startswith("PASS ") and line.endswith("| "), line)

    def test_halves_that_are_not_the_whole_fail(self):
        for theirs in ("3", "5"):
            with self.subTest(theirs=theirs):
                _, line = self.shared(expected="FAIL", THEIRS=theirs)
                self.assertTrue(line.endswith("| flutter"), line)

    def test_without_a_second_machine_the_first_runs_everything(self):
        for helper in ("", "phones", "nowhere", "fixture"):
            with self.subTest(helper=helper):
                self.write("tools/dev/flutter-tests", "# knows --part\n")
                self.env["MAIN_GATE_HELPER"] = helper
                self.verify()
                self.assertFalse((self.home / "halves").exists())
                self.assertEqual("tools/dev/flutter-gate", (self.home / "commands").read_text().splitlines()[-1])

    def test_flutter_gate_takes_only_lanes_it_has(self):
        for words in (["--fast"], ["--part"], ["--part", "4"], ["--part", "1-4/8", "compare"], ["--only"], ["--only", "compare", "speed"], ["compare"]):
            result = subprocess.run([ROOT / "tools/dev/flutter-gate", *words], capture_output=True, text=True, timeout=20)
            self.assertEqual(2, result.returncode)
            self.assertIn("usage: tools/dev/flutter-gate", result.stderr)
