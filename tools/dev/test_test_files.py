"""Every test file is run by the gate or listed with a reason, and the runner notices a test that didn't run."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
PASSES = "import unittest\nclass T(unittest.TestCase):\n    def test_it(self):\n        pass\n"
SKIPS = PASSES.replace("    def", "    @unittest.skip('no')\n    def")


class TestFilesTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        (self.root / "tools/dev").mkdir(parents=True)
        shutil.copy2(ROOT / "tools/dev/test-files", self.root / "tools/dev/test-files")
        self.write("tests/integration/test_one.py", PASSES)
        self.write("apps/flutter/tool/built_from.py", "")
        self.table("")

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def table(self, text):
        self.write("tests/gate.toml", text)

    def call(self, *arguments):
        done = subprocess.run([self.root / "tools/dev/test-files", *arguments], capture_output=True, text=True, timeout=60,
                              env={**os.environ, "GIT_CEILING_DIRECTORIES": str(self.root.parent)})
        return done.returncode, done.stdout + done.stderr

    def test_this_repository_leaves_no_test_file_out(self):
        done = subprocess.run([ROOT / "tools/dev/test-files", "check"], capture_output=True, text=True, timeout=60)
        self.assertEqual(0, done.returncode, done.stderr)

    def test_a_new_python_test_runs_without_being_listed(self):
        self.write("tools/dev/test_two.py", PASSES)
        code, output = self.call("run")
        self.assertEqual(0, code, output)
        self.assertIn("2 of 2 passed", output)

    def test_a_java_test_of_the_android_app_is_compiled_and_started(self):
        name = "apps/flutter/android/app/src/test/java/com/wordperch/app/RuleTest.java"
        self.write(name, "")
        for tool, code in (("javac", 0), ("java", 3)):
            self.write(f"bin/{tool}", f'#!/bin/sh\necho "{tool} $*"\nexit {code}\n')
            (self.root / "bin" / tool).chmod(0o755)
        with mock.patch.dict(os.environ, PATH=f"{self.root / 'bin'}:{os.environ['PATH']}"):
            self.assertEqual(0, self.call("check")[0])
            code, output = self.call("run")
            self.assertEqual(1, code, output)
            self.assertIn(f"-sourcepath apps/flutter/android/app/src/main/java {name}", output)
            self.assertRegex(output, r"java -cp \S+ com\.wordperch\.app\.RuleTest\n")
            self.assertIn(f"failed: {name}", output)
            self.write("bin/java", "#!/bin/sh\nexit 0\n")
            self.assertEqual(0, self.call("run")[0])

    def test_a_test_file_nothing_runs_is_refused(self):
        for name in ("tests/integration/reader_check.py", "apps/flutter/tool/spare_test.dart", "crates/new/src/tests.rs",
                     "apps/flutter/ios/NewTests/Checks.swift", "apps/flutter/android/app/src/test/BridgeTest.kt"):
            with self.subTest(name=name):
                self.write(name, "")
                code, output = self.call("check")
                self.assertEqual(1, code)
                self.assertIn(f"{name} is a test file that nothing runs", output)
                self.assertEqual(1, self.call("run")[0])
                (self.root / name).unlink()

    def test_a_check_that_opens_a_browser_cannot_be_left_to_a_person(self):
        name = "tests/integration/reader_check.py"
        self.write(name, "from browser import expect, sync_playwright\nsync_playwright()\n")
        self.table(f'[[by_hand]]\nwhy = "takes long"\nfiles = ["{name}"]\n')
        code, output = self.call("check")
        self.assertEqual(1, code)
        self.assertIn(f"{name} opens a browser, which the gate has", output)
        for table in (f'daily = ["{name}"]\n', f'[[by_hand]]\nwhy = "needs a container engine"\nfiles = ["{name}"]\n'):
            self.table(table)
            self.assertEqual(0, self.call("check")[0])

    def test_a_listed_check_that_does_nothing_when_run_is_refused(self):
        name = "tests/integration/flutter_tide.py"
        self.table(f'daily = ["{name}"]\n')
        self.write(name, "def verify():\n    pass\n")
        code, output = self.call("check")
        self.assertEqual(1, code)
        self.assertIn(f"{name} does nothing when it is run", output)
        self.write(name, "def verify():\n    pass\n\n\nif __name__ == \"__main__\":\n    verify()\n")
        self.assertEqual((0, True), (self.call("check")[0], "0 problems" in self.call("check")[1]))

    def test_a_check_that_looks_for_words_the_app_dropped_is_refused(self):
        self.write("tools/i18n/flutter_catalog.py", "def strings():\n    return {'libraryStart': {'values': 'Start'}}\n")
        name = "tests/integration/reader_check.py"
        self.table(f'daily = ["{name}"]\n')
        self.write(name, "from wording import WORDS\nWORDS.libraryStart\nWORDS.libraryRenew\n")
        code, output = self.call("check")
        self.assertEqual(1, code)
        self.assertIn(f"{name} looks for WORDS.libraryRenew, which the app no longer has", output)
        self.assertNotIn("WORDS.libraryStart,", output)
        self.write(name, "from wording import WORDS\nWORDS.libraryStart\n")
        self.assertEqual(0, self.call("check")[0])

    def test_a_dart_test_that_flutter_passes_over_is_refused(self):
        flutter = '[[elsewhere]]\nby = "flutter test"\nfiles = ["apps/flutter/test/**"]\n'
        self.table(flutter)
        self.write("apps/flutter/test/one_test.dart", "void main() {}\n")
        self.write("apps/flutter/test/glass_test.dart", "@Tags(['impeller'])\nlibrary;\nvoid main() {}\n")
        self.write("apps/flutter/test/browser/kept_test.dart", "@TestOn('browser')\nlibrary;\nvoid main() {}\n")
        self.write("apps/flutter/test/support/helper.dart", "void helps() {}\n")
        self.assertEqual(0, self.call("check")[0])
        for name, text, said in (("apps/flutter/test/spare.dart", "void main() {}\n", "named *_test.dart"),
                                 ("apps/flutter/test/web_test.dart", "@TestOn('browser')\nlibrary;\n", "only for a browser"),
                                 ("apps/flutter/test/browser/fox_test.dart", "@TestOn('firefox')\n", "only for a browser"),
                                 ("apps/flutter/test/shade_test.dart", '@Tags(["impeller"])\nlibrary;\n', "impeller tag"),
                                 ("apps/flutter/test/tag_test.dart", "test('a', () {}, tags: 'impeller');\n", "impeller tag")):
            with self.subTest(name=name):
                self.write(name, text)
                code, output = self.call("check")
                self.assertEqual(1, code)
                self.assertIn(name, output)
                self.assertIn(said, output)
                (self.root / name).unlink()
        self.write("apps/flutter/test/web_test.dart", "@TestOn('browser')\nlibrary;\n")
        self.table(flutter + '[[by_hand]]\nwhy = "needs a browser"\nfiles = ["apps/flutter/test/web_test.dart"]\n')
        self.assertEqual(0, self.call("check")[0])

    def test_a_folder_inside_another_can_have_its_own_entry(self):
        both = "".join(f'[[elsewhere]]\nby = "{by}"\nfiles = ["{files}"]\n' for by, files in (
            ("flutter test", "apps/flutter/test/**"), ("the browser", "apps/flutter/test/browser/**")))
        self.table(both)
        self.write("apps/flutter/test/one_test.dart", "")
        self.write("apps/flutter/test/browser/two_test.dart", "")
        self.assertEqual(0, self.call("check")[0])
        self.table(both + '[[by_hand]]\nwhy = "again"\nfiles = ["apps/flutter/test/browser/**"]\n')
        self.assertIn("two_test.dart is in tests/gate.toml 2 times", self.call("check")[1])

    def test_a_browser_check_that_passes_still_names_its_browser(self):
        self.write("tests/integration/page.py", "print('browser: chromium 156.0.1.2')\n")
        self.table('browser = ["tests/integration/page.py"]\n')
        code, output = self.call("run", "--browser")
        self.assertEqual(0, code, output)
        self.assertIn("browser: chromium 156.0.1.2", output)

    def test_a_check_that_cannot_run_here_is_named_and_fails_the_gate(self):
        self.write("tests/integration/fox.py", "import sys\nprint('no Firefox here')\nsys.exit(77)\n")
        self.write("tests/integration/page.py", "print('read')\n")
        self.table('reader = ["tests/integration/fox.py", "tests/integration/page.py"]\n')
        code, output = self.call("run", "--reader")
        self.assertEqual(code, 0, output)
        self.assertIn("NOT RUN         tests/integration/fox.py: no Firefox here", output)
        self.assertIn("1 of 2 passed, 1 not run here", output)
        self.table('pages = ["tests/integration/fox.py", "tests/integration/page.py"]\n')
        with mock.patch.dict(os.environ, {"WORDPERCH_BROWSERS": "yes"}):
            code, output = self.call("run", "--pages")
        self.assertEqual(code, 0, output)
        self.assertIn("1 of 2 passed, 1 not run here", output)
        self.table('reader = ["tests/integration/fox.py", "tests/integration/page.py"]\n')
        code, output = self.call("run", "--reader", "--every")
        self.assertEqual(code, 1, output)
        self.assertIn("no Firefox here", output)
        self.assertIn("failed: tests/integration/fox.py", output)

    def test_a_reader_from_other_source_is_not_opened(self):
        self.write("tests/integration/page.py", "print('opened')\n")
        self.write("apps/flutter/tool/built_from.py", "raise SystemExit('main.dart.js was not compiled from this checkout.')\n")
        for group in ("reader", "pages"):
            self.table(f'{group} = ["tests/integration/page.py"]\n')
            with self.subTest(group), mock.patch.dict(os.environ, {"WORDPERCH_BROWSERS": "yes"}):
                code, output = self.call("run", f"--{group}")
                self.assertEqual(1, code, output)
                self.assertIn("test-files: main.dart.js was not compiled from this checkout.", output)
                self.assertNotIn("opened", output)

    def test_the_browser_checks_run_whole_or_in_the_two_parts_of_the_gate(self):
        for name in ("app", "opened"):
            self.write(f"tests/integration/{name}.py", f"print('this is {name}')\n")
        self.table('browser = ["tests/integration/app.py"]\nreader = ["tests/integration/opened.py"]\n')
        for option, parts in (("--browser", {"app", "opened"}), ("--app-browser", {"app"}), ("--reader", {"opened"})):
            with self.subTest(option):
                code, output = self.call("run", option)
                self.assertEqual((0, parts), (code, {name for name in ("app", "opened") if f"this is {name}" in output}))

    def test_a_list_needs_reasons_and_real_files_and_no_repeats(self):
        self.write("tests/integration/phone.py", "")
        listed = '[[by_hand]]\nwhy = "%s"\nfiles = ["tests/integration/phone.py"%s]\n'
        self.table(listed % ("needs a phone", ""))
        self.assertEqual(0, self.call("check")[0])
        for table, problem in ((listed % ("", ""), "has no reason"),
                               (listed % ("needs a phone", ', "tests/integration/gone.py"'), "matches no test file"),
                               (listed % ("a", "") + listed % ("b", ""), "2 times")):
            with self.subTest(problem=problem):
                self.table(table)
                code, output = self.call("check")
                self.assertEqual(1, code)
                self.assertIn(problem, output)

    def test_a_failure_or_a_file_with_no_tests_fails(self):
        for text, said in ((PASSES.replace("pass", "self.fail('broken lamp')"), "broken lamp"), ("", "It ran no tests")):
            with self.subTest(said=said):
                self.write("tests/integration/test_one.py", text)
                code, output = self.call("run")
                self.assertEqual(1, code)
                self.assertIn(said, output)
                self.assertIn("failed: tests/integration/test_one.py", output)

    def test_a_skipped_test_is_named_and_fails_where_nothing_else_can_run_it(self):
        self.write("tests/integration/test_one.py", SKIPS)
        code, output = self.call("run")
        self.assertEqual(0, code, output)
        self.assertIn("1 skipped here", output)
        self.table('clone = ["tests/integration/test_one.py"]\n')
        self.assertEqual(1, self.call("run", "--clone")[0])

    def test_a_skipped_go_test_is_named_with_its_reason(self):
        self.write("bin/go", "#!/bin/sh\nprintf '    delay_test.go:9: too busy: load 90\\n--- SKIP: TestDelay (1.00s)\\nPASS\\n'\n")
        (self.root / "bin/go").chmod(0o755)
        self.write("tools/dev/lab/delay_test.go", "package main\n")
        with mock.patch.dict(os.environ, PATH=f"{self.root / 'bin'}:{os.environ['PATH']}"):
            code, output = self.call("run")
        self.assertEqual(0, code, output)
        self.assertIn("tools/dev/lab, 1 skipped here; TestDelay: too busy: load 90", output)


if __name__ == "__main__":
    unittest.main()
