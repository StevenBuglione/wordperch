"""tools/dev/remote removes from the other machine the files that are gone here, and nothing it didn't send."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import importlib.machinery
import importlib.util
from pathlib import Path
import socket
import subprocess
import tempfile
import time
import unittest

TOOL = Path(__file__).resolve().parents[2] / "tools/dev/remote"


def load():
    loader = importlib.machinery.SourceFileLoader("wordperch_remote", str(TOOL))
    spec = importlib.util.spec_from_loader("wordperch_remote", loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


class Forget(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.repo = self.tmp / "repo"
        self.there = self.tmp / "there"
        self.repo.mkdir()
        self.there.mkdir()
        # Stands in for ssh: ignores the machine name and runs the command here.
        fake = self.tmp / "ssh"
        fake.write_text('#!/bin/sh\nshift\nexec sh -c "$1"\n')
        fake.chmod(0o755)
        self.remote = load()
        self.remote.SSH = [str(fake)]
        self.remote.REPO = self.repo
        self.git("init", "-q")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "user.name", "Test")

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.repo, check=True, capture_output=True)

    def put(self, root, *names):
        for name in names:
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(name)

    def sync(self, *names):
        self.remote.forget("machine", str(self.there), b"\0".join(n.encode() for n in names))

    def test_a_file_sent_before_and_gone_now_is_removed_and_nothing_else(self):
        self.put(self.there, "keep.txt", "old/template.json", "build/output.bin")
        self.sync("keep.txt", "old/template.json")
        self.sync("keep.txt")
        self.assertTrue((self.there / "keep.txt").exists())
        self.assertFalse((self.there / "old/template.json").exists())
        self.assertTrue((self.there / "build/output.bin").exists(), "the machine's own files stay")

    def test_without_a_list_only_what_git_deleted_is_removed(self):
        self.put(self.repo, "gone.txt", "kept.txt")
        self.git("add", ".")
        self.git("commit", "-qm", "add")
        self.git("rm", "-q", "gone.txt")
        self.git("commit", "-qm", "remove")
        self.put(self.there, "gone.txt", "kept.txt", "cache/thing")
        self.sync("kept.txt")
        self.assertFalse((self.there / "gone.txt").exists())
        self.assertTrue((self.there / "kept.txt").exists())
        self.assertTrue((self.there / "cache/thing").exists())

    def test_a_file_git_renamed_away_is_removed_even_after_the_first_run(self):
        self.put(self.repo, "old/plugin.json")
        self.git("add", ".")
        self.git("commit", "-qm", "add")
        (self.repo / "new").mkdir()
        self.git("mv", "old/plugin.json", "new/plugin.json")
        self.git("commit", "-qm", "move")
        (self.there / self.remote.MANIFEST).write_bytes(b"new/plugin.json")
        self.put(self.there, "old/plugin.json", "new/plugin.json")
        self.sync("new/plugin.json")
        self.assertFalse((self.there / "old/plugin.json").exists())
        self.assertTrue((self.there / "new/plugin.json").exists())

    def test_a_path_that_climbs_out_is_never_removed(self):
        outside = self.tmp / "outside.txt"
        outside.write_text("x")
        (self.there / self.remote.MANIFEST).write_bytes(b"../outside.txt\0/abs.txt")
        self.sync("keep.txt")
        self.assertTrue(outside.exists())


class Relay(unittest.TestCase):
    """The download relay for machines without internet belongs to one job and ends with it."""

    def run_check(self, check):
        quick = check.replace("seq 75", "seq 3")
        return subprocess.run(["bash", "-c", quick + "echo started"], capture_output=True, text=True, timeout=30)

    def test_a_job_starts_once_its_own_relay_answers(self):
        remote = load()
        forward = remote.relayed({"relay": True, "relay_port": 18999})
        check = forward[1].split("export https_proxy")[0]
        # There is no ssh here, so the check asks the relay's own port.
        done = self.run_check(check.replace("/18999 ", f"/{forward[0].rsplit(':', 1)[1]} "))
        self.assertEqual((done.returncode, done.stdout), (0, "started\n"), done.stderr)

    def test_a_job_refuses_another_jobs_relay_and_a_dead_one(self):
        remote = load()
        other = remote.relayed({"relay": True, "relay_port": 18999})[0].rsplit(":", 1)[1]
        mine = remote.relayed({"relay": True, "relay_port": 18999})
        check = mine[1].split("export https_proxy")[0]
        dead = socket.socket()
        self.addCleanup(dead.close)
        dead.bind(("127.0.0.1", 0))
        for port in (other, str(dead.getsockname()[1])):
            done = self.run_check(check.replace("/18999 ", f"/{port} "))
            self.assertEqual((done.returncode, done.stdout), (97, ""), done.stderr)
            self.assertIn("relay didn't come up", done.stderr)

    def test_the_forward_ends_when_the_job_is_killed(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake, pid = Path(tmp) / "ssh", Path(tmp) / "pid"
            # Stands in for ssh: the forward runs its last word (`cat`), the job itself waits.
            fake.write_text(f'#!/bin/sh\nfor last; do :; done\n[ "$last" = cat ] || exec sleep 60\necho $$ > {pid}.new\n'
                            f'mv {pid}.new {pid}\nexec cat\n')
            fake.chmod(0o755)
            code = (f"import sys; sys.path.insert(0, {str(Path(__file__).parent)!r}); import test_remote_sync as t; r = t.load(); "
                    f"import contextlib; r.SSH = [{str(fake)!r}]; r.LOCK.held = lambda *a: contextlib.nullcontext(); "
                    f"r.execute('there', {{'ssh': 'there', 'relay': True, 'slots': 1}}, 'true')")
            job = subprocess.Popen([sys.executable, "-c", code])
            self.addCleanup(job.kill)
            self.wait(pid.exists)
            forward = int(pid.read_text())
            job.kill()
            job.wait()
            self.wait(lambda: not Path(f"/proc/{forward}").exists())

    def wait(self, met):
        for _ in range(100):
            if met():
                return
            time.sleep(0.1)
        self.fail("it didn't happen in 10 seconds")


if __name__ == "__main__":
    unittest.main()
