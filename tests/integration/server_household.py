"""The household updater on a server nobody uses: its plan, a phone that is away, updates cut off, and signing that ran out (#80).

tests/integration/server_manager.py runs this with --household-only in a virtual machine without a network. The
updater, the manager, the server and its web reader are the real ones, from --bundle and --newer. Each later release
is the newer bundle again under another build and commit. The checkout holds this tree's release tools and nothing
to build a server from, so each bundle is put where `household prepare` would have left it.

A stand-in for `ssh` plays the Mac and its paired iPhone. It runs the real tools/release/ios-device.py, with small
programs in place of codesign, security and devicectl, and "signs" an app that is only its version and its profile.
What Apple's own tools answer isn't proven here.
"""
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess

PORT = 18790
HOME = "/home/ada/wordperch-stable"
SERVER = "/home/ada/.local/share/wordperch"
TOOL = "~/checkout/tools/release/household"
TEAM, PHONE = "ABCDE12345", "0" * 24
DATES = {name: f"2026-12-{day:02} 12:00:00 +0000" for day, name in enumerate(
    ("one", "three", "next", "breaks", "killed", "cut", "expired"), 1)}
# What the release tools read from a checkout. The app itself is a placeholder.
HELD = ("tools/release", "tools/dev", "apps/flutter/tool", "deploy/household", "VERSION")
PLACEHOLDERS = ("pubspec.yaml", "pubspec.lock", "assets/a", "shaders/a", "ios/a", "lib/a.dart")

MAC = r'''#!PYTHON
import json, os, pathlib, plistlib, subprocess, sys
home = pathlib.Path("/home/ada/mac")
asked = sys.argv[-1]
with (home / "asked").open("a") as log:
    log.write(asked[:300].replace("\n", " ") + "\n")
if (home / "unreachable").exists():
    sys.exit("ssh: connect to host mac port 22: No route to host")
os.chdir(home)
if "--mac-session" in asked:
    folder = home / asked.split("'")[1].removesuffix("/src")
    number = asked.split("tools/release/ios-archive ")[1].split()[0]
    app = folder / "WordPerch.xcarchive/Products/Applications/WordPerch.app"
    app.mkdir(parents=True)
    (app / "WordPerch").write_bytes(b"an app that is only its version")
    (app / "Info.plist").write_bytes(plistlib.dumps(dict(CFBundleIdentifier="com.wordperch.app", CFBundleVersion=number,
        CFBundleShortVersionString=(folder / "src/VERSION").read_text().strip(), CFBundleExecutable="WordPerch",
        CFBundleSupportedPlatforms=["iPhoneOS"])))
    (app / "embedded.mobileprovision").write_bytes((home / "profile").read_bytes())
    (folder / "build.exit").write_text("0")
    sys.exit(0)
environment = dict(os.environ, HOME=str(home), PATH=f"{home}/bin:" + os.environ["PATH"])
sys.exit(subprocess.run(["/bin/sh", "-c", asked], env=environment).returncode)
'''
APPLE = r'''#!PYTHON
import json, pathlib, plistlib, sys
home, name, words = pathlib.Path("/home/ada/mac"), pathlib.Path(sys.argv[0]).name, sys.argv[1:]
phone = home / "phone.json"
if name == "security":
    sys.stdout.buffer.write(pathlib.Path(words[-1]).read_bytes())
elif name == "codesign" and "-d" in words:
    sys.stdout.buffer.write(plistlib.dumps({"com.apple.developer.team-identifier": "TEAM", "application-identifier": "TEAM.com.wordperch.app"}))
elif name == "xcrun":
    held = json.loads(phone.read_text())
    if (home / "away").exists() and words[1:3] != ["list", "devices"]:
        sys.exit("The device is not connected.")
    if words[1:3] == ["list", "devices"]:
        found = {"devices": [dict(identifier="phone", hardwareProperties=dict(deviceType="iPhone", udid="PHONE"),
                                  connectionProperties=dict(pairingState="paired"))]}
    elif words[1:3] == ["device", "install"]:
        info = plistlib.loads((pathlib.Path(words[6]) / "Info.plist").read_bytes())
        held["installs"] += 1
        if not (home / "ignores").exists():
            held["build"], held["version"] = info["CFBundleVersion"], info["CFBundleShortVersionString"]
        phone.write_text(json.dumps(held))
        found = {}
    else:
        found = {"apps": [dict(bundleIdentifier="com.wordperch.app", bundleVersion=held["build"], version=held["version"])]}
    pathlib.Path(words[words.index("--json-output") + 1]).write_text(json.dumps({"result": found}))
'''


def git(*words, cwd, day=None):
    who = {f"GIT_{role}_{what}": value for role in ("AUTHOR", "COMMITTER")
           for what, value in (("NAME", "Test"), ("EMAIL", "test@example.invalid"), ("DATE", day or DATES["one"]))}
    return subprocess.run(["git", "-c", "init.defaultBranch=main", *words], cwd=cwd, check=True, text=True, capture_output=True,
                          env=dict(os.environ, GIT_CONFIG_GLOBAL="/dev/null", **who)).stdout.strip()


def from_nix(name, proof=None):
    """A program that can be copied into the machine with all it needs. The updater opens .zst files, so Python is 3.14."""
    for folder in os.environ["PATH"].split(os.pathsep):
        program = Path(os.path.realpath(Path(folder) / name))
        if program.is_file() and program.is_relative_to("/nix/store") and (
                not proof or subprocess.run([program, "-I", "-c", proof], capture_output=True).returncode == 0):
            return program.parents[1]
    raise AssertionError(f"no {name} from /nix/store on the PATH")


def releases(root, work):
    """A repository with one commit for each release, and those commits."""
    tree = work / "checkout"
    tree.mkdir()
    git("init", "-q", cwd=tree)
    for path in HELD:
        for name in git("ls-files", "-co", "--exclude-standard", path, cwd=root).splitlines():
            if (root / name).is_file():
                (tree / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(root / name, tree / name)
    for name in PLACEHOLDERS:
        path = tree / "apps/flutter" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("placeholder\n")
    commits = {}
    for name, day in DATES.items():
        (tree / "crates").mkdir(exist_ok=True)
        (tree / "crates/release").write_text(name + "\n")
        git("add", "-A", "-f", cwd=tree)
        git("commit", "-q", "--no-verify", "-m", name, cwd=tree, day=day)
        commits[name] = git("rev-parse", "HEAD", cwd=tree)
    return tree, commits


def profile(year):
    return (f'<?xml version="1.0"?><plist version="1.0"><dict><key>ExpirationDate</key><date>{year}-01-01T00:00:00Z</date>'
            f"<key>TeamIdentifier</key><array><string>{TEAM}</string></array>"
            f"<key>ProvisionedDevices</key><array><string>{PHONE}</string></array></dict></plist>")


class Household:
    def __init__(self, machine, wp, files, commits):
        self.machine, self.wp, self.files, self.commits = machine, wp, files, commits
        self.run = machine.run

    def ask(self, words, expected=0):
        """Whatever the tool said to the person, and to its private log."""
        return self.run(f"PATH=~/tools:$PATH {TOOL} {words} 2>&1", expected=expected, timeout=900)

    def log(self, said):
        return self.run("cat " + re.search(r"Private log (\S+)", said)[1])

    def batch(self, said):
        return re.search(r"household follow (\S+)", said)[1]

    def releases(self, name, bundle=True):
        """Puts [name] on main and in the checkout, with the bundle `household prepare` would have made."""
        commit = self.commits[name]
        self.run(f"git() {{ PATH=~/tools:$PATH command git \"$@\"; }}; git -C ~/origin.git update-ref refs/heads/main {commit} && "
                 f"git -C ~/checkout fetch -q origin main && git -C ~/checkout checkout -q --detach {commit}")
        if bundle:
            self.prepares(name)
        return self.files[name][1]

    def prepares(self, name):
        file, number = self.files[name]
        kept = f"{HOME}/bundles/wordperch-0.1.0-{number}-linux-x86_64.tar"
        self.run(f"mkdir -p -m 700 {HOME}/bundles")
        self.machine.send(Path(file), kept)
        self.run(f"printf {self.commits[name]} > {kept}.commit")

    def process(self):
        return self.run("systemctl --user show -p MainPID --value wordperch.service").strip()

    def phone(self):
        held = json.loads(self.run("cat mac/phone.json"))
        return int(held["build"]), held["installs"]

    def mac_was_asked(self):
        return self.run("cat mac/asked 2>/dev/null; true")

    def held(self):
        """What a person would miss: who the server is, their note, their place and that they are signed in."""
        return self.wp.sql("SELECT (SELECT id FROM installation), (SELECT group_concat(id||body) FROM reader_note), "
                           "(SELECT group_concat(edition_id||utf16_offset||'/'||revision) FROM reading_checkpoint), "
                           "(SELECT count(*) FROM reader_session)")

    def is_whole(self, build):
        self.wp.healthy(build, 40)
        assert self.held() == self.before, (self.held(), self.before)


def talks_to_its_person(run):
    """The bus every desktop has for its person: the updater waits for its worker through it. This small server came without."""
    units = {"dbus.socket": "[Socket]\nListenStream=%t/bus\n[Install]\nWantedBy=sockets.target\n",
             "dbus.service": "[Unit]\nRequires=dbus.socket\n[Service]\nType=notify\nExecStart=/usr/bin/dbus-daemon --session "
                             "--address=systemd: --nofork --nopidfile --systemd-activation --syslog-only\n"}
    run("mkdir -p ~/.config/systemd/user; test -x /usr/bin/dbus-daemon")
    for name, unit in units.items():
        run(f"cat > ~/.config/systemd/user/{name}", stdin=unit)
    run("systemctl --user daemon-reload && systemctl --user enable -q --now dbus.socket && systemctl --user start dbus.service "
        "&& systemd-run --user --wait -q true")


def begins(machine, wp, files, commits, tree):
    run = machine.run
    talks_to_its_person(run)
    house = Household(machine, wp, files, commits)
    programs = [from_nix("python3", "import sys, compression.zstd"), from_nix("git")]
    paths = subprocess.run(["nix-store", "-qR", *map(str, programs)], check=True, text=True, capture_output=True).stdout.split()
    packed = subprocess.Popen(["tar", "-cf", "-", *paths], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    subprocess.run([*machine.ssh("root"), "tar -C / -xf -"], stdin=packed.stdout, check=True, timeout=900)
    assert packed.wait() == 0
    python, git_program = (f"{folder}/bin/{name}" for folder, name in zip(programs, ("python3", "git")))
    run(f"mkdir -p tools mac/bin && ln -s {python} tools/python3 && ln -s {git_program} tools/git")
    run("cat > tools/ssh && chmod 700 tools/ssh", stdin=MAC.replace("PYTHON", python))
    for name in ("codesign", "security", "xcrun"):
        run(f"cat > mac/bin/{name} && chmod 700 mac/bin/{name}",
            stdin=APPLE.replace("PYTHON", python).replace("TEAM", TEAM).replace("PHONE", PHONE))
    run("cat > mac/profile", stdin=profile(2999))
    run("cat > mac/phone.json", stdin=json.dumps({"build": str(files["one"][1]), "version": (tree / "VERSION").read_text().strip(), "installs": 0}))

    bundle = tree.with_name("repository.bundle")
    git("bundle", "create", "-q", str(bundle), "main", cwd=tree)
    machine.send(bundle, "repository.bundle")
    run("PATH=~/tools:$PATH; git clone -q --bare repository.bundle origin.git && git clone -q origin.git checkout")

    run("tar -xf one.tar wordperch")
    wp.command, wp.port = "./wordperch", PORT
    assert wp.ask(f"install --file one.tar --unsigned --port {PORT}")["outcome"] == "installed"
    wp.command = "~/.local/bin/wordperch"
    number = files["one"][1]
    run(f"umask 077; mkdir -p {HOME}/releases/{number} {HOME}/backups && ln -s releases/{number} {HOME}/current && "
        f"cat > {HOME}/releases/{number}/release.json", stdin=json.dumps({"commit": commits["one"]}))
    run(f"umask 077; cat > {HOME}/iphone.json", stdin=json.dumps({"mac": "mac", "team": TEAM, "udid": PHONE}))
    record = json.loads(run(f"cat {SERVER}/installation.json"))
    record["tookOver"] = {"backup": "none", "since": 1, "old": {
        "folder": HOME, "port": PORT, "release": record["releases"][-1], "reached": False, "timer": False}}
    run(f"umask 077; cat > {SERVER}/installation.json", stdin=json.dumps(record))
    return house


def settles_in(house):
    house.wp.sql("INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,created_at,updated_at) "
                 "VALUES('note','ada','book-lantern','edition','c1.xhtml',1,8,'lantern','Who lights it?',1,1772366300,1772366300)")
    house.before = house.held()
    house.run("sync")


def plans(house):
    """The dry run says what an update would do. It builds nothing, asks no Mac and leaves the server alone."""
    number, process = house.releases("three", bundle=False), house.process()
    listing = f"cd {SERVER} && find . -type f ! -name '*sqlite3*' ! -name '*.log' ! -name lock -exec sha256sum {{}} + | sort; ls {HOME}"
    before = house.run(listing).replace("\n", " ")
    said = house.ask("update --wait --dry-run")
    for words in (f"Active server and browser build {house.files['one'][1]} verified.", f"Would build and test bundle {number}",
                  "Would check the paired iPhone", "No build or deployment ran. No Mac, iPhone or TV was contacted.", "Dry run complete."):
        assert words in said, said
    after = re.sub(r" (update-\S+\.log|\.making|\.maintenance)", "", house.run(listing).replace("\n", " "))
    assert after == before, "the dry run changed a file"
    assert (house.process(), house.mac_was_asked()) == (process, ""), "the dry run restarted the server or asked the Mac"
    assert "Dry run complete." in house.ask("follow " + house.batch(said))
    house.run("echo changed >> checkout/VERSION")
    assert "Commit tracked changes first" in house.ask("update --wait --dry-run", expected=1)
    house.run("PATH=~/tools:$PATH git -C checkout checkout -q VERSION")
    house.is_whole(house.files["one"][1])


def fails_to_build(house):
    process = house.process()
    said = house.ask("update --wait", expected=1)
    assert "Building bundle" in house.log(said), house.log(said)
    assert "Incomplete update" in house.ask("follow " + house.batch(said), expected=1)
    assert house.process() == process, "a build that failed restarted the server"
    assert house.phone() == (house.files["one"][1], 0)
    house.is_whole(house.files["one"][1])


def phone_is_away(house):
    """The server is updated without the phone. The same command then does only what is left."""
    house.prepares("three")
    number = house.files["three"][1]
    house.run("touch mac/away")
    said = house.ask("update --wait", expected=1)
    assert f"Server {number} is ready. Retry only the phone" in house.log(said), house.log(said)
    assert "Incomplete update" in house.ask("follow " + house.batch(said), expected=1)
    house.is_whole(number)
    assert house.phone() == (house.files["one"][1], 0)
    assert "Dry run complete." in house.ask("update --wait --dry-run")
    process = house.process()
    house.ask("push-iphone", expected=1)
    house.run("rm mac/away; touch mac/ignores")
    assert "Could not confirm the installed version" in house.ask("push-iphone", expected=1)
    house.run("rm mac/ignores")
    said = house.ask("update --wait")
    assert "Household update verified." in said and house.phone() == (number, 2), (said, house.phone())
    assert "Household update verified." in house.ask("follow " + house.batch(said))
    house.ask("push-iphone")
    assert house.phone() == (number, 2), "a phone that is up to date got the app again"
    assert house.process() == process, "the server was restarted for the phone"
    house.is_whole(number)


def caller_leaves(house):
    number = house.releases("next")
    said = house.ask("update --background")
    assert "Started a background update" in said, said
    assert "Household update verified." in house.ask("follow " + house.batch(said))
    assert house.phone()[0] == number
    house.is_whole(number)


def goes_back(house):
    before = house.files["next"][1]
    number, phone = house.releases("breaks"), house.phone()
    said = house.ask("update --wait", expected=1)
    print("  the log ends:", house.log(said).strip().splitlines()[-1], flush=True)
    assert house.phone() == phone, "the phone got an app the server doesn't run"
    house.is_whole(before)
    house.ask("status --iphone")
    house.run(f"rm {HOME}/bundles/*-{number}-linux-*")


def cut_off(house, name, step, cut):
    before = house.wp.status()["release"]["build"]
    number = house.releases(name)
    house.run("sync")
    said = house.ask("update --background")
    house.run(f"for i in $(seq 60000); do grep -Eq '\"step\": ?\"{step}\"' {SERVER}/operation.json && "
              f"grep -Eq '\"finished\": ?false' {SERVER}/operation.json && exit 0; sleep .002; done; exit 1")
    cut()
    build = house.wp.settle()["release"]["build"]
    assert build in (before, number), build
    house.is_whole(build)
    assert "Incomplete update" in house.ask("follow " + house.batch(said), expected=1)
    said = house.ask("update --wait")
    assert "Household update verified." in said and house.phone()[0] == number, said
    house.is_whole(number)
    print(f"  cut off at {step}: came back on {'the new' if build == number else 'the old'} build", flush=True)


def signing_ran_out(house):
    """An app signed with a profile that ran out never gets as far as the server or the phone."""
    before, phone = house.wp.status()["release"]["build"], house.phone()
    number, process = house.releases("expired"), house.process()
    house.run("cat > mac/profile", stdin=profile(2020))
    for _ in range(2):
        said = house.ask("update --wait", expected=1)
        assert "Expired iPhone provisioning profile" in house.log(said), house.log(said)
        assert (house.process(), house.phone()) == (process, phone)
    house.is_whole(before)
    house.run("cat > mac/profile", stdin=profile(2999))
    said = house.ask("update --wait")
    assert "Household update verified." in said and house.phone()[0] == number, said
    house.is_whole(number)


def check(machine, wp, files, commits, tree, told, begun):
    house = begins(machine, wp, files, commits, tree)
    begun()
    settles_in(house)
    kill = lambda: house.run("systemctl --user kill -s KILL wordperch-household-update.service")
    for what, step in (
            ("said what an update would do and did nothing", plans),
            ("left everything alone when the build failed", fails_to_build),
            ("updated without the phone, then only the phone", phone_is_away),
            ("finished an update nobody waited for", caller_leaves),
            ("went back by itself and kept the phone where it was", goes_back),
            ("resumed after its worker was killed", lambda house: cut_off(house, "killed", "backup", kill)),
            ("resumed after the power was cut", lambda house: cut_off(house, "cut", "switch", machine.cut_power)),
            ("stopped before the server when the signing had run out, and went on once it was renewed", signing_ran_out)):
        with told(machine.system, what):
            step(house)
