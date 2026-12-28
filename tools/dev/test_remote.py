"""Checks that a job on a builder is stopped at its memory and time limits, and that the machine's other work goes on."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import contextlib
import io
import os
from pathlib import Path
import runpy
import secrets
import shlex
import shutil
import signal
import socket
import subprocess
import tempfile
import threading
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
remote = runpy.run_path(str(ROOT / "tools/dev/remote"))
limited = remote["limited"]
# Its own slice, so a test never changes the limit real jobs share.
limited.__globals__["SLICE"] = "wordperchtest.slice"
SESSION = {**os.environ, "XDG_RUNTIME_DIR": f"/run/user/{os.getuid()}"}
EAT = "import sys; kept = [bytearray(10_000_000) for _ in range(100)]; print('ate a gigabyte')"


def job(command, **machine):
    return subprocess.run(["bash", "-c", limited(machine, command)], env=SESSION, text=True, capture_output=True, timeout=120)


def sleeping(nap):
    seen = subprocess.run(["pgrep", "-fx", f"sleep {nap}"], text=True, capture_output=True).stdout
    return len(seen.split())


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
        self.assertEqual(done.returncode, 98)
        self.assertIn("doesn't count as a pass", done.stderr)

    def beside_each_other(self, *commands):
        """How long each command, made from one that keeps a certain core busy for four seconds, had that core."""
        core = min(os.sched_getaffinity(0))
        work = ("import os, sys, time; os.sched_setaffinity(0, {int(sys.argv[1])}); end = time.monotonic() + 4\n"
                "while time.monotonic() < end: pass\nprint(time.process_time())")
        busy = f"{sys.executable} -c {shlex.quote(work)} {core}"
        jobs = [subprocess.Popen(["bash", "-c", command(busy)], env=SESSION, text=True, stdout=subprocess.PIPE)
                for command in commands]
        return [float(each.communicate(timeout=60)[0]) for each in jobs]

    def test_a_job_that_goes_first_has_most_of_a_busy_processor(self):
        first, other = self.beside_each_other(lambda busy: limited({}, f"nice -n 10 {busy}", first=True),
                                              lambda busy: limited({}, busy))
        self.assertGreater(first, other * 3)

    def test_a_job_that_goes_first_takes_nothing_more_from_the_owners_programs(self):
        def owners(busy):
            return f"systemd-run --user --scope --quiet --collect --slice=wordperchtestowner.slice -p CPUWeight=100 {busy}"
        subprocess.run(["systemctl", "--user", "set-property", "--runtime", "wordperchtest.slice", "CPUWeight=100"], env=SESSION,
                       check=True, timeout=20)
        for first in (False, True):
            with self.subTest(first=first):
                job, own = self.beside_each_other(lambda busy: limited({}, busy, first=first), owners)
                self.assertGreater(own, job * .7)

    def test_a_job_that_lost_a_process_keeps_its_own_failure(self):
        done = job(f"{sys.executable} -c {shlex.quote(EAT)}; exit 7", job_memory="200M")
        self.assertEqual(done.returncode, 7)
        self.assertNotIn("doesn't count as a pass", done.stderr)

    def test_stopping_a_job_here_ends_its_processes_on_the_machine(self):
        for told in (signal.SIGTERM, signal.SIGHUP):
            nap = f"600.{secrets.randbelow(10**9):09}"
            start = ("import runpy, sys; tool = runpy.run_path(sys.argv[1]); tool['limited'].__globals__['SLICE'] = 'wordperchtest.slice'; "
                     "sys.exit(tool['execute']('here', {'local': True}, sys.argv[2]))")
            with tempfile.TemporaryDirectory() as home:
                run = subprocess.Popen([sys.executable, "-c", start, str(ROOT / "tools/dev/remote"), f"echo began; sleep {nap} & sleep {nap}"],
                                       env={**SESSION, "HOME": home}, cwd=ROOT, text=True, stdout=subprocess.PIPE)
                with run:
                    self.assertEqual(run.stdout.readline(), "began\n")
                    deadline = time.monotonic() + 20
                    while sleeping(nap) < 2 and time.monotonic() < deadline:
                        time.sleep(.05)
                    begun = sleeping(nap)
                    run.send_signal(told)
                    self.assertEqual(run.wait(60), 128 + told)
                self.assertEqual((begun, sleeping(nap)), (2, 0))

    def test_a_job_that_fits_is_left_alone(self):
        done = job(f"{sys.executable} -c {shlex.quote(EAT)}; exit 7", job_memory="2G")
        self.assertEqual((done.returncode, done.stdout, done.stderr), (7, "ate a gigabyte\n", ""))

    def test_a_job_that_never_ends_is_stopped(self):
        done = job("sleep 60", job_minutes=1 / 60)
        self.assertEqual(done.returncode, 124)
        self.assertIn("Stopped: the job ran longer than", done.stderr)

    def test_a_job_uses_no_more_processors_than_it_may(self):
        done = job("cat /sys/fs/cgroup$(cut -d: -f3- /proc/self/cgroup)/cpu.max", job_cpus=3)
        self.assertEqual(done.stdout, "300000 100000\n")

    def test_a_full_machine_can_be_left_for_another(self):
        locks = remote["LOCK"]
        with tempfile.TemporaryDirectory() as temp, mock.patch.object(locks, "LOCKS", Path(temp)):
            for slots in (1, 2):
                names = ["machine-full"] + [f"machine-full-{i}" for i in range(1, slots)]
                with contextlib.ExitStack() as taken:
                    for name in names:
                        taken.enter_context(locks.held(name, "another job"))
                    with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as left:
                        remote["execute"]("full", {"local": True, "slots": slots}, "touch ran", wait=False)
                self.assertEqual(left.exception.code, 75)

    def test_shell_variables_reach_the_command_as_written(self):
        done = job("true | false; echo ${PIPESTATUS[1]} ${missing:-none}")
        self.assertEqual((done.stdout, done.stderr), ("1 none\n", ""))

    def test_temporary_files_stay_in_memory_and_go_when_the_job_ends(self):
        for ending, code in (("exit 5", 5), ("sleep 60", 124)):
            done = job(f'echo x > "$TMPDIR/file"; echo "$TMPDIR"; {ending}', memory_tmp=True, job_minutes=1 / 30)
            folder = done.stdout.strip()
            self.assertEqual(done.returncode, code, done.stderr)
            self.assertTrue(folder.startswith("/dev/shm/wp-"), folder)
            self.assertFalse(Path(folder).exists())

    def test_jobs_on_this_computer_give_way_to_its_own_programs(self):
        done = job("cat /sys/fs/cgroup$(cut -d: -f3- /proc/self/cgroup)/../cpu.weight", local=True)
        self.assertEqual(done.stdout, "20\n")

    def test_jobs_on_this_computer_cannot_reach_its_session_or_hidden_folders(self):
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "library.sqlite3").write_text("mine")
            session = shlex.quote(SESSION["XDG_RUNTIME_DIR"])
            look = f"ls -A {session} {shlex.quote(tmp)} | grep -v :; systemctl --user is-system-running; podman ps; kill -0 {os.getpid()}"
            done = job(look, local=True, hide=[tmp])
            self.assertEqual(done.stdout.strip(), "offline" if "offline" in done.stdout else "")
            self.assertNotEqual(done.returncode, 0)
            self.assertEqual(Path(tmp, "library.sqlite3").read_text(), "mine")

    def test_this_computer_builds_in_a_copy_and_brings_results_back(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo, big = Path(tmp, "repo"), Path(tmp, "big disk")
            repo.mkdir()
            git = ["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid"]
            subprocess.run([*git, "init", "-q"], cwd=repo, check=True)
            (repo / "kept.txt").write_text("kept")
            (repo / ".gitignore").write_text("web\n")
            (repo / "web").mkdir()
            (repo / "web/page").write_text("built")
            subprocess.run([*git, "add", "."], cwd=repo, check=True)
            subprocess.run([*git, "commit", "-qm", "one"], cwd=repo, check=True)
            inventory = Path(tmp, "machines.toml")
            inventory.write_text(f'[machines.here]\nlocal = true\nroles = ["build"]\nmin_free_gb = 0\ndir = "{big}"\n')
            start = ("import runpy, sys; tool = runpy.run_path(sys.argv[1]); main = tool['main']; "
                     "main.__globals__['SLICE'] = 'wordperchtest.slice'; sys.argv = sys.argv[1:]; main()")
            env = {**SESSION, "WORDPERCH_MACHINES": str(inventory), "HOME": tmp}
            for name, days in (("repo", 9), ("unused", 9), ("used", 1)):
                (big / name).mkdir(parents=True)
                (big / name / remote["MANIFEST"]).touch()
                os.utime(big / name / remote["MANIFEST"], (time.time() - days * 86400,) * 2)
            (big / "repo/built-before").touch()
            build = "mkdir -p out && cat kept.txt web/page > out/result && echo hers > /tmp/scratch && pwd"
            done = subprocess.run([sys.executable, "-c", start, str(ROOT / "tools/dev/remote"), "run", "here", "--back", "out", "--with", "web",
                                   "--", "sh", "-c", build], cwd=repo, env=env, text=True, capture_output=True, timeout=60)
            self.assertEqual((done.returncode, done.stdout.split("\n")[0]), (0, str(big / "repo")), done.stderr)
            self.assertEqual((repo / "out/result").read_text(), "keptbuilt")
            self.assertEqual((big / "tmp/scratch").read_text(), "hers\n")
            self.assertTrue((big / "repo/built-before").exists() and (big / "used").exists())
            self.assertFalse((big / "unused").exists())

    def test_a_machine_short_of_room_still_runs_the_clean_up(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo, tool = Path(tmp, "repo"), "tools/release/ios-folders"
            (repo / tool).parent.mkdir(parents=True)
            (repo / tool).write_text("import sys; print('looked', *sys.argv[1:])")
            clean = runpy.run_path(str(ROOT / "tools/dev/remote"))["FLUTTER_CLEAN"]
            (repo / "apps/flutter").mkdir(parents=True)
            (repo / "apps/flutter/pubspec.yaml").write_text("name: reader")
            flutter = Path(tmp, "big/.cache/wordperch/sdk-3.50.3/flutter/bin/flutter")
            flutter.parent.mkdir(parents=True)
            flutter.write_text('#!/bin/sh\necho "cleaned $PWD $*"\n')
            flutter.chmod(0o755)
            git = ["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid"]
            for step in (["init", "-q"], ["add", "."], ["commit", "-qm", "one"]):
                subprocess.run([*git, *step], cwd=repo, check=True)
            inventory = Path(tmp, "machines.toml")
            inventory.write_text(f'[machines.here]\nlocal = true\nroles = ["build"]\nmin_free_gb = 99999999\ndir = "{tmp}/big"\n')
            start = ("import runpy, sys; tool = runpy.run_path(sys.argv[1]); main = tool['main']; "
                     "main.__globals__['SLICE'] = 'wordperchtest.slice'; sys.argv = sys.argv[1:]; main()")

            def run(*command, options=()):
                return subprocess.run([sys.executable, "-c", start, str(ROOT / "tools/dev/remote"), "run", "here", *options, "--", *command],
                                      cwd=repo, env={**SESSION, "WORDPERCH_MACHINES": str(inventory), "HOME": f"{tmp}/big"},
                                      text=True, capture_output=True, timeout=60)

            done = run("python3", tool, "--installed", "7")
            self.assertEqual((done.returncode, done.stdout.split("\n")[0]), (0, "looked --installed 7"), done.stderr)
            done = run(*clean)
            self.assertEqual((done.returncode, done.stdout.split("\n")[0]), (0, f"cleaned {tmp}/big/repo/apps/flutter clean"), done.stderr)
            shell, option, line = clean
            for command in (["echo", "built"], ["python3", "build.py", tool], ["sh", "-c", f"python3 {tool}; echo built"],
                            [*clean, "built"], ["echo", *clean], [shell, "-lc", line], [shell, option, f"{line} --verbose"],
                            [shell, option, f"{line}; echo built"], [shell, option, f"echo built && {line}"],
                            [shell, option, line.replace(" clean", " build ios")], [shell, option, line.replace("apps/flutter", ".")],
                            ["flutter", "clean"]):
                refused = run(*command)
                self.assertEqual(refused.returncode, 1, command)
                self.assertEqual(refused.stdout, "", command)
                self.assertIn("it needs 99999999 GB", refused.stderr)
            refused = run(*clean, options=["--with", "apps"])
            self.assertEqual((refused.returncode, refused.stdout), (1, ""))
            self.assertIn("it needs 99999999 GB", refused.stderr)


SSHD = shutil.which("sshd", path=os.pathsep.join([os.environ.get("PATH", ""), "/usr/sbin", "/run/current-system/sw/bin"]))
START = ("import runpy, sys; tool = runpy.run_path(sys.argv[1]); its = tool['execute'].__globals__; "
         "its['SLICE'] = 'wordperchtest.slice'; its['SSH'][1:1] = ['-F', sys.argv[2]]; "
         "sys.exit(tool['execute']('there', {'ssh': 'there', 'slots': 2}, sys.argv[3]))")


class Line:
    """A network line to a port on this computer that can go silent and come back, as Wi-Fi does."""

    def __init__(self, port):
        self.port, self.up = port, threading.Event()
        self.up.set()
        self.door = socket.create_server(("127.0.0.1", 0))
        self.number = self.door.getsockname()[1]
        threading.Thread(target=self.answer, daemon=True).start()

    def answer(self):
        with contextlib.suppress(OSError):
            while True:
                near = self.door.accept()[0]
                far = socket.create_connection(("127.0.0.1", self.port))
                for ends in ((near, far), (far, near)):
                    threading.Thread(target=self.carry, args=ends, daemon=True).start()

    def carry(self, a, b):
        with contextlib.suppress(OSError):
            while data := a.recv(65536):
                self.up.wait()
                b.sendall(data)
        for end in (a, b):
            with contextlib.suppress(OSError):
                end.shutdown(socket.SHUT_RDWR)


@unittest.skipUnless(systemd() and SSHD, "needs a systemd user session and an SSH server program")
class OverSsh(unittest.TestCase):
    """Runs jobs over real SSH, to a server of its own that only this computer reaches, with keys made for the test."""

    def setUp(self):
        self.home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        for name in ("host", "own"):
            subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", self.home / name], check=True)
        with socket.create_server(("127.0.0.1", 0)) as free:
            port = free.getsockname()[1]
        (self.home / "sshd").write_text(
            f"ListenAddress 127.0.0.1\nPort {port}\nHostKey {self.home}/host\nAuthorizedKeysFile {self.home}/own.pub\n"
            "PidFile none\nStrictModes no\nPasswordAuthentication no\nKbdInteractiveAuthentication no\n"
            f"SetEnv HOME={self.home} XDG_RUNTIME_DIR={SESSION['XDG_RUNTIME_DIR']} PATH={os.environ['PATH']}\n")
        server = subprocess.Popen([SSHD, "-D", "-e", "-f", self.home / "sshd"], stderr=subprocess.DEVNULL)
        self.addCleanup(server.wait)
        self.addCleanup(server.terminate)
        self.line = Line(port)
        self.addCleanup(self.line.door.close)
        self.addCleanup(self.line.up.set)
        # One silent second would end the connection if the tool left the choice to these settings.
        (self.home / "ssh").write_text(
            f"Host there\nHostName 127.0.0.1\nPort {self.line.number}\nIdentityFile {self.home}/own\nIdentitiesOnly yes\n"
            "StrictHostKeyChecking no\nUserKnownHostsFile /dev/null\nLogLevel ERROR\n"
            "ServerAliveInterval 1\nServerAliveCountMax 1\n")
        self.until(lambda: self.reached(port), "the SSH server did not start")

    def reached(self, port):
        with contextlib.suppress(OSError), socket.create_connection(("127.0.0.1", port), 1):
            return True

    def until(self, true, why):
        deadline = time.monotonic() + 30
        while not true():
            self.assertLess(time.monotonic(), deadline, why)
            time.sleep(.05)

    def start(self, command):
        run = subprocess.Popen([sys.executable, "-c", START, str(ROOT / "tools/dev/remote"), str(self.home / "ssh"), command],
                               env=SESSION, cwd=ROOT, text=True, stdout=subprocess.PIPE)
        self.addCleanup(run.stdout.close)
        self.addCleanup(run.wait)
        self.addCleanup(run.terminate)
        self.assertEqual(run.stdout.readline(), "began\n")
        return run

    def test_a_short_network_drop_does_not_end_the_job(self):
        run = self.start("echo began; sleep 3; echo went on; exit 7")
        self.line.up.clear()
        time.sleep(6)
        self.assertIsNone(run.poll())
        self.line.up.set()
        self.assertEqual((run.stdout.readline(), run.wait(30)), ("went on\n", 7))

    def test_only_the_stopped_job_ends(self):
        naps = [f"600.{secrets.randbelow(10**9):09}" for _ in range(2)]
        gone, kept = (self.start(f"echo began; sleep {nap}; echo over") for nap in naps)
        self.until(lambda: [sleeping(nap) for nap in naps] == [1, 1], "the jobs did not start")
        gone.send_signal(signal.SIGTERM)
        self.assertEqual(gone.wait(60), 128 + signal.SIGTERM)
        self.assertEqual([sleeping(nap) for nap in naps], [0, 1])
        self.assertIsNone(kept.poll())
        subprocess.run(["pkill", "-fx", f"sleep {naps[1]}"], check=True)
        self.assertEqual((kept.stdout.readline(), kept.wait(30)), ("over\n", 0))


class Refusals(unittest.TestCase):
    def test_a_machine_that_cannot_set_limits_runs_nothing(self):
        broken = "systemctl() { return 1; }; "
        done = subprocess.run(["bash", "-c", broken + limited({}, "echo ran")], text=True, capture_output=True, timeout=20)
        self.assertEqual((done.returncode, done.stdout), (96, ""))
        self.assertIn("so nothing ran", done.stderr)

    def test_a_mac_for_ios_builds_nothing_else(self):
        for command in ("tools/dev/rust-gate check", "nice -n 10 bash -c 'cd x; cargo build'", "flutter build web --wasm",
                        "tools/dev/flutter-reader", "./gradlew assemble", "nix build .#wordperch-server"):
            self.assertTrue(remote["NOT_IOS"].search(command), command)
        for command in ("./tools/release/ios-archive --check", "flutter build ios --simulator", "bash apps/flutter/tool/p27/ref.sh",
                        "xcodebuild -scheme Runner", "bash reader.sh 8973", "tools/dev/flutter-native ios"):
            self.assertFalse(remote["NOT_IOS"].search(command), command)

    @contextlib.contextmanager
    def two_checkouts(self):
        """Two checkouts called repo, the builder folder they would share, and how each asks for it."""
        with tempfile.TemporaryDirectory() as tmp:
            where = Path(tmp, "big disk/repo")
            first, second = Path(tmp, "one/repo"), Path(tmp, "two/repo")
            for checkout in (first, second):
                (checkout / ".git").mkdir(parents=True)

            @contextlib.contextmanager
            def claimed(checkout, computer="here"):
                with mock.patch.dict(remote["claimed"].__wrapped__.__globals__, {"REPO": checkout}), \
                        mock.patch.object(remote["LOCK"], "LOCKS", Path(tmp, "locks")), \
                        mock.patch("socket.gethostname", return_value=computer):
                    with remote["claimed"]("builder", None, str(where)):
                        yield

            yield first, second, where, claimed

    def refused(self, claim, words):
        with self.assertRaises(SystemExit) as stopped, claim:
            self.fail("the folder was given away")
        self.assertIn(words, stopped.exception.code)

    def test_two_checkouts_with_one_name_never_share_a_folder(self):
        with self.two_checkouts() as (first, second, where, claimed):
            with claimed(first), claimed(first):
                (where / "target").write_text("built")
            self.refused(claimed(second), f"belongs to another checkout, {first} on here, so nothing was sent")
            self.refused(claimed(first, "elsewhere"), f"belongs to another checkout, {first} on here, so nothing was sent")
            (first / ".git").rmdir()
            with claimed(second):
                self.assertEqual((where / "target").read_text(), "built")
            (first / ".git").mkdir()
            self.refused(claimed(first), f"belongs to another checkout, {second} on here")

    def test_a_deleted_checkouts_job_keeps_its_folder_until_it_ends(self):
        with self.two_checkouts() as (first, second, where, claimed):
            with claimed(first):
                (first / ".git").rmdir()
                self.refused(claimed(second), f"A job of {first} still uses the builder folder")
            (where / "target").mkdir()
            # Its connection is gone, and with it the lock, but the build goes on.
            build = subprocess.Popen(["sleep", "60"], cwd=where / "target")
            try:
                self.refused(claimed(second), f"A job of {first} still uses the builder folder")
            finally:
                build.kill()
                build.wait()
            with claimed(second):
                pass

    def test_a_folder_without_a_name_is_not_taken_while_a_build_runs_there(self):
        with self.two_checkouts() as (first, _, where, claimed):
            where.mkdir(parents=True)
            build = subprocess.Popen(["sleep", "60"], cwd=where)
            try:
                self.refused(claimed(first), "A job of an unknown checkout still uses the builder folder")
            finally:
                build.kill()
                build.wait()
            with claimed(first):
                self.assertTrue((where / remote["CHECKOUT"]).exists())

    def test_a_machine_that_cannot_say_what_runs_gives_nothing_away(self):
        nothing = subprocess.CompletedProcess([], 0, stdout="/work/repo\n")
        with mock.patch("subprocess.run", return_value=nothing):
            self.assertTrue(remote["building"](None, "/work/repo"))

    def test_nothing_is_sent_to_a_folder_of_another_checkout(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo, there = Path(tmp, "repo"), Path(tmp, "big/repo")
            for folder in (repo, there):
                folder.mkdir(parents=True)
            subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
            (repo / "mine.txt").write_text("mine")
            (there / remote["CHECKOUT"]).write_text("elsewhere:/work/repo")
            inventory = Path(tmp, "machines.toml")
            inventory.write_text(f'[machines.here]\nlocal = true\nroles = ["build"]\nmin_free_gb = 0\ndir = "{tmp}/big"\n')
            done = subprocess.run([sys.executable, str(ROOT / "tools/dev/remote"), "run", "here", "--", "touch", "ran"], cwd=repo,
                                  env={**os.environ, "WORDPERCH_MACHINES": str(inventory)}, text=True, capture_output=True, timeout=60)
            self.assertEqual(done.returncode, 1, done.stderr)
            self.assertIn("/work/repo on elsewhere", done.stderr)
            self.assertEqual([p.name for p in there.iterdir()], [remote["CHECKOUT"]])

    def test_a_result_that_does_not_come_back_fails_and_says_why(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo, tools = Path(tmp, "repo"), Path(tmp, "tools")
            repo.mkdir()
            tools.mkdir()
            subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
            subprocess.run(["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "-q", "--allow-empty",
                            "-m", "one"], cwd=repo, check=True)
            inventory = Path(tmp, "machines.toml")
            inventory.write_text(f'[machines.here]\nlocal = true\nroles = ["build"]\nmin_free_gb = 0\ndir = "{tmp}/big"\n')
            # Copies there work. The copy back meets a full disk, or another failure.
            fake = Path(tools, "rsync")
            fake.write_text('#!/bin/sh\ncase "$*" in *--files-from*) cat >/dev/null; exit 0 ;; esac\n'
                            'echo "rsync: [receiver] write failed: $WHY" >&2; exit 11\n')
            fake.chmod(0o755)
            start = ("import runpy, sys; tool = runpy.run_path(sys.argv[1]); main = tool['main']; "
                     "main.__globals__['execute'] = lambda *a, **k: {}; sys.argv = sys.argv[1:]; main()")
            for option, why, told, ended, code in (
                    ("--back", "No space left on device (28)", "couldn't copy out back: no space on this computer", 0, 1),
                    ("--back", "Input/output error (5)", "couldn't copy out back: rsync ended with 11", 0, 1),
                    ("--back", "No space left on device (28)", "couldn't copy out back: no space on this computer", 7, 7),
                    ("--bring", "Input/output error (5)", "out stays there: rsync ended with 11", 0, 0),
                    ("--bring", "Input/output error (5)", "out stays there: rsync ended with 11", 7, 7)):
                done = subprocess.run([sys.executable, "-c", start.format(ended), str(ROOT / "tools/dev/remote"), "run", "here", option, "out",
                                       "--", "true"], cwd=repo, text=True, capture_output=True, timeout=60,
                                      env={**os.environ, "WORDPERCH_MACHINES": str(inventory), "WHY": why,
                                           "PATH": f"{tools}:{os.environ['PATH']}"})
                self.assertEqual(done.returncode, code, done.stderr)
                self.assertIn(why, done.stderr)
                self.assertEqual(done.stderr.splitlines()[-1], f"remote: {told}")

    def test_this_computer_needs_a_folder_outside_the_checkout(self):
        for folder in ("", "builds", str(ROOT / "builds")):
            with self.assertRaises(SystemExit):
                remote["place"]({"local": True, "dir": folder})


if __name__ == "__main__":
    unittest.main()
