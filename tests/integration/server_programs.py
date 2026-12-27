"""Reading without the AI sandbox, and an AI sign-in that an ordinary update keeps (#307).

tests/integration/server_manager.py runs this with --programs-only in each of its virtual machines. A person sets up a
clean computer and reads a page before Podman is there, while a Podman never answers, and with one that always fails.
Then a working Podman is added, unless the system brings its own. A stand-in program (server_takeover_programs.py)
is installed, signed in to and asked something: before an update, after it, after a power cut and after going back.
No vendor, account or network is part of it.
"""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import time

import server_doctor
from server_journey import Reader, begins
from server_nights import done
from server_setup import ORIGIN, PASSWORD
from server_takeover_home import Site
from server_takeover_programs import NAME, Companion, build

ROOT = Path(__file__).resolve().parents[2]
DATA = "/home/ada/.local/share/wordperch/data"
STAND_IN = "/usr/local/bin/podman"
MISSING = ("Needs Podman on your server",)
# The server asks a Podman that is there for some minutes before it says that it doesn't answer.
NOT_READY = ("AI programs run only in Podman on your server, and it isn't ready", "Podman is installed but isn't answering on your server")
# What doctor says to run on each system. Debian 12's own Podman is too old, so it gets no command.
INSTALLS = {"debian": None, "ubuntu": "sudo apt update && sudo apt install podman", "fedora": "sudo dnf install podman"}
BROKEN = {"never answers": "exec sleep infinity", "always fails": "echo 'this Podman is broken' >&2; exit 125"}


def package(name):
    shown = subprocess.run(["nix", "build", "--no-link", "--print-out-paths", "--inputs-from", ROOT, f"nixpkgs#{name}"],
                           check=True, capture_output=True, text=True).stdout.split()
    return next(Path(one) for one in shown if not one.endswith("-man"))


def adds_podman(machine):
    """What a system's own packages bring: Podman, the two programs that map user numbers, and a policy for images."""
    machine.add_podman(package("podman"))
    shadow = package("shadow")
    paths = subprocess.run(["nix-store", "-qR", shadow], check=True, capture_output=True, text=True).stdout.split()
    with subprocess.Popen(["tar", "-cf", "-", *paths], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as packed:
        subprocess.run([*machine.ssh("root"), "tar -C / -xf - --skip-old-files"], stdin=packed.stdout, check=True, timeout=600)
    machine.run(f"for one in newuidmap newgidmap; do install -m 4755 {shadow}/bin/$one /usr/local/bin/$one; done; "
                "echo ada:100000:65536 | tee /etc/subuid > /etc/subgid; mkdir -p /etc/containers; cat > /etc/containers/policy.json; sync",
                user="root", stdin='{"default": [{"type": "insecureAcceptAnything"}]}\n')


def why_not(machine, expected, seconds=180):
    """What the owner is told about the sandbox."""
    deadline = time.monotonic() + seconds
    while not (told := done(machine, "jar", "GET", "admin/agent-runtime").get("unavailable") or "").startswith(expected):
        assert time.monotonic() < deadline, (told, expected)
        time.sleep(1)
    return told


def reads_without(machine, wp, reader, build_number, say):
    """A page and a new place, while Podman is missing, silent or broken."""
    place = 40

    def reads():
        nonlocal place
        began = time.monotonic()
        reader.reads_to(place := place + 1)
        reader.finds(build_number, place, False)
        return time.monotonic() - began
    has_its_own = machine.run("command -v podman || true").strip()
    if not has_its_own:
        reads()
        say(f"a page is read without Podman, and the owner is told: {why_not(machine, MISSING)}")
        (sandbox,) = [found["problem"] for found in server_doctor.diagnose(machine, wp)["findings"] if found["check"] == "sandbox"]
        install = INSTALLS[machine.system]
        assert sandbox["fix"] == (install and f"{install} && wordperch stop && wordperch start"), sandbox
        assert install or "Debian 13 brings one that works" in sandbox["message"], sandbox
        say(f"doctor says how to get it: {sandbox['fix'] or sandbox['message']}")
    for words, does in BROKEN.items():
        machine.run(f"cat > {STAND_IN} && chmod 755 {STAND_IN}", user="root", stdin=f"#!/bin/sh\n{does}\n")
        wp.ask("stop")
        wp.ask("start")
        took = reads()
        told = why_not(machine, NOT_READY)
        reads()
        say(f"a page is read in {took:.1f} s from a server whose Podman {words}, and the owner is told: {told}")
    machine.run(f"rm {STAND_IN}", user="root")
    if not has_its_own:
        adds_podman(machine)
    wp.ask("stop")
    wp.ask("start")
    reads()
    return place


def signed_in_program(machine, work):
    """The stand-in, installed by the owner, with a reader signed in to it."""
    home = type("Home", (), {})()
    done(machine, "jar", "POST", "admin/link", {"password": PASSWORD, "deviceSecret": False})
    rows = [line.removeprefix("#HttpOnly_").split("\t") for line in machine.run("cat jar").splitlines() if line.count("\t") == 6]
    home.site = Site(machine, 8785)
    home.cookies = dict.fromkeys(("owner", "ada"), "; ".join(f"{row[5]}={row[6]}" for row in rows))
    one = Companion(type("Trial", (), {"home": home, "machine": machine})(), build(work))
    one.server, one.origin, one.data = ORIGIN, ORIGIN, DATA
    one.installs()
    one.signs_in("ada")
    one.opens_thread()
    return one


def check(machine, wp, files, book, newer_database):
    first, newer = files["one"][1], files["three"][1]
    say = lambda words: print(f"{machine.system}: {words}", flush=True)
    machine.run("loginctl enable-linger ada", user="root")
    begins(machine, wp, book)
    reader = Reader(machine, wp)
    place = reads_without(machine, wp, reader, first, say)
    version = machine.run("podman --version").strip()
    with TemporaryDirectory(prefix="wordperch-307-") as work:
        one = signed_in_program(machine, Path(work))
        try:
            before, volumes = one.answers(), one.stored()["volumes"]
            assert before["signedInAs"].startswith("made-up sign-in") and volumes, (before, volumes)
            assert before["CapEff"] == "0" * 16 and before["NoNewPrivs"] == "1" and before["Seccomp"] == "2", before
            assert before["otherHost"] == "Forbidden" and "unreachable" in before["straightOut"], before
            say(f"{NAME}, a stand-in, is signed in and answers from its container in {version}")

            def same(when, number, changed):
                one.trial.home.site.wait()
                one.ready()
                after = one.answers()
                assert after["signedInAs"] == before["signedInAs"] and after["CapEff"] == before["CapEff"], (when, after)
                kept = one.stored()["volumes"]
                assert volumes.items() <= kept.items(), (when, volumes, kept)
                reader.finds(number, place, changed)
                say(f"{when} it answers with the same sign-in, and nobody signed in again")
            wp.ask("update --file three.tar --unsigned")
            same(f"after the update from build {first} to {newer}", newer, newer_database)
            machine.cut_power()
            wp.settle()
            same("after a power cut", newer, newer_database)
            wp.ask("rollback")
            same(f"after going back to build {first}", first, False)
        finally:
            one.trial.home.site.close()
