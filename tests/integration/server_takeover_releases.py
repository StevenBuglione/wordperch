"""The household's own releases after the switch, for server_takeover.py: `household update --wait` and everything around it.

The machine is server_takeover.nix with `workshop = true`. It has a copy of this repository whose `origin` is a folder
beside it, and new commits are made there: a change to the server that works, and one that stops the server on real data.
The household tool, the web reader's build, the bundle and the manager are the real ones. These stand in:

- `nix` hands its work to this computer, where --builder runs it, and gives back the same paths in /nix/store.
- `ssh` is a Mac that remembers which build and commit it was asked to archive and to install.
- The program from tools/dev/opencode/talkerstub is what this copy's recipe names as OpenCode, so that `ai.json` lists a
  provider and every release builds and qualifies its image. Nobody signs in to it, and nothing leaves the machine.
- `adb`, `aapt` and `apksigner` are a TV with one app, and the commits make a small file instead of the TV's app.
"""
from contextlib import contextmanager
from hashlib import sha256
import io
import json
from pathlib import Path
import shlex
import subprocess
import tarfile
import threading
import time

from server_takeover_home import STABLE
from server_takeover_programs import build as stand_in_program

ROOT = Path(__file__).resolve().parents[2]
MAC, UDID, TEAM = "stand-in-mac", "0" * 25, "STANDINMAC"
LISTENS = '"WordPerch is listening"'
STOPS = '''    if std::env::var_os("WORDPERCH_REHEARSAL").is_none() {
        std::process::exit(1);
    }
'''
NIX = """#!/usr/bin/env python3
# Asks the computer this machine runs on to build, and waits.
import os, pathlib, subprocess, sys, tempfile, time
stage, _, what = sys.argv[-1].removeprefix("path:").partition("#")
assert sys.argv[1] == "build" and what, sys.argv
asks = pathlib.Path.home() / "nix-asks"
asks.mkdir(exist_ok=True)
ask = pathlib.Path(tempfile.mkdtemp(prefix="ask-", dir=asks))
subprocess.run(["tar", "-C", stage, "-cf", ask / "stage.tar", "."], check=True)
(ask / "what.part").write_text(what)
(ask / "what.part").rename(ask / "what")
while not (ask / "answer").exists():
    time.sleep(.5)
answer = (ask / "answer").read_text().strip()
if not answer.startswith("/nix/store/"):
    sys.exit("nix: " + answer)
print(answer)
"""
SSH = """#!/usr/bin/env python3
# A Mac with one iPhone. It keeps what it was asked, and never leaves this machine.
import ast, json, pathlib, re, sys
kept = pathlib.Path.home() / "mac.json"
mac = json.loads(kept.read_text()) if kept.exists() else {"asked": [], "archives": [], "installed": None}
words, code = sys.argv[-1], 0
assert "stand-in-mac" in sys.argv, sys.argv
if words == "python3 -":
    call = sys.stdin.read().rstrip().splitlines()[-1]
    action, commit, number, version, _ = ast.literal_eval("(" + call.removeprefix("remote_main(").removesuffix(")") + ")")
    build = [number, commit]
    mac["asked"].append([action, *build, version])
    if action == "check":
        code = 0 if build in mac["archives"] else 42
    elif action == "current":
        code = 0 if build == mac["installed"] else 42
    elif action == "status":
        code = 0 if build == mac["installed"] else 1
    elif action == "install":
        mac["installed"] = build
elif found := re.search(r"WordPerchReleases/([0-9a-f]{40})-([0-9]+)/src' && exec bash", words):
    mac["archives"].append([int(found[2]), found[1]])
    mac["asked"].append(["archive", int(found[2]), found[1], ""])
elif "tar -xf" in words:
    sys.stdin.buffer.read()
kept.write_text(json.dumps(mac))
sys.exit(code)
"""
# The TV's app is a file with its build number and signer in it.
TV = """#!/usr/bin/env python3
import hashlib, json, pathlib, shutil, sys
name, words = pathlib.Path(sys.argv[0]).name, sys.argv[1:]
app = pathlib.Path.home() / "tv-app"
def told(file):
    return json.loads(pathlib.Path(file).read_text())
if name == "aapt":
    print(f"package: name='com.wordperch.app' versionCode='{told(words[-1])['build']}'")
elif name == "apksigner" and words[0] == "verify":
    print("Signer #1 certificate SHA-256 digest: " + told(words[-1])["signer"])
elif name == "apksigner":
    made = told(words[-1]) | {"signer": "a" * 64}
    pathlib.Path(words[words.index("--out") + 1]).write_text(json.dumps(made))
else:
    said = " ".join(words[2:])
    if said == "get-state":
        print("device")
    elif "getprop" in said:
        print("BRAVIA stand-in")
    elif said == "reverse --list":
        print("host tcp:18790 tcp:18790")
    elif "dumpsys" in said:
        print(f"versionCode={told(app)['build']} userId=10001")
    elif "pm path" in said:
        print("package:/data/app/reader.apk")
    elif words[2] == "pull":
        shutil.copyfile(app, words[-1])
    elif words[2] == "install":
        shutil.copyfile(words[-1], app)
    elif "sha256sum" in said:
        print(hashlib.sha256(app.read_bytes()).hexdigest(), "reader.apk")
"""
NATIVE = """#!/usr/bin/env bash
# This stand-in makes a small file where the TV's app would be.
set -euo pipefail
[[ $1 == tv-household ]]
out=$(dirname "$0")/../../apps/flutter/build/native/tv-household
mkdir -p "$out"
printf '{"build": %s}' "$WORDPERCH_BUILD_NUMBER" >"$out/reader.apk"
"""
# The household tool's own functions put the old release where it puts every release: with its checksums, and with a link to
# its server in the Nix store.
STAGE = """
import importlib.machinery, importlib.util, os, pathlib, shutil, sys
loader = importlib.machinery.SourceFileLoader("household", "tools/release/household")
tool = importlib.util.module_from_spec(importlib.util.spec_from_loader("household", loader))
loader.exec_module(tool)
number, commit, server = int(sys.argv[1]), sys.argv[2], pathlib.Path(sys.argv[3])
old = tool.HOME / "laid-out"
(tool.BUILDS / str(number)).rename(old)
tool.ROOTS.mkdir(mode=0o700)
tool.server_root(number).symlink_to(server)
tool.stage(number, commit, tool.front_door(old), old / "web", old / "wordperch.apk", store=server,
           plugins=[pathlib.Path("plugins/shelf/openlibrary.wasm")])
assert tool.active_build() == number
"""
RECIPE = """
import json, pathlib
p = pathlib.Path("crates/agents/recipes/opencode.json")
recipe = json.loads(p.read_text())
recipe["version"] = "9.9.9"
recipe["downloads"]["linux/amd64"]["sha256"] = {digest!r}
p.write_text(json.dumps(recipe, indent=2) + "\\n")
"""
LISTED = ("/owner: admin/plugins/1/plugins/2/", "/owner: admin/settings/1/readerOpenCode/")
PATHS = 'export PATH="$HOME/stand-ins:$HOME/flutter/bin:$PATH"'


class Workshop:
    def __init__(self, trial, args):
        self.trial, self.args, self.machine, self.over = trial, args, trial.machine, threading.Event()
        self.built = []

    def write(self, path, text, mode="700"):
        self.machine.run(f"mkdir -p $(dirname {path}) && cat > {path} && chmod {mode} {path}", stdin=text)

    def set_up(self):
        machine, args = self.machine, self.args
        for name, text in (("nix", NIX), ("ssh", SSH), ("java", "#!/bin/sh\n")):
            self.write(f"stand-ins/{name}", text)
        tools = f"{STABLE}/android-sdk/libexec/android-sdk"
        for name in ("platform-tools/adb", "build-tools/36.0.0/aapt", "build-tools/36.0.0/apksigner"):
            self.write(f"{tools}/{name}", TV)
        installed = json.dumps({"build": self.trial.old, "signer": "a" * 64})
        self.write("tv-app", installed, "600")
        self.write(f"{STABLE}/releases/{self.trial.old}/wordperch.apk", installed, "600")
        self.write(".android/debug.keystore", "invented", "600")
        self.write(f"{STABLE}/tv-address", "stand-in-tv", "600")
        self.write(f"{STABLE}/iphone.json", json.dumps({"mac": MAC, "team": TEAM, "udid": UDID}), "600")
        for folder, name in ((args.flutter, "flutter"), (args.pub_cache, ".pub-cache")):
            with subprocess.Popen(["tar", "-C", folder, "-cf", "-", "."], stdout=subprocess.PIPE) as packed:
                subprocess.run([*machine.ssh("ada"), f"mkdir -p {name} && tar -C {name} -xf -"], stdin=packed.stdout, check=True,
                               timeout=900)
        # The SDK's own packages, from the copy of the cache: without this Flutter asks for them online the first time.
        machine.run("cd flutter/packages/flutter_tools && ~/flutter/bin/cache/dart-sdk/bin/dart pub get --offline --example")
        # The history as it is here, in a folder that stands in for GitHub.
        with subprocess.Popen(["git", "-C", ROOT, "bundle", "create", "-q", "-", "HEAD"], stdout=subprocess.PIPE) as packed:
            subprocess.run([*machine.ssh("ada"), "cat > history.bundle"], stdin=packed.stdout, check=True, timeout=600)
        machine.run("git config --global user.name Ada && git config --global user.email ada@example.com && "
                    "git config --global init.defaultBranch main && git config --global --add safe.directory '*' && "
                    "git init -q --bare origin.git && git -C origin.git fetch -q ../history.bundle HEAD:refs/heads/main && "
                    "git clone -q origin.git checkout", timeout=600)

    def lists_a_program(self):
        """What the owner did for the AI programs: an archive, and `household ai`. Gives the change to the recipe."""
        packed = io.BytesIO()
        with tarfile.open(fileobj=packed, mode="w:gz", format=tarfile.USTAR_FORMAT) as archive:  # Like the vendor's.
            archive.add(stand_in_program(self.args.work), "opencode")
        subprocess.run([*self.machine.ssh("ada"), "cat > opencode.tar.gz"], input=packed.getvalue(), check=True)
        return RECIPE.format(digest=sha256(packed.getvalue()).hexdigest())

    def ai(self):
        """The AI lines of the manager's settings, and what the server says of the program."""
        settings = self.machine.run("grep -E '^WORDPERCH_(AI_|OPENCODE_|OPENROUTER_)' .local/share/wordperch/settings.env; true")
        runtime, _ = self.trial.home.site.ask("GET", "admin/agent-runtime", None, self.trial.home.cookies["owner"])
        return settings, next(one for one in runtime["harnesses"] if one["id"] == "opencode")

    @contextmanager
    def builds(self):
        """Answers the machine's `nix` for as long as the work inside takes."""
        worker = threading.Thread(target=self.answers, daemon=True)
        worker.start()
        try:
            yield
        finally:
            self.over.set()
            worker.join()

    def answers(self):
        while not self.over.wait(2):
            try:
                asked = self.machine.run("for ask in nix-asks/ask-*; do [ -e $ask/what ] && [ ! -e $ask/answer ] && "
                                         "echo $ask $(cat $ask/what); done; true").split("\n")
            except (AssertionError, subprocess.SubprocessError):
                continue
            for line in filter(None, asked):
                ask, what = line.split()
                self.write(f"{ask}/answer", self.make(ask, what), "600")

    def make(self, ask, what):
        stage = self.args.work / f"nix-{Path(ask).name}"
        stage.mkdir()
        with subprocess.Popen([*self.machine.ssh("ada"), f"cat {ask}/stage.tar"], stdout=subprocess.PIPE) as sent:
            subprocess.run(["tar", "-C", stage, "-xf", "-"], stdin=sent.stdout, check=True)
        began = time.monotonic()
        done = subprocess.run([*shlex.split(self.args.builder or ""), "nix", "build", "--no-link", "--print-out-paths",
                               f"path:{stage}#{what}"], cwd=ROOT, stdin=subprocess.DEVNULL, capture_output=True, text=True, check=False)
        found = [line for line in done.stdout.splitlines() if line.startswith("/nix/store/")]
        self.built.append((what, round(time.monotonic() - began), found))
        if done.returncode or not found:
            return "the build failed: " + done.stderr[-1500:]
        if self.machine.run(f"test -e {found[-1]} && echo there; true").strip() != "there":
            # The machine doesn't share this computer's store, or saw it before this was made.
            paths = subprocess.run(["nix-store", "-qR", found[-1]], check=True, capture_output=True, text=True).stdout.split()
            with subprocess.Popen(["tar", "-cf", "-", *paths], stdout=subprocess.PIPE) as packed:
                subprocess.run([*self.machine.ssh("root"), "mount -o remount,bind,rw /nix/store && tar -C / -xf - --skip-old-files "
                                "&& mount -o remount,bind,ro /nix/store"], stdin=packed.stdout, check=True)
        return found[-1]

    def commits(self, subject, change):
        """One more commit on the stand-in's main: [change] is Python that edits the files. The gate passed it."""
        self.machine.run("cd checkout && python3 - && git add -A && git commit -q -m " + shlex.quote(subject) +
                         " && git push -q origin HEAD:main", stdin=change)
        commit = self.machine.run("git -C checkout rev-parse HEAD").strip()
        self.machine.run(f"mkdir -p .cache/wordperch && echo 'PASS {commit} everything' >> .cache/wordperch/main-gate.log")
        return commit

    def household(self, words, timeout=5400):
        """The owner's command in the checkout, from a terminal."""
        done = self.machine.run(f"{PATHS}; cd checkout && ./tools/release/household {words} 2>&1; echo \"exit $?\"", timeout=timeout)
        said, _, code = done.rstrip().rpartition("exit ")
        return int(code), said.strip()

    def works(self, words):
        code, said = self.household(words)
        assert code == 0, (words, said, self.log())
        return said

    def log(self):
        return self.machine.run(f"tail -n 60 $(ls -t {STABLE}/update-*.log | head -n 1) 2>/dev/null; true")

    def mac(self):
        return json.loads(self.machine.run("cat mac.json"))

    def running(self):
        return json.loads(self.works("release"))

    def says(self, build, commit):
        """Every way to ask names this build and commit: the tool, the manager, the web address, the iPhone's check."""
        assert self.running() == {"build": build, "commit": commit}, self.running()
        assert self.trial.serves() == build
        said = self.works("status")
        assert f"Serving {build} {commit}" in said, said


def replaced(path, old, new):
    return (f"import pathlib\np = pathlib.Path({path!r})\ntext = p.read_text()\nassert text.count({old!r}) == 1\n"
            f"p.write_text(text.replace({old!r}, {new!r}))\n")


def releases(trial, args):
    """Takes the household over from its own checkout, and then releases, fails, goes back and releases again."""
    machine, home, say = trial.machine, trial.home, trial.say
    shop = Workshop(trial, args)
    shop.set_up()
    was = json.loads(subprocess.run(["tar", "-xOf", args.old, "manifest.json"], check=True, capture_output=True).stdout)
    old = {"build": trial.old, "commit": was["commit"]}
    with shop.builds():
        recipe = shop.lists_a_program()
        first = shop.commits("chore: stand-ins", recipe + f"pathlib.Path('tools/dev/flutter-native').write_text({NATIVE!r})\n")
        machine.run(f"{PATHS}; cd checkout && python3 - {old['build']} {old['commit']} {args.nix_server} && git clean -fdq", stdin=STAGE)
        shop.works("ai --providers openrouter --opencode-archive ~/opencode.tar.gz --claude-glibc "
                   "$(dirname $(readlink -f /run/current-system/sw/share/nix-ld/lib/ld.so)) --openrouter-model example/free-1:free "
                   "--openrouter-endpoint example --openrouter-ceiling-usd 0.01")
        assert shop.running() == old, shop.running()
        before, volatile = trial.photographed()
        said = shop.works("takeover")
        trial.only_new("new")
        build = trial.old + 1
        shop.says(build, first)
        trial.same(before, volatile, "after household takeover")
        assert json.loads(machine.run(f"cat {STABLE}/current/release.json"))["build"] == trial.old
        say(f"household takeover built {build} from the checkout and handed the server over: {said.splitlines()[-1]}")

        good = shop.commits("feat: say more", replaced("crates/server/src/main.rs", LISTENS, '"WordPerch is listening after a household update"'))
        said = shop.works("update --wait")
        build += 1
        assert "Household update verified." in said, said
        shop.says(build, good)
        # The first update is also the first to list what `household ai` asked for.
        trial.same(before, volatile, "after household update --wait", LISTED)
        before, volatile = trial.photographed()
        listed, program = shop.ai()
        assert 'WORDPERCH_AI_PROVIDERS="openrouter"' in listed and program["version"] == "9.9.9", (listed, program, shop.log())
        say(f"the update read ai.json, built and qualified the program's image and listed it: {program['state']}, {listed.split()}")
        assert "listening after a household update" in machine.run("journalctl --user -u wordperch.service -o cat --no-pager | tail -n 40")
        mac = shop.mac()
        assert mac["installed"] == [build, good] and {tuple(one[1:3]) for one in mac["asked"]} == {(build, good)}, mac
        say(f"household update --wait installed {build} and asked the Mac for {build} at that commit only: "
            f"{[one[0] for one in mac['asked']]}")
        batch = machine.run(f"ls -t {STABLE}/update-*.log | head -n 1").strip().rsplit("/update-", 1)[1].removesuffix(".log")
        assert "Household update verified." in shop.works(f"follow {batch}")
        shop.works("status --iphone")
        shop.works("push-tv")
        assert json.loads(machine.run("cat tv-app"))["build"] == build
        say(f"household push-tv gave the TV {build}, and follow and status --iphone name it")

        broken = shop.commits("feat: break", replaced("crates/server/src/main.rs", f"    tracing::info!(address = %settings.bind, {LISTENS[:-1]} after",
                                                      STOPS + f"    tracing::info!(address = %settings.bind, {LISTENS[:-1]} after"))
        code, said = shop.household("update --wait")
        assert code != 0, said
        why = [line for line in shop.log().splitlines() if line.startswith("WordPerch: ")]
        shop.says(build, good)
        trial.same(before, volatile, "after a broken update")
        assert shop.mac()["installed"] == [build, good], shop.mac()
        assert shop.ai()[0] == listed, "the AI settings are the broken build's"
        say(f"a build that stops on real data ({broken[:12]}) switched back by itself: {why}")

        code, said = shop.household("rollback")
        assert code == 1 and "wordperch rollback" in said, said
        trial.wp.ask("rollback", timeout=900)
        shop.says(build - 1, first)
        trial.same(before, volatile, "after wordperch rollback")
        shop.works("push-iphone")
        asked = shop.mac()["asked"][-1]
        assert asked[1:3] == [build - 1, first], asked
        say(f"after wordperch rollback everything names {build - 1}, push-iphone included")

        mended = shop.commits("fix: mend", replaced("crates/server/src/main.rs", STOPS, ""))
        shop.works("update --wait")
        build += 2
        shop.says(build, mended)
        assert shop.mac()["installed"] == [build, mended]
        trial.same(before, volatile, "after one more household update --wait")
        say(f"one more household update --wait installed {build}")

        shop.works("takeover --go-back")
        trial.only_old()
        assert shop.running() == old
        say("household takeover --go-back returned to the old server, and household release names it")
    say(f"nix on this computer: {[one[:2] for one in shop.built]}")
