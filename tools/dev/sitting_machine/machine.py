"""The folder, the virtual machine and its two units."""
from hashlib import sha256
import json
import os
from pathlib import Path
import secrets
import shlex
import shutil
import socket
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/integration"))
from server_manager import Machine, call  # noqa: E402

FACTS = "machine.json"
# The household's server, its older one and WordPerch Preview.
TAKEN = (8785, 18790, 9443)
SETTLES = 300
# The person's programs reach the internet, but no other computer at home, nothing on this one and nothing in a tailnet.
# UDP may go home, so that a phone on the same Wi-Fi finds the short way instead of a relay.
WALL = """flush ruleset
table inet sitting {
  chain out {
    type filter hook output priority 0; policy accept;
    oif lo accept
    ct state established,related accept
    ip daddr 10.0.2.3 meta l4proto { tcp, udp } th dport 53 accept
    ip daddr 10.0.2.0/24 udp dport { 67, 68 } accept
    ip daddr 10.0.2.0/24 reject
    ip daddr { 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 169.254.0.0/16, 100.64.0.0/10 } meta l4proto != udp reject
  }
}
"""


WALL_UNIT = """[Unit]
Description=Keep the throwaway server away from the home
Before=network-pre.target
Wants=network-pre.target
DefaultDependencies=no
[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart={nft} -f /etc/sitting-wall
[Install]
WantedBy=sysinit.target
"""

# What Debian's dbus-user-session holds. Podman asks systemd through it to keep each program to its memory.
BUS_SOCKET = """[Unit]
Description=Session bus
[Socket]
ListenStream=%t/bus
ExecStartPost=-/usr/bin/systemctl --user set-environment DBUS_SESSION_BUS_ADDRESS=unix:path=%t/bus
[Install]
WantedBy=sockets.target
"""
BUS_SERVICE = """[Unit]
Description=Session bus
Requires=dbus.socket
[Service]
Type=notify
ExecStart=/usr/bin/dbus-daemon --session --address=systemd: --nofork --nopidfile --systemd-activation --syslog-only
"""


class Refused(SystemExit):
    def __init__(self, why):
        super().__init__(f"sitting-machine: {why}")


def default_folder():
    return Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state") / "wordperch-sitting-machine"


def kept_apart(folder):
    """Refuses a folder that is, holds or lies in one of the person's own WordPerch folders or the code."""
    home, folder = Path.home().resolve(), folder.resolve()
    if folder == home or folder in home.parents:
        raise Refused(f"{folder} holds your own files. Choose an empty folder.")
    own = [ROOT, home / "wordperch-stable"]
    own += [home / part / name for part in (".local/share", ".config", ".local/state") for name in ("wordperch", "wordperch-preview")]
    for one in (path.resolve() for path in own):
        if folder == one or one in folder.parents or folder in one.parents:
            raise Refused(f"{folder} isn't apart from {one}. Choose another folder.")
    return folder


def private(path, text):
    path.parent.mkdir(mode=0o700, exist_ok=True)
    fresh = path.with_name(f".{path.name}.{secrets.token_hex(4)}")
    with os.fdopen(os.open(fresh, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as file:
        file.write(text)
    fresh.rename(path)


def told(folder):
    file = folder / FACTS
    return json.loads(file.read_text()) if file.is_file() else None


def free_port(port):
    if port in TAKEN or not 1024 <= port <= 65535:
        raise Refused(f"port {port} belongs to another WordPerch server. Choose another with --port.")
    with socket.socket() as probe:
        if probe.connect_ex(("127.0.0.1", port)) == 0:
            raise Refused(f"something already answers on port {port}. Choose another with --port.")


def through(process):
    """How systemd starts something in the network of [process] instead of the computer's own."""
    return [shutil.which("nsenter"), "--user", "--preserve-credentials", "--net", "--target", str(process)] if process else []


class Sitting(Machine):
    """A machine that outlives the command that made it. systemd runs it for this person until the computer restarts."""

    def __init__(self, folder, facts):
        self.system, self.folder, self.facts, self.work = "debian", folder, facts, folder / "machine"
        self.key, self.port, self.within = folder / "private/ssh-key", facts["ssh"], through(facts["network"])
        mark = sha256(str(folder).encode()).hexdigest()[:6]
        self.unit, self.way = f"wordperch-sitting-{mark}", f"wordperch-sitting-{mark}-way"

    def tell(self, **facts):
        self.facts |= facts
        private(self.folder / FACTS, json.dumps(self.facts, indent=1) + "\n")

    def make(self, image, qemu):
        """A disk of its own, with nothing left outside the folder."""
        self.work.mkdir(mode=0o700)
        call("ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "wordperch-sitting", "-f", self.key)
        call(qemu / "bin/qemu-img", "convert", "-O", "qcow2", image, self.work / "disk.qcow2")
        call(qemu / "bin/qemu-img", "resize", "-q", self.work / "disk.qcow2", f"{self.facts['disk']}G")
        seed = self.work / "seed"
        seed.mkdir()
        public = self.key.with_suffix(".pub").read_text().strip()
        people = [{"name": name, "lock_passwd": True, "shell": "/bin/bash", "ssh_authorized_keys": [public]} for name in ("ada", "root")]
        (seed / "user-data").write_text("#cloud-config\n" + json.dumps(
            {"users": people, "disable_root": False, "ssh_pwauth": False, "package_update": False}))
        (seed / "meta-data").write_text(json.dumps({"instance-id": self.unit, "local-hostname": "reading-room"}))

    def runs(self, unit=None):
        return subprocess.run(["systemctl", "--user", "is-active", "--quiet", unit or self.unit], check=False).returncode == 0

    def unit_for(self, unit, what, *settings, command):
        call("systemd-run", "--user", "--quiet", "--collect", f"--unit={unit}", f"--description={what}",
             *(f"--property={one}" for one in settings), "--", *self.within, *command)

    def start(self):
        qemu = Path(self.facts["qemu"])
        self.unit_for(
            self.unit, "WordPerch for one sitting: the virtual machine (throwaway)", "KillMode=mixed", "OOMScoreAdjust=-100", command=[
                qemu / "bin/qemu-system-x86_64", "-machine", "q35,accel=kvm", "-cpu", "host", "-smp", self.facts["processors"],
                "-m", f"{self.facts['memory']}G", "-nographic", "-serial", f"file:{self.work}/console.log",
                "-monitor", f"unix:{self.work}/monitor,server=on,wait=off",
                "-drive", f"file={self.work}/disk.qcow2,if=none,id=disk,cache=writeback,discard=unmap",
                "-device", "virtio-blk-pci,drive=disk,bootindex=1",
                "-blockdev", f"driver=vvfat,node-name=seed,dir={self.work}/seed,label=cidata,read-only=on",
                "-device", "virtio-blk-pci,drive=seed",
                "-netdev", f"user,id=net,ipv6=off,hostfwd=tcp:127.0.0.1:{self.port}-:22", "-device", "virtio-net-pci,netdev=net",
                "-device", "virtio-rng-pci"])
        self.wait(SETTLES)
        self.run("cloud-init status --wait || true", user="root", timeout=SETTLES)
        port = self.facts["port"]
        # The server answers only inside its machine. This brings the same address to this computer, and to no other.
        way = [*self.ssh("ada")[:-1], "-N", "-o", "ExitOnForwardFailure=yes", "-L", f"127.0.0.1:{port}:127.0.0.1:{port}", "ada@127.0.0.1"]
        self.unit_for(self.way, "WordPerch for one sitting: the way to it", "Restart=always", "RestartSec=3",
                      f"BindsTo={self.unit}.service", f"After={self.unit}.service", command=[shutil.which("ssh"), *way[1:]])

    def stop(self):
        if self.runs():
            self.run("systemctl poweroff", user="root", expected=None)
            deadline = time.monotonic() + 90
            while self.runs() and time.monotonic() < deadline:
                time.sleep(1)
        for unit in (self.way, self.unit):
            subprocess.run(["systemctl", "--user", "stop", unit], capture_output=True, check=False)
            subprocess.run(["systemctl", "--user", "reset-failed", unit], capture_output=True, check=False)

    def furnish(self, podman, idmap):
        """What an administrator adds before WordPerch: the wall, Podman, and a person whose programs stay when they leave."""
        for name, text in (("dbus.socket", BUS_SOCKET), ("dbus.service", BUS_SERVICE)):
            self.run(f"cat > /etc/systemd/user/{name}", user="root", stdin=text)
        self.run("systemctl --global enable --quiet dbus.socket", user="root")
        self.run("systemctl --user daemon-reload && systemctl --user start dbus.socket")
        # Nothing may change by itself between the evening and the owner's morning.
        self.run("systemctl disable --quiet --now apt-daily.timer apt-daily-upgrade.timer; loginctl enable-linger ada", user="root")
        self.add_podman(podman)
        # Debian's cloud image has no nftables. Podman brings one.
        nft = next(path for path in map(Path, call("nix-store", "-qR", podman).split()) if (path / "bin/nft").exists()) / "bin/nft"
        self.run("cat > /etc/sitting-wall", user="root", stdin=WALL)
        self.run("cat > /etc/systemd/system/sitting-wall.service && systemctl daemon-reload && systemctl enable --quiet --now sitting-wall "
                 f"&& {nft} list chain inet sitting out >/dev/null", user="root", stdin=WALL_UNIT.format(nft=nft))
        paths = call("nix-store", "-qR", idmap).split()
        with subprocess.Popen(["tar", "-cf", "-", *paths], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as packed:
            subprocess.run([*self.ssh("root"), "tar -C / -xf - --skip-old-files"], stdin=packed.stdout, check=True, timeout=600)
        self.run(f"for one in newuidmap newgidmap; do install -m 4755 {idmap}/bin/$one /usr/local/bin/$one; done; "
                 "echo ada:100000:65536 | tee /etc/subuid > /etc/subgid", user="root")
        # A distribution's package brings this file. Without it Podman builds no image.
        self.run("mkdir -p /etc/containers && cat > /etc/containers/policy.json", user="root",
                 stdin='{"default": [{"type": "insecureAcceptAnything"}]}\n')

    def copy(self, source, target):
        source = source.resolve()
        if source.is_dir():
            with subprocess.Popen(["tar", "-C", str(source), "-cf", "-", "."], stdout=subprocess.PIPE) as packed:
                subprocess.run([*self.ssh("ada"), f"mkdir -p {shlex.quote(target)} && tar -C {shlex.quote(target)} -xf - --no-same-owner"],
                               stdin=packed.stdout, check=True)
            if packed.returncode:
                raise Refused(f"{source} could not be read.")
        else:
            self.run(f"mkdir -p \"$(dirname {shlex.quote(target)})\"")
            self.send(source, target)
