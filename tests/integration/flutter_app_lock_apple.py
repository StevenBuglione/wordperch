"""Walks through the app lock in an iPhone simulator with Face ID (#321).

    python3 tests/integration/flutter_app_lock_apple.py WORK     # on the Mac

It makes its own simulator and removes it at the end. The app is a copy with tool/lock_simulator.dart, which reads what
VoiceOver could read and taps by name. The copy also counts Face ID's questions and opens the app the way Spotlight and
the shortcut do, because nothing outside a simulator can press those. A simulator's Keychain hands out the secret
without asking for a face, which an iPhone must not do, so the copy asks before it reads the secret. The server is
flutter_apple.py's, on this Mac.
What it can't do: press Cancel on Face ID's own question, tap a notification or take a call.
"""
from http.server import ThreadingHTTPServer
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from threading import Thread
import time

from flutter_apple import BUNDLE, Fixture, TITLE, seed, sim

ROOT = Path(__file__).resolve().parents[2]
CODE, PHONE, SYSTEM = "246810", "com.apple.CoreSimulator.SimDeviceType.iPhone-17", "com.apple.CoreSimulator.SimRuntime.iOS-27-2"
STAGE = """set -euo pipefail
root=$1 stage=$2 desk=$3 platform=ios version=0.0.1 build=1
cd "$root/apps/flutter"
source "$root/tools/dev/flutter-stage.sh"
stage_reader "$stage"
stage_host "$stage"
cp tool/lock_simulator.dart "$stage/lib/"
cd "$stage"
locked_packages
flutter build ios --config-only --debug --simulator --no-pub --target=lib/lock_simulator.dart --dart-define="DESK=$desk"
"""
DOORS = """
enum LockLab {
  static func count() {
    let file = "%s/questions"
    let before = (try? String(contentsOfFile: file, encoding: .utf8)).flatMap(Int.init) ?? 0
    try? String(before + 1).write(toFile: file, atomically: true, encoding: .utf8)
  }

  static func keeps(_ entry: [String: Any]) -> OSStatus {
    let status = SecItemAdd(entry as CFDictionary, nil)
    try? "\\(status)".write(toFile: "%s/kept", atomically: true, encoding: .utf8)
    return status
  }

  static func listen() {
    for (name, open) in [("shortcut", shortcut), ("spotlight", spotlight)] {
      var token: Int32 = 0
      notify_register_dispatch("wordperch.lab." + name, &token, .main) { _ in open() }
    }
  }

  private static let shortcut = { _ = Task { @MainActor in try? await ContinueReading().perform() } }
  private static let spotlight = {
    let activity = NSUserActivity(activityType: CSSearchableItemActionType)
    activity.userInfo = [CSSearchableItemActivityIdentifier: "example"]
    guard let scene = UIApplication.shared.connectedScenes.first else { return }
    scene.delegate?.scene?(scene, continue: activity)
  }
}
"""

ASKS_FIRST = """context.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: reason) { passed, _ in
      guard passed else {
        DispatchQueue.main.async {
          Self.prompting = false
          reply(nil)
        }
        return
      }
      var found: CFTypeRef?"""


def staged(stage, desk):
    host = stage / "ios/Runner"
    shelf = host / "LibraryShelf.swift"
    shelf.write_text("import Security\nimport UIKit\nimport notify\n" + shelf.read_text() + DOORS % (desk, desk))
    for name, before, after in (("BiometricsBridge.swift", "Self.prompting = true", "Self.prompting = true; LockLab.count()"),
                                ("BiometricsBridge.swift", "SecItemAdd(entry as CFDictionary, nil)", "LockLab.keeps(entry)"),
                                ("BiometricsBridge.swift", "work.async {\n      var found: CFTypeRef?", ASKS_FIRST),
                                ("AppDelegate.swift", "biometrics = BiometricsBridge(", "LockLab.listen(); biometrics = BiometricsBridge(")):
        source = (host / name).read_text()
        assert before in source, (name, before)
        (host / name).write_text(source.replace(before, after))


class English(Fixture):
    def reply(self, body):
        if "ui.language" in body.get("values", {}):
            body = {"values": {**body["values"], "ui.language": "en"}}
        super().reply(body)


class Lab:
    def __init__(self, phone, desk):
        self.phone, self.desk, self.number = phone, desk, 0

    def ask(self, **words):
        self.number += 1
        asked = self.desk / "asked.json"
        part = asked.with_suffix(".part")
        part.write_text(json.dumps({"number": self.number, **words}))
        part.rename(asked)
        end = time.monotonic() + 30
        while time.monotonic() < end:
            try:
                told = json.loads((self.desk / "told.json").read_text())
                if told["number"] == self.number:
                    assert not (isinstance(told["answer"], dict) and "failed" in told["answer"]), told
                    self.state = told["state"]
                    return told["answer"]
            except (FileNotFoundError, json.JSONDecodeError):
                pass
            time.sleep(.1)
        raise AssertionError(f"the app didn't answer {words}")

    def labels(self):
        return self.ask()

    def find(self, pattern, seconds=30):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            seen = self.labels()
            if any(re.fullmatch(pattern, word, re.S) for word in seen):
                return
            time.sleep(.3)
        raise AssertionError((pattern, self.state, seen))

    def tap(self, pattern):
        self.find(pattern)
        end = time.monotonic() + 15
        while not self.ask(on=pattern):
            assert time.monotonic() < end, (pattern, self.state, self.labels())
            time.sleep(.3)

    def digits(self):
        for digit in CODE:
            self.tap(digit)

    def tells(self, name):
        sim("spawn", self.phone, "notifyutil", "-p", name)

    def face(self, matches):
        self.tells("com.apple.BiometricKit_Sim.pearl." + ("match" if matches else "nomatch"))

    def questions(self):
        file = self.desk / "questions"
        return int(file.read_text()) if file.exists() else 0

    def opens(self):
        sim("launch", self.phone, BUNDLE)

    def leaves(self):
        sim("launch", self.phone, "com.apple.Preferences")
        time.sleep(2)

    def starts(self):
        subprocess.run(["xcrun", "simctl", "terminate", self.phone, BUNDLE], capture_output=True, timeout=60)
        self.opens()

    def waits_for_a_question(self, begun):
        end = time.monotonic() + 60
        while self.questions() == begun:
            assert time.monotonic() < end, self.labels()
            time.sleep(.2)
        time.sleep(1)

    def gets_the_face_kept(self):
        """iOS gives up on a question it can't show within five seconds, which happens in a simulator that has just started."""
        kept, end = self.desk / "kept", time.monotonic() + 240
        while True:
            for _ in range(8):
                self.face(True)
                time.sleep(1)
                if kept.exists():
                    return
            assert time.monotonic() < end, "iOS never showed its question"
            print("Face ID's window didn't come in time, once more", flush=True)
            begun = self.questions()
            self.tap("Unlock with Face ID.*")
            self.waits_for_a_question(begun)

    def asks_once(self, begun):
        self.waits_for_a_question(begun)
        time.sleep(8)
        assert self.questions() == begun + 1, self.questions() - begun

    def is_closed(self):
        seen = self.labels()
        assert "WordPerch is locked" in " ".join(seen) and TITLE not in " ".join(seen), seen


def sees_faces(phone, home):
    """Someone has set up Face ID and allowed it for the app, as they would by tapping Allow once."""
    sim("spawn", phone, "notifyutil", "-s", "com.apple.BiometricKit.enrollmentChanged", "1")
    sim("spawn", phone, "notifyutil", "-p", "com.apple.BiometricKit.enrollmentChanged")
    with sqlite3.connect(home / "Library/TCC/TCC.db") as db:
        db.execute("INSERT OR REPLACE INTO access(service,client,client_type,auth_value,auth_reason,auth_version)"
                   " VALUES('kTCCServiceFaceID',?,0,2,2,1)", [BUNDLE])


def shows_nothing_in_the_switcher(home, work):
    """iOS keeps a picture of the app for the switcher. The middle of the newest one is a single colour."""
    pictures = sorted(home.glob("Library/SplashBoard/Snapshots/**/*.ktx"), key=lambda path: path.stat().st_mtime)
    assert pictures, "iOS kept no picture of the app"
    subprocess.run(["sips", "-s", "format", "bmp", pictures[-1], "--out", work / "switcher.bmp"], check=True, capture_output=True, timeout=60)
    drawn = (work / "switcher.bmp").read_bytes()
    start, wide, tall = (int.from_bytes(drawn[at:at + 4], "little", signed=True) for at in (10, 18, 22))
    size = int.from_bytes(drawn[28:30], "little") // 8
    line, tall = (wide * size + 3) // 4 * 4, abs(tall)
    middle = {drawn[(at := start + y * line + x * size):at + 3]
              for y in range(tall * 3 // 10, tall * 7 // 10, 5) for x in range(wide * 3 // 10, wide * 7 // 10, 5)}
    assert len(middle) == 1, f"{len(middle)} colours"


def check(lab, work, home):
    say = lambda words: print("lock:", words, flush=True)
    book = f".*{TITLE}.*"
    lab.find(book, 150)
    lab.tap("Account")
    lab.tap("Account\n.*")
    lab.tap("App lock.*")
    lab.find("Ask for a password when WordPerch opens.*")
    lab.tap("App lock")
    lab.find("Choose a password.*")
    lab.digits()
    lab.find("Type it again.*")
    lab.digits()
    lab.waits_for_a_question(0)
    lab.gets_the_face_kept()
    print("the Keychain said:", (lab.desk / "kept").read_text(), flush=True)
    lab.tap("Always ask.*")
    lab.find("WordPerch locks every time you leave it.*")
    say("it can be turned on with a password and Face ID")

    begun = lab.questions()
    lab.starts()
    lab.asks_once(begun)
    lab.is_closed()
    lab.face(True)
    lab.find(book, 60)
    say("a new start asks once, shows nothing meanwhile, and the right face opens the app")

    lab.leaves()
    shows_nothing_in_the_switcher(home, work)
    say("the picture for the app switcher is a plain cover")

    begun = lab.questions()
    lab.opens()
    lab.asks_once(begun)
    lab.face(False)
    time.sleep(3)
    lab.is_closed()
    say(f"another face is refused; Face ID's own question {'stays' if lab.state != 'resumed' else 'went away'}")
    lab.face(True)
    lab.find(book)

    for way in ("spotlight", "shortcut"):
        lab.leaves()
        begun = lab.questions()
        lab.opens()
        lab.tells("wordperch.lab." + way)
        lab.asks_once(begun)
        lab.is_closed()
        print(way, "while locked:", lab.labels(), flush=True)
        lab.face(True)
        time.sleep(5)
        print(way, "after unlocking:", lab.labels(), flush=True)
        lab.starts()
        lab.waits_for_a_question(begun + 1)
        lab.face(True)
        lab.find(book, 60)
        say(f"{way} waits behind the lock")


def built(work, desk):
    """The app for the simulator. A second run on the same Mac takes the one that is there."""
    app, note = work / "Runner.app", work / "made-from"
    sources = sorted(path for part in ("lib", "ios/Runner", "tool/lock_simulator.dart", "pubspec.lock")
                     for path in ([ROOT / "apps/flutter" / part] if (ROOT / "apps/flutter" / part).is_file()
                                  else (ROOT / "apps/flutter" / part).rglob("*")) if path.suffix in {".dart", ".swift", ".plist", ".lock"})
    made_from = sha256((STAGE + DOORS + ASKS_FIRST).encode() + b"".join(path.read_bytes() for path in sources)).hexdigest()
    if app.is_dir() and note.is_file() and note.read_text() == made_from:
        return app
    shutil.rmtree(app, ignore_errors=True)
    sdks = [str(Path.home() / ".cache/wordperch" / sdk / "bin") for sdk in ("sdk-3.50.3/flutter", "flutter-review/sdk")]
    env = {**os.environ, "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "FLUTTER_SUPPRESS_ANALYTICS": "true",
           "COCOAPODS_DISABLE_STATS": "true", "PATH": ":".join([*sdks, os.environ["PATH"], "/opt/homebrew/bin"])}
    with tempfile.TemporaryDirectory(prefix="wordperch-lock-") as folder:
        folder = Path(folder).resolve()
        stage = folder / "app"
        subprocess.run(["bash", "-c", STAGE, "stage", ROOT, stage, desk], check=True, timeout=1200, env=env)
        staged(stage, desk)
        subprocess.run(["xcodebuild", "-quiet", "-workspace", stage / "ios/Runner.xcworkspace", "-scheme", "Runner",
                        "-configuration", "Debug", "-sdk", "iphonesimulator", "-destination", "generic/platform=iOS Simulator",
                        "-derivedDataPath", folder / "DerivedData", f"ARCHS={os.uname().machine}",
                        "COMPILER_INDEX_STORE_ENABLE=NO", "build"], check=True, timeout=1500, env=env)
        shutil.move(folder / "DerivedData/Build/Products/Debug-iphonesimulator/Runner.app", app)
    note.write_text(made_from)
    return app


def run(work):
    desk = work / "desk"
    desk.mkdir(parents=True, exist_ok=True)
    app = built(work, desk)
    for name in ("asked.json", "told.json", "questions", "kept"):
        (desk / name).unlink(missing_ok=True)
    phone = sim("create", "WordPerch app lock check", PHONE, SYSTEM)
    server = ThreadingHTTPServer(("127.0.0.1", 0), English)
    Thread(target=server.serve_forever, daemon=True).start()
    try:
        subprocess.run(["xcrun", "simctl", "bootstatus", phone, "-b"], check=True, timeout=600, stdout=subprocess.DEVNULL)
        sim("install", phone, app)
        home = Path(sim("get_app_container", phone, BUNDLE, "data"))
        seed(server.server_port, home / "Library/Preferences" / f"{BUNDLE}.plist",
             home / "Library/Application Support/saved/book-example")
        sees_faces(phone, home.parents[3])
        lab = Lab(phone, desk)
        lab.opens()
        check(lab, work, home)
    except BaseException:
        said = subprocess.run(["xcrun", "simctl", "spawn", phone, "log", "show", "--last", "3m", "--style", "compact", "--predicate",
                               'process == "Runner"'], capture_output=True, text=True, timeout=120).stdout
        (work / "app.log").write_text(said)
        running = subprocess.run(["xcrun", "simctl", "spawn", phone, "launchctl", "list"], capture_output=True, text=True).stdout
        for number in re.findall(rf"^(\d+)\t.*{re.escape(BUNDLE)}", running, re.M):
            stacks = subprocess.run(["sample", number, "2"], capture_output=True, text=True, timeout=60).stdout
            (work / "stacks.txt").write_text(stacks)
        raise
    finally:
        subprocess.run(["xcrun", "simctl", "io", phone, "screenshot", work / "last.png"], timeout=60)
        subprocess.run(["xcrun", "simctl", "shutdown", phone], timeout=120)
        subprocess.run(["xcrun", "simctl", "delete", phone], timeout=120)
        server.shutdown()


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    run(Path(sys.argv[1]).resolve())
