"""tools/dev/task, against a disposable repository and a file remote."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
USUAL = "1+ada@users.noreply.github.com"
PRIVATE = "ada@home.example"


class TaskTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="wordperch-task-")
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name)
        self.env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        programs = self.home / "programs"
        programs.mkdir()
        for name in ("git", "python3", "env", "sh"):
            (programs / name).symlink_to(shutil.which(name))
        self.env.update(HOME=temp.name, XDG_CONFIG_HOME=temp.name, GIT_CONFIG_NOSYSTEM="1", PATH=str(programs),
                        WORDPERCH_TASKS=str(self.home / "tasks"))
        self.git("config", "--global", "user.name", "Ada", where=self.home)
        self.git("config", "--global", "user.email", PRIVATE, where=self.home)
        first = self.home / "first"
        for name in ("tools/dev/task", "tools/git-hooks/addresses.py"):
            (first / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / name, first / name)
        self.git("init", "-q", "-b", "main", where=first)
        self.git("add", ".", where=first)
        self.first = first

    def git(self, *words, where=None):
        return subprocess.run(["git", *words], cwd=where or self.clone, env=self.env, check=True, text=True,
                              capture_output=True).stdout.strip()

    def published(self, address, name="Ada"):
        self.git("-c", "user.name=" + name, "-c", "user.email=" + address, "commit", "-qm", "feat: begin", where=self.first)
        self.clone = self.home / "clone"
        self.git("clone", "-q", str(self.first), str(self.clone), where=self.home)

    def starts(self):
        done = subprocess.run(["tools/dev/task", "start", "5", "--slug", "work"], cwd=self.clone, env=self.env, text=True,
                              capture_output=True)
        self.assertEqual(done.returncode, 0, done.stderr)
        for address in (USUAL, PRIVATE):
            self.assertNotIn(address, done.stdout + done.stderr)
        return self.git("config", "user.email", where=self.home / "tasks/5-work")

    def test_a_new_clone_gets_the_address_of_the_earlier_commits(self):
        self.published(USUAL)
        self.assertEqual(self.starts(), USUAL)

    def test_an_address_chosen_for_this_clone_stays(self):
        self.published(USUAL)
        self.git("config", "user.email", "ada@work.example")
        self.assertEqual(self.starts(), "ada@work.example")

    def test_nothing_changes_without_earlier_commits_or_with_an_ordinary_address(self):
        for address, name in ((USUAL, "Bob"), ("ada@work.example", "Ada")):
            with self.subTest(name=name):
                self.setUp()
                self.published(address, name)
                self.assertEqual(self.starts(), PRIVATE)


if __name__ == "__main__":
    unittest.main()
