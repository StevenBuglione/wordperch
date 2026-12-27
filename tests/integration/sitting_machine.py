"""Rehearse the throwaway computer of tools/dev/sitting-machine, from making it to deleting it, away from everything real.

    python3 tests/integration/sitting_machine.py --bundle BUNDLE [--image FILE] [--folder EMPTY_FOLDER]

It starts itself again in a network of its own that leads nowhere. There programs/address/rehearsal stands for Tailscale
and Let's Encrypt, and joins a phone and a TV. The machine is made by the real command, from the real
bundle, and runs the bundle's own programs unchanged. The rehearsal then

- installs a stand-in AI program (server_takeover_programs.py) and has it answer from its container
- connects the secure address, taps where the owner would, and reads WordPerch as the phone and the TV would
- cuts the power, turns the machine on again, and expects all of that to be back without a tap
- leaves the tailnet, deletes the machine and looks for anything left behind.

No real account, provider or address is part of it. It needs KVM, Nix, systemd and room for 20 GB.
"""
import argparse
from http.client import HTTPSConnection
import json
import os
from pathlib import Path
import socket
import ssl
import subprocess
import sys
from tempfile import TemporaryDirectory
import threading
import time
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/dev"))
from server_takeover_home import Site  # noqa: E402
from server_takeover_programs import NAME, Companion, build  # noqa: E402
from sitting_machine import machine as place  # noqa: E402
from sitting_machine.server import Server  # noqa: E402

TOOL = ROOT / "tools/dev/sitting-machine"
OUTSIDE = "198.51.100.10"
STANDINS = ("controlplane.tailscale.com", "login.tailscale.com", "acme-v02.api.letsencrypt.org", "derp.rehearsal.example")
RELEASE = "/home/ada/.local/share/wordperch/current"
DATA = "/home/ada/.local/share/wordperch/data"
DOORS = {"phone": 8443, "tv": 8444}
BIG = 40 << 20


def say(text):
    print(f"[{time.strftime('%H:%M:%S')}] {text}", flush=True)


def apart():
    """Goes on in a user and network namespace whose only other computer is the one the stand-ins answer for."""
    if os.environ.get("SITTING_REHEARSAL") == "apart":
        for line in ("link set lo up", f"addr add {OUTSIDE}/32 dev lo", "link add home type dummy", "addr add 203.0.113.20/24 dev home",
                     "link set home up", "route add default dev home"):
            subprocess.run(["ip", *line.split()], check=True)
        return
    os.environ["SITTING_REHEARSAL"] = "apart"
    os.execvp("unshare", ["unshare", "--user", "--map-root-user", "--net", sys.executable, *sys.argv])


class Device:
    """The owner's phone or TV: it knows only the server's name and trusts only certificates for it."""

    def __init__(self, name, address, trust):
        self.name, self.host, self.door = name, address.removeprefix("https://"), DOORS[name]
        self.trust = ssl.create_default_context(cafile=trust)
        self.cookies = {}

    def open(self):
        plain = socket.create_connection(("127.0.0.1", self.door), timeout=60)
        return self.trust.wrap_socket(plain, server_hostname=self.host)

    def ask(self, method, path, body=None, status=200, headers=None):
        line = HTTPSConnection(self.host, timeout=60)
        line.sock = self.open()
        try:
            line.request(method, path, None if body is None else json.dumps(body), {
                "Origin": f"https://{self.host}", "Content-Type": "application/json",
                "Cookie": "; ".join(f"{name}={value}" for name, value in self.cookies.items()), **(headers or {})})
            answer = line.getresponse()
            data = answer.read()
            assert answer.status == status, (self.name, method, path, answer.status, data[:300])
            for set_cookie in answer.headers.get_all("Set-Cookie") or []:
                assert "Secure" in set_cookie, "a sign-in over https has to stay on https"
                name, value = set_cookie.split(";", 1)[0].split("=", 1)
                self.cookies[name] = value
            return data
        finally:
            line.close()

    def reads(self):
        """What the reader loads first, and its largest file in one piece and in parts."""
        page = self.ask("GET", "/reader/")
        assert b"flutter" in page.lower(), page[:200]
        self.ask("GET", "/health/ready")
        whole = self.ask("GET", "/reader/main.dart.js")
        part = self.ask("GET", "/reader/main.dart.js", headers={"Range": "bytes=1000-1999"}, status=206) if self.ranges() else whole[1000:2000]
        assert part == whole[1000:2000]
        return len(whole)

    def ranges(self):
        line = HTTPSConnection(self.host, timeout=60)
        line.sock = self.open()
        line.request("GET", "/reader/main.dart.js", headers={"Range": "bytes=0-9"})
        status = line.getresponse().status
        line.close()
        return status == 206


class Rehearsal:
    def __init__(self, args, work):
        self.args, self.work, self.folder = args, work, args.folder or work / "sitting"
        self.world = None

    def tool(self, *words, expected=0):
        done = subprocess.run([TOOL, "--folder", self.folder, *words], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=False)
        assert done.returncode == expected, (words, done.returncode, done.stdout)
        return done.stdout

    @property
    def machine(self):
        return place.Sitting(self.folder, place.told(self.folder))

    @property
    def server(self):
        return Server(self.machine)

    def told(self):
        with urlopen("http://127.0.0.1:9000/", timeout=10) as answer:
            return json.load(answer)

    def begin(self):
        """The stand-ins, before the machine: its first question for a name already goes to them."""
        source = subprocess.run([ROOT / "tools/dev/rust-flake", "source"], check=True, capture_output=True, text=True).stdout.strip()
        program = subprocess.run(["nix", "build", "--no-link", "--print-out-paths", f"{source}#wordperch-address-rehearsal"],
                                 check=True, capture_output=True, text=True).stdout.strip()
        folder = self.work / "world"
        folder.mkdir()
        self.world = subprocess.Popen([f"{program}/bin/rehearsal", folder], stdout=(folder / "log").open("w"), stderr=subprocess.STDOUT)
        self.trust = folder / "trust.pem"
        deadline = time.monotonic() + 60
        while not self.trust.exists():
            assert self.world.poll() is None and time.monotonic() < deadline, (folder / "log").read_text()
            time.sleep(.1)

    def makes(self):
        began = time.monotonic()
        image = ["--image", self.args.image] if self.args.image else []
        said = self.tool("up", "--bundle", self.args.bundle, *image, "--network", str(os.getpid()), "--memory", "8", "--disk", "30")
        kept = self.folder / "private/sign-in.json"
        assert kept.stat().st_mode & 0o777 == 0o600 and self.folder.stat().st_mode & 0o777 == 0o700
        account = json.loads(kept.read_text())["accounts"]["owner"]
        assert account["username"] == "Alex" and account["password"] not in said
        assert self.tool("status").count("not connected yet") == 1
        self.tool("disconnect", expected=1)
        self.tool("up", "--bundle", self.args.bundle, expected=1)
        say(f"one command made the machine and installed build {self.machine.facts['build']} in {time.monotonic() - began:.0f} seconds")

    def trusts(self):
        """Has the machine believe the stand-ins. Its programs stay as they are in the bundle."""
        names = "".join(f"{OUTSIDE} {name}\n" for name in STANDINS)
        self.machine.run("cat >> /etc/hosts", user="root", stdin=names)
        self.machine.run(f"cat >> {RELEASE}/share/wordperch/ca-certificates.crt", stdin=self.trust.read_text())

    def program(self):
        """The owner installs a program into the machine's own engine, signs in and asks it something."""
        home = type("Home", (), {})()
        home.site, home.cookies = Site(self.machine, self.machine.facts["port"]), {}
        companion = Companion(type("Trial", (), {"home": home, "machine": self.machine})(), build(self.work))
        companion.server = companion.origin = self.server.origin
        companion.data = DATA
        account = self.server.accounts()["accounts"]["owner"]
        self.server.call("POST", "me/admin/open", {"password": account["password"]})
        # Until there is a library, a reader's sign-in opens nothing but their own page.
        self.server.call("POST", "admin/libraries", {"name": "Books", "provider": "managed", "location": "Books"})
        # The administrator signed in on the machine: a sign-in, and administration that is open for an hour.
        jar = self.machine.run("cat sitting-session").splitlines()
        rows = [line.removeprefix("#HttpOnly_").split("\t") for line in jar if line.count("\t") == 6]
        home.cookies["owner"] = home.cookies["ada"] = "; ".join(f"{row[5]}={row[6]}" for row in rows)
        self.companion = companion
        companion.installs()
        companion.signs_in("ada")
        companion.opens_thread()
        self.answers()

    def answers(self):
        found = self.companion.answers()
        assert found["signedInAs"].startswith("made-up sign-in") and found["CapEff"] == "0" * 16 and found["Seccomp"] == "2", found
        assert found["otherHost"] == "Forbidden" and "unreachable" in found["straightOut"], found
        say(f"{NAME}, a stand-in, answers from its container in the machine's own Podman")

    def connects(self):
        """The owner's evening: the command shows a link, they open it, and it shows the next one."""
        assert self.told()["server"] == "", "the server joined a tailnet before anybody asked"
        began = time.monotonic()
        asking = subprocess.Popen([TOOL, "--folder", self.folder, "connect"], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        said, links = "", []
        watchdog = threading.Timer(300, asking.kill)
        watchdog.start()
        for line in asking.stdout:
            said += line
            if (link := line.strip()).startswith("https://login.tailscale.com/"):
                links.append(link)
                assert self.told()["taps"] in (None, [one.split("/")[3] for one in links[:-1]]), "something was agreed without the owner"
                subprocess.run(["curl", "-sSf", "--cacert", self.trust, "--resolve", f"login.tailscale.com:443:{OUTSIDE}", link],
                               check=True, stdout=subprocess.DEVNULL)
        watchdog.cancel()
        assert asking.wait() == 0, said
        self.address = self.server.accounts()["phone"]
        assert self.address.startswith("https://shelf-") and self.address.endswith(".ts.net") and self.address in said, said
        assert self.told()["taps"] == ["auth", "f"], self.told()
        say(f"connected after {len(links)} taps and {time.monotonic() - began:.0f} seconds")

    def visits(self):
        """The same server from both devices: the reader, a sign-in, and a TV that the phone lets in."""
        phone, tv = (Device(name, self.address, self.trust) for name in DOORS)
        sizes = [device.reads() for device in (phone, tv)]
        account = self.server.accounts()["accounts"]["owner"]
        phone.ask("POST", "/api/v2/auth/wordperch", account)
        me = json.loads(phone.ask("GET", "/api/v2/me"))
        offer = json.loads(tv.ask("POST", "/api/v2/pairings", {"name": "Living room", "apiMajor": 2}, status=201))
        code = {"code": offer["code"]}
        found = json.loads(phone.ask("POST", "/api/v2/pairings/review", code))
        phone.ask("POST", f"/api/v2/pairings/{found['id']}/approve", code, status=204)
        tv.ask("POST", f"/api/v2/pairings/{offer['id']}/exchange", {"proof": offer["proof"]})
        tv.ask("GET", "/api/v2/display")
        # A paired TV waits for the phone in one long request, which has to survive the way through the tailnet.
        began = time.monotonic()
        tv.ask("GET", "/api/v2/display/commands?wait=15")
        assert time.monotonic() - began > 14
        asked = json.loads(phone.ask("POST", "/api/v2/me/admin/request", {}))
        assert "Allowed" in self.tool("approve") and "No device" in self.tool("approve")
        phone.ask("POST", "/api/v2/me/admin/request/finish", {"id": asked["id"], "deviceSecret": False})
        phone.ask("POST", "/api/v2/me/admin/open", {"password": account["password"]})
        assert json.loads(phone.ask("GET", "/api/v2/me/admin"))["open"]
        ways = self.told()["ways"]
        say(f"phone and TV read {sizes[0] >> 10} KB of the reader at the same https address; {me.get('name') or 'the owner'} signs in on "
            f"the phone, lets the TV in and opens administration; the ways were {ways}")

    def stays(self):
        """A power cut, and everything back without a tap."""
        subprocess.run(["systemctl", "--user", "kill", "--signal=KILL", self.machine.unit], check=True)
        deadline = time.monotonic() + 60
        while self.machine.runs():
            assert time.monotonic() < deadline
            time.sleep(.5)
        self.tool("run", "--", "true", expected=1)
        self.tool("start")
        taps = self.told()["taps"]
        deadline = time.monotonic() + 120
        while True:
            try:
                Device("phone", self.address, self.trust).reads()
                break
            except (OSError, AssertionError):
                assert time.monotonic() < deadline, "the address didn't come back"
                time.sleep(1)
        assert self.told()["taps"] == taps
        self.companion.trial.machine = self.machine
        self.companion.ready()
        self.answers()
        say("after a power cut the same address and the same program are back, without a tap")

    def leaves(self):
        said = self.tool("disconnect")
        assert "login.tailscale.com/admin/machines" in said and self.server.accounts()["phone"] is None
        self.tool("status")
        try:
            Device("phone", self.address, self.trust).ask("GET", "/health/ready")
        except OSError:
            pass
        else:
            raise AssertionError("the address still answers")
        say("disconnected: the address is gone, and only the list in the owner's account still names the server")

    def ends(self, before):
        machine = self.machine
        self.tool("down")
        assert not self.folder.exists()
        shown = subprocess.run(["systemctl", "--user", "list-units", "--all", "--plain", "--no-legend", f"{machine.unit}*"],
                               check=True, capture_output=True, text=True).stdout
        assert not shown, shown
        assert subprocess.run(["pgrep", "-f", str(self.folder)], capture_output=True, check=False).returncode == 1
        for port in (machine.facts["port"], machine.facts["ssh"]):
            with socket.socket() as probe:
                assert probe.connect_ex(("127.0.0.1", port)), f"something still answers on port {port}"
        assert ssh_folder() == before, "the person's own ssh folder changed"
        say("one command deleted it: no unit, process, port or file is left")

    def run(self):
        before = ssh_folder()
        self.begin()
        self.makes()
        self.trusts()
        self.program()
        self.connects()
        self.visits()
        self.stays()
        self.leaves()
        self.ends(before)


def ssh_folder():
    folder = Path.home() / ".ssh"
    return {path.name: path.stat().st_mtime_ns for path in folder.iterdir()} if folder.exists() else {}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bundle", type=Path, required=True)
    parser.add_argument("--image", type=Path)
    parser.add_argument("--folder", type=Path, help="keep the machine's files here instead of the temporary folder")
    args = parser.parse_args()
    apart()
    with TemporaryDirectory(prefix="sitting-rehearsal-") as work:
        rehearsal = Rehearsal(args, Path(work))
        try:
            rehearsal.run()
        finally:
            if rehearsal.world:
                rehearsal.world.kill()
            if rehearsal.folder.exists() and place.told(rehearsal.folder):
                print("\n".join(rehearsal.tool("down", "--leave-signed-in").splitlines()), file=sys.stderr)


if __name__ == "__main__":
    main()
