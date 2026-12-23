"""Exercise both Android note editors against a disposable reader and a new AVD."""
import argparse
import base64
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory
import time
from xml.etree import ElementTree

from android_emulator import emulator_app
from flutter_contract import reading_server
from flutter_native import Device, NATIVE


class Editor(Device):
    def __init__(self, adb, wp, book, form):
        super().__init__(adb, wp, preview=True)
        self.book = book
        self.shots = NATIVE / "editor" / form
        self.shots.mkdir(parents=True, exist_ok=True)
        _, self.reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})

    def capture(self, step):
        (self.shots / (step + ".png")).write_bytes(self.adb("exec-out", "screencap", "-p"))

    def rotate(self, rotation):
        self.shell("wm", "user-rotation", "lock", rotation)
        time.sleep(1.5)

    def start(self):
        self.shell("settings", "put", "secure", "show_ime_with_hard_keyboard", "1")
        self.rotate(0)
        self.launch()
        self.tap("Server address", r"(?s).*Server address.*")
        self.enter(self.wp.origin)
        self.tap("Use a Kavita API key")
        self.tap("Kavita API key")
        self.enter("synthetic-reader")
        self.tap("Start reading")
        self.path = [self.tap("Notebook"),
                     self.tap("All highlights and notes", r"(?s)All highlights and notes.*"),
                     *(self.tap(label) for label in ("New note", "The Lantern"))]
        self.wait("Save")

    def reopen(self):
        # UIAutomator enables accessibility, which selects the accessible TextField.
        # Relaunch without a semantics request and replay the three taps we measured
        # on this device. Verify the two AppFlowy paragraphs after typing.
        self.rotate(0)
        self.launch()
        time.sleep(6)
        for center in self.path:
            self.shell("input", "tap", *center)
            time.sleep(2)

    def notes(self):
        return self.wp.request(f"books/{self.book}/notes", session=self.reader)[0]["notes"]

    def write(self, label):
        first, last = label + " line", "Second line on rotation"
        before = {n["id"] for n in self.notes()}
        time.sleep(.8)
        self.shell("input", "text", first.replace(" ", "%s"))
        time.sleep(.5)
        self.keys("ENTER")
        self.shell("input", "text", "Second%sline")
        time.sleep(.9)
        self.capture(label + "-original")
        self.rotate(1)
        self.shell("input", "text", "%son%srotation")
        time.sleep(.6)
        self.capture(label + "-rotated")
        body = first + "\n" + last
        if label == "Accessible":
            _, node = self.wait(body)
            if node.get("class") != "android.widget.EditText" or node.get("hint") != "Thought":
                raise AssertionError("Missing accessible note field")
        else:
            for paragraph in (first, last):
                _, node = self.wait(paragraph)
                if node.get("class") != "android.view.View":
                    raise AssertionError("Expected AppFlowy paragraphs")
        self.tap("Save")
        self.wait("Edit note")
        saved, = [note for note in self.notes() if note["id"] not in before]
        if saved["body"] != body or not saved["quote"] or (
                saved["end"] - saved["start"] != len(saved["quote"].encode("utf-16-le")) // 2):
            raise AssertionError("Position or draft changed on save")
        print(label, "multiline input, rotation and anchored save passed", flush=True)
        return saved

    def pending(self):
        contents = self.shell("run-as", self.app, "cat", "shared_prefs/wordperch.xml")
        prefs = ElementTree.fromstring(contents)
        who = prefs.findtext("string[@name='notes.lastReader']") or ""
        if not who.startswith(self.wp.origin + ".reader."):
            raise AssertionError("Wrong owner for local notes")
        raw = prefs.findtext("string[@name='notes.waiting." + who + "']")
        return json.loads(raw) if raw else []

    def select_all(self):
        # adb input keycombination drops the Ctrl modifier in Flutter on API 36.
        # Use Android's virtual USB keyboard in this disposable AVD instead.
        commands = [
            dict(command="register", name="Notebook fixture", vid=1234, pid=5678, bus="usb",
                 configuration=[dict(type="UI_SET_EVBIT", data=["EV_KEY"]),
                                dict(type="UI_SET_KEYBIT", data=["KEY_LEFTCTRL", "KEY_A", "KEY_Q"])]),
            dict(command="delay", duration=1200),
        ]
        for key, down in (("KEY_LEFTCTRL", 1), ("KEY_A", 1), ("KEY_A", 0), ("KEY_LEFTCTRL", 0)):
            commands.append(dict(command="inject", events=["EV_KEY", key, down, "EV_SYN", "SYN_REPORT", 0]))
            commands.append(dict(command="delay", duration=120))
        payload = "\n".join(json.dumps(dict(id=1, **c)) for c in commands)
        data = base64.b64encode(payload.encode()).decode()
        self.shell("echo", data, "|", "base64", "-d", "|", "uinput", "-")
        time.sleep(.5)

    def offline(self, original):
        self.rotate(0)
        self.tap("Edit note")
        # Flutter exposes either a single EditText or one node per paragraph.
        first, last = original["body"].split("\n")
        current, _ = self.wait(first, re.escape(first) + "|" + re.escape(original["body"]))
        if current == first:
            self.wait(last)
        # Exercise Select All on the existing AppFlowy paragraphs with the
        # Android keyboard open. A composing word must not absorb the shortcut.
        self.select_all()
        self.capture("select-all")
        self.keys("DEL")
        self.shell("input", "text", "Edited%soffline")
        self.keys("ENTER")
        self.shell("input", "text", "Second%sthought")
        expected = "Edited offline\nSecond thought"
        if current == first:
            self.wait("Edited offline")
            self.wait("Second thought")
        else:
            self.wait(expected)
        port = "tcp:" + self.wp.origin.split(":")[-1]
        self.adb("reverse", "--remove", port)
        try:
            # Let the HTTP client's last keep-alive expire before attempting the edit.
            time.sleep(18)
            self.tap("Save")
            self.wait("Waiting to sync", r"(?s).*Waiting to sync.*")
            self.capture("pending")
            change, = self.pending()
            if (change["kind"] != "change" or change["id"] != original["id"] or
                    change["expectedRevision"] != original["revision"] or change["body"] != expected):
                raise AssertionError("Offline edit not queued for the same note")
            self.shell("am", "force-stop", self.app)
            if original not in self.notes():
                raise AssertionError("Server changed during offline edit")
        finally:
            self.adb("reverse", "--no-rebind", port, port)
        self.launch()
        self.wait("The Lantern")
        deadline = time.monotonic() + 30
        while self.pending():
            if time.monotonic() >= deadline:
                raise AssertionError("Offline edit remained queued after restart")
            time.sleep(.3)
        updated, = [n for n in self.notes() if n["id"] == original["id"]]
        if (updated["body"] != expected or updated["revision"] != original["revision"] + 1 or
                any(updated[k] != original[k] for k in ("quote", "href", "start", "end"))):
            raise AssertionError("Offline replay changed the note anchor or revision count")
        print("Offline edit, restart and a single revision passed", flush=True)


def run(form):
    with TemporaryDirectory() as tmp, reading_server() as (wp, book):
        apk = NATIVE / "emulator/reader.apk"
        with emulator_app(Path(tmp), tv=False, tablet=form == "tablet", apk=apk) as adb:
            device = Editor(adb, wp, book, form)
            try:
                device.start()
                device.write("Accessible")
                device.reopen()
                device.offline(device.write("AppFlowy"))
            except Exception:
                device.capture("failure")
                raise


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("form", choices=["phone", "tablet"])
    run(parser.parse_args().form)
