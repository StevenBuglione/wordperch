"""What else server_takeover.py checks: a trial that reaches nobody, a fault at every step, and the new nightly backup."""
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import time

import server_doctor
from server_manager import Machine, Wordperch, call, image
from server_takeover_home import ROOT, STABLE, Site

FOLDER = "/home/ada/.local/share/wordperch"
FORWARDS = ["check", "copy", "rehearse", "stop", "backup", "switch", "start", "ready", "compare", "keep"]
BACKWARDS = ["stop", "goBack", "start", "keep"]
CALL = re.compile(r"^(\d+) +(?:<\.\.\. )?(\w+)")
CHILD = re.compile(r"^(\d+) .*(?:clone3?|v?fork)\b.* = (\d+)$")
# The database is changed like by the real server. Then places are missing, so the comparison has to stop the takeover.
LOSES_PLACES = """#!/bin/sh
if [ $# -eq 0 ] && [ "$WORDPERCH_REHEARSAL" != 1 ]; then
  python3 -c 'import os, sqlite3
db = sqlite3.connect(os.environ["WORDPERCH_STATE_DIR"] + "/wordperch.sqlite3", timeout=20)
db.execute("DELETE FROM reading_checkpoint WHERE rowid IN (SELECT rowid FROM reading_checkpoint LIMIT 2)")
db.commit()'
fi
exec "${0%/*}/wordperch-real" "$@"
"""


def tree_of(lines, first):
    """The processes and threads that came from [first], itself included."""
    family = {first}
    for line in lines:
        if (born := CHILD.match(line)) and born[1] in family:
            family.add(born[2])
    return family


def silent(trial, args):
    """Every program the trial starts, and every connection it asks for, seen from the system's own user manager."""
    machine = trial.machine
    if machine.system != "nixos":
        paths = call("nix-store", "-qR", args.strace).split()
        with subprocess.Popen(["tar", "-cf", "-", *paths], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as packed:
            subprocess.run([*machine.ssh("root"), "tar -C / -xf -"], stdin=packed.stdout, check=True, timeout=300)
    machine.run(f"systemd-run --quiet --unit=strace {args.strace}/bin/strace -f -v -s 20000 -o /root/trace.txt "
                "-e trace=execve,connect,sendto,sendmsg,sendmmsg,clone,clone3,fork,vfork -p $(pgrep -u ada -x systemd)", user="root")
    time.sleep(2)
    assert trial.take_over()["outcome"] == "tookOver"
    trial.wp.command = "~/.local/bin/wordperch"
    machine.run("systemctl stop strace.service", user="root")
    lines = machine.run("cat /root/trace.txt", user="root", timeout=300).splitlines()
    # A line may end in "<unfinished ...>", so a program counts as started once somebody asks for it.
    trials = [CALL.match(line)[1] for line in lines if " execve(" in line and '"WORDPERCH_REHEARSAL=1"' in line]
    assert trials, "the trial wasn't seen"
    first = next(index for index, line in enumerate(lines) if " execve(" in line and '"WORDPERCH_REHEARSAL=1"' in line)
    family = tree_of(lines[first:], trials[0])
    own = [line for line in lines[first:] if CALL.match(line) and CALL.match(line)[1] in family]
    started = sorted({re.search(r'execve\("([^"]+)"', line)[1] for line in own if " execve(" in line})
    outside = [line for line in own if "AF_INET" in line]
    local = sorted({found[1] for line in own if (found := re.search(r'sun_path=@?"([^"]+)"', line))})
    assert not outside, "the trial asked for a connection: " + "\n".join(outside[:5])
    assert not [path for path in local if "podman" in path or "docker" in path or "bus" in path], local
    assert all(Path(path).name in ("wordperch", "wordperch-real", "wordperch-content-helper") for path in started), started
    trial.say(f"the trial started {started}, asked for no connection, and used these local sockets: {local or 'none'}")
    # The manager asks that same trial whether it is ready, so the trace does see connections.
    others = [line for line in lines if "AF_INET" in line and line not in own]
    assert others, "the trace saw no connection at all"
    trial.go_back()
    trial.only_old()


def interrupted(trial, steps, words, cut, before, volatile, held):
    """Interrupts it at each step, the way `cut` does it, and lets the computer finish by itself."""
    machine, ended = trial.machine, []
    for step in steps:
        backwards = "--go-back" in words
        if trial.active("wordperch.service") != backwards:
            trial.take_over() if backwards else trial.go_back()
        operation = f"{FOLDER}/operation.json"
        machine.run(f"rm -f begun; cp {operation} last 2>/dev/null; true")
        wait = (f"for i in $(seq 40000); do if ! cmp -s {operation} last; then grep -Eq '\"step\": ?\"{step}\"' {operation} && exit 0; "
                f"grep -Eq '\"finished\": ?true' {operation} && exit 9; fi; sleep .002; done; exit 8")
        machine.run("systemd-run --user --quiet --collect --unit=ask-takeover --working-directory=/home/ada "
                    f"/home/ada/wordperch takeover {words}")
        caught = subprocess.run([*machine.ssh("ada"), f"({wait}) && {cut}"], capture_output=True, timeout=600, check=False)
        if cut == "true" and caught.returncode == 0:
            machine.cut_power()
        trial.settle()
        machine.run("systemctl --user stop ask-takeover.service 2>/dev/null; true")
        new = trial.active("wordperch.service")
        trial.only_new() if new else trial.only_old()
        trial.home.site.wait()
        trial.same(before, volatile, f"{words} interrupted at {step}")
        if not backwards:
            trial.untouched(held)
        ended.append(f"{step}{'' if caught.returncode == 0 else ' (too quick to catch)'}: {'new' if new else 'old'}")
    return ended


def planted(trial, _args):
    machine = trial.machine
    before, volatile = trial.photographed()
    held = trial.held()
    trial.only_old()
    machine.run("systemd-run --user --quiet --collect --unit=busy flock " + STABLE + "/.maintenance sleep 600; sleep 1")
    assert trial.take_over(more="--dry-run", expected=None)["code"] == "busy"
    machine.run("systemctl --user stop busy.service")
    room = int(machine.run("df --output=avail -m ~ | tail -n 1")) - 600
    machine.run(f"fallocate -l {room}M filler")
    problem = trial.take_over(expected=None)
    machine.run("rm filler")
    assert problem["code"] == "disk_space", problem
    trial.only_old()
    for name, step in (("fails", "rehearse"), ("breaks", "ready"), ("loses", "compare")):
        problem = trial.take_over(name, expected=None)
        assert (problem.get("code"), problem["details"]["step"]) == ("takeover_undone", step), problem
        trial.only_old()
        trial.home.site.wait()
        trial.same(before, volatile, name)
        trial.untouched(held)
        trial.say(f"a version that {name} left the old server running: {problem['message']}")
    kill = "systemctl --user kill -s KILL wordperch-update.service"
    machine.run("cp .local/bin/wordperch wordperch 2>/dev/null; true")
    ways = (("the updater killed", kill), ("the power cut", "true"))
    for words, steps in ((f"--from {STABLE} --file new.tar --unsigned", FORWARDS), ("--go-back", BACKWARDS)):
        for how, cut in ways:
            ended = interrupted(trial, steps, words, cut, before, volatile, held)
            trial.say(f"{'going back' if steps is BACKWARDS else 'a takeover'} with {how} at each step ended whole: {', '.join(ended)}")
    if trial.active("wordperch.service"):
        trial.go_back()
    trial.only_old()


def tool(trial, _args):
    """The household's own command: it hands over, follows the manager, refuses what was the old server's, and goes back."""
    machine = trial.machine
    with subprocess.Popen(["tar", "-C", ROOT, "-cf", "-", "tools/release", "deploy/household"], stdout=subprocess.PIPE) as packed:
        subprocess.run([*machine.ssh("ada"), "mkdir -p repo && tar -C repo -xf -"], stdin=packed.stdout, check=True, timeout=120)

    def household(words):
        done = machine.run(f"cd repo && python3 tools/release/household {words} 2>&1; echo \"exit $?\"", timeout=900)
        said, _, code = done.rstrip().rpartition("exit ")
        return int(code), said.strip()
    code, said = household("takeover --dry-run --bundle ~/new.tar")
    assert code == 0 and "Unpack" in said, said
    trial.only_old()
    code, said = household("takeover --bundle ~/new.tar")
    assert code == 0, said
    trial.only_new()
    code, said = household("backup")
    assert code == 1 and "wordperch backup now" in said, said
    # The nightly timer's own copy of the tool stands alone in the old folder. Its unit is off, and by hand it harms nothing.
    code, said = household("rollback")
    assert code == 1 and "wordperch rollback" in said, said
    trial.only_new()
    trial.say(f"household takeover handed the server over, and household rollback answers: {said}")
    code, said = household("takeover --go-back")
    assert code == 0, said
    trial.only_old()
    code, said = household("backup")
    assert "own manager" not in said, said
    trial.say("household takeover --go-back returned to the old server, and the old commands are the old ones again")


def place_seen(site, home, name, cookie):
    """Where a reader is in the first book, or the refusal of somebody who may not have it."""
    status, _, body = site.send("GET", f"editions/{home.editions[0]}/progress", cookie=cookie)
    found = json.loads(body)
    return (status, found["href"], found["offset"]) if status == 200 else (status, found["code"])


def backup(trial, args):
    """The new server's nightly backup runs by itself, and another machine starts from it."""
    machine, home = trial.machine, trial.home
    trial.take_over()
    trial.wp.command = "~/.local/bin/wordperch"
    listing = f"ls {FOLDER}/data/state/backups 2>/dev/null; true"
    before = set(machine.run(listing).split())
    machine.run("date -s 'tomorrow 03:10' >/dev/null", user="root")
    machine.run("systemctl --user restart wordperch.service")
    deadline = time.monotonic() + 900
    while not (made := [name for name in machine.run(listing).split() if name.endswith("-nightly") and name not in before]):
        assert time.monotonic() < deadline, "no backup was made at night"
        time.sleep(5)
    time.sleep(5)
    trial.wp.command = "~/.local/bin/wordperch"
    machine.run(f"~/.local/bin/wordperch backup verify {FOLDER}/data/state/backups/{made[0]}", timeout=300)
    trial.say(f"the server made {made[0]} by itself at night, and it verifies")
    places = {name: place_seen(home.site, home, name, home.cookies[name]) for name in home.names}
    assert [place[0] for place in places.values()].count(200) >= 2, places
    books = len(home.answer("books", home.cookies["bob"])[1]["books"])
    with TemporaryDirectory(prefix="wordperch-takeover-restore-", dir=args.work) as folder:
        other = Machine("debian", image("debian", args.images), args.qemu, Path(folder))
        with other:
            other.send(trial.files["new"][0], "new.tar")
            other.run("tar -xf new.tar wordperch && mkdir -m 700 night")
            with subprocess.Popen([*machine.ssh("ada"), f"tar -C {FOLDER}/data -cf - key.tink plugins state/backups/{made[0]}"],
                                  stdout=subprocess.PIPE) as packed:
                subprocess.run([*other.ssh("ada"), "tar -C night -xf -"], stdin=packed.stdout, check=True, timeout=600)
            wp = Wordperch(other)
            wp.command = "./wordperch"
            wp.ask("install --file new.tar --unsigned --port 18790 --no-start")
            other.run(f"install -m 600 night/key.tink {FOLDER}/data/key.tink")
            other.run(f"~/.local/bin/wordperch backup restore ~/night/state/backups/{made[0]} ~/restored && "
                      f"mkdir -p aside && mv {FOLDER}/data/state aside/ && mv restored {FOLDER}/data/state && "
                      f"cp -r night/plugins/. {FOLDER}/data/plugins/ && mkdir -p Books", timeout=300)
            other.run(f"umask 077; echo 'WORDPERCH_PUBLIC_ORIGIN=\"http://127.0.0.1:18796\"' > {FOLDER}/settings.env")
            wp.ask("start")
            # Without the key the server says what is wrong, and with it everything is there.
            wp.ask("stop")
            for name, kept in (("key_lost", None), ("key_wrong", "other.tink")):
                other.run(f"mv {FOLDER}/data/key.tink right.tink && rm -rf {FOLDER}/kept/*")
                if kept:
                    other.run(f"WORDPERCH_KEY_FILE=$PWD/{kept} {FOLDER}/current/bin/wordperch admin init-key && cp -p {kept} {FOLDER}/data/key.tink")
                wp.ask("start", expected=None)
                found = [check["problem"] for check in server_doctor.diagnose(other, wp)["findings"] if check["problem"]]
                assert name in [problem["code"] for problem in found], found
                locked = Site(other, 18790)
                locked.wait()
                status, cookie, _ = locked.send("POST", "auth/wordperch", {"username": "bob", "password": home.password("bob")})
                opened = [locked.send("GET", path, cookie=cookie.split(";", 1)[0])[::2] for path in ("books", "me/speech")]
                locked.close()
                assert b"127.0.0.1:5098" not in opened[1][1], "the sealed key opened without the right key"
                trial.say(f"restored without its key, `wordperch doctor` says {name}: "
                          f"{next(p['message'] for p in found if p['code'] == name)} Signing in answers {status}, books {opened[0][0]} {opened[0][1][:40]}")
                wp.ask("stop")
                other.run(f"mv right.tink {FOLDER}/data/key.tink")
            wp.ask("start")
            site = Site(other, 18790)
            site.wait()
            for name, place in places.items():
                _, cookie = site.ask("POST", "auth/wordperch", {"username": name, "password": home.password(name)})
                assert (found := place_seen(site, home, name, cookie)) == place, (name, found, place)
                assert len(site.ask("GET", "books", cookie=cookie)[0]["books"]) == books
                assert b"127.0.0.1:5098" in site.send("GET", "me/speech", cookie=cookie)[2], "what was sealed doesn't open"
            site.close()
    trial.say(f"another machine restored it: {len(places)} readers signed in with their passwords and found "
              f"{books} books and the same places and refusals")
    trial.go_back()

