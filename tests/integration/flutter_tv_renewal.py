"""A paired Android TV whose saved sign-in can no longer be read: pairing again, with the app killed on the way.

    tools/dev/lock emulator-tv -- python3 tests/integration/flutter_tv_renewal.py

It needs `tools/dev/flutter-native emulator` and a Rust server (tests/integration/servers.py). The TV is a disposable
emulator. The key of its storage is damaged on purpose, first only until the next start and then for good.
"""
import base64
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/dev"))
import sealed_tests  # noqa: E402,F401

from android_emulator import emulator_app  # noqa: E402
from flutter_contract import reading_server  # noqa: E402
from flutter_native import APP, NATIVE, Device  # noqa: E402

PREFS = "shared_prefs/"
HOME = "Listen|Start reading|Continue reading"
WRITTEN = "the new pairing was on the disk"
WAITS = (WRITTEN, WRITTEN, WRITTEN, 0, .03, .06, .09, .11, .13, .15, .17, .2, .3)


class Television(Device):
    def file(self, name):
        try:
            return self.shell("run-as", self.app, "cat", f"'{PREFS}{name}.xml'")
        except subprocess.CalledProcessError:
            return b""

    def state(self):
        text = self.file("wordperch.vault")
        values = {i.get("name"): int(i.get("value")) for i in ElementTree.fromstring(text).iter("int")} if text.strip() else {}
        return tuple(values.get(name, 0) for name in ("current", "begun", "last"))

    def key_file(self):
        current = self.state()[0]
        return "FlutterSecureKeyStorage" + (f":wordperch.vault.{current}" if current else "")

    def put(self, name, text):
        kept = base64.b64encode(text).decode()
        self.shell("run-as", self.app, "sh", "-c", f"'echo {kept} | base64 -d > \"{PREFS}{name}.xml\"'")

    def launch(self):
        """Starts the app. After a kill the TV's own start screen can come up later than the app and cover it."""
        super().launch()
        for _ in range(4):
            time.sleep(2)
            if f"{self.app}/".encode() not in self.shell("dumpsys window | grep mCurrentFocus"):
                self.shell("am", "start", "-W", "-n", self.app + "/" + APP + ".MainActivity")

    def damage(self):
        """Stops the app and makes the key of its storage unreadable. Returns what puts it right again."""
        self.shell("am", "force-stop", self.app)
        name = self.key_file()
        good = self.file(name)
        bad = re.sub(rb"(<string name=\"[^\"]+\">)[^<]{12}", rb"\1AAAAAAAAAAAA", good)
        assert good != bad, name
        self.put(name, bad)
        return lambda: self.put(name, good)

    def code(self):
        return self.wait("pairing code", "[A-Z0-9]{8}")[0]

    def approve(self, code, reader):
        found, _ = self.wp.request("pairings/review", body={"code": code}, session=reader)
        self.wp.request(f"pairings/{found['id']}/approve", body={"code": code}, session=reader, status=204)

    def first_pairing(self, reader):
        self.launch()
        self.wait("Connect to your server")
        self.keys("DPAD_DOWN", "DPAD_CENTER")
        for _ in range(20):
            if b"mInputShown=true" in self.shell("dumpsys", "input_method"):
                break
            time.sleep(.2)
        self.shell("input", "text", self.wp.origin)
        self.wait(self.wp.origin)
        self.keys("ENTER")
        self.approve(self.code(), reader)
        self.home()

    def home(self):
        self.wait("Home", HOME)

    def kill_in_the_renewal(self, wait, pair):
        """Pairs, and kills the app without a goodbye `wait` seconds after the renewal began, or once WRITTEN.

        Returns whether the renewal was still going on. The watcher runs on the TV and starts before the pairing.
        """
        before = self.state()[2]
        sign = (f"name=.[^_] {PREFS}wordperch.vault.{before + 1}.xml" if wait == WRITTEN
                else f"last..value=.{before + 1}. {PREFS}wordperch.vault.xml")
        script = (f"n=0; while [ $n -lt 9000 ]; do if grep -q {sign} 2>/dev/null; then "
                  f"sleep {0 if wait == WRITTEN else wait}; kill -9 $(pidof {self.app}); exit 0; fi; n=$((n+1)); done; exit 1")
        with ThreadPoolExecutor() as watching:
            watcher = watching.submit(self.shell, "run-as", self.app, "sh", "-c", f"'{script}'")
            time.sleep(1)
            pair()
            watcher.result()
        if self.state()[2] == before:
            raise AssertionError("The app was stopped before the renewal began")
        return self.state()[1] > 0


def run():
    with tempfile.TemporaryDirectory() as tmp, reading_server() as (wp, _), \
            emulator_app(Path(tmp), tv=True, apk=NATIVE / "emulator/reader.apk") as adb:
        check(Television(adb, wp, True), wp)


def check(tv, wp):
    _, reader = wp.sign_in()
    tv.first_pairing(reader)
    during = 0
    for passing in (True, False):
        for wait in WAITS:
            mend = tv.damage()
            tv.launch()
            code = tv.code()
            cut = tv.kill_in_the_renewal(wait, lambda: tv.approve(code, reader))
            during += cut
            if passing:
                mend()
            before = tv.state()
            tv.launch()
            shown, _ = tv.wait("Home or a pairing code", HOME + "|[A-Z0-9]{8}")
            paired = not re.fullmatch("[A-Z0-9]{8}", shown)
            print(f"{'passing' if passing else 'lasting'} damage, killed {'when ' + wait if wait == WRITTEN else f'after {wait} s'}, renewal {'cut' if cut else 'done'}: "
                  f"{'still paired' if paired else 'asks to pair again'} (storage {before} then {tv.state()})", flush=True)
            if passing and cut and not paired:
                raise AssertionError("A pairing that could be read again was lost")
            if not cut and not paired:
                raise AssertionError("A finished renewal lost the new pairing")
            if not paired:
                tv.approve(tv.code(), reader)
                tv.home()
            tv.launch()
            tv.home()
    if during < 4:
        raise AssertionError(f"Only {during} kills came during a renewal, so this proves little")
    print("Verified that a pairing survives a kill during the renewal of its storage", flush=True)


if __name__ == "__main__":
    run()
