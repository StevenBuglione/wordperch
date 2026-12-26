"""Hand a server installed the old way to WordPerch's own manager, and take it back, on throwaway machines.

    python3 tests/integration/server_takeover.py --old BUNDLE --bundle BUNDLE [--nixos VM --nix-server SERVER] [--only PART]...

--old is a bundle of the version the old server runs; only its files are used. --bundle is one with a higher number and
the takeover. A newer one and the broken ones are made from it. The household is invented (server_takeover_home.py) and
holds about 400 MB. Debian is the image server_manager.py uses. --nixos is a NixOS machine built from
server_takeover.nix, and --nix-server the server Nix built for the old version, which is what a household on NixOS runs.

The parts: `switch` takes over, compares what every app is told, restarts the machine, goes back, takes over again and
updates. `silent` watches every program the trial starts and every connection it asks for. `planted` breaks the
takeover and going back at each step, with the updater killed and with the power cut. `backup` lets the new server make
its own nightly backup and restores it on another machine. `tool` does the switch with `household takeover`. Two more run on NixOS only. `programs` has readers signed in to
a stand-in AI program that runs in Podman, and compares its container, its voice and what the old and the new service are
given. `household` builds and installs releases with `household update --wait`, and runs only with --flutter and
--pub-cache, on a machine built with `workshop = true`. docs/v2.0/platform/server-takeover.md describes the takeover.
"""
import argparse
from http.client import HTTPException
import json
from pathlib import Path
import shlex
import shutil
import socket
import subprocess
from tempfile import TemporaryDirectory
import threading
import time
import traceback

from server_manager import NEVER_STARTS, ORCHARD, SQL, STOPS_ON_REAL_DATA, Machine, Wordperch, call, image, repack, told
import server_takeover_parts
import server_takeover_programs
import server_takeover_releases
from server_takeover_home import CHANGED, PASSWORD, STABLE, Household, Refused, differences, refused

FOLDER = "/home/ada/.local/share/wordperch"
OLD, NEW, TIMER = "wordperch-stable.service", "wordperch.service", "wordperch-backup.timer"
UPDATER = "wordperch-update.service"
PARTS = ("switch", "silent", "tool", "planted", "backup")
NIXOS_PARTS = ("programs", "household")
LOADER = "/lib64/ld-linux-x86-64.so.2"
# Asks the server many times a second, and says how long it didn't answer.
WATCHER = """
import http.client, sys, time
gone = longest = 0.0
last = time.monotonic()
end = last + float(sys.argv[1])
while time.monotonic() < end:
    try:
        asked = http.client.HTTPConnection("127.0.0.1", 18790, timeout=2)
        asked.request("GET", "/health/ready")
        ready = asked.getresponse().status == 200
    except OSError:
        ready = False
    except http.client.HTTPException:
        ready = False
    now = time.monotonic()
    if ready:
        longest = max(longest, now - last)
        last = now
        print(f"{longest:.2f}", flush=True)
    time.sleep(.02)
"""


class NixMachine(Machine):
    """A NixOS machine from server_takeover.nix. It reads this computer's /nix/store, and its disk is its own."""

    def __init__(self, vm, key, work):
        self.system, self.vm, self.work, self.key = "nixos", vm, work, key
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            self.port = free.getsockname()[1]

    def __enter__(self):
        (program,) = (self.vm / "bin").glob("run-*-vm")
        self.process = subprocess.Popen(
            [program, "-monitor", f"unix:{self.work}/monitor,server=on,wait=off"], stdin=subprocess.DEVNULL,
            stdout=(self.work / "console.log").open("w"), stderr=subprocess.STDOUT, cwd=self.work,
            env={"PATH": "/run/current-system/sw/bin", "NIX_DISK_IMAGE": f"{self.work}/disk.qcow2",
                 "TMPDIR": str(self.work), "USE_TMPDIR": "1",
                 "QEMU_NET_OPTS": f"restrict=on,hostfwd=tcp:127.0.0.1:{self.port}-:22"})
        try:
            self.wait()
        except BaseException:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        # The start script leaves QEMU as its child.
        subprocess.run(["pkill", "-KILL", "-P", str(self.process.pid)], check=False)
        self.process.kill()
        self.process.wait()


class Trial:
    def __init__(self, machine, files, old):
        self.machine, self.files, self.old = machine, files, old
        self.wp = Wordperch(machine)
        self.wp.command = "./wordperch"
        self.home = Household(machine, old)

    def say(self, words):
        print(f"{self.machine.system}: {words}", flush=True)

    def prepare(self, tree, args):
        machine = self.machine
        for name, (file, _) in self.files.items():
            machine.send(file, f"{name}.tar")
        machine.run("cat > sql.py", stdin=SQL)
        machine.run("cat > watcher.py", stdin=WATCHER)
        machine.run("loginctl enable-linger ada", user="root")
        machine.run("tar -xf new.tar wordperch && mkdir -p files")
        with tree.open("rb") as packed:
            subprocess.run([*machine.ssh("ada"), "tar -x -C files"], stdin=packed, check=True, timeout=300)
        server = "chmod -R u+w files && cp files/share/wordperch/shelf/openlibrary.wasm . && mkdir -p {folder} && mv files/web {folder}/web && "
        server += f"ln -s {args.nix_server} {{folder}}/server" if machine.system == "nixos" else "mv files {folder}/server"
        self.home.lay_out(server)
        self.home.begins(ORCHARD)

    # What is so

    def active(self, unit):
        return self.machine.run(f"systemctl --user is-active {unit}; true").strip() == "active"

    def enabled(self, unit):
        return self.machine.run(f"systemctl --user is-enabled {unit} 2>/dev/null; true").strip() == "enabled"

    def serves(self):
        text = self.machine.run("curl -sf --retry 60 --retry-delay 1 --retry-all-errors http://127.0.0.1:18790/api/v2/release")
        return json.loads(text)["build"]

    def only_old(self):
        assert self.active(OLD) and not self.active(NEW)
        assert self.enabled(OLD) and self.enabled(TIMER) and not self.enabled(NEW)
        assert self.serves() == self.old

    def only_new(self, name="new"):
        assert self.active(NEW) and not self.active(OLD)
        assert self.enabled(NEW) and not self.enabled(OLD) and not self.enabled(TIMER)
        assert self.serves() == self.files[name][1]

    def settle(self, seconds=400):
        """Waits for whatever was interrupted to finish by itself."""
        deadline = time.monotonic() + seconds
        while True:
            text = self.machine.run(f"cat {FOLDER}/operation.json 2>/dev/null; true")
            state = self.machine.run(f"systemctl --user is-active {UPDATER}; true").strip()
            # Before the old server stops, a power cut leaves only a note, which the next command clears.
            early = (text and json.loads(text)["step"] in ("check", "copy", "rehearse", "stop") and self.active(OLD)
                     and not self.enabled(NEW))
            done = not text or json.loads(text)["finished"] or early
            if state in ("inactive", "failed") and done and (self.active(OLD) or self.active(NEW)):
                return
            assert time.monotonic() < deadline, text
            time.sleep(.5)

    def held(self):
        """Every file of the old folder except what the old server writes by itself: its databases and tonight's backup."""
        return self.machine.run(f"cd {STABLE} && find . \\( -path ./kept -o -path './data/state/backups/*-nightly*' \\) -prune -o -type f ! -name '*sqlite3*' ! -name '*.log' "
                                "-print0 | sort -z | xargs -0 sha256sum", timeout=300)

    def untouched(self, held):
        now = self.held()
        assert now == held, "the old folder changed: " + ", ".join(sorted(set(now.splitlines()) ^ set(held.splitlines()))[:10])

    def photographed(self):
        """What the apps are told now, and which of it changes by itself."""
        first = self.home.photo()
        time.sleep(4)
        second = self.home.photo()
        return second, set(differences(first, second))

    def same(self, before, volatile, what, but=()):
        changed = {path: pair for path, pair in differences(before, self.home.photo()).items()
                   if path not in volatile and not path.startswith(but or "-")}
        assert not changed, f"{what}: {json.dumps(dict(list(changed.items())[:20]), default=str)[:3000]}"

    def take_over(self, name="new", more="", expected=0):
        return self.wp.ask(f"takeover --from {STABLE} --file {name}.tar --unsigned {more}", expected, timeout=900)

    def go_back(self, more="", expected=0):
        return self.wp.ask(f"takeover --go-back {more}", expected, timeout=900)

    def watched(self, act):
        """Does it, and gives how long the server didn't answer."""
        self.machine.run("systemd-run --user --quiet --collect --unit=watcher sh -c "
                         "'exec python3 -I /home/ada/watcher.py 900 > /home/ada/gaps.txt'")
        time.sleep(1)
        began = time.monotonic()
        answer = act()
        took = time.monotonic() - began
        time.sleep(1)
        self.machine.run("systemctl --user stop watcher.service")
        return answer, float(self.machine.run("tail -n 1 gaps.txt")), took


def previews(trial):
    machine = trial.machine
    if machine.system == "nixos":
        # What a NixOS without programs.nix-ld does: not even the bundle's own command starts there.
        machine.run(f"mv {LOADER} {LOADER}.away", user="root")
        said = machine.run("./wordperch --version 2>&1; echo $?")
        machine.run(f"mv {LOADER}.away {LOADER}", user="root")
        assert said.split()[-1] == "127", said
        trial.say("without the loader nothing of the bundle starts, and nothing changed")
    held = trial.held()
    listing = "find . -path ./wordperch-stable -prune -o -path ./.cache -prune -o -print | grep -v progress.txt | sort"
    files = machine.run(listing)
    planned = trial.take_over(more="--dry-run")
    assert planned["outcome"] == "planned" and len(planned["plan"]) >= 9, planned
    assert machine.run(listing) == files and trial.held() == held, "the preview changed something"
    trial.only_old()
    trial.say("the preview changed nothing, and lists: " + " | ".join(planned["plan"]))


def reading_on(trial, name, edition):
    """A reader who never stops. Gives a function that ends it and says the last place the server accepted."""
    accepted, stop = [None], threading.Event()

    def read():
        for offset in range(100, 100_000):
            if stop.is_set():
                return
            try:
                trial.home.reads_to(name, edition, offset % 400)
                accepted[0] = offset % 400
            except (OSError, HTTPException, Refused, ValueError):
                time.sleep(.2)
    thread = threading.Thread(target=read)
    thread.start()

    def end():
        stop.set()
        thread.join()
        return accepted[0]
    return end


def switches(trial, _args):
    machine, home, ask = trial.machine, trial.home, trial.home.site.ask
    previews(trial)
    held = trial.held()
    before, volatile = trial.photographed()
    size = machine.run(f"du -sm {STABLE}/data | cut -f1").strip()
    trial.say(f"{len(before)} answers noted, {size} MB of data, {len(volatile)} values that change by themselves")

    change, away, took = trial.watched(lambda: trial.take_over())
    assert change["outcome"] == "tookOver", change
    trial.say(f"TAKEN OVER in {took:.0f} s. The server was away for {away:.1f} s")
    trial.wp.command = "~/.local/bin/wordperch"
    trial.only_new()
    starts = machine.run(f"journalctl --user -u {NEW} -o cat | grep -c 'WordPerch is listening'; true").strip()
    # The old folder keeps its own key, and the takeover names the file to keep somewhere else without showing it.
    machine.run(f"cmp {STABLE}/data/key.tink {FOLDER}/data/key.tink")
    assert any(f"{FOLDER}/data/key.tink" in note["message"] for note in change["notes"]), change["notes"]
    assert starts == "1", f"the new server started {starts} times"
    trial.same(before, volatile, "after the takeover")
    trial.untouched(held)
    machine.run(f"! systemctl --user start {OLD}")
    trial.only_new()
    machine.cut_power()
    trial.settle()
    trial.only_new()
    home.site.wait()
    trial.same(before, volatile, "after a restart of the machine")
    trial.say("everything is the same, also after a restart, and the old service refuses to start beside it")

    # What is taken away after the switch
    ask("POST", "me/password", {"password": PASSWORD, "newPassword": CHANGED}, home.cookies["bob"])
    home.changed.add("bob")
    changed_password(trial)
    dora = home.names["dora"]
    home.reads_to("ada", home.editions[0], 111)
    def who():
        """Which of the household's sign-ins, TVs and keys are let in."""
        asked = [("me", cookie, None) for cookie in home.cookies.values()]
        asked += [("display", cookie, None) for cookie in home.screens.values()]
        asked += [("admin/readers", None, {"Authorization": f"Bearer {key['secret']}"}) for key in home.keys.values()]
        return [home.site.send("GET", path, cookie=cookie, headers=headers)[0] for path, cookie, headers in asked]
    planned = trial.go_back("--dry-run")
    trial.say("going back would: " + " | ".join(planned["plan"]))
    trial.only_new()

    def closed_and_gone():
        """The doors close in the last moment before going back."""
        ask("PUT", f"admin/readers/{dora}/permissions", {"download": False}, home.cookies["owner"])
        ask("DELETE", "me", None, home.cookies["cleo"])
        ask("DELETE", f"admin/keys/{home.keys['withdrawn script']['key']['id']}", None, home.cookies["owner"])
        ask("DELETE", "display", None, home.screens["Bedroom"])
        return trial.go_back()
    let_in = who()
    change, away, took = trial.watched(closed_and_gone)
    # What closed in that moment: Cleo's sign-in, the TV in the bedroom and one key.
    gone = [list(home.cookies).index("cleo"), len(home.cookies) + list(home.screens).index("Bedroom"),
            len(home.cookies) + len(home.screens) + list(home.keys).index("withdrawn script")]
    assert [let_in[at] for at in gone] == [200] * 3, let_in
    let_in = [401 if at in gone else status for at, status in enumerate(let_in)]
    assert change["outcome"] == "gaveBack" and change["kept"]["writes"] >= 1, change
    trial.say(f"WENT BACK in {took:.0f} s. The server was away for {away:.1f} s")
    trial.only_old()
    assert (now := who()) == let_in, f"who is let in changed: {let_in}, {now}"
    changed_password(trial)
    assert refused(home.site, "GET", "display", None, home.screens["Bedroom"]), "a removed TV is back"
    assert refused(home.site, "GET", "me", None, home.cookies["cleo"]), "a sign-in that ended works again"
    assert ask("GET", "me", None, home.cookies["dora"])[0]["permissions"]["download"] is False, "a right that was taken away is back"
    status, _, _ = home.site.send("GET", "admin/readers",
                                  headers={"Authorization": f"Bearer {home.keys['withdrawn script']['secret']}"})
    assert status in (401, 403), "a key that was withdrawn works again"
    ask("GET", "display", None, home.screens["Kitchen"])
    assert home.place("ada", home.editions[0])["offset"] == 40, "the old server has its own places"
    home.start_command(f"backup import-writes {shlex.quote(change['kept']['file'])}")
    assert home.place("ada", home.editions[0])["offset"] == 111
    trial.say("what was taken away stayed away, and what was read since came along from the kept file")
    machine.cut_power()
    trial.settle()
    trial.only_old()

    del home.names["cleo"], home.cookies["cleo"], home.screens["Bedroom"], home.keys["withdrawn script"]
    home.site.wait()
    before, volatile = trial.photographed()
    end = reading_on(trial, "ada", home.editions[1])
    change, away, took = trial.watched(lambda: trial.take_over())
    accepted = end()
    trial.say(f"TAKEN OVER AGAIN in {took:.0f} s while somebody read on. The server was away for {away:.1f} s")
    trial.only_new()
    assert accepted is not None and home.place("ada", home.editions[1])["offset"] == accepted, "a place the server had accepted is lost"
    trial.same(before, volatile, "after the second takeover", ("/ada: ", "/Kitchen: "))

    trial.wp.ask("update --file newer.tar --unsigned", timeout=900)
    trial.only_new("newer")
    trial.same(before, volatile, "after an update", ("/ada: ", "/Kitchen: "))
    trial.wp.ask("rollback", timeout=900)
    trial.only_new()
    trial.say("updated to a newer bundle and back, with everything the same")


def changed_password(trial):
    site = trial.home.site
    assert refused(site, "POST", "auth/wordperch", {"username": "bob", "password": PASSWORD}), "the old password works"
    _, trial.home.cookies["bob"] = site.ask("POST", "auth/wordperch", {"username": "bob", "password": CHANGED})


def files_for(args, work):
    """The bundles, and the old version's files as a tar that a machine without zstd can read."""
    def number(bundle):
        return json.loads(subprocess.run(["tar", "-xOf", bundle, "manifest.json"], check=True, capture_output=True).stdout)["build"]
    old, new = number(args.old), number(args.bundle)
    assert new > old, "--bundle has to be newer than --old"
    tree = work / "tree"
    tree.mkdir()
    with subprocess.Popen(["tar", "-xOf", args.old, "files.tar.zst"], stdout=subprocess.PIPE) as packed:
        subprocess.run(["tar", "--zstd", "-x", "-C", tree], stdin=packed.stdout, check=True)
    call("tar", "-cf", work / "tree.tar", "-C", tree, ".")
    made = {"new": (args.bundle, new)}
    for name, more, change, part in (("newer", 1, None, "switch"), ("fails", 2, NEVER_STARTS, "planted"),
                                     ("breaks", 3, STOPS_ON_REAL_DATA, "planted"),
                                     ("loses", 4, server_takeover_parts.LOSES_PLACES, "planted")):
        if part not in (args.only or PARTS):
            continue
        made[name] = (repack(args.bundle, work, args.images, f"takeover-{name}", new + more, change), new + more)
    return made, old, work / "tree.tar"


def check(system, args, files, old, tree):
    with TemporaryDirectory(prefix=f"wordperch-takeover-{system}-", dir=args.work) as folder:
        work = Path(folder)
        with told(system, "the machine started"):
            machine = (NixMachine(args.nixos, args.nixos_key, work) if system == "nixos"
                       else Machine(system, image(system, args.images), args.qemu, work)).__enter__()
        trial = Trial(machine, files, old)
        try:
            with told(system, "a household lives on a server from before the manager"):
                trial.prepare(tree, args)
            for part in args.only or (*PARTS, *(NIXOS_PARTS[:1 + bool(args.flutter)] if system == "nixos" else ())):
                if trial.active(NEW):
                    trial.go_back()
                with told(system, f"passed the part {part}"):
                    {"switch": switches, "silent": server_takeover_parts.silent, "tool": server_takeover_parts.tool, "planted": server_takeover_parts.planted,
                     "backup": server_takeover_parts.backup, "programs": server_takeover_programs.programs,
                     "household": server_takeover_releases.releases}[part](trial, args)
        except BaseException:
            print(subprocess.run([*machine.ssh("ada"), f"cat progress.txt {FOLDER}/operation.json; systemctl --user --no-pager status "
                                  f"{OLD} {NEW}; journalctl --user --no-pager | tail -60"], capture_output=True, text=True,
                                 check=False).stdout[-12000:], flush=True)
            if args.keep:
                print(f"{system} is still there: {shlex.join(machine.ssh('ada'))}", flush=True)
                input("Press Return to end it. ")
            raise
        finally:
            trial.home.site.close()
            machine.__exit__()


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    whole = lambda text: Path(text).resolve()
    parser.add_argument("--old", type=whole, required=True)
    parser.add_argument("--bundle", type=whole, required=True)
    parser.add_argument("--nixos", type=Path, help="a machine built from server_takeover.nix")
    parser.add_argument("--nixos-key", type=whole, help="the ssh key that machine lets in")
    parser.add_argument("--nix-server", type=Path, help="the old version as Nix built it")
    parser.add_argument("--qemu", type=Path, help="its folder in /nix/store, instead of the one on the PATH")
    parser.add_argument("--strace", type=Path, help="its folder in /nix/store, instead of the one on the PATH")
    parser.add_argument("--images", type=whole, default=Path("target/machines").resolve())
    parser.add_argument("--work", type=Path, help="where to keep the machines' disks while they run")
    parser.add_argument("--only", action="append", choices=PARTS + NIXOS_PARTS)
    parser.add_argument("--flutter", type=Path, help="this computer's Flutter SDK, for the part household")
    parser.add_argument("--pub-cache", type=Path, default=Path.home() / ".pub-cache")
    parser.add_argument("--builder", help="a command in front of `nix build` for the part household, such as a build queue's")
    parser.add_argument("--system", action="append", choices=("debian", "nixos"))
    parser.add_argument("--keep", action="store_true", help="wait before ending a machine something failed on")
    args = parser.parse_args()
    systems = args.system or ["debian", *(["nixos"] if args.nixos else [])]
    if "nixos" in systems and not (args.nixos and args.nixos_key and args.nix_server):
        parser.error("NixOS needs --nixos, --nixos-key and --nix-server")
    if set(args.only or ()) & set(NIXOS_PARTS) and systems != ["nixos"]:
        parser.error("the parts programs and household run with --system nixos")
    if "household" in (args.only or ()) and not args.flutter:
        parser.error("the part household needs --flutter")
    args.qemu = args.qemu or Path(shutil.which("qemu-system-x86_64")).resolve().parents[1]
    args.strace = args.strace or Path(shutil.which("strace")).resolve().parents[1]
    args.images.mkdir(parents=True, exist_ok=True)
    failed = []
    with TemporaryDirectory(prefix="wordperch-takeover-bundles-", dir=args.work) as folder:
        files, old, tree = files_for(args, Path(folder))
        for system in systems:
            try:
                check(system, args, files, old, tree)
                print(f"{system}: passed", flush=True)
            except (AssertionError, OSError, ValueError, KeyError, HTTPException, subprocess.SubprocessError):
                traceback.print_exc()
                print(f"{system}: failed", flush=True)
                failed.append(system)
    if failed:
        raise SystemExit("failed on " + ", ".join(failed))


if __name__ == "__main__":
    main()
