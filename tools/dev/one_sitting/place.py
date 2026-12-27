"""The folder, the box and the running server of tools/dev/one-sitting."""
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tarfile
import time

UNIT = "wordperch-one-sitting"
MARK = "one-sitting.json"
# The household's server, WordPerch Preview and what they answer on.
TAKEN = (18790, 8785, 9443)
LOADER = Path("/run/current-system/sw/share/nix-ld/lib")


class Refused(SystemExit):
    def __init__(self, why):
        super().__init__(f"one-sitting: {why}")


def default_folder():
    state = os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state"
    return Path(state) / "wordperch-one-sitting"


def kept_apart(folder):
    """Refuses a folder that is, holds or lies in one of the person's own WordPerch folders or the code."""
    home = Path.home()
    data, config, state = (home / part for part in (".local/share", ".config", ".local/state"))
    own = [home / "wordperch-stable", *(root / name for root in (data, config, state) for name in ("wordperch", "wordperch-preview")),
           Path(__file__).resolve().parents[3]]
    folder = folder.resolve()
    if folder == home or folder in home.parents:
        raise Refused(f"{folder} holds your own files. Choose an empty folder.")
    for one in own:
        one = one.resolve()
        if folder == one or one in folder.parents or folder in one.parents:
            raise Refused(f"{folder} isn't apart from {one}. Choose another folder.")
    return folder


def told(folder):
    mark = folder / MARK
    return json.loads(mark.read_text()) if mark.is_file() else None


def tell(folder, facts):
    (folder / MARK).write_text(json.dumps(facts, indent=1) + "\n")


def free(port):
    if port in TAKEN or not 1024 <= port <= 65535:
        raise Refused(f"port {port} belongs to another WordPerch server. Choose another with --port.")
    with socket.socket() as probe:
        if probe.connect_ex(("127.0.0.1", port)) == 0:
            raise Refused(f"something already answers on port {port}. Choose another with --port.")


def unpack(bundle, app):
    """Unpacks a release's files. Returns what its manifest says about it."""
    with tarfile.open(bundle) as outer:
        manifest = json.load(outer.extractfile("manifest.json"))
        with outer.extractfile("files.tar.zst") as packed, subprocess.Popen(
                ["zstd", "-dcq"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as unzip:
            app.mkdir(parents=True)
            with subprocess.Popen(["tar", "-x", "-C", str(app)], stdin=unzip.stdout) as files:
                unzip.stdout.close()
                shutil.copyfileobj(packed, unzip.stdin, 1 << 20)
                unzip.stdin.close()
    if unzip.returncode or files.returncode:
        raise Refused(f"{bundle} could not be unpacked.")
    return manifest


def settings(facts):
    port = str(facts["port"])
    values = dict(STATE_DIR="/data/state", ASSETS_DIR="/data/assets", PLUGINS_DIR="/data/plugins", KEY_FILE="/data/key",
                  SHARED_DIR="/shared", WEB_DIR="/app/web", SHELF_DIR="/app/share/wordperch/shelf", PDFIUM_LIBRARY="/app/lib/pdfium/libpdfium.so",
                  BIND_ADDRESS="127.0.0.1", PORT=port, LOCAL_PORT=port, UPDATE_CHECK="off", NIGHTLY_BACKUPS="off",
                  BUILD=str(facts["build"]), PODMAN="/nonexistent/podman")
    if facts.get("address"):
        values["PUBLIC_ORIGIN"] = facts["address"]
    return {f"WORDPERCH_{name}": value for name, value in values.items()}


def boxed(folder, facts, *command):
    """The server in a box: it sees its own folder and its program, but no home folder, no /run and so no Podman. Without
    /etc/resolv.conf it can't look up any name outside this computer either."""
    values = {"HOME": "/data/home", "PATH": "/nonexistent", **settings(facts)}
    box = ["bwrap", "--unshare-pid", "--unshare-ipc", "--unshare-uts", "--die-with-parent", "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp",
           "--ro-bind-try", "/nix/store", "/nix/store", "--ro-bind-try", "/lib64", "/lib64", "--ro-bind-try", "/lib", "/lib",
           "--ro-bind-try", "/usr/lib", "/usr/lib", "--ro-bind", str(folder / "app"), "/app", "--bind", str(folder / "data"), "/data",
           "--ro-bind", str(folder / "shared"), "/shared", "--chdir", "/data", "--clearenv"]
    # The content helper is started through a small /bin/sh script, without any of the server's settings.
    shell = Path("/bin/sh").resolve()
    box += ["--symlink", str(shell), "/bin/sh"] if shell.is_relative_to("/nix/store") else ["--ro-bind", "/bin", "/bin", "--ro-bind", "/usr/bin", "/usr/bin"]
    if LOADER.is_dir():
        box += ["--ro-bind", str(LOADER.resolve()), str(LOADER)]
    for name, value in values.items():
        box += ["--setenv", name, value]
    return [*box, "/app/bin/wordperch", *command]


def admin(folder, facts, action):
    done = subprocess.run(boxed(folder, facts, "admin", action), capture_output=True, text=True)
    if done.returncode:
        raise Refused(f"the server's own `admin {action}` failed: {done.stderr.strip()[-400:]}")
    return done.stdout.strip()


def running():
    return subprocess.run(["systemctl", "--user", "is-active", "--quiet", UNIT]).returncode == 0


def stop():
    if running():
        subprocess.run(["systemctl", "--user", "stop", UNIT], check=True)
    subprocess.run(["systemctl", "--user", "reset-failed", UNIT], stderr=subprocess.DEVNULL)


def start(folder, facts, answers):
    program = boxed(folder, facts)
    program[0] = shutil.which(program[0]) or program[0]
    subprocess.run(["systemd-run", "--user", "--quiet", "--collect", f"--unit={UNIT}", "--description=WordPerch for one sitting (throwaway)",
                    f"--property=StandardOutput=append:{folder}/server.log", f"--property=StandardError=append:{folder}/server.log",
                    "--property=MemoryMax=3G", *program], check=True)
    until = time.monotonic() + 120
    while time.monotonic() < until:
        if answers():
            return
        if not running():
            break
        time.sleep(.3)
    raise Refused(f"the server didn't start. See {folder}/server.log.")
