"""Writes, turns and uses the keyboard on an iPad simulator, with iOS's own keyboard and keys (#7).

    tools/dev/lock mac -- python3 tests/integration/flutter_ipad.py PICTURES     # from the computer with the server

It starts a throwaway server here, lets the Mac reach it at the same loopback address over SSH, and runs itself there
through tools/dev/remote. On the Mac it builds the app, makes its own simulator and removes it at the end. An interface
test (ios/TabletTests) taps, turns and types for it: letters go through the keys on the screen, shortcuts through a
keyboard that iOS takes for a connected one. A simulator is not an iPad: VoiceOver, touch and speed need the real one.

It has not passed yet. Its first two runs got as far as typing the server's address with iOS's keyboard on the screen.
Return on the connected keyboard didn't connect there, and it isn't known whether the app or this check is the reason.
"""
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import signal
import subprocess
import sys
import tempfile
from threading import Thread
import time

ROOT = Path(__file__).resolve().parents[2]
NAME = "WordPerch iPad check"
BUNDLE, HANDS = "com.wordperch.app", "com.wordperch.tabletcheck"
SYSTEM = "com.apple.CoreSimulator.SimRuntime.iOS-27-2"
SHOTS = "apps/flutter/build/ipad-check"
KEYBOARD, KEY, BUTTON = 19, 20, 9
NOTE, OLD = r"Who agreed to keep the lantern lit\?.*", "Jory promised"


def sim(*words, seconds=300, check=True):
    return subprocess.run(["xcrun", "simctl", *words], check=check, capture_output=True, text=True, timeout=seconds).stdout


def project(work):
    """An Xcode project with nothing but the interface test. Over SSH no debugger attaches, so the scheme names none."""
    settings = {"PRODUCT_NAME": "Hands", "PRODUCT_BUNDLE_IDENTIFIER": HANDS, "GENERATE_INFOPLIST_FILE": "YES",
                "SDKROOT": "iphonesimulator", "IPHONEOS_DEPLOYMENT_TARGET": "18.0", "SWIFT_VERSION": "5.0",
                "CODE_SIGN_IDENTITY": "-", "TARGETED_DEVICE_FAMILY": "1,2", "ONLY_ACTIVE_ARCH": "YES",
                "ALWAYS_SEARCH_USER_PATHS": "NO"}
    source = str(ROOT / "apps/flutter/ios/TabletTests/TabletHands.swift")
    parts = {
        "project": {"isa": "PBXProject", "buildConfigurationList": "all", "compatibilityVersion": "Xcode 14.0",
                    "mainGroup": "files", "targets": ["target"]},
        "files": {"isa": "PBXGroup", "children": ["source", "product"], "sourceTree": "<group>"},
        "source": {"isa": "PBXFileReference", "lastKnownFileType": "sourcecode.swift", "path": source,
                   "sourceTree": "<absolute>"},
        "product": {"isa": "PBXFileReference", "explicitFileType": "wrapper.cfbundle", "path": "Hands.xctest",
                    "sourceTree": "BUILT_PRODUCTS_DIR"},
        "compiled": {"isa": "PBXBuildFile", "fileRef": "source"},
        "sources": {"isa": "PBXSourcesBuildPhase", "files": ["compiled"]},
        "target": {"isa": "PBXNativeTarget", "name": "Hands", "productName": "Hands", "productReference": "product",
                   "productType": "com.apple.product-type.bundle.ui-testing", "buildConfigurationList": "configs",
                   "buildPhases": ["sources"], "buildRules": [], "dependencies": []},
        "configs": {"isa": "XCConfigurationList", "buildConfigurations": ["debug"], "defaultConfigurationName": "Debug"},
        "debug": {"isa": "XCBuildConfiguration", "name": "Debug", "buildSettings": settings},
        "all": {"isa": "XCConfigurationList", "buildConfigurations": ["plain"], "defaultConfigurationName": "Debug"},
        "plain": {"isa": "XCBuildConfiguration", "name": "Debug", "buildSettings": {}},
    }
    ids = {name: f"{number:024X}" for number, name in enumerate(parts, 1)}
    links = {"buildConfigurationList", "mainGroup", "targets", "children", "fileRef", "files", "productReference",
             "buildPhases", "buildConfigurations"}

    def linked(value):
        return [ids[one] for one in value] if isinstance(value, list) else ids[value]

    objects = {ids[name]: {key: linked(value) if key in links else value for key, value in part.items()}
               for name, part in parts.items()}
    folder = work / "Hands.xcodeproj"
    schemes = folder / "xcshareddata/xcschemes"
    schemes.mkdir(parents=True)
    (folder / "project.pbxproj").write_bytes(plistlib.dumps(
        {"archiveVersion": "1", "objectVersion": "56", "classes": {}, "objects": objects, "rootObject": ids["project"]}))
    (schemes / "Hands.xcscheme").write_text(f"""<?xml version="1.0" encoding="UTF-8"?>
<Scheme version="1.7"><TestAction buildConfiguration="Debug" selectedDebuggerIdentifier=""
 selectedLauncherIdentifier="Xcode.IDEFoundation.Launcher.PosixSpawn"><Testables><TestableReference skipped="NO">
<BuildableReference BuildableIdentifier="primary" BlueprintIdentifier="{ids['target']}" BuildableName="Hands.xctest"
 BlueprintName="Hands" ReferencedContainer="container:Hands.xcodeproj"/></TestableReference></Testables></TestAction></Scheme>
""")
    return folder


class Tablet:
    def __init__(self, device, desk, pictures, hands):
        self.device, self.desk, self.pictures, self.hands, self.number = device, desk, pictures, hands, 0

    def order(self, act, seconds=90, **more):
        self.number += 1
        part = self.desk / "asked.part"
        part.write_text(json.dumps({"number": self.number, "act": act, **more}))
        part.replace(self.desk / "asked.json")
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            assert self.hands.poll() is None, "the interface test ended"
            try:
                told = json.loads((self.desk / "told.json").read_text())
            except (FileNotFoundError, json.JSONDecodeError):
                told = {"number": 0}
            if told["number"] == self.number:
                assert not told.get("trouble"), (act, more, told["trouble"])
                return told["seen"]
            time.sleep(.1)
        raise AssertionError(f"no answer to {act} {more}")

    def see(self):
        return [{**one, "said": ", ".join(w for w in (one["label"], one["value"] or one["hint"]) if w).replace("\n", ", ")}
                for one in self.order("see")]

    def say(self, name):
        seen = self.see()
        print("SCREEN", name, [one["said"][:60] for one in seen if one["kind"] != KEY], flush=True)
        return seen

    def find(self, pattern, seconds=30, kind=None):
        end = time.monotonic() + seconds
        while True:
            seen = self.see()
            for one in reversed(seen):
                if re.fullmatch(pattern, one["said"], re.S | re.I) and one["frame"][2] > 0 and kind in (None, one["kind"]):
                    return one
            if time.monotonic() > end:
                raise AssertionError((pattern, [one["said"][:60] for one in seen if one["kind"] != KEY]))
            time.sleep(.4)

    def tap(self, pattern, **more):
        x, y, width, height = self.find(pattern, **more)["frame"]
        self.order("tap", x=x + width / 2, y=y + height / 2)
        time.sleep(1.2)

    def letters(self, word):
        for letter in word:
            self.tap_key(letter)

    def tap_key(self, letter):
        x, y, width, height = self.find(re.escape(letter), kind=KEY)["frame"]
        self.order("tap", x=x + width / 2, y=y + height / 2)

    def key(self, name, *held):
        self.order("key", words=name, held=list(held))
        time.sleep(1.2)

    def turn(self, way):
        self.order("turn", words=way)
        time.sleep(3)

    def picture(self, name):
        self.order("picture", words=name)
        shutil.copy(self.desk / f"{name}.png", self.pictures / f"{name}.png")

    def keyboard(self):
        return any(one["kind"] == KEYBOARD and one["frame"][3] > 100 for one in self.see())

    def draft(self, *words):
        """The one note being written, with everything typed so far."""
        said = [one["said"] for one in self.see() if one["kind"] != KEY and all(w.lower() in one["said"].lower() for w in words)]
        assert said, (words, self.say("no draft"))
        return said[0]


def lets_it_run(device, hands):
    """Xcode 26.6 on macOS 27.3 leaves the test's app stopped (state T). Only the one in this simulator is continued."""
    while hands.poll() is None:
        for line in subprocess.run(["ps", "-axo", "pid=,stat=,command="], capture_output=True, text=True).stdout.splitlines():
            pid, state, command = line.split(None, 2)
            if state.startswith("T") and re.search(rf"/{device}/.*/Hands-Runner\.app/Hands-Runner$", command):
                os.kill(int(pid), signal.SIGCONT)
        time.sleep(1)


def removed(device):
    """Shuts the simulator down and deletes it, and says so when the Mac doesn't manage either in time."""
    for act, seconds in (("shutdown", 120), ("delete", 60)):
        try:
            sim(act, device, seconds=seconds, check=False)
        except subprocess.TimeoutExpired:
            print(f"LEFT BEHIND: simctl {act} {device} gave no answer in {seconds} s", flush=True)
    if device in sim("list", "devices", seconds=60):
        raise SystemExit(f"flutter_ipad: the simulator {device} could not be deleted")


def calms_down():
    """A new simulator keeps every processor busy for some minutes, and a key then takes longer than the test waits."""
    end = time.monotonic() + 600
    while os.getloadavg()[0] > os.cpu_count() and time.monotonic() < end:
        time.sleep(5)
    print("LOAD", os.getloadavg()[0], "on", os.cpu_count(), flush=True)


def signs_in(tablet, origin, passphrase):
    tablet.say("Welcome")
    tablet.tap(r".*(Server address|books\.example\.com).*")
    paste(tablet, origin)
    tablet.key("return")
    time.sleep(4)
    if any(one["said"].startswith("Username") for one in tablet.see()):
        print("RETURN connects", flush=True)
    else:
        print("RETURN does nothing", flush=True)
        tablet.tap("go", kind=BUTTON)
    tablet.tap("Username.*")
    paste(tablet, "reader")
    tablet.tap("Password.*")
    paste(tablet, passphrase)
    tablet.tap("go|done|return", kind=BUTTON)
    tablet.tap("Start reading", seconds=60)
    time.sleep(2)


def paste(tablet, words):
    for letter in words:
        tablet.order("key", words=letter, held=[])


def writes_and_turns(tablet):
    tablet.tap("Notebook.*")
    tablet.tap("All .*notes.*")
    tablet.tap(NOTE)
    tablet.tap("Edit note")
    tablet.say("Editor")
    tablet.tap(rf"(Answer.*|{OLD}.*)")
    assert tablet.keyboard(), "tapping the note brings no keyboard"
    tablet.key("return")
    tablet.say("After Return in the note")
    tablet.letters("draft")
    tablet.draft("draft", OLD)
    for way in ("landscape", "portrait"):
        tablet.turn(way)
        tablet.picture(f"writing-{way}")
        tablet.draft("draft", OLD)
        assert tablet.keyboard(), f"the keyboard went away in {way}"
        tablet.letters(way[:4])
        tablet.draft("draft", way[:4], OLD)
        print("PASS writing goes on in", way, flush=True)
    tablet.key("s", "command")
    tablet.find("Edit note")
    print("PASS Command S saves", flush=True)


def uses_keys(tablet):
    tablet.key("escape")
    tablet.say("Escape from the note")
    tablet.picture("escape-1")
    tablet.key("f", "command")
    tablet.say("Command F")
    tablet.picture("find-notes")
    tablet.key("escape")
    tablet.say("Escape from the search")


def looks_around(tablet, name):
    for page in ("Home", "Library", "Notebook"):
        tablet.tap(f"{page}(,.*)?")
        for way in ("landscape", "portrait"):
            tablet.turn(way)
            tablet.picture(f"{name}-{page.lower()}-{way}")
        tablet.say(f"{name} {page}")


def on_the_mac(origin, passphrase):
    older = [line.strip() for line in sim("list", "devices", seconds=60).splitlines() if NAME in line]
    if older:
        raise SystemExit(f"flutter_ipad: an earlier run's simulator is still there: {older}")
    pictures = ROOT / SHOTS
    shutil.rmtree(pictures, ignore_errors=True)
    pictures.mkdir(parents=True)
    subprocess.run([ROOT / "tools/dev/flutter-native", "simulator"], cwd=ROOT, check=True, timeout=1500)
    app = next((ROOT / "apps/flutter/build").rglob("Runner.app"))
    kinds = json.loads(sim("list", "devicetypes", "-j"))["devicetypes"]
    kind = next(k["identifier"] for k in kinds if re.fullmatch(r"iPad Pro 11-inch \(M\d\)", k["name"]))
    with tempfile.TemporaryDirectory(prefix="wordperch-ipad-") as temporary:
        work = Path(temporary).resolve()
        folder = project(work)
        device = sim("create", f"{NAME} {os.getpid()}", kind, SYSTEM).strip()
        hands = None
        try:
            sim("bootstatus", device, "-b", seconds=600)
            calms_down()
            sim("install", device, app)
            hands = subprocess.Popen(
                ["xcodebuild", "-quiet", "test", "-project", folder, "-scheme", "Hands", "-configuration", "Debug",
                 "-destination", f"platform=iOS Simulator,id={device}", "-derivedDataPath", work / "built",
                 "-parallel-testing-enabled", "NO", "COMPILER_INDEX_STORE_ENABLE=NO"],
                env={**os.environ, "TEST_RUNNER_DESK": str(work)}, stdout=sys.stderr)
            Thread(target=lets_it_run, args=(device, hands), daemon=True).start()
            tablet = Tablet(device, work, pictures, hands)
            tablet.order("see", seconds=400)
            try:
                signs_in(tablet, origin, passphrase)
                tablet.say("Home")
                writes_and_turns(tablet)
                uses_keys(tablet)
                looks_around(tablet, "plain")
                sim("ui", device, "content_size", "accessibility-large")
                sim("spawn", device, "defaults", "write", "com.apple.Accessibility", "ReduceMotionEnabled", "-bool", "YES")
                tablet.order("restart")
                time.sleep(6)
                looks_around(tablet, "large")
            except BaseException:
                tablet.picture("stopped")
                raise
            tablet.number += 1
            (work / "asked.json").write_text(json.dumps({"number": tablet.number, "act": "end"}))
            hands.wait(timeout=60)
        finally:
            if hands and hands.poll() is None:
                hands.terminate()
            removed(device)
    print("flutter_ipad: passed", flush=True)


def from_here(pictures):
    sys.path[:0] = [str(ROOT / "tools/dev"), str(ROOT / "tests/integration")]
    from importlib.machinery import SourceFileLoader
    from importlib.util import module_from_spec, spec_from_loader
    from flutter_contract import reading_server
    from flutter_native import PASSPHRASE

    loader = SourceFileLoader("remote", str(ROOT / "tools/dev/remote"))
    remote = module_from_spec(spec_from_loader("remote", loader))
    loader.exec_module(remote)
    import tomllib
    machine = tomllib.loads(remote.INVENTORY.read_text())["machines"]["mac"]["ssh"]
    with reading_server() as (server, book):
        port = server.origin.rsplit(":", 1)[1]
        tunnel = subprocess.Popen([*remote.SSH, "-o", "ExitOnForwardFailure=yes", "-R",
                                   f"127.0.0.1:{port}:127.0.0.1:{port}", machine, "cat"], stdin=subprocess.PIPE)
        try:
            done = subprocess.run([ROOT / "tools/dev/remote", "run", "mac", "--role", "ios", "--back", SHOTS, "--",
                                   "python3", "tests/integration/flutter_ipad.py", "--at", server.origin, PASSPHRASE], cwd=ROOT)
            _, reader = server.sign_in()
            print("SAVED", [n["body"] for n in server.request(f"books/{book}/notes", session=reader)[0]["notes"]], flush=True)
        finally:
            tunnel.stdin.close()
            tunnel.terminate()
    if (ROOT / SHOTS).is_dir():
        shutil.copytree(ROOT / SHOTS, pictures, dirs_exist_ok=True)
    raise SystemExit(done.returncode)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--at"]:
        on_the_mac(*sys.argv[2:])
    elif len(sys.argv) == 2:
        from_here(Path(sys.argv[1]))
    else:
        raise SystemExit(__doc__)
