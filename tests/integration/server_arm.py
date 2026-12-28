"""Starts the bundle for ARM and lives with it: set-up, sign-in, a book, a backup, a restore and two restarts (#347).

No ARM computer takes part. The machine is Debian for x86-64, and QEMU translates each of the bundle's ARM programs while
it runs. So this shows that the programs start and work together. It says nothing about an ARM kernel, about speed, about
the C library of a real ARM system, whose place Nix's takes here, or about the secure address, whose service forbids what
the translation needs.

It runs anywhere with KVM, also without Nix. On a computer with Nix, make the archive for --emulator first:

    tar -cf emulator.tar $(nix-store -qR /nix/store/...-qemu-user-... /nix/store/...-glibc-... | sort -u)
    python3 tests/integration/server_arm.py --bundle BUNDLE --emulator emulator.tar --qemu FOLDER --images FOLDER
"""
import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from server_journey import FOLDER, Reader, begins
from server_manager import ORCHARD, SQL, Machine, Wordperch, image, told
from server_nights import call, done
from server_setup import PASSWORD

STATE = f"{FOLDER}/data/state"
ARM = "print(int.from_bytes(open(FILE, 'rb').read(20)[18:], 'little'))"
# How Linux knows a 64-bit ARM program: the start of the file, and which bits of it count.
MAGIC = r"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xb7\x00"
MASK = r"\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff"


class SmallMachine(Machine):
    """Two processors, so that it can run beside other work."""

    def begin(self, *command):
        command = list(command)
        command[command.index("-smp") + 1] = "2"
        super().begin(*command)


def adds_emulator(machine, archive):
    machine.run("tar -xf one.tar wordperch")
    alone = machine.run("./wordperch --version 2>&1; echo $?", expected=None)
    assert alone.strip().endswith("126"), f"an ARM program started without the emulator: {alone}"
    with archive.open("rb") as held:
        subprocess.run([*machine.ssh("root"), "tar -C / -xf -"], stdin=held, check=True, timeout=600)
    emulator = machine.run("ls -d /nix/store/*/bin/qemu-aarch64").strip()
    machine.run("ln -s $(ls -d /nix/store/*/lib/ld-linux-aarch64.so.1) /lib/", user="root")
    machine.run("cat > /etc/binfmt.d/arm.conf && systemctl restart systemd-binfmt && loginctl enable-linger ada && sync",
                user="root", stdin=f":arm:M::{MAGIC}:{MASK}:{emulator}:F\n")
    return machine.run("./wordperch --version").strip()


def all_arm(machine):
    programs = machine.run(f"find -L {FOLDER}/current {FOLDER}/manager -type f -perm -u+x").split()
    kinds = {}
    for program in programs:
        if machine.run(f"head -c 4 {program} | od -An -c").split()[1:] == ["E", "L", "F"]:
            kinds[program] = machine.run(f"python3 -c \"{ARM.replace('FILE', repr(program))}\"").strip()
    assert len(kinds) > 2 and set(kinds.values()) == {"183"}, kinds
    return len(kinds)


def signs_in(machine):
    done(machine, "jar", "POST", "auth/wordperch", {"username": "ada", "password": PASSWORD})


def check(machine, wp, build, archive):
    say = lambda words: print(f"arm: {words}", flush=True)
    say(f"the emulator starts {adds_emulator(machine, archive)}")
    with told("arm", "set up from nothing"):
        begins(machine, wp, ORCHARD)
    say(f"all {all_arm(machine)} programs and libraries in use are for ARM")
    signs_in(machine)
    with told("arm", "opened a book"):
        reader = Reader(machine, wp)
        reader.reads_to(40)
        reader.finds(build, 40, False)
    pdf = '{"protocol":1,"job":{"kind":"pdf-read","path":"/home/ada/text.pdf"}}'
    assert "The Tide Clock" in machine.run(f"{FOLDER}/current/bin/wordperch-content-helper", stdin=pdf + "\n")
    say("read a PDF")
    address = machine.run(f"{FOLDER}/current/libexec/wordperch/wordperch-address --help 2>&1; echo $?", expected=None)
    assert address.split()[-1] not in ("126", "127"), address
    say(f"the program for the secure address starts, no more was tried: {address.split(chr(10))[0]}")

    with told("arm", "backed up and restored"):
        machine.run(f"{wp.command} backup create-with-originals /home/ada/backup", timeout=600)
        machine.run(f"{wp.command} backup verify /home/ada/backup", timeout=600)
        reader.reads_to(90)
        wp.ask("stop")
        machine.run(f"mv {STATE} state-before && {wp.command} backup restore /home/ada/backup {STATE}", timeout=600)
        wp.ask("start")
        assert call(machine, "jar", "GET", "me")[0] == 401, "a restore has to end every sign-in"
        signs_in(machine)
        reader.finds(build, 40, False)
    with told("arm", "started again, also with the computer"):
        reader.reads_to(120)
        wp.ask("stop")
        wp.ask("start")
        reader.finds(build, 120, False)
        machine.run("sync")
        machine.cut_power()
        wp.settle()
        reader.finds(build, 120, False)
    found = wp.ask("doctor", expected=None)
    broken = [finding for finding in found["findings"] if finding["condition"] == "broken"]
    say(f"doctor finds {len(broken)} of {len(found['findings'])} checks broken: {json.dumps(broken)}")
    assert not broken
    assert wp.ask("uninstall --delete-data --confirm wordperch")["outcome"] == "uninstalled"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("--bundle", "--emulator", "--qemu", "--images"):
        parser.add_argument(name, type=lambda text: Path(text).resolve(), required=True)
    args = parser.parse_args()
    manifest = json.loads(subprocess.run(["tar", "-xOf", args.bundle, "manifest.json"], check=True, capture_output=True).stdout)
    assert manifest["processor"] == "aarch64", "--bundle isn't for ARM"
    print(f"arm: build {manifest['build']}, {manifest['commit']}", flush=True)
    with TemporaryDirectory(prefix="wordperch-arm-") as folder:
        with SmallMachine("debian", image("debian", args.images), args.qemu, Path(folder)) as machine:
            machine.send(args.bundle, "one.tar")
            machine.send(ORCHARD.parents[1] / "pdf/text.pdf", "text.pdf")
            machine.run("cat > sql.py", stdin=SQL)
            try:
                check(machine, Wordperch(machine), manifest["build"], args.emulator)
            except BaseException:
                print(machine.run(f"cat progress.txt; journalctl --user --no-pager | tail -60; cat {FOLDER}/operation.json",
                                  expected=None))
                raise
    print("arm: passed, on an emulated processor", flush=True)


if __name__ == "__main__":
    main()
