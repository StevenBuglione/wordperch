"""Checks that a job on a builder is stopped at its memory and time limits, and that the machine's other work goes on."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
from pathlib import Path
import runpy
import shlex
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[2]
remote = runpy.run_path(str(ROOT / "tools/dev/remote"))
limited = remote["limited"]
# Its own slice, so a test never changes the limit real jobs share.
limited.__globals__["SLICE"] = "wordperchtest.slice"
SESSION = {**os.environ, "XDG_RUNTIME_DIR": f"/run/user/{os.getuid()}"}
EAT = "import sys; kept = [bytearray(10_000_000) for _ in range(100)]; print('ate a gigabyte')"


def job(command, **machine):
    return subprocess.run(["bash", "-c", limited(machine, command)], env=SESSION, text=True, capture_output=True, timeout=120)


def systemd():
    try:
        probe = ["systemd-run", "--user", "--scope", "--quiet", "--collect", "-p", "OOMPolicy=continue", "true"]
        return subprocess.run(probe, env=SESSION, capture_output=True, timeout=20).returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        return False


@unittest.skipUnless(systemd(), "needs a systemd user session")
class Limits(unittest.TestCase):
    def test_a_runaway_process_is_stopped_and_the_job_goes_on(self):
        done = job(f"{sys.executable} -c {shlex.quote(EAT)}; echo eater $?; echo next check", job_memory="200M")
        self.assertEqual(done.stdout.split("\n")[:2], ["eater 137", "next check"])
        self.assertIn("Stopped at the memory limit (200M for one job, 85% for all of them). Processes stopped: 1", done.stderr)

    def test_a_job_that_fits_is_left_alone(self):
        done = job(f"{sys.executable} -c {shlex.quote(EAT)}; exit 7", job_memory="2G")
        self.assertEqual((done.returncode, done.stdout, done.stderr), (7, "ate a gigabyte\n", ""))

    def test_a_job_that_never_ends_is_stopped(self):
        done = job("sleep 60", job_minutes=1 / 60)
        self.assertEqual(done.returncode, 124)
        self.assertIn("Stopped: the job ran longer than", done.stderr)


class Refusals(unittest.TestCase):
    def test_a_machine_that_cannot_set_limits_runs_nothing(self):
        broken = "systemctl() { return 1; }; "
        done = subprocess.run(["bash", "-c", broken + limited({}, "echo ran")], text=True, capture_output=True, timeout=20)
        self.assertEqual((done.returncode, done.stdout), (96, ""))
        self.assertIn("so nothing ran", done.stderr)


if __name__ == "__main__":
    unittest.main()
