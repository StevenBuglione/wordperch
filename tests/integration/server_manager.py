"""Install, update, go back and uninstall WordPerch on clean Debian, Ubuntu and Fedora machines without Nix (#343).

    python3 tests/integration/server_manager.py --bundle BUNDLE --newer BUNDLE [--podman FOLDER] [--system NAME]...

Each system is its distribution's own cloud image, checked against the digest below, in a virtual machine that has no
way to the internet. The person in it has no administrator rights. --bundle is a bundle from tools/release/bundle.
--newer is one with a higher build number and at least one more database migration, such as the next release; without one,
build it from a scratch copy of the source with an extra file in crates/store/migrations. Its build number is at least
two higher. The broken versions are made from it here.

It needs /dev/kvm, a QEMU in /nix/store (from `nix shell nixpkgs#qemu`, or --qemu), ssh and zstd, and removes the machines
it makes. Where only administrators may use /dev/kvm, QEMU runs in Docker. The images and the bundles made from the two
stay in --images for the next run. Nothing is installed on the computer that runs it.

The systems run side by side with the same bundles, each in a process of its own. After a failure, repeat only what
failed: name the system with --system and the part with one of the options below.

--address-only runs just the part about the secure address, and needs no --newer. --requests-only runs just the
updates asked for in the app. It can do without --newer, and then never changes the database. --nights-only runs just
the updates at night and the people who may not ask for one, on a clock it moves. Both sign their bundles with a key
of their own, so they need openssl, as a whole run does. --journey-only runs one server's whole life from setup to
uninstall, with one person's reading kept through all of it. --releases-only installs with the one-line command from a
page of releases inside the machine, updates from it and reads everything that was sent (#347). It never uses --newer.
--programs-only reads without a working AI sandbox, and keeps a stand-in program's sign-in through an update, a power cut
and going back (#307). It takes Podman and the program from Nix, and any newer bundle.
--trip-only takes one server to the newer version, back and to it again, and looks at everything two people have after
each step. It takes five minutes, needs no browser and takes any two bundles from build 292 on. Debian and Ubuntu only.
--household-only updates a server from a checkout with tools/release/household, with a stand-in for the Mac and the phone.
--television OLD.apk NEW.apk pairs an Android TV emulator and updates it and the server separately, with keys made here.
--contacts-only records every name a server looks up and every host it contacts from set-up to removal (#342). It never
uses --newer. With --internet its machine reaches the internet, but no other computer at home.

The images have no Podman. --podman names one in /nix/store to copy into the machine once WordPerch is installed, so the
rest of the run also shows that AI sign-ins survive and that doctor finds the sandbox.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import shlex
import shutil
import socket
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
import time
import traceback
from uuid import uuid4

import server_contacts
import server_doctor
import server_household
import server_journey
import server_mixed
import server_nights
import server_programs
import server_releases
import server_requests
import server_secure
import server_setup
import server_television
import server_trip

IMAGES = {
    "debian": ("https://cloud.debian.org/images/cloud/bookworm/20261217-2695/"
               "debian-12-genericcloud-amd64-20261217-2695.qcow2", "sha512",
               "13fdbdd402156a8ba32e985c5fdf25288d6be4e0adb24a99ae3201335d0ccc96"
               "0cdb484dcb9378ed7706cf56f3294bba74a4e81e2def278f3e7881abbd16d368"),
    "ubuntu": ("https://cloud-images.ubuntu.com/noble/20261215/noble-server-cloudimg-amd64.img", "sha256",
               "8b30889c4dd7210ebb9a875fb57ea0a678064afcbeea2c73fc921352dacf8757"),
    "fedora": ("https://dl.fedoraproject.org/pub/fedora/linux/releases/45/Cloud/x86_64/images/"
               "Fedora-Cloud-Base-Generic-45-1.4.x86_64.qcow2", "sha256",
               "50bdc5e70f6a24f540932d15411c1c6ae9fcfa40fb990d876d83c5cc823b2ad0"),
}
# The container only holds QEMU, which comes from /nix/store. Any small Linux image does.
HOLDER = "alpine@sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f"
STEPS = ["check", "unpack", "rehearse", "stop", "backup", "switch", "start", "ready", "keep"]
ORCHARD = Path(__file__).resolve().parents[1] / "fixtures/ebooks/orchard.epub"
FOLDER = "/home/ada/.local/share/wordperch"
# Stands in for an AI sign-in, which the server keeps in the person's own Podman volumes.
VOLUME = "wordperch-test-sign-in"
MOUNTED = f"$(podman volume inspect -f '{{{{.Mountpoint}}}}' {VOLUME})"
SEED = """
INSERT INTO library_connection(id, base_url) VALUES('source', 'https://library.invalid');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
    VALUES('ada', 'source', 1, 'Ada', x'01', 1);
INSERT INTO library_series(id) VALUES('book-lantern');
INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('edition', 'book-lantern',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855', 'v1');
INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision, saved_at)
    VALUES('ada', 'edition', 'c1.xhtml', 40, 1, 1772366300);
"""
SQL = """
import json, sqlite3, sys
db = sqlite3.connect(sys.argv[1], timeout=20)
text = sys.stdin.read()
if text.lstrip().upper().startswith("SELECT"):
    print(json.dumps(db.execute(text).fetchall()))
else:
    db.executescript(text)
"""
NEVER_STARTS = "#!/bin/sh\necho 'this build is broken' >&2\nexit 1\n"
# The server changes the database before it listens, so an address it can't have stops it just after that.
STOPS_ON_REAL_DATA = """#!/bin/sh
if [ $# -eq 0 ] && [ "$WORDPERCH_REHEARSAL" != 1 ]; then export WORDPERCH_BIND_ADDRESS=192.0.2.1; fi
exec "${0%/*}/wordperch-real" "$@"
"""


def call(*args, **options):
    return subprocess.run([str(arg) for arg in args], check=True, text=True, capture_output=True, **options).stdout


def image(system, folder):
    url, algorithm, digest = IMAGES[system]
    file = folder / url.rsplit("/", 1)[1]
    if not file.exists():
        partial = file.with_suffix(".partial")
        call("curl", "-fsSL", "--retry", "3", "-o", partial, url)
        partial.rename(file)
    with file.open("rb") as held:
        found = hashlib.file_digest(held, algorithm).hexdigest()
    assert found == digest, f"{file.name} isn't the image this test names"
    return file


class Machine:
    def __init__(self, system, base, qemu, work, record=False, internet=False):
        self.system, self.qemu, self.work, self.internet = system, qemu, work, internet
        self.heard = work / "heard.pcap" if record else None
        self.name = f"wordperch-343-{system}-{uuid4().hex[:8]}"
        self.key = work / "ssh-key"
        call("ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "wordperch-test", "-f", self.key)
        call(qemu / "bin/qemu-img", "create", "-q", "-f", "qcow2", "-b", base, "-F", "qcow2", work / "disk.qcow2", "16G")
        seed = work / "seed"
        seed.mkdir()
        public = self.key.with_suffix(".pub").read_text().strip()
        person = {"name": "ada", "lock_passwd": True, "shell": "/bin/bash", "ssh_authorized_keys": [public]}
        root = {"name": "root", "lock_passwd": True, "ssh_authorized_keys": [public]}
        config = {"users": [person, root], "disable_root": False, "ssh_pwauth": False, "package_update": False}
        (seed / "user-data").write_text("#cloud-config\n" + json.dumps(config))
        (seed / "meta-data").write_text(json.dumps({"instance-id": self.name, "local-hostname": "reading-room"}))
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            self.port = free.getsockname()[1]

    def __enter__(self):
        # The guest has no route out, so ssh has to arrive from this computer's own loopback address.
        self.begin(
             self.qemu / "bin/qemu-system-x86_64", "-machine", "q35,accel=kvm", "-cpu", "host", "-smp", "4", "-m", "4096",
             "-nographic", "-serial", f"file:{self.work}/console.log",
             "-monitor", f"unix:{self.work}/monitor,server=on,wait=off",
             "-drive", f"file={self.work}/disk.qcow2,if=none,id=disk,cache=writeback",
             "-device", "virtio-blk-pci,drive=disk,bootindex=1",
             "-blockdev", f"driver=vvfat,node-name=seed,dir={self.work}/seed,label=cidata,read-only=on",
             "-device", "virtio-blk-pci,drive=seed",
             "-netdev", f"user,id=net,{'ipv6=off' if self.internet else 'restrict=on'},hostfwd=tcp:127.0.0.1:{self.port}-:22",
             "-device", "virtio-net-pci,netdev=net", "-device", "virtio-rng-pci",
             *(("-object", f"filter-dump,id=heard,netdev=net,file={self.heard}") if self.heard else ()))
        try:
            self.wait()
            self.run("cloud-init status --wait || true", user="root", timeout=300)
        except BaseException:
            self.__exit__()
            raise
        return self

    def begin(self, *command):
        self.process = None
        if os.access("/dev/kvm", os.R_OK | os.W_OK):
            self.process = subprocess.Popen([str(part) for part in command], stdin=subprocess.DEVNULL)
            return
        call("docker", "run", "-d", "--name", self.name, "--label", "wordperch-343", "--device", "/dev/kvm",
             "--user", f"{os.getuid()}:{os.getgid()}", "--group-add", os.stat("/dev/kvm").st_gid, "--network", "host",
             "-v", "/nix/store:/nix/store:ro", "-v", f"{self.work}:{self.work}",
             "-v", f"{self.base_folder()}:{self.base_folder()}:ro", HOLDER, *command)

    def base_folder(self):
        info = json.loads(call(self.qemu / "bin/qemu-img", "info", "--output=json", self.work / "disk.qcow2"))
        return Path(info["full-backing-filename"]).parent

    def __exit__(self, *_):
        if self.process:
            self.process.kill()
            self.process.wait()
        else:
            subprocess.run(["docker", "rm", "-f", self.name], capture_output=True, check=False)

    def ssh(self, user):
        return ["ssh", "-F", "/dev/null", "-q", "-i", str(self.key), "-p", str(self.port),
                "-o", "StrictHostKeyChecking=no", "-o", f"UserKnownHostsFile={self.work}/known", "-o", "BatchMode=yes",
                "-o", "ConnectTimeout=5", "-o", "ServerAliveInterval=5", "-o", "ServerAliveCountMax=3", f"{user}@127.0.0.1"]

    def run(self, command, user="ada", expected=0, stdin=None, timeout=180):
        done = subprocess.run([*self.ssh(user), command], text=True, input=stdin, capture_output=True, timeout=timeout,
                              check=False)
        assert expected is None or done.returncode == expected, \
            f"{self.system}: {command} ended {done.returncode}\n{done.stdout[-3000:]}\n{done.stderr[-3000:]}"
        return done.stdout

    def send(self, file, name):
        with file.open("rb") as held:
            subprocess.run([*self.ssh("ada"), f"cat > {shlex.quote(name)}"], stdin=held, check=True, timeout=300)

    def add_podman(self, folder):
        """Copies this Podman and all it needs, as an administrator would add it with the system's package manager."""
        paths = call("nix-store", "-qR", folder).split()
        packed = subprocess.Popen(["tar", "-cf", "-", *paths], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        subprocess.run([*self.ssh("root"), "tar -C / -xf -"], stdin=packed.stdout, check=True, timeout=600)
        assert packed.wait() == 0
        # Cloud images have no newuidmap. Without extra user IDs Podman uses the person's own and doesn't ask for it.
        # Ubuntu lets only programs with an AppArmor profile make user namespaces. Its own Podman package has this one.
        profile = f"abi <abi/4.0>,\ninclude <tunables/global>\nprofile podman-test {folder}/bin/*podman* flags=(unconfined) {{\n  userns,\n}}\n"
        self.run("if [ -e /proc/sys/kernel/apparmor_restrict_unprivileged_userns ]; then cat > /etc/apparmor.d/podman-test && "
                 "apparmor_parser -r /etc/apparmor.d/podman-test; fi", user="root", stdin=profile)
        self.run(f"ln -s {folder}/bin/podman /usr/local/bin/podman && sed -i /^ada:/d /etc/subuid /etc/subgid && sync",
                 user="root")

    def wait(self, seconds=240):
        deadline = time.monotonic() + seconds
        while subprocess.run([*self.ssh("ada"), "true"], capture_output=True, check=False).returncode:
            assert time.monotonic() < deadline, f"{self.system} didn't start:\n{self.console()}"
            time.sleep(1)

    def console(self):
        log = self.work / "console.log"
        return log.read_text(errors="replace")[-3000:] if log.exists() else ""

    def cut_power(self):
        """The computer resets at once: nothing it hadn't written to its disk is left."""
        with socket.socket(socket.AF_UNIX) as monitor:
            monitor.connect(str(self.work / "monitor"))
            monitor.recv(4096)
            monitor.sendall(b"system_reset\n")
            time.sleep(.5)
        self.wait()


class Wordperch:
    def __init__(self, machine):
        self.machine = machine
        self.command = "~/.local/bin/wordperch"
        self.has_podman = machine.run("command -v podman || true").strip() != ""
        self.key = None
        self.port = 8785

    def ask(self, words, expected=0, timeout=400):
        text = self.machine.run(f"{self.command} {words} --json 2>progress.txt", expected=expected, timeout=timeout)
        (line,) = text.splitlines()
        answer = json.loads(line)
        assert expected is None or answer["ok"] == (expected == 0), answer
        return answer["result"] if answer["ok"] else answer["problem"]

    def status(self):
        return self.ask("status")

    def sql(self, text):
        out = self.machine.run(f"python3 sql.py {FOLDER}/data/state/wordperch.sqlite3", stdin=text)
        return json.loads(out) if out.strip() else None

    def place(self):
        return self.sql("SELECT utf16_offset FROM reading_checkpoint")[0][0]

    def read_on(self, place):
        self.sql(f"UPDATE reading_checkpoint SET utf16_offset={place}, revision=revision+1, saved_at=saved_at+10")

    def is_signed_in(self):
        shown = self.machine.run("curl -s -o /dev/null -w '%{http_code}' -b cookies "
                                 f"http://127.0.0.1:{self.port}/api/v2/admin/jobs")
        return shown.strip() == "200"

    def volume_key(self):
        return self.machine.run(f"sha256sum {FOLDER}/data/state/agent-volume.key") if self.has_podman else None

    def healthy(self, build, place):
        status = self.status()
        assert (status["ready"], status["release"]["build"]) == (True, build), status
        assert self.place() == place
        assert self.is_signed_in(), "the owner has to sign in again"
        assert self.machine.run(f"cat {FOLDER}/data/plugins/clock.wasm") == "clock"
        assert self.volume_key() == self.key, "the AI sign-ins' volumes would no longer be found"
        assert not self.has_podman or self.machine.run(f"cat {MOUNTED}/account") == "signed-in"
        return status

    def settle(self, seconds=300):
        """Waits, as a person would, for whatever was interrupted to finish by itself."""
        deadline = time.monotonic() + seconds
        while True:
            status = self.status()
            operation = status["operation"]
            if (operation is None or operation["finished"]) and status["ready"]:
                return status
            assert time.monotonic() < deadline, status
            time.sleep(.5)


def repack(source, work, store, name, number, change=None, commit=None):
    """A bundle with the same files, another build number and, for a broken version, `change` made to them."""
    with source.open("rb") as held:
        made_from = hashlib.file_digest(held, "sha256").hexdigest() + str(number) + (change or "") + (commit or "")
    output = store / f"{name}-{hashlib.sha256(made_from.encode()).hexdigest()[:16]}.tar"
    if output.exists():
        return output
    folder = work / name
    folder.mkdir()
    with tarfile.open(source) as bundle:
        bundle.extractall(folder, filter="data")
    manifest = json.loads((folder / "manifest.json").read_text())
    tree = folder / "tree"
    tree.mkdir()
    subprocess.run(["tar", "--zstd", "-xf", folder / "files.tar.zst", "-C", tree], check=True)
    if change:
        program = tree / "bin/wordperch"
        program.rename(tree / "bin/wordperch-real")
        program.write_text(change)
        program.chmod(0o755)
    call(folder / "wordperch", "bundle", "pack", "--tree", tree, "--manager", folder / "wordperch", "--build", number,
         "--commit", commit or manifest["commit"], "--processor", manifest["processor"], "--glibc", manifest["glibc"],
         "--output", output)
    shutil.rmtree(folder)
    return output


def damaged(source, work):
    size = source.stat().st_size
    tampered, short, other = (work / f"{name}.tar" for name in ("tampered", "short", "arm"))
    data = bytearray(source.read_bytes())
    short.write_bytes(data[:size // 2])
    other.write_bytes(data.replace(b'"processor": "x86_64"', b'"processor": "armv7l"', 1))
    data[size // 2] ^= 1
    tampered.write_bytes(data)
    return {"tampered": (tampered, "bundle_damaged"), "short": (short, "bundle_damaged"),
            "arm": (other, "bundle_for_another_computer")}


def bundles(args, work):
    build = json.loads(subprocess.run(["tar", "-xOf", args.bundle, "manifest.json"], check=True, capture_output=True).stdout)
    if args.address_only:
        first = build["build"]
        return {"one": (args.bundle, first), "two": (repack(args.bundle, work, args.images, "two", first + 1), first + 1)}, {}
    if (args.requests_only or args.nights_only or args.releases_only or args.contacts_only) and not args.newer:
        first = build["build"]
        steps = (("two", 1, None), ("three", 2, None), ("broken", 3, NEVER_STARTS))
        return {"one": (args.bundle, first), **{
            name: (repack(args.bundle, work, args.images, name, first + more, change), first + more)
            for name, more, change in steps}}, {}
    newer = json.loads(subprocess.run(["tar", "-xOf", args.newer, "manifest.json"], check=True, capture_output=True).stdout)
    first, last = build["build"], newer["build"]
    assert last > first, "--newer isn't newer enough"
    if args.household_only:
        args.tree, args.commits = server_household.releases(Path(__file__).resolve().parents[2], work)
        planned = (("one", args.bundle, first, None), ("three", args.newer, last, None), ("next", args.newer, last + 1, None),
                   ("breaks", args.newer, last + 2, STOPS_ON_REAL_DATA), ("killed", args.newer, last + 3, None),
                   ("cut", args.newer, last + 4, None), ("expired", args.newer, last + 5, None))
        with ThreadPoolExecutor(3) as packing:
            made = [(name, number, packing.submit(repack, source, work, args.images, name, number, change, args.commits[name]))
                    for name, source, number, change in planned]
        return {name: (bundle.result(), number) for name, number, bundle in made}, {}
    if args.mixed_only or args.television:
        return {"one": (args.bundle, first), "three": (args.newer, last)}, {}
    if args.programs_only or args.trip_only:
        args.newer_database = newer["database"]["newest"] > build["database"]["newest"]
        return {"one": (args.bundle, first), "three": (args.newer, last)}, {}
    assert newer["database"]["newest"] > build["database"]["newest"] and last > first + 1, "--newer isn't newer enough"
    made = {
        "one": (args.bundle, first),
        "two": (repack(args.bundle, work, args.images, "two", first + 1), first + 1),
        "three": (args.newer, last),
        "broken": (repack(args.newer, work, args.images, "broken", last + 1, NEVER_STARTS), last + 1),
        "breaks": (repack(args.newer, work, args.images, "breaks", last + 2, STOPS_ON_REAL_DATA), last + 2),
    }
    if args.journey_only:
        made["stuck"] = (repack(args.newer, work, args.images, "stuck", last + 3, server_journey.NEVER_READY), last + 3)
    return made, damaged(args.bundle, work)


@contextmanager
def told(system, words):
    start = time.monotonic()
    yield
    print(f"{system}: {words} ({time.monotonic() - start:.0f} s)", flush=True)


def installs(machine, wp, files, bad):
    run = machine.run
    run("test ! -e /nix && ! sudo -n true 2>/dev/null")
    run("tar -xf one.tar wordperch && test -x wordperch")
    wp.command = "./wordperch"
    assert wp.status()["installed"] is False
    for name, (_, code) in bad.items():
        problem = wp.ask(f"install --file {name}.tar --unsigned", expected=3)
        assert problem["code"] == code, problem
    assert wp.ask("install --file one.tar", expected=3)["code"] == "bundle_unsigned"
    assert wp.ask("install --file one.tar --unsigned --dry-run")["outcome"] == "planned"
    run("test ! -e ~/.local/share/wordperch && test ! -e ~/.config/systemd/user/wordperch.service")
    change = wp.ask("install --file one.tar --unsigned")
    assert change["outcome"] == "installed", change
    wp.command = "~/.local/bin/wordperch"
    run("rm wordperch")
    assert wp.ask("install --file one.tar --unsigned")["outcome"] == "alreadyInstalled"
    release = json.loads(run("curl -sf http://127.0.0.1:8785/api/v2/release"))
    assert (release["build"], release["localBuild"]) == (files["one"][1], True), release
    assert "flutter" in run("curl -sf http://127.0.0.1:8785/reader/")
    pdf = '{"protocol":1,"job":{"kind":"pdf-read","path":"/home/ada/text.pdf"}}'
    assert "The Tide Clock" in run(f"{FOLDER}/current/bin/wordperch-content-helper", stdin=pdf + "\n")


def signs_in(machine, wp, podman):
    if podman:
        machine.add_podman(podman)
        wp.has_podman = True
        # The server makes the key of the AI sign-ins' volumes the first time it starts with Podman there.
        wp.ask("stop")
        wp.ask("start")
    if wp.has_podman:
        machine.run(f"for i in $(seq 60); do [ -s {FOLDER}/data/state/agent-volume.key ] && exit 0; sleep 1; done; exit 1")
    code = machine.run("~/.local/bin/wordperch admin claim").strip().splitlines()[-1]
    address = f"http://127.0.0.1:{wp.port}"
    machine.run(f"umask 077; curl -sf -c cookies -H 'Content-Type: application/json' -H 'Origin: {address}' "
                f"-d @- {address}/api/v2/setup/claim", stdin=json.dumps({"code": code, "name": "Ada"}))
    wp.sql(SEED)
    # This test's own files have to reach the disk before it cuts the power.
    if wp.has_podman:
        machine.run(f"podman volume create --ignore {VOLUME} >/dev/null && printf signed-in > {MOUNTED}/account")
    machine.run(f"printf clock > {FOLDER}/data/plugins/clock.wasm && sync")
    wp.key = wp.volume_key()


def starts_with_computer(machine, wp):
    """Some systems keep this for an administrator. The manager then has to say so and give the command."""
    status = wp.status()
    if status["startsWithComputer"]:
        return
    (fix,) = [note["fix"] for note in status["notes"] if note["needsPerson"]]
    why = machine.run("loginctl --no-ask-password enable-linger 2>&1; true").strip()
    print(f"{machine.system}: an administrator has to run {fix}, because: {why}", flush=True)
    machine.run(fix.replace("sudo ", "").replace("$USER", "ada") + " && sync", user="root")
    assert wp.status()["startsWithComputer"]


def refusals(machine, wp, files, bad):
    held = f"cd {FOLDER} && find . -type f ! -name '*sqlite3*' ! -name lock -exec sha256sum {{}} + | sort"
    before = machine.run(held)
    for name, (_, code) in bad.items():
        problem = wp.ask(f"update --file {name}.tar --unsigned", expected=3)
        assert problem["code"] == code, problem
    assert machine.run(held) == before, "a refused bundle changed something"
    wp.healthy(files["one"][1], 40)


def broken_versions(machine, wp, build):
    process = "systemctl --user show -p MainPID --value wordperch.service"
    before = machine.run(process)
    problem = wp.ask("update --file broken.tar --unsigned", expected=6)
    assert problem["code"] == "rehearsal_failed", problem
    assert machine.run(process) == before, "the server stopped for a version that never worked"
    wp.healthy(build, 40)
    problem = wp.ask("update --file breaks.tar --unsigned", expected=6)
    assert problem["code"] == "update_went_back" and problem["details"]["running"]["build"] == build, problem
    wp.healthy(build, 40)


def goes_back(machine, wp, files):
    wp.read_on(900)
    kept = wp.ask("rollback")["kept"]
    assert kept["brought"] >= 1 and not kept["leftOut"] and not kept["addBack"], kept
    wp.healthy(files["two"][1], 900)
    machine.run(f"~/.local/bin/wordperch backup import-writes {shlex.quote(kept['file'])}")
    assert wp.place() == 900
    wp.read_on(40)


def interrupted(machine, wp, files, cut):
    """Interrupts one update at each step, the way `cut` does it, and lets the computer finish by itself."""
    seen = []
    for step in STEPS:
        wait = (f"until grep -Eq '\"step\": ?\"{step}\"' {FOLDER}/operation.json; do "
                f"grep -Eq '\"finished\": ?true' {FOLDER}/operation.json && test -e begun && exit 9; "
                f"grep -Eq '\"finished\": ?false' {FOLDER}/operation.json && touch begun; sleep .002; done")
        machine.run("rm -f begun; systemd-run --user --quiet --collect --unit=ask-update "
                    f"{wp.command.replace('~', '/home/ada')} update --file /home/ada/three.tar --unsigned")
        caught = subprocess.run([*machine.ssh("ada"), f"{wait}; {cut}"], capture_output=True, timeout=300, check=False)
        if cut == "true" and caught.returncode == 0:
            machine.cut_power()
        if caught.returncode != 9:
            seen.append(step)
        status = wp.settle()
        machine.run("systemctl --user stop ask-update.service 2>/dev/null || true")
        build = status["release"]["build"]
        assert build in (files["two"][1], files["three"][1]), status
        wp.healthy(build, 40)
        if build == files["three"][1]:
            wp.ask("rollback")
            wp.healthy(files["two"][1], 40)
    return seen


def uninstalls(machine, wp, files):
    assert wp.ask("uninstall --delete-data", expected=4)["code"] == "confirmation_needed"
    assert wp.ask("uninstall")["outcome"] == "uninstalled"
    machine.run(f"test ! -e ~/.local/bin/wordperch && test ! -e {FOLDER}/releases && test -s {FOLDER}/data/key.tink")
    machine.run("! systemctl --user is-active wordperch.service && ! curl -sf http://127.0.0.1:8785/health/ready")
    machine.run("tar -xf two.tar wordperch")
    wp.command = "./wordperch"
    assert wp.ask("install --file two.tar --unsigned")["outcome"] == "installed"
    wp.healthy(files["two"][1], 40)
    assert wp.ask("uninstall --delete-data --confirm wordperch")["outcome"] == "uninstalled"
    machine.run(f"test ! -e {FOLDER} && test ! -e ~/.config/systemd/user/wordperch.service")


def check(system, args, files, bad):
    with TemporaryDirectory(prefix=f"wordperch-343-{system}-", dir=args.work) as folder:
        with told(system, "the machine started"):
            machine = Machine(system, image(system, args.images), args.qemu, Path(folder), args.contacts_only, args.internet).__enter__()
        try:
            wp = Wordperch(machine)
            for name, (file, _) in {**files, **bad}.items() if not args.household_only else [("one", files["one"])]:
                machine.send(Path(file), f"{name}.tar")
            machine.send(Path(__file__).resolve().parents[1] / "fixtures/pdf/text.pdf", "text.pdf")
            machine.run("cat > sql.py", stdin=SQL)
            print(f"{system}:", machine.run("uname -r; ldd --version | head -1").replace("\n", " "), flush=True)
            if args.address_only:
                with told(system, "kept working with a secure address that never came"):
                    server_secure.check(machine, wp)
                return
            if args.journey_only:
                with told(system, "went from setup to uninstall with one person's reading"):
                    server_journey.check(machine, wp, files, ORCHARD)
                return
            if args.mixed_only:
                with told(system, "worked with an older and a newer app, and with a full disk or no network"):
                    server_mixed.check(machine, wp, files, ORCHARD, Path(folder))
                return
            if args.trip_only:
                with told(system, "went to the newer version, back and to it again with everything in place"):
                    server_trip.check(machine, wp, files, ORCHARD, args.newer_database, Path(folder))
                return
            if args.television:
                with told(system, "kept a television paired while it and the server had different versions"):
                    server_television.check(machine, wp, files, ORCHARD, Path(folder), *args.television)
                return
            if args.household_only:
                begun = lambda: (signs_in(machine, wp, None), starts_with_computer(machine, wp))
                with told(system, "updated a household from its own checkout, with a phone"):
                    server_household.check(machine, wp, files, args.commits, args.tree, told, begun)
                return
            if args.programs_only:
                with told(system, "read without a sandbox, and kept an AI sign-in through an update, a power cut and going back"):
                    server_programs.check(machine, wp, files, ORCHARD, args.newer_database)
                return
            if args.nights_only:
                with told(system, "updated at night, waited for a reader and refused who may not ask"):
                    machine.run("loginctl enable-linger ada", user="root")
                    server_nights.check(machine, wp, files, ORCHARD)
                return
            if args.contacts_only:
                if args.internet:
                    machine.run("for one in 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 169.254.0.0/16 100.64.0.0/10; do "
                                "ip route add unreachable $one; done", user="root")
                with told(system, "contacted no service run by the project, from set-up to removal"):
                    server_contacts.check(machine, wp, files, ORCHARD)
                return
            if args.releases_only:
                with told(system, "installed and updated from a page of releases, and refused what it should"):
                    machine.run("loginctl enable-linger ada", user="root")
                    server_releases.check(machine, wp, files, lambda: signs_in(machine, wp, args.podman))
                return
            if args.requests_only:
                with told(system, "updated, went back and refused forged requests from the app"):
                    machine.run("loginctl enable-linger ada", user="root")
                    server_requests.check(machine, wp, files, lambda: signs_in(machine, wp, args.podman), bool(args.newer))
                return
            one, two, three = (files[name][1] for name in ("one", "two", "three"))
            with told(system, "installed without administrator rights or Nix"):
                installs(machine, wp, files, bad)
            signs_in(machine, wp, args.podman)
            with told(system, "damaged, short and foreign bundles refused"):
                refusals(machine, wp, files, bad)
            with told(system, "started by itself after the power was cut"):
                starts_with_computer(machine, wp)
                wp.healthy(one, 40)
                machine.cut_power()
                wp.settle()
                wp.healthy(one, 40)
            with told(system, "updated"):
                wp.ask("update --file two.tar --unsigned")
                wp.healthy(two, 40)
                assert wp.ask("update --file one.tar --unsigned", expected=3)["code"] == "bundle_older"
            with told(system, "doctor found and mended what was broken"):
                server_doctor.check(machine, wp, two)
                wp.healthy(two, 40)
            with told(system, "went back with the same database and forward again"):
                wp.ask("rollback")
                wp.healthy(one, 40)
                wp.ask("update --file two.tar --unsigned")
            with told(system, "broken versions went back by themselves"):
                broken_versions(machine, wp, two)
            with told(system, "changed the database, went back and kept the new writes"):
                wp.ask("update --file three.tar --unsigned")
                wp.healthy(three, 40)
                goes_back(machine, wp, files)
            kill = "systemctl --user kill -s KILL wordperch-update.service"
            for words, cut in (("the updater killed", kill), ("the power cut", "true")):
                with told(system, f"finished or undid an update with {words}"):
                    print(f"{system}: at", *interrupted(machine, wp, files, cut), flush=True)
            if wp.has_podman:
                print(f"{system}: a Podman volume survived all of it", flush=True)
            with told(system, "uninstalled, installed again on the same data, and removed it all"):
                uninstalls(machine, wp, files)
            with told(system, "updated, went back and refused forged requests from the app"):
                server_requests.check(machine, wp, files, lambda: signs_in(machine, wp, None))
            with told(system, "installed and updated from a page of releases, and refused what it should"):
                server_releases.check(machine, wp, files, lambda: signs_in(machine, wp, None))
            if "\n  setup " in machine.run("tar -xf one.tar wordperch && ./wordperch --help"):
                with told(system, "set up from nothing, with a person's part done over the web"):
                    server_setup.check(machine, wp, ORCHARD)
                with told(system, "kept working with a secure address that never came"):
                    server_secure.check(machine, wp)
        except BaseException:
            print(subprocess.run([*machine.ssh("ada"), "cat progress.txt; journalctl --user --no-pager | tail -60; "
                                  f"cat {FOLDER}/operation.json"], capture_output=True, text=True, check=False).stdout)
            raise
        finally:
            machine.__exit__()


def side_by_side(systems):
    only = argparse.ArgumentParser(add_help=False)
    only.add_argument("--system", action="append")
    rest = only.parse_known_args()[1]
    runs = {system: subprocess.Popen([sys.executable, "-u", __file__, *rest, "--system", system]) for system in systems}
    try:
        return [system for system, run in runs.items() if run.wait()]
    finally:
        for run in runs.values():
            run.terminate()
        for run in runs.values():
            run.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bundle", type=lambda text: Path(text).resolve(), required=True)
    parser.add_argument("--newer", type=lambda text: Path(text).resolve())
    parser.add_argument("--address-only", action="store_true", help="check only the secure address")
    parser.add_argument("--requests-only", action="store_true", help="check only the updates asked for in the app")
    parser.add_argument("--releases-only", action="store_true", help="check only installing and updating from releases")
    parser.add_argument("--nights-only", action="store_true", help="check only updates at night and who may ask for one")
    parser.add_argument("--journey-only", action="store_true", help="check only one server's life from setup to uninstall")
    parser.add_argument("--programs-only", action="store_true", help="check only reading without a sandbox and AI sign-ins through an update")
    parser.add_argument("--mixed-only", action="store_true", help="check only apps and servers of two versions, a full disk and a lost network")
    parser.add_argument("--trip-only", action="store_true", help="check only one server going to the newer version, back and to it again")
    parser.add_argument("--television", nargs=2, type=lambda text: Path(text).resolve(), metavar=("OLD", "NEW"),
                        help="check only a paired television, with its packages for the two bundles")
    parser.add_argument("--household-only", action="store_true", help="check only tools/release/household, with a stand-in for its Mac and iPhone")
    parser.add_argument("--contacts-only", action="store_true", help="record every name looked up and host contacted, from set-up to removal")
    parser.add_argument("--internet", action="store_true", help="with --contacts-only, let the machine reach the internet")
    parser.add_argument("--qemu", type=Path, help="its folder in /nix/store, instead of the one on the PATH")
    parser.add_argument("--podman", type=Path, help="a Podman in /nix/store to copy into the machines")
    parser.add_argument("--images", type=lambda text: Path(text).resolve(), default=Path("target/machines").resolve())
    parser.add_argument("--work", type=Path, help="where to keep the machines' disks while they run")
    parser.add_argument("--system", action="append", choices=sorted(IMAGES))
    args = parser.parse_args()
    if not args.newer and not (args.address_only or args.requests_only or args.nights_only or args.releases_only or args.contacts_only):
        parser.error("--newer is needed")
    args.qemu = args.qemu or Path(shutil.which("qemu-system-x86_64")).resolve().parents[1]
    args.images.mkdir(parents=True, exist_ok=True)
    systems = list(dict.fromkeys(args.system or (server_trip.SYSTEMS if args.trip_only else IMAGES)))
    if args.trip_only and not set(systems) <= set(server_trip.SYSTEMS):
        parser.error("--trip-only runs on " + " and ".join(server_trip.SYSTEMS))
    if len(systems) > 1:
        if failed := side_by_side(systems):
            raise SystemExit("failed on " + ", ".join(failed))
        return
    system, = systems
    with TemporaryDirectory(prefix="wordperch-343-bundles-", dir=args.work) as folder:
        files, bad = bundles(args, Path(folder))
        try:
            check(system, args, files, bad)
            print(f"{system}: passed", flush=True)
        except (AssertionError, OSError, ValueError, subprocess.SubprocessError):
            traceback.print_exc()
            raise SystemExit(f"{system}: failed") from None


if __name__ == "__main__":
    main()
