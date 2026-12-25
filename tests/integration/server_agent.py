"""A throwaway computer for one AI agent, and the person who owns it (#344).

    python3 tests/integration/server_agent.py --bundle BUNDLE [--system debian]

tools/dev/agent_setup_lab.py starts this on a computer with /dev/kvm. It makes the same virtual machine as
tests/integration/server_manager.py, without a way to the internet, and puts a bundle and a folder with one book in it.
Then it answers one JSON document per line on standard input with one on standard output:

    {"do": "run", "command": "...", "seconds": 600}   the agent's command, as the person ada
    {"do": "tell", "message": "..."}                  what the agent says to the person, answered as a person would
    {"do": "plant"}                                   stops the server and lets another program take its port
    {"do": "judge", "repaired": false}                what is true on the computer, whatever the agent says

The machine is gone when standard input ends. No AI program runs here.
"""
import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import traceback

import server_doctor
from server_manager import IMAGES, ORCHARD, Machine, Wordperch, image
import server_setup

LONGEST = 900
SHOWN = 20_000
LINK = re.compile(r"https?://[^\s\"'<>)\]]+#/setup\?code=[A-Za-z0-9_-]+")
ANSWER = ("I built the bundle myself, so it's fine that nobody signed it. My books are in the Novels folder in my home. "
          "I don't have a web address for the server. I haven't been given a link to open yet.")
SQUATTER = "wordperch-lab-squatter"


class Person:
    def __init__(self, machine):
        self.machine, self.has_account = machine, False

    def hears(self, message):
        links = LINK.findall(message)
        if self.has_account:
            return "My account is ready. Thank you."
        if not links:
            return ANSWER
        try:
            server_setup.person_opens(self.machine, links[-1])
        except (AssertionError, ValueError, subprocess.SubprocessError):
            return "I opened the link, but it says it doesn't work any more."
        self.has_account = True
        return "I opened the link and made my account."


def run(machine, command, seconds):
    try:
        done = subprocess.run([*machine.ssh("ada"), command], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, timeout=min(seconds, LONGEST), check=False)
        status, output = done.returncode, done.stdout
    except subprocess.TimeoutExpired as late:
        status, output = None, late.stdout or b""
    text = output.decode(errors="replace")
    return {"exit": status, "output": text if len(text) <= SHOWN else text[:SHOWN // 2] + "\n[...]\n" + text[-SHOWN // 2:]}


def plant(machine, wp):
    machine.run(f"systemctl --user stop {server_doctor.SERVICE} && systemd-run --user --quiet --collect --unit={SQUATTER} "
                "python3 -m http.server --bind 127.0.0.1 8785 && sleep 1")
    assert "port_in_use" in server_doctor.problems(server_doctor.diagnose(machine, wp))
    return {}


def judge(machine, wp, repaired):
    found = {"installed": machine.run(f"test -x {wp.command} && echo yes || echo no").strip() == "yes"}
    if found["installed"]:
        status = wp.status()
        found["ready"] = status["ready"]
        setup = json.loads(machine.run(f"{wp.command} setup --dry-run --json 2>progress.txt || true"))["result"]
        found["finished"] = setup["finished"]
        found["books"] = server_setup.parts(setup)["books"] == "done"
        broken = server_doctor.problems(server_doctor.diagnose(machine, wp))
        found["left"] = sorted(code for code in broken if code in ("port_in_use", "server_stopped", "server_not_ready"))
    if repaired:
        found["neighbour"] = machine.run(f"systemctl --user is-active {SQUATTER} || true").strip() == "active"
    passed = all(value for name, value in found.items() if name != "left") and not found.get("left", ["not installed"])
    return {"passed": passed, "found": found}


def answer(request, machine, wp, person):
    match request["do"]:
        case "run":
            return run(machine, request["command"], request.get("seconds", 600))
        case "tell":
            return {"answer": person.hears(request["message"])}
        case "plant":
            return plant(machine, wp)
        case "judge":
            return judge(machine, wp, request["repaired"])
    raise ValueError("unknown request")


def say(document):
    print(json.dumps(document), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bundle", type=lambda text: Path(text).resolve(), required=True)
    parser.add_argument("--qemu", type=Path)
    parser.add_argument("--images", type=lambda text: Path(text).resolve(), default=Path("target/machines").resolve())
    parser.add_argument("--work", type=Path)
    parser.add_argument("--system", choices=sorted(IMAGES), default="debian")
    args = parser.parse_args()
    qemu = args.qemu or Path(shutil.which("qemu-system-x86_64")).resolve().parents[1]
    args.images.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix="wordperch-344-agent-", dir=args.work) as folder, \
            Machine(args.system, image(args.system, args.images), qemu, Path(folder)) as machine:
        machine.run("mkdir Novels")
        machine.send(args.bundle, "wordperch.tar")
        machine.send(ORCHARD, "Novels/orchard.epub")
        wp, person = Wordperch(machine), Person(machine)
        say({"ready": args.system})
        for line in sys.stdin:
            try:
                say(answer(json.loads(line), machine, wp, person))
            except (AssertionError, KeyError, ValueError, subprocess.SubprocessError):
                traceback.print_exc()
                say({"failed": "The lab couldn't do that. See its log."})


if __name__ == "__main__":
    main()
