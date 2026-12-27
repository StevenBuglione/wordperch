"""Fails if a Python test could reach the owner's real AI sign-ins (#163). Run with python3 -I tools/dev/test_sealed_tests.py.

Checks that every test module imports sealed_tests before anything else, that this process and its children run in a
fresh temporary home with no provider keys or keyring, and that the live labs refuse to start or find a real profile.
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import ast
import os
from pathlib import Path
import pwd
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import lab_state

ROOT = Path(__file__).resolve().parents[2]
PROLOGUE = [ast.unparse(node) for node in ast.parse(
    'import pathlib\nimport sys\nsys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))\n'
    'import sealed_tests\n').body]
# The account's real home, as the password database gives it, whatever HOME says.
OWNER = Path(pwd.getpwuid(os.getuid()).pw_dir).resolve()


def test_modules():
    return sorted(p for p in [*ROOT.glob("tools/**/test_*.py"), *ROOT.glob("tests/**/test_*.py")]
                  if "build" not in p.relative_to(ROOT).parts and "node_modules" not in p.parts)


class EveryTestModule(unittest.TestCase):
    def test_imports_sealed_tests_before_anything_else(self):
        modules = test_modules()
        self.assertIn(Path(__file__).resolve(), modules)
        for path in modules:
            body = ast.parse(path.read_text()).body
            if body and isinstance(body[0], ast.Expr) and isinstance(body[0].value, ast.Constant):
                body = body[1:]
            self.assertEqual(PROLOGUE, [ast.unparse(node) for node in body[:4]], path.relative_to(ROOT))


class SealedHome(unittest.TestCase):
    def test_this_process_and_its_children_run_in_a_fresh_temporary_home(self):
        home = Path(os.environ["HOME"])
        self.assertEqual("1", os.environ["WORDPERCH_TEST"])
        self.assertEqual(home, Path(os.environ["WORDPERCH_TEST_HOME"]))
        self.assertTrue(home.is_relative_to(Path(tempfile.gettempdir()).resolve()), home)
        self.assertEqual(home, Path.home())
        self.assertEqual(str(home / ".claude"), os.path.expanduser("~/.claude"))
        for name in ("XDG_STATE_HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR"):
            self.assertTrue(Path(os.environ[name]).is_relative_to(home), name)
        child = subprocess.run([sys.executable, "-I", "-c", "import os; print(os.environ['HOME'], os.environ['WORDPERCH_TEST'])"],
                               capture_output=True, text=True, check=True).stdout.split()
        self.assertEqual([str(home), "1"], child)

    def test_the_folder_nix_adds_does_not_lengthen_a_tests_paths(self):
        rust = [ROOT / "tools/dev/sealed-test", "bash", "-c", 'echo "$HOME"; echo "$TMPDIR"']
        python = [sys.executable, "-c", "import sealed_tests, tempfile; print(sealed_tests.HOME); print(tempfile.gettempdir())"]
        with tempfile.TemporaryDirectory() as shared:
            for folder in (Path(shared) / "nix-shell.aB3xYz", Path(shared)):
                folder.mkdir(exist_ok=True)
                env = {**os.environ, "TMPDIR": str(folder)}
                for command, inside in ((rust, "{home}/tmp"), (python, str(Path(shared)))):
                    home, temporary = subprocess.run(command, cwd=ROOT / "tools/dev", env=env, capture_output=True, text=True,
                                                     check=True).stdout.split()
                    self.assertEqual(Path(shared).resolve(), Path(home).resolve().parent)
                    self.assertEqual(inside.format(home=home), temporary)

    def test_the_real_lab_profiles_and_provider_logins_are_out_of_reach(self):
        home = Path.home()
        self.assertNotEqual(OWNER, home)
        reachable = [home / ".claude", home / ".codex", home / ".gemini", Path(os.environ["XDG_CONFIG_HOME"]),
                     lab_state.root(), Path(os.environ["XDG_STATE_HOME"]) / "wordperch/lab"]
        for path in reachable:
            self.assertTrue(path.resolve().is_relative_to(home), path)
        for real in (OWNER / ".local/state/wordperch/lab", OWNER / ".claude", OWNER / ".codex", OWNER / ".config"):
            self.assertFalse(real.is_relative_to(home), real)

    def test_no_provider_key_profile_override_or_keyring_is_inherited(self):
        for name in ("CODEX_HOME", "CLAUDE_CONFIG_DIR", "ANTHROPIC_API_KEY", "OPENAI_API_KEY", "OPENROUTER_API_KEY",
                     "GEMINI_API_KEY", "GOOGLE_API_KEY", "DBUS_SESSION_BUS_ADDRESS"):
            self.assertNotIn(name, os.environ)
        self.assertEqual([], [name for name in os.environ if name.endswith(sealed_tests.SUFFIXES)])


class LabsRefuse(unittest.TestCase):
    def test_lab_entry_points_refuse_to_start(self):
        with self.assertRaisesRegex(SystemExit, "never run inside an automated test"):
            lab_state.start()
        for lab in sorted(p for p in (ROOT / "tools/dev").glob("*_lab.py") if not p.name.startswith("test_")) + [ROOT / "tools/dev" / name for name in (
                "opencode_sandbox.py",)]:
            source = lab.read_text()
            self.assertIn('if __name__ == "__main__":\n    lab_state.start()\n', source, lab.name)
            run = subprocess.run([sys.executable, "-I", str(lab)], capture_output=True, text=True, timeout=60,
                                 stdin=subprocess.DEVNULL)
            self.assertNotEqual(0, run.returncode, lab.name)
            self.assertIn(lab_state.REFUSAL, run.stderr, lab.name)

    def test_the_kept_profile_lookup_refuses_the_real_home(self):
        for state in (str(OWNER / ".local/state"), str(ROOT.parent / "state")):
            with patch.dict(os.environ, {"XDG_STATE_HOME": state}):
                with self.assertRaisesRegex(SystemExit, "never run inside an automated test"):
                    lab_state.root()
        with patch.dict(os.environ, {"HOME": str(OWNER)}), patch.dict(os.environ, clear=False) as env:
            env.pop("XDG_STATE_HOME")
            with self.assertRaises(SystemExit):
                lab_state.profile("codex")
        # A test's own temporary folders stay usable for synthetic lab profiles.
        with tempfile.TemporaryDirectory() as scratch, patch.dict(os.environ, {"XDG_STATE_HOME": scratch}):
            self.assertEqual(Path(scratch) / "wordperch/lab/claude", lab_state.profile("claude"))


if __name__ == "__main__":
    unittest.main()
