"""Records every name a machine looks up and every host it contacts, from set-up to removal (#342, criterion 4).

tests/integration/server_manager.py runs this with --contacts-only in each of its virtual machines. QEMU itself writes
down all that leaves the machine, so nothing inside can hide from it. A person sets a server up, reads, updates, goes
back, lets two nights pass and removes everything. None of it may contact a service run by the project. The one exception is
downloading a release the person asks for, which goes to GitHub, and is recorded apart.

Without --internet nothing leaves the machine: a name that is looked up shows, but not where its owner would send us
next. With --internet the machine reaches the internet, but no other computer at home.
"""
from collections import defaultdict
from pathlib import Path
import socket
import struct
import time

import server_journey
from server_nights import HOUR, LOOKS, night
from server_requests import FOLDER

# The machine's own network, which QEMU plays: itself, its way out and its name server.
INSIDE = ("10.0.2.", "127.", "0.0.0.0", "255.255.255.255", "224.", "239.")
# What the distributions ask for by themselves, with or without WordPerch.
SYSTEMS = ("debian.org", "ntp.org", "ubuntu.com", "snapcraft.io", "snapcraftcontent.com", "fedoraproject.org", "fedora.pool.ntp.org")
# Set-up looks for a Kavita at home under these two names.
AT_HOME = ("kavita", "kavita.local")
DOWNLOADS = ("github.com", "githubusercontent.com")
# Any valid key will do. Without one the manager refuses before it asks GitHub for a release.
KEY = Path(__file__).resolve().parents[1] / "fixtures/plugins/cosign/cosign.pub"
LOOKUP, MULTICAST = 53, (5353, 5355)


def name_in(packet, at=12):
    parts = []
    while at < len(packet) and (size := packet[at]) and size < 64:
        parts.append(packet[at + 1:at + 1 + size].decode("ascii", "replace"))
        at += size + 1
    return ".".join(parts).lower()


def server_named(hello):
    """The host a TLS or plain HTTP connection asks for, from the first bytes it sends."""
    if hello[:4] in (b"GET ", b"POST", b"HEAD", b"PUT "):
        return next((line[6:].decode().split(":")[0] for line in hello.split(b"\r\n") if line.lower().startswith(b"host: ")), None)
    if hello[:1] != b"\x16" or len(hello) < 44:
        return None
    try:
        at = 43
        at += 1 + hello[at]
        at += 2 + struct.unpack_from("!H", hello, at)[0]
        at += 1 + hello[at]
        end = at + 2 + struct.unpack_from("!H", hello, at)[0]
        at += 2
        while at + 4 <= min(end, len(hello)):
            kind, size = struct.unpack_from("!HH", hello, at)
            if kind == 0:
                return hello[at + 9:at + 4 + size].decode()
            at += 4 + size
    except (IndexError, struct.error):
        pass
    return None


class Record:
    """The file QEMU writes, read on from where the last step ended."""

    def __init__(self, file):
        self.file, self.at = file, 24

    def packets(self):
        with self.file.open("rb") as held:
            held.seek(self.at)
            while len(head := held.read(16)) == 16:
                size = struct.unpack("<I", head[8:12])[0]
                if len(packet := held.read(size)) < size:
                    return
                self.at = held.tell()
                yield packet

    def since(self):
        """The names looked up, and the hosts contacted as (address, port, the name asked for there)."""
        names, begun, sent = set(), {}, defaultdict(dict)
        for packet in self.packets():
            kind = struct.unpack_from("!H", packet, 12)[0]
            if kind == 0x0800:
                size = (packet[14] & 15) * 4
                protocol, whole = packet[23], struct.unpack_from("!H", packet, 16)[0]
                source, target = (socket.inet_ntoa(packet[at:at + 4]) for at in (26, 30))
                body = packet[14 + size:14 + whole]
            elif kind == 0x86DD:
                protocol, source, target = packet[20], *(socket.inet_ntop(socket.AF_INET6, packet[at:at + 16]) for at in (22, 38))
                body = packet[54:]
            else:
                continue
            if protocol not in (6, 17) or not source.startswith(("10.0.2.15", "f")):
                continue
            here, port = struct.unpack_from("!HH", body)
            if protocol == 17:
                if port == LOOKUP or port in MULTICAST:
                    if not body[10] & 0x80:
                        names.add(name_in(body[8:]))
                elif not target.startswith((*INSIDE, "ff")):
                    begun[here, target, port] = True
                continue
            number, flags, start = struct.unpack_from("!I", body, 4)[0], body[13], (body[12] >> 4) * 4
            flow = here, target, port
            if flags & 0x12 == 0x02:
                if port == LOOKUP:
                    continue
                begun[flow] = True
            if flow in begun and len(body) > start:
                sent[flow][number] = body[start:]
        hosts = {(target, port, server_named(b"".join(data for _, data in sorted(sent[here, target, port].items()))[:16384]))
                 for here, target, port in begun if not target.startswith(INSIDE)}
        return names - {""}, hosts


def under(name, owners):
    return any(name == owner or name.endswith("." + owner) for owner in owners)


def of_system(names, hosts):
    return {name for name in names if under(name, SYSTEMS)}, {host for host in hosts if host[1] == 123 or under(host[2] or "", SYSTEMS)}


class Listener:
    def __init__(self, machine):
        self.machine, self.record, self.all = machine, Record(machine.heard), []

    def step(self, words, allowed=()):
        names, hosts = self.record.since()
        own = of_system(names, hosts)
        names, hosts = names - own[0], hosts - own[1]
        shown = lambda items: ", ".join(sorted(items)) or "nothing"
        print(f"{self.machine.system}: {words}: looked up {shown(names)}; contacted "
              f"{shown(f'{name or address}:{port}' for address, port, name in hosts)}"
              + (f"; the system itself: {shown(own[0] | {f'{address}:{port}' for address, port, _ in own[1]})}" if any(own) else ""), flush=True)
        self.all.append((words, sorted(names), sorted(map(str, hosts))))
        wrong = {name for name in names if not under(name, allowed)}
        assert not wrong, f"{words} looked up {wrong}"
        wrong = {host for host in hosts if not under(host[2] or "", allowed)}
        assert not wrong, f"{words} contacted {wrong}"
        return names, hosts


def hears(machine, listener):
    """The recording works: a name nobody else would ask for shows up in it."""
    machine.run("getent hosts recorded.wordperch.example; curl -s -m 5 -o /dev/null http://192.0.2.7:8080/", expected=None)
    names, hosts = listener.record.since()
    assert "recorded.wordperch.example" in names, names
    assert any(address == "192.0.2.7" for address, _, _ in hosts), hosts


def check(machine, wp, files, book):
    machine.run("systemctl stop apt-daily.timer apt-daily-upgrade.timer dnf-makecache.timer snapd.service 2>/dev/null; true", user="root")
    machine.run("loginctl enable-linger ada", user="root")
    # QEMU offers a closed machine no way out. With one, an attempt to reach an address shows too, though nothing answers.
    machine.run("ip route show default | grep -q . || ip route add default via 10.0.2.2", user="root")
    listener = Listener(machine)
    hears(machine, listener)
    listener.step("before WordPerch")

    server_journey.begins(machine, wp, book)
    listener.step("set-up", AT_HOME)
    reader = server_journey.Reader(machine, wp)
    reader.reads_to(40)
    wp.ask("status")
    machine.run("~/.local/bin/wordperch doctor >/dev/null", expected=None)
    listener.step("reading, status and doctor")

    wp.ask("update --file two.tar --unsigned")
    listener.step("update")
    wp.ask("rollback")
    listener.step("going back")

    midnight = int(time.time()) // (24 * HOUR) * 24 * HOUR
    for day in (1, 2):
        night(machine, wp, midnight + day * 24 * HOUR)
        time.sleep(LOOKS)
        machine.run(f"date -u -s @{midnight + (day * 24 + 12) * HOUR} >/dev/null", user="root")
        time.sleep(LOOKS)
        listener.step(f"night {day} and the day after it")
    reader.finds(files["one"][1], 40, False)

    assert wp.ask("uninstall --delete-data --confirm wordperch")["outcome"] == "uninstalled"
    machine.run(f"test ! -e {FOLDER} && test ! -e ~/.local/bin/wordperch")
    time.sleep(5)
    listener.step("removal")

    machine.send(KEY, "key.pub")
    machine.run("tar -xf two.tar wordperch")
    text = machine.run("./wordperch install --key key.pub --json 2>&1", expected=None)
    names, hosts = listener.step("asking for the newest release", DOWNLOADS)
    assert "github.com" in names, text
    print(f"{machine.system}: GitHub was asked, and the answer was: {text.strip()[-300:]}", flush=True)
