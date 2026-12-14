"""Edit a notebook note on a disposable Android phone and tablet while the server can't be reached.

The edit has to stay on the device, say it is waiting, and reach the server once the connection
returns. Uses a synthetic library and the debug app; no private account, book or model is involved.
"""
import argparse
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from uuid import uuid4
from xml.etree import ElementTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from android_emulator import emulator_app
from intelligence_demo import STORY, fixture_server, stop, synthetic_reading, wait_for_server

SIZES = {"phone": ("900x1956", "360"), "tablet": ("1944x2592", "360")}


def run(adb, screens):
    def shell(*args):
        return adb("shell", *args)

    def nodes():
        for _ in range(5):
            if b"dumped to:" in shell("uiautomator", "dump", "/data/local/tmp/notebook.xml"):
                root = ElementTree.fromstring(adb("exec-out", "cat", "/data/local/tmp/notebook.xml"))
                return [n for n in root.iter("node") if n.get("package") == "com.wordperch.app"]
        return []

    def labelled(label, node):
        return label in (node.get("text"), node.get("content-desc"), node.get("class"))

    def find(label, timeout=20):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            for node in nodes():
                if labelled(label, node):
                    return node
            time.sleep(.5)
        seen = sorted({n.get("text") or n.get("content-desc") for n in nodes()} - {"", None})
        if screens:
            (screens / "missing.png").write_bytes(adb("exec-out", "screencap", "-p"))
        raise AssertionError(f"Missing on screen: {label}. Showing: {seen}")

    def gone(label, timeout=20):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if not any(labelled(label, n) for n in nodes()):
                return
            time.sleep(.5)
        raise AssertionError("Still on screen: " + label)

    def tap(label):
        left, top, right, bottom = map(int, re.findall(r"\d+", find(label).get("bounds")))
        shell("input", "tap", str((left + right) // 2), str((top + bottom) // 2))
        time.sleep(.6)

    def hide_keyboard():
        if b"mInputShown=true" in shell("dumpsys", "input_method"):
            shell("input", "keyevent", "KEYCODE_BACK")
            time.sleep(.4)

    def enter(value, replace=False):
        tap("android.widget.EditText")
        if replace:
            shell("input", "keycombination", "KEYCODE_CTRL_LEFT", "KEYCODE_A")
            shell("input", "keyevent", "KEYCODE_DEL")
        shell("input", "text", value.replace(" ", "%s"))
        time.sleep(.4)
        hide_keyboard()

    def capture(name):
        if screens:
            time.sleep(.6)
            (screens / (name + ".png")).write_bytes(adb("exec-out", "screencap", "-p"))

    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        def admin(command):
            return subprocess.check_output([server, "admin", command], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        running = []

        def start():
            running.append(subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
            wait_for_server(wp, running[-1])

        start()
        try:
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            book = synthetic_reading(tmp / "db", open_book=lambda b: wp.request(
                f"books/{b}/prepare", method="POST", session=reader)[0])
            notes = {}
            for size in SIZES:
                notes[size] = str(uuid4())
                wp.request(f"books/{book}/notes", session=reader, status=201, body=dict(
                    id=notes[size], body=f"A promise at dusk on the {size}.", quote=STORY, href="a.xhtml",
                    start=0, end=len(STORY), chapter=1))

            def entry(note):
                return next(n for n in wp.request("notebook", session=reader)[0]["notes"] if n["id"] == note)

            port = env["WORDPERCH_PORT"]
            link = ("reverse", "tcp:" + port, "tcp:" + port)
            adb(*link)
            shell("wm", "size", SIZES["phone"][0])
            shell("wm", "density", SIZES["phone"][1])
            shell("am", "start", "-W", "-n", "com.wordperch.app/.MainActivity")
            enter(wp.origin)
            tap("Continue")
            tap("Use an API key instead")
            enter("synthetic-reader")
            tap("Sign in")
            # First launch asks three questions; the defaults will do.
            tap("Page")
            tap("Start reading")
            for size, (pixels, density) in SIZES.items():
                note, original = notes[size], f"A promise at dusk on the {size}."
                mine = f"Jory kept the lantern lit on the {size}."
                shell("wm", "size", pixels)
                shell("wm", "density", density)
                time.sleep(2)
                tap("Notebook")
                tap(original)
                tap("Edit note")
                enter(mine, replace=True)
                revision = entry(note)["revision"]

                # Without the server, the edit stays on this device and says it is waiting.
                stop(running.pop())
                tap("Save changes")
                find("Waiting to sync")
                find(mine)
                capture(f"android-{size}-waiting")
                start()
                assert entry(note)["body"] == original, size + " changed the server while it was unreachable"

                # The server is back: the notebook sends the edit on its next attempt.
                deadline = time.monotonic() + 60
                while time.monotonic() < deadline and entry(note)["body"] != mine:
                    time.sleep(1)
                saved = entry(note)
                assert saved["body"] == mine and saved["revision"] == revision + 1, (size, saved)
                gone("Waiting to sync")
                find(mine)
                capture(f"android-{size}-sent")
                if size == "phone":
                    shell("input", "keyevent", "KEYCODE_BACK")
                print(size, "kept the offline edit and sent it once the server was back")
        finally:
            for process in running:
                stop(process)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("This check requires Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="New directory for synthetic captures")
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(mode=0o700, parents=True)
    with TemporaryDirectory() as folder, emulator_app(Path(folder), tv=False) as adb:
        run(adb, args.screens)
