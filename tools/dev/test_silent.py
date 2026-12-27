"""Fails if something the tests start could play through this computer's speakers. Run with python3 -I tools/dev/test_silent.py.

Reads every script that starts a browser or an emulator and follows its imports to tools/dev/silent.py, and checks that the
browser launcher passes the silence on whatever its caller asks for. tests/integration/browser_silence.py tries it for real.
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import ast
import os
from pathlib import Path
import re
import subprocess
import unittest
from unittest import mock

import silent

ROOT = Path(__file__).resolve().parents[2]
INTEGRATION = ROOT / "tests/integration"
sys.path.append(str(INTEGRATION))
import browser  # noqa: E402

FOLDERS = ("tests", "tools", "apps/flutter/tool")
# What only a script that starts a browser or an emulator says.
STARTS = re.compile(r"""^\s*(?:from|import)\ playwright\b|["']--headless|-no-window\b""", re.M | re.X)
EMULATOR = re.compile(r"-no-window\b")


def imported(path):
    """The names of the modules a script imports anywhere in it."""
    for node in ast.walk(ast.parse(path.read_text())):
        if isinstance(node, ast.Import):
            yield from (name.name for name in node.names)
        elif isinstance(node, ast.ImportFrom) and node.module:
            yield node.module


def is_silent(path, seen=()):
    for name in imported(path):
        if name == "silent":
            return True
        near = [folder / f"{name}.py" for folder in (path.parent, INTEGRATION, ROOT / "tools/dev")]
        found = next((one for one in near if one.is_file()), None)
        if found and found not in seen and is_silent(found, (*seen, path)):
            return True
    return False


def scripts():
    listed = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", *FOLDERS], cwd=ROOT,
                            capture_output=True, text=True).stdout
    names = filter(None, listed.split("\0")) if listed else (
        str(path.relative_to(ROOT)) for folder in FOLDERS for path in (ROOT / folder).rglob("*"))
    for name in names:
        path = ROOT / name
        if path == Path(__file__).resolve() or not path.is_file() or path.suffix not in ("", ".py", ".sh", ".mjs", ".js"):
            continue
        text = path.read_text(errors="ignore")
        if STARTS.search(text):
            yield path, text


class Silent(unittest.TestCase):
    def test_every_script_that_starts_a_browser_or_an_emulator_is_silent(self):
        found = dict(scripts())
        for known in ("tests/integration/browser.py", "tests/integration/reader_firefox.py",
                      "tests/integration/android_emulator.py", "apps/flutter/tool/web_glass_lab.py"):
            self.assertIn(ROOT / known, found)
        for path, text in found.items():
            with self.subTest(path.relative_to(ROOT)):
                if path.suffix == ".py":
                    self.assertTrue(is_silent(path), "Import silent, or start browsers through tests/integration/browser.py")
                if EMULATOR.search(text):
                    self.assertTrue("-no-audio" in text, "Give the emulator -no-audio")

    def test_a_script_without_the_silence_is_noticed(self):
        self.assertFalse(is_silent(ROOT / "apps/flutter/tool/web_glass_server.py"))

    def test_a_child_of_a_test_inherits_the_silence(self):
        child = subprocess.run([sys.executable, "-I", "-c", "import json, os; print(json.dumps(dict(os.environ)))"],
                               capture_output=True, text=True, check=True).stdout
        for name, value in silent.SILENT.items():
            self.assertIn(f'"{name}": "{value}"', child)
        self.assertFalse(Path(silent.NOWHERE).exists())

    def test_a_browser_is_silent_whatever_its_caller_asks_for(self):
        with mock.patch.dict(os.environ, {"PULSE_SERVER": "unix:/run/user/1000/pulse/native"}):
            for options in ({}, {"env": {"PULSE_SERVER": "tcp:speakers", "KEPT": "1"}}):
                given = browser._options("webkit", options)["env"]
                self.assertEqual(silent.SILENT, {name: given[name] for name in silent.SILENT})
            self.assertEqual("1", given["KEPT"])


if __name__ == "__main__":
    unittest.main()
