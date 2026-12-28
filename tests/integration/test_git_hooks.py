"""Exercise Git and Lefthook against a disposable repository and a file remote."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]


@unittest.skipUnless(shutil.which("lefthook") and shutil.which("git"), "requires Git and Lefthook")
class GitHookTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="wordperch hooks ")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.env = {k: v for k, v in os.environ.items() if not k.startswith(("GIT_", "LEFTHOOK"))}
        self.env.update(HOME=temp.name, XDG_CONFIG_HOME=temp.name, GIT_CONFIG_NOSYSTEM="1")
        for name in ("lefthook.yml", "tools/git-hooks/commits.py", "tools/git-hooks/pre-push/subjects",
                     "tools/git-hooks/addresses.py", "tools/git-hooks/pre-push/addresses",
                     "tools/git-hooks/migrations.py", "tools/git-hooks/pre-push/migrations",
                     "tools/git-hooks/stored_keys.py", "tools/git-hooks/pre-push/stored-keys",
                     "tools/dev/setup-hooks", ".github/release-please-config.json"):
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / name, target)
        # These two build Rust in the real repository. Their own rules are tested in xtask.
        for name in ("comments", "ratchet"):
            hook = self.root / "tools/git-hooks/pre-push" / name
            hook.write_text("#!/bin/sh\nexit 0\n")
            hook.chmod(0o755)
        self.run_cmd("git", "init", "-b", "main")
        self.run_cmd("git", "config", "user.name", "Fixture")
        self.run_cmd("git", "config", "user.email", "fixture@example.invalid")
        self.run_cmd("git", "init", "--bare", "-b", "unused", "remote.git")
        self.run_cmd("git", "remote", "add", "origin", str(self.root / "remote.git"))

    def run_cmd(self, *args, success=True):
        result = subprocess.run(args, cwd=self.root, env=self.env, capture_output=True,
                                text=True, timeout=20, stdin=subprocess.DEVNULL)
        output = result.stdout + result.stderr
        self.assertEqual(result.returncode == 0, success, (args, output))
        return output

    def test_install_commit_and_push(self):
        self.run_cmd("git", "config", "core.hooksPath", "tools/git-hooks")
        self.run_cmd("tools/dev/setup-hooks")
        self.run_cmd("tools/dev/setup-hooks")
        message = self.root / "commit message"
        message.write_text("fix: handle paths with spaces\n")
        self.run_cmd("git", "hook", "run", "commit-msg", "--", str(message))
        self.assertIn("Conventional Commit", self.run_cmd(
            "git", "commit", "--allow-empty", "-m", "missing type", success=False))
        self.run_cmd("git", "commit", "--allow-empty", "-m", "fix(reader): restore the last page")
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/main")
        # Simulate a commit imported from a clone with no hook installed.
        self.run_cmd("git", "commit", "--no-verify", "--allow-empty", "-m", "missing type")
        self.run_cmd("git", "commit", "--allow-empty", "-m", "docs: explain navigation")
        for branch in ("main", "new"):
            with self.subTest(branch=branch):
                self.assertIn("Invalid outgoing commits", self.run_cmd(
                    "git", "push", "origin", "HEAD:refs/heads/" + branch, success=False))
        self.run_cmd("git", "push", "origin", "--delete", "main")

    def test_a_push_that_changes_the_app_checks_its_stored_names(self):
        self.run_cmd("tools/dev/setup-hooks")
        tools = self.root / "bin"
        tools.mkdir()
        flutter = tools / "flutter"
        flutter.write_text('#!/bin/sh\n[ -z "$GIT_DIR" ] || exit 9\necho "$PWD $*" >>"$HOME/asked"\nexit "$(cat "$HOME/answer")"\n')
        flutter.chmod(0o755)
        self.env["PATH"] = f"{tools}{os.pathsep}{self.env['PATH']}"
        app, asked, answer = self.root / "apps/flutter", self.root / "asked", self.root / "answer"
        (app / ".dart_tool").mkdir(parents=True)
        (app / ".dart_tool/package_config.json").write_text("{}")

        def commit(name):
            file = self.root / name
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(name + str(time.monotonic()))
            self.run_cmd("git", "add", "--", name)
            self.run_cmd("git", "commit", "-m", "fix: change a file")

        answer.write_text("1")
        commit("docs/words.md")
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/words")
        self.assertFalse(asked.exists())
        commit("apps/flutter/lib/reader/voice.dart")
        commit("docs/later.md")
        self.assertIn("A phone refuses to save", self.run_cmd(
            "git", "push", "origin", "HEAD:refs/heads/voice", success=False))
        self.assertIn(f"{app} test --no-pub test/storage_keys_test.dart", asked.read_text())
        answer.write_text("0")
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/voice")
        asked.unlink()
        answer.write_text("1")
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/again")
        self.assertFalse(asked.exists(), "what a remote branch already has is not checked again")

    def test_a_migration_numbered_below_main_is_refused(self):
        self.run_cmd("tools/dev/setup-hooks")
        folder = self.root / "crates/store/migrations"
        folder.mkdir(parents=True)

        def migration(name):
            (folder / name).write_text("SELECT 1;\n")
            self.run_cmd("git", "add", str(folder / name))
            self.run_cmd("git", "commit", "-m", "feat(server): add " + name)

        migration("V1__first.sql")
        migration("V3__third.sql")
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/main")
        migration("V2__late.sql")
        self.assertIn("Renumber it above V3", self.run_cmd(
            "git", "push", "origin", "HEAD:refs/heads/main", success=False))
        self.run_cmd("git", "mv", str(folder / "V2__late.sql"), str(folder / "V4__late.sql"))
        self.run_cmd("git", "commit", "-m", "fix(server): renumber the late migration")
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/main")
        # Another branch may carry any number until it reaches main.
        migration("V0__branch_only.sql")
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/topic")

    def commits(self, subject, address, name="Ada", merge=None):
        who = ("-c", "user.name=" + name, "-c", "user.email=" + address)
        words = ("merge", "--no-ff", merge) if merge else ("commit", "--allow-empty")
        self.run_cmd("git", *who, *words, "-m", subject)

    def refused(self, branch, *private):
        said = self.run_cmd("git", "push", "origin", "HEAD:refs/heads/" + branch, success=False)
        self.assertIn("another address than your earlier commits", said)
        for address in private:
            self.assertNotIn(address, said)

    def test_a_push_with_another_address_than_before_is_refused(self):
        self.run_cmd("tools/dev/setup-hooks")
        usual, private = "1+ada@users.noreply.github.com", "ada@home.example"
        self.commits("feat: begin", usual)
        self.commits("feat: help", "bob@work.example", "Bob")
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/main")
        self.run_cmd("git", "switch", "-c", "topic")
        self.commits("fix: go on", usual.upper())
        self.commits("fix: help from another place", "bob@home.example", "Bob")
        self.commits("fix: a first commit", "eve@home.example", "Eve")
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/topic")

        self.commits("fix: from a new clone", private)
        self.refused("topic", usual, private)
        self.refused("new", usual, private)
        self.run_cmd("git", "-c", "user.name=Ada", "-c", "user.email=" + usual, "commit", "--amend", "--no-edit",
                     "--allow-empty")
        self.refused("topic", usual, private)
        self.run_cmd("git", "-c", "user.name=Ada", "-c", "user.email=" + usual, "commit", "--amend", "--no-edit",
                     "--allow-empty", "--reset-author")
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/topic")

    def test_a_merge_and_a_branch_that_already_has_the_address_are_refused(self):
        self.run_cmd("tools/dev/setup-hooks")
        usual, private = "1+ada@users.noreply.github.com", "ada@home.example"
        self.commits("feat: begin", usual)
        self.run_cmd("git", "push", "origin", "HEAD:refs/heads/main")
        self.run_cmd("git", "switch", "-c", "part")
        self.commits("fix: a part", usual)
        self.run_cmd("git", "switch", "-c", "round", "main")
        self.commits("chore: merge the part", private, merge="part")
        self.refused("round", usual, private)
        self.run_cmd("git", "push", "--no-verify", "origin", "HEAD:refs/heads/round")
        self.commits("fix: more on top", usual)
        self.refused("on-top", usual, private)

    def test_bootstrap_and_native_merge(self):
        self.run_cmd("git", "commit", "--allow-empty", "-m", "Pre-policy subject")
        base = self.run_cmd("git", "rev-parse", "HEAD").strip()
        config = self.root / ".github/release-please-config.json"
        config.write_text(json.dumps({"bootstrap-sha": base}))
        self.run_cmd("tools/dev/setup-hooks")
        self.run_cmd("git", "add", "lefthook.yml", "tools", ".github")
        self.run_cmd("git", "commit", "-m", "chore: adopt commit policy")
        self.run_cmd("git", "switch", "-c", "topic")
        self.run_cmd("git", "commit", "--allow-empty", "-m", "feat(study)!: change review format",
                     "-m", "BREAKING CHANGE: migrate saved grades")
        self.run_cmd("git", "switch", "main")
        self.run_cmd("git", "merge", "--no-ff", "--no-edit", "topic")
        self.run_cmd("git", "push", "--atomic", "origin", "main", "topic")

    def test_preserve_existing_hooks(self):
        self.run_cmd("git", "config", "core.hooksPath", "custom")
        self.assertIn("custom", self.run_cmd("tools/dev/setup-hooks", success=False))
        self.assertEqual("custom", self.run_cmd("git", "config", "core.hooksPath").strip())
        self.run_cmd("git", "config", "--unset", "core.hooksPath")
        path = self.root / ".git/hooks/commit-msg"
        path.write_text("#!/bin/sh\nexit 1\n")
        self.assertIn("Existing hook", self.run_cmd("tools/dev/setup-hooks", success=False))
        self.assertEqual("#!/bin/sh\nexit 1\n", path.read_text())
