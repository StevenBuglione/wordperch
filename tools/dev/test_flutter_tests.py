"""The app's tests run in groups (tools/dev/flutter-tests): every file once, and a failure in any group fails them all."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import gzip
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest

HERE = Path(__file__).resolve().parent
# A stand-in for `flutter test` that passes over what it is told to and reports like the real one.
FLUTTER = r'''#!/usr/bin/env python3
import json, os, pathlib, sys
report = next(arg.split("json:", 1)[1] for arg in sys.argv if arg.startswith("--file-reporter="))
files = [arg for arg in sys.argv if arg.endswith("_test.dart")]
shaders = "--tags" in sys.argv
broken, missing, crash = (os.environ.get(name, "") for name in ("BROKEN", "MISSING", "CRASH"))
if crash in files and shaders == bool(os.environ.get("SHADERS")):
    print("the compiler stopped")
    sys.exit(1)
assert pathlib.Path("../../docs/told.md").read_text() == "told", "a test can't read what is around the app"
assert not pathlib.Path("build/made").exists(), "two groups share one folder"
pathlib.Path("build").mkdir(exist_ok=True)
code = 0
with open(report, "w") as out:
    say = lambda **event: print(json.dumps(event), file=out)
    for number, name in enumerate(files):
        if name == missing and os.environ.get("WHERE", "") in ("", "shaders" if shaders else "first"):
            continue
        say(type="suite", suite={"id": number, "path": str(pathlib.Path(name).resolve())}, time=0)
        for test in range(2):
            fails = name == broken and test == 1 and shaders == bool(os.environ.get("SHADERS"))
            say(type="testStart", test={"id": number * 2 + test, "name": f"test {test}", "suiteID": number}, time=0)
            say(type="testDone", testID=number * 2 + test, result="failure" if fails else "success", skipped=name == os.environ.get("SKIPS") and test == 1,
                hidden=False, time=36000)
            code = code or int(fails)
print("ran", *files)
sys.exit(code)
'''
FILES = ["a_test.dart", "b_test.dart", "domain/c_test.dart", "d_test.dart", "glass_test.dart"]


class FlutterTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name) / "checkout"
        self.write("docs/told.md", "told")
        for name in FILES:
            self.write(f"apps/flutter/test/{name}", "@Tags(['impeller'])\n" if "glass" in name else "")
        self.write("apps/flutter/test/support/helper.dart", "")
        self.write("apps/flutter/test/browser/kept_test.dart", "@TestOn('browser')\nlibrary;\n")
        self.write("tools/dev/flutter-tests", (HERE / "flutter-tests").read_text())
        self.write("bin/flutter", FLUTTER)
        (self.root / "bin/flutter").chmod(0o755)

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def start(self, *options, **said):
        env = {**os.environ, **said, "PATH": f"{self.root / 'bin'}:{os.environ['PATH']}"}
        done = subprocess.run(["python3", self.root / "tools/dev/flutter-tests", *options], env=env, text=True,
                              capture_output=True, timeout=60)
        return done.returncode, done.stdout, done.stderr

    def groups(self, output):
        return [set(line.split()[1:]) for line in output.splitlines() if line.startswith("ran ")]

    @unittest.skipUnless(shutil.which("rsync"), "needs rsync")
    def test_every_file_runs_in_one_group_and_the_shaders_again_in_theirs(self):
        code, output, errors = self.start("--groups", "3")
        self.assertEqual((0, ""), (code, errors))
        *groups, shaders = self.groups(output)
        self.assertEqual(3, len(groups))
        self.assertEqual({f"test/{name}" for name in FILES}, set().union(*groups))
        self.assertEqual(len(FILES), sum(map(len, groups)), "a file is in two groups")
        self.assertEqual({"test/glass_test.dart"}, shaders)
        self.assertIn("flutter-tests: 12 tests in 5 of 5 files, in 4 groups", output)

    def test_a_failure_in_any_group_fails_and_is_named(self):
        for name in FILES:
            with self.subTest(name):
                code, _, errors = self.start("--groups", "4", BROKEN=f"test/{name}")
                self.assertEqual(1, code)
                self.assertRegex(errors, rf"group \d: test/{name}: test 1")
        code, _, errors = self.start("--groups", "4", BROKEN="test/glass_test.dart", SHADERS="1")
        self.assertEqual(1, code)
        self.assertIn("group shaders: test/glass_test.dart: test 1", errors)

    def test_a_group_that_stops_without_a_report_fails(self):
        self.assertEqual(0, self.start("--groups", "2")[0])
        code, output, errors = self.start("--groups", "2", CRASH="test/d_test.dart")
        self.assertEqual(1, code)
        self.assertIn("the compiler stopped", output)
        self.assertRegex(errors, r"group \d: flutter test ended with 1")
        self.assertRegex(errors, r"group \d: test/d_test.dart didn't run", "an earlier run's report was believed")

    def test_the_reports_of_the_last_run_are_kept_for_the_gate(self):
        def kept():
            return {path.name: gzip.decompress(path.read_bytes()).decode()
                    for path in (self.root / "apps/flutter/build/test-reports").iterdir()}
        self.start("--groups", "3")
        self.assertEqual({"1.json.gz", "2.json.gz", "3.json.gz", "shaders.json.gz"}, set(kept()))
        for name in FILES:
            self.assertIn(f"test/{name}", "".join(kept().values()))
        self.start("--groups", "3", "--part", "2")
        self.assertEqual({"2.json.gz"}, set(kept()))

    def test_a_file_that_is_passed_over_fails(self):
        code, _, errors = self.start("--groups", "2", MISSING="test/domain/c_test.dart")
        self.assertEqual(1, code)
        self.assertIn("test/domain/c_test.dart didn't run", errors)

    def test_a_file_with_only_shader_tests_must_run_with_the_shaders(self):
        only = "test/glass_test.dart"
        code, output, errors = self.start("--groups", "2", MISSING=only, WHERE="first")
        self.assertEqual((0, ""), (code, errors))
        self.assertIn("in 5 of 5 files", output)
        code, _, errors = self.start("--groups", "2", MISSING=only, WHERE="shaders")
        self.assertEqual(1, code)
        self.assertIn(f"group shaders: {only} didn't run", errors)

    @unittest.skipUnless(shutil.which("rsync"), "needs rsync")
    def test_two_machines_with_a_part_each_run_every_file_once(self):
        def part(numbers):
            code, output, errors = self.start("--groups", "4", "--part", numbers)
            self.assertEqual((0, ""), (code, errors))
            ran, every = re.search(r"tests in (\d+) of (\d+) files", output).groups()
            return self.groups(output), int(ran), int(every)

        (*first, shaders), here, every = part("1-2")
        others, there, same = part("3-4")
        self.assertEqual((2, 2, {"test/glass_test.dart"}), (len(first), len(others), shaders))
        self.assertIn("test/glass_test.dart", first[0], "the file with shaders isn't with the shaders")
        self.assertEqual(sorted(f"test/{name}" for name in FILES), sorted(name for group in first + others for name in group))
        self.assertEqual((5, 5, 5), (here + there, every, same))

    def test_a_part_still_fails_for_its_own_files(self):
        away = self.groups(self.start("--groups", "4", "--part", "3-4")[1])[0]
        name = sorted(away)[0]
        for wrong, told in (("BROKEN", f"{name}: test 1"), ("MISSING", f"{name} didn't run"), ("CRASH", "ended with 1")):
            with self.subTest(wrong):
                self.assertEqual(0, self.start("--groups", "4", "--part", "1-2", **{wrong: name})[0])
                code, _, errors = self.start("--groups", "4", "--part", "3-4", **{wrong: name})
                self.assertEqual(1, code)
                self.assertIn(told, errors)

    def test_a_test_skipped_for_what_a_machine_lacks_is_no_pass(self):
        for name in ("a_test.dart", "glass_test.dart"):
            with self.subTest(name):
                code, output, _ = self.start("--groups", "2", SKIPS=f"test/{name}")
                self.assertEqual(0, code)
                self.assertIn(", 1 skipped took", output)
                code, _, errors = self.start("--groups", "2", "--none-skipped", SKIPS=f"test/{name}")
                self.assertEqual(1, code)
                self.assertRegex(errors, rf"group \d: test/{name}: test 1 was skipped")
        self.assertEqual(0, self.start("--groups", "2", "--none-skipped")[0])

    def test_a_part_that_names_no_groups_is_refused(self):
        for part in ("0-1", "3-5", "5", "3-2", "x", "1-"):
            with self.subTest(part):
                code, output, errors = self.start("--groups", "4", "--part", part)
                self.assertEqual((2, ""), (code, output))
                self.assertIn("--part names groups of --groups", errors)
        self.assertEqual(2, self.start("--groups", "4", "--part", "1-2", "--record")[0])

    def test_a_removed_file_leaves_the_copies(self):
        self.start("--groups", "1")
        (self.root / "apps/flutter/test/a_test.dart").unlink()
        (self.root / "apps/flutter/test/support/helper.dart").unlink()
        self.assertEqual(0, self.start("--groups", "1")[0])
        copied = self.root / "apps/flutter/build/tests/1/apps/flutter/test"
        self.assertFalse((copied / "a_test.dart").exists() or (copied / "support/helper.dart").exists())

    def test_the_long_files_are_written_down_and_spread(self):
        self.assertEqual(0, self.start("--groups", "2", "--record")[0])
        times = json.loads((self.root / "tools/dev/flutter-test-times.json").read_text())
        self.assertEqual({f"test/{name}": 72 for name in FILES}, times)
        self.write("tools/dev/flutter-test-times.json", json.dumps({"test/b_test.dart": 60, "test/d_test.dart": 50, "test/gone_test.dart": 9}))
        first, second, _ = self.groups(self.start("--groups", "2")[1])
        self.assertEqual([False, False], [{"test/b_test.dart", "test/d_test.dart"} <= group for group in (first, second)])


if __name__ == "__main__":
    unittest.main()
