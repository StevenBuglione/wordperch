"""Pruning removes the build folders and server dependencies nobody uses, and never one a build is using."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import fcntl
import os
import subprocess
import tempfile
import time
from unittest import main, TestCase

TOOLS = pathlib.Path(__file__).resolve().parent
HOUR = 3600
MEGABYTE = 2**20


class Prune(TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.home = pathlib.Path(held.name)
        self.root = self.home / "rust"
        self.worktree = self.home / "worktree"
        self.worktree.mkdir()
        (self.home / "no-store").mkdir()

    def folder(self, name, hours=0, owner=None, megabytes=0):
        folder = self.root / "build" / name
        folder.mkdir(parents=True)
        (folder / ".worktree").write_text(f"{owner or self.worktree}\n")
        (folder / "output").write_bytes(os.urandom(megabytes * MEGABYTE))
        then = time.time() - hours * HOUR
        for path in (folder / ".worktree", folder):
            os.utime(path, (then, then))
        return folder

    def left(self):
        return {p.name for p in (self.root / "build").iterdir()}

    def prune(self, *args, **settings):
        subprocess.run([TOOLS / "rust-prune", self.root, *args], check=True,
                       env=dict(os.environ, **{"NIX_STORE_DIR": str(self.home / "no-store"), **settings}))

    def hold(self, folder):
        """A build in the folder: claims it, says so, and goes on until its input closes."""
        build = subprocess.Popen(
            ["bash", "-euc", '. "$1/rust-claim"; claim "$2" "$3" "$4"; echo claimed; cat', "build", TOOLS, self.root,
             folder, self.worktree], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.addCleanup(build.stdout.close)
        self.addCleanup(build.communicate)
        self.assertEqual("claimed\n", build.stdout.readline())
        return build

    def test_only_folders_of_missing_worktrees_go(self):
        clone = self.home / "clone"
        (clone / ".git").mkdir(parents=True)
        self.folder("clone", owner=clone)
        self.folder("copy-on-a-builder")
        self.folder("gone", owner=self.home / "removed")
        subprocess.run([TOOLS / "cargo", "prune"], check=True, capture_output=True,
                       env=dict(os.environ, WORDPERCH_RUST_SHELL="dev", RUST_BUILD_ROOT=str(self.root),
                                XDG_CONFIG_HOME=str(self.home / "config"), RUST_MIN_FREE_GB="0",
                                NIX_STORE_DIR=str(self.home / "no-store")))
        self.assertEqual({"clone", "copy-on-a-builder"}, self.left())

    def test_folders_idle_for_two_days_go(self):
        self.folder("yesterday", hours=47)
        self.folder("idle", hours=49)
        self.prune("--now")
        self.assertEqual({"yesterday"}, self.left())

    def test_a_recent_build_counts_as_use_even_when_the_folder_looks_old(self):
        folder = self.folder("busy", hours=80)
        (folder / "debug").mkdir()
        (folder / "debug/.cargo-build-lock").touch()
        os.utime(folder, (0, 0))
        self.prune("--now")
        self.assertEqual({"busy"}, self.left())

    def test_past_the_limit_the_longest_unused_go_first(self):
        for name, hours in {"oldest": 30, "older": 20, "newer": 10}.items():
            self.folder(name, hours=hours, megabytes=4)
        self.prune("--now", RUST_BUILD_MAX_GB=str(9 / 1024))
        self.assertEqual({"older", "newer"}, self.left())

    def test_many_folders_of_the_same_hour_stay_within_the_limit(self):
        for minutes in range(1, 9):
            self.folder(f"minute-{minutes}", hours=minutes / 60, megabytes=2)
        self.prune("--now", RUST_BUILD_MAX_GB=str(7 / 1024))
        self.assertEqual({"minute-1", "minute-2", "minute-3"}, self.left())

    def test_everything_beside_the_folders_counts_and_stays(self):
        store = self.root / "forge/store"
        store.mkdir(parents=True)
        (store / "library").write_bytes(os.urandom(5 * MEGABYTE))
        shares = self.folder("shares", hours=3)
        os.link(store / "library", shares / "library")
        os.utime(shares, (time.time() - 3 * HOUR,) * 2)
        for name, hours in {"older": 2, "newer": 1}.items():
            self.folder(name, hours=hours, megabytes=4)
        self.prune("--now", RUST_BUILD_MAX_GB=str(15 / 1024))
        self.assertEqual({"shares", "older", "newer"}, self.left())
        self.prune("--now", RUST_BUILD_MAX_GB=str(10 / 1024))
        self.assertEqual({"newer"}, self.left())
        self.assertEqual(5 * MEGABYTE, (store / "library").stat().st_size)

    def test_a_build_at_work_counts_for_what_it_will_grow_to(self):
        for name, hours in {"older": 2, "newer": 1}.items():
            self.folder(name, hours=hours, megabytes=4)
        self.prune("--now", RUST_BUILD_MAX_GB=str(15 + 6 / 1024))
        self.assertEqual({"older", "newer"}, self.left())
        self.hold(self.folder("held", hours=90))
        self.prune("--now", RUST_BUILD_MAX_GB=str(15 + 6 / 1024))
        self.assertEqual({"held", "newer"}, self.left())

    def test_past_the_limit_the_main_gates_folder_goes_last(self):
        gate = self.home / "main-gate"
        gate.mkdir()
        for name, hours, owner in (("gate-main", 11, gate), ("gate-task", 9, None), ("newest", 0.8, None), ("task", 3, None)):
            self.folder(name, hours=hours, owner=owner, megabytes=4)
        self.prune("--now", RUST_BUILD_MAX_GB=str(13 / 1024))
        self.assertEqual({"gate-main", "newest", "task"}, self.left())
        self.prune("--now", RUST_BUILD_MAX_GB="0.0001")
        self.assertEqual({"gate-main"}, self.left())
        for path in (self.root / "build/gate-main/.worktree", self.root / "build/gate-main"):
            os.utime(path, (time.time() - 13 * HOUR,) * 2)
        self.prune("--now", RUST_BUILD_MAX_GB="0.0001")
        self.assertEqual(set(), self.left())

    def test_a_folder_a_build_holds_stays_until_the_build_ends(self):
        folder = self.folder("held", hours=90)
        build = self.hold(folder)
        for path in (folder / ".worktree", folder / ".in-use", folder):
            os.utime(path, (0, 0))
        self.prune("--now")
        self.assertEqual({"held"}, self.left())
        build.communicate()
        self.prune("--now")
        self.assertEqual(set(), self.left())
        self.assertEqual([], list(self.root.glob(".trash-*")))

    def test_by_itself_it_looks_at_most_every_five_minutes(self):
        self.folder("first", hours=90)
        self.prune()
        self.assertEqual(set(), self.left())
        self.folder("second", hours=90)
        self.prune()
        self.assertEqual({"second"}, self.left())
        os.utime(self.root / ".pruned-folders", (time.time() - 301,) * 2)
        self.prune()
        self.assertEqual(set(), self.left())

    def test_two_never_work_at_once(self):
        self.folder("idle", hours=90)
        with open(self.root / ".pruning", "a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self.prune()
            self.assertEqual({"idle"}, self.left())
        self.prune()
        self.assertEqual(set(), self.left())

    def test_a_dry_run_only_says_what_would_go(self):
        self.folder("idle", hours=90)
        done = subprocess.run([TOOLS / "rust-prune", self.root, "--dry-run"], check=True, capture_output=True, text=True,
                              env=dict(os.environ, NIX_STORE_DIR=str(self.home / "no-store")))
        self.assertEqual("rust-prune: would remove build/idle\n", done.stdout)
        self.assertEqual({"idle"}, self.left())


class Dependencies(TestCase):
    """An invented Nix store, and a nix-store that answers for it and notes what it is asked to delete."""

    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        home = pathlib.Path(held.name)
        self.root, self.store, self.asked = home / "rust", home / "store", home / "asked"
        (self.root / "build").mkdir(parents=True)
        self.store.mkdir()
        tool = home / "bin/nix-store"
        tool.parent.mkdir()
        tool.write_text(f"""#!{sys.executable}
import os, pathlib, sys
what, path = sys.argv[-2], pathlib.Path(sys.argv[-1])
note = pathlib.Path({str(home)!r}) / (what.strip("-") + "-" + path.name)
if sys.argv[1] == "--add-root":
    link = pathlib.Path(sys.argv[2])
    link.unlink(missing_ok=True)
    link.symlink_to(path)
    sys.exit()
if what == "--roots" and any(link.resolve() == path for link in pathlib.Path({str(self.root)!r}).glob("bundles/*/*")):
    print("a round keeps it")
    sys.exit()
if sys.argv[1:-2] == ["--query"]:
    print(note.read_text() if note.exists() else "", end="")
    sys.exit(what == "--referrers" and (note.parent / ("broken-" + path.name)).exists())
assert sys.argv[1:-1] == ["--delete"], sys.argv
with open({str(self.asked)!r}, "a") as asked:
    print(path.name, file=asked)
if (note.parent / ("used-" + path.name)).exists():
    sys.exit("error: cannot delete path since it is still alive")
path.rmdir()
""")
        tool.chmod(0o755)
        self.home = home
        self.env = dict(os.environ, RUST_BUILD_ROOT=str(self.root), NIX_STORE_DIR=str(self.store), PATH=f"{tool.parent}:{os.environ['PATH']}")

    def add(self, letter, name="wordperch-server-deps-0.1.0"):
        path = self.store / f"{letter * 32}-{name}"
        path.mkdir()
        time.sleep(.02)
        return path

    def say(self, what, path, text=""):
        (self.home / f"{what}-{path.name}").write_text(text)

    def prune(self, option="--now"):
        return subprocess.run([TOOLS / "rust-prune", self.root, option], env=self.env, check=True, capture_output=True,
                              text=True).stdout

    def left(self):
        return {path.name[0] for path in self.store.iterdir()}

    def test_the_newest_three_stay_and_older_ones_go(self):
        first, second, *_ = [self.add(letter) for letter in "abcde"]
        told = self.prune("--dry-run")
        self.assertEqual({f"rust-prune: would remove {path}" for path in (first, second)}, set(told.splitlines()))
        self.assertEqual(set("abcde"), self.left())
        self.assertFalse(self.asked.exists())
        told = self.prune()
        self.assertEqual({f"rust-prune: removed {path}" for path in (first, second)}, set(told.splitlines()))
        self.assertEqual(set("cde"), self.left())
        self.assertEqual("", self.prune())

    def test_only_the_exact_name_goes(self):
        for letter, name in {"a": "wordperch-server-0.1.0", "b": "wordperch-server-deps-0.1.0.drv", "c": "other-server-deps-0.1.0",
                             "d": "wordperch-server-deps-0.1.0-extra", "f": "wordperch-server-deps-"}.items():
            self.add(letter, name)
        (self.store / "short-wordperch-server-deps-0.1.0").mkdir()
        (self.store / f"{'e' * 32}-wordperch-server-deps-0.1.0.lock").touch()
        for letter in "vwxyz":
            self.add(letter)
        self.prune()
        self.assertEqual(set("abcdefs") | set("xyz"), self.left())

    def test_one_that_something_needs_stays(self):
        referred, rooted, itself, unknown, used, *_ = [self.add(letter) for letter in "abcdexyz"]
        self.say("referrers", referred, f"{self.store}/{'q' * 32}-wordperch-server-0.1.0\n")
        self.say("roots", rooted, "/home/someone/result -> it\n")
        self.say("referrers", itself, f"{itself}\n")
        self.say("broken", unknown)
        self.say("used", used)
        self.assertEqual(f"rust-prune: removed {itself}\n", self.prune())
        self.assertEqual(set("abdexyz"), self.left())
        self.assertEqual({itself.name, used.name}, set(self.asked.read_text().split()))

    def bundle(self, letter, cpu="x86_64"):
        return [self.add(letter, f"wordperch-bundle-{name}")
                for name in (f"tree-{cpu}", f"programs-{cpu}-0.1.0", f"licences-{cpu}", f"pdfium-{cpu}")]

    def keep(self, number, paths, hours="0"):
        """Keeps the paths for the round, then prunes with every bundle older than the hours counted as old."""
        (self.root / ".pruned").unlink(missing_ok=True)
        return subprocess.run([TOOLS / "bundle-round", str(number), *paths], env=dict(self.env, RUST_BUNDLE_IDLE_HOURS=hours),
                              check=True, capture_output=True, text=True).stdout

    def test_a_newer_bundle_takes_the_older_ones_place_in_its_round(self):
        first = self.bundle("a")
        self.keep(298, first[:2])
        self.assertEqual({"a"}, self.left())
        second = self.bundle("b")
        self.keep(298, second[:2])
        self.assertEqual({path.name for path in second[:2]}, {path.name for path in self.store.iterdir()})

    def test_the_three_rounds_kept_last_stay(self):
        for letter, number in zip("abcd", (295, 296, 297, 298)):
            told = self.keep(number, self.bundle(letter)[:2])
        self.assertIn("let go of round 295\n", told)
        self.assertEqual(set("bcd"), self.left())
        self.assertEqual({"296", "297", "298"}, {path.name for path in (self.root / "bundles").iterdir()})

    def test_a_bundle_no_round_keeps_stays_for_half_a_day(self):
        self.bundle("a")
        self.assertEqual("", self.keep(298, self.bundle("b")[:2], hours=""))
        self.assertEqual(set("ab"), self.left())
        self.env["RUST_BUNDLE_IDLE_HOURS"] = "0"
        self.assertEqual(6, len(self.prune("--dry-run").splitlines()))
        self.prune()
        self.assertEqual({"b"}, self.left())

    def test_each_processor_keeps_its_newest_three_bundle_dependencies(self):
        for letter in "abcd":
            self.add(letter, "wordperch-bundle-programs-x86_64-deps-0.1.0")
        for letter in "vwxyz":
            self.add(letter, "wordperch-bundle-programs-aarch64-deps-0.1.0")
        self.env["RUST_BUNDLE_IDLE_HOURS"] = "0"
        self.prune()
        self.assertEqual(set("bcd") | set("xyz"), self.left())

    def test_a_round_keeps_only_bundles(self):
        other = self.add("a", "wordperch-server-0.1.0")
        for wrong in ([298, other], ["next", self.add("b", "wordperch-bundle-tree-x86_64")], [298]):
            done = subprocess.run([TOOLS / "bundle-round", *map(str, wrong)], env=self.env, capture_output=True)
            self.assertEqual(2, done.returncode)
        self.assertFalse((self.root / "bundles").exists())


if __name__ == "__main__":
    main()
