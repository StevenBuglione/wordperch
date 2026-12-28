"""A call in the Android app, on an emulator, against a voice service that is made up (android_call.py).

    python3 tests/integration/flutter_android_voice.py
    python3 tests/integration/flutter_android_voice.py --talkback CONSOLE_PORT

It checks what only Android decides: when the microphone opens and closes, that it is the one for conversations, which
Android sends through the phone's echo filter, and that an answer leaves it open. The microphone hears silence, and the
emulator plays nothing.

--talkback uses a running emulator with TalkBack instead, named by its console port. Its adb server and device come from
ANDROID_ADB_SERVER_PORT and ANDROID_SERIAL. The call is then started, muted, unmuted and ended by swiping from control to
control and tapping twice, as a person who can't see the screen does. What TalkBack says is read from its own log.

An emulator has no loudspeaker beside a microphone, so this can't show that an echo is filtered out. That needs a phone.
"""
import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import re
import socket
import subprocess
import tempfile
import time

from android_call import voice_relay
from android_emulator import emulator_app
from flutter_contract import reading_server
from flutter_native import NATIVE, Device
from wording import WORDS

TALKBACK = "com.google.android.marvin.talkback/com.google.android.marvin.talkback.TalkBackService"
APK = NATIVE / "emulator/reader.apk"


def until(check, what, seconds=20):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if found := check():
            return found
        time.sleep(.2)
    raise AssertionError(what)


class Screen:
    """A person who sees the screen."""

    def __init__(self, device):
        self.device = device

    def press(self, label):
        self.device.tap(label, rf"(?s)(?:.*\. )?{re.escape(label)}(?:,.*|\n.*)?")

    def allow(self):
        self.device.tap("While using the app", r"(?i)while using the app")

    def control(self, label):
        """The call's controls fold away after a few seconds. Touching the orb brings them back."""
        self.device.shell("uiautomator", "dump", "/data/local/tmp/wp.xml")
        if f'"{label}"'.encode() not in self.device.adb("exec-out", "cat", "/data/local/tmp/wp.xml"):
            self.device.tap(WORDS.liveControls, rf"(?s).*\b{re.escape(WORDS.liveControls)}\b.*")
        self.press(label)


class Spoken(Screen):
    """A person who uses TalkBack: a swipe to the next control, and two taps to press it."""

    def __init__(self, device, console):
        super().__init__(device)
        self.console = console
        self.said = []
        self.unfolded = False

    def finger(self, *steps):
        self.console(*(f"event mouse {x} {y} 0 {down}" for x, y, down in steps))

    def swipe(self, forward=True):
        ways = range(300, 851, 78)
        path = list(ways if forward else reversed(ways))
        self.finger(*((x, 1300, 1) for x in path), (path[-1], 1300, 0))

    def twice(self):
        for _ in range(2):
            self.finger((540, 1300, 1))
            time.sleep(.04)
            self.finger((540, 1300, 0))
            time.sleep(.09)

    def hears(self, do, wait=1.2):
        since = self.device.shell("date", "+%m-%d_%H:%M:%S.000").decode().strip().replace("_", " ")
        do()
        time.sleep(wait)
        log = self.device.shell("logcat", "-d", "-T", f"'{since}'").decode(errors="replace")
        said = re.findall(r'execute\(\) feedback[^\n]*?action=SPEAK\s+text="(.*?)"\s+options', log, re.S)
        self.said += said
        return said

    def find(self, label, swipes=45):
        for forward in (True, False):
            for _ in range(swipes):
                if any(re.search(rf"\b{re.escape(label)}\b", words) for words in self.hears(lambda: self.swipe(forward))):
                    return True
        return False

    def press(self, label):
        assert self.find(label), f"TalkBack never said {label}. It said: {self.said[-40:]}"
        self.hears(self.twice)

    def allow(self):
        self.press("While using the app")

    def control(self, label):
        """An answer folds the controls away for everybody. The orb says what brings them back, and then they stay."""
        if not self.unfolded:
            self.press(WORDS.liveControls)
            self.unfolded = True
        self.press(label)


def microphone(device):
    """What Android records for the app now: the source of each open recording."""
    text = device.shell("dumpsys", "audio").decode(errors="replace")
    part = text.partition("RecordActivityMonitor dump time")[2].partition("Events log")[0]
    return re.findall(rf"source client=(\w+)[^\n]*pack:{re.escape(device.app)}\b", part)


def conversation(device):
    return b"Actual mode = MODE_IN_COMMUNICATION" in device.shell("dumpsys", "audio")


def verify(device, relay, person):
    assert not relay.calls and not microphone(device), "nothing is heard before Talk"
    person.press(WORDS.readerTalk)
    person.press(WORDS.composerStartTalking)
    person.allow()
    line = until(lambda: relay.calls and relay.calls[0], "the call reaches the voice service")
    until(lambda: line.sound, "the microphone's sound arrives")
    assert microphone(device) == ["VOICE_COMMUNICATION"], microphone(device)
    assert conversation(device), "Android knows it is a conversation"
    print("Started: one microphone, the one Android filters for conversations", flush=True)

    before = len(line.sound)
    line.answer(1, seconds=4)
    time.sleep(3)
    assert len(line.sound) > before + 20, "the reader is heard while an answer plays"
    assert not line.told("mute") and not line.closed
    print("An answer leaves the microphone open", flush=True)

    person.control(WORDS.composerMute)
    until(lambda: line.told("mute"), "Mute is told to the service")
    until(lambda: not microphone(device), "Mute closes the microphone")
    still = len(line.sound)
    time.sleep(1)
    assert len(line.sound) == still, "nothing is sent while muted"
    person.control(WORDS.composerUnmute)
    until(lambda: microphone(device), "Unmute opens it again")
    until(lambda: len(line.sound) > still, "and it is heard again")
    print("Mute closes the microphone and Unmute opens it", flush=True)

    person.control(WORDS.composerEnd)
    until(lambda: line.told("end"), "End is told to the service")
    until(lambda: not microphone(device) and not conversation(device), "the microphone and the conversation are over")
    assert len(relay.calls) == 1
    print("End closes both", flush=True)


class Console:
    """The emulator's own console. TalkBack takes only fingers that come from the screen, not from `input`."""

    def __init__(self, port):
        self.socket = socket.create_connection(("127.0.0.1", port), 5)
        self.lines = self.socket.makefile("rwb")
        hello = self.answer()
        key = next(line.strip("'") for line in hello if line.startswith("'"))
        self("auth " + Path(key).read_text(encoding="utf-8").strip())

    def answer(self):
        lines = []
        while line := self.lines.readline().decode().strip():
            if line == "OK" or line.startswith("KO"):
                return lines
            lines.append(line)
        return lines

    def __call__(self, *commands):
        for command in commands:
            self.lines.write(command.encode() + b"\n")
            self.lines.flush()
            self.answer()


@contextmanager
def talkback_phone(port):
    """The app, fresh, on a phone somebody already started. It leaves without the app and with TalkBack off."""
    serial = ["adb", "-s", os.environ["ANDROID_SERIAL"]]

    def adb(*args):
        return subprocess.check_output([*serial, *args], timeout=170, stderr=subprocess.DEVNULL)

    app = "com.wordperch.app.preview"
    subprocess.run([*serial, "uninstall", app], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
    adb("install", "--no-streaming", str(APK))
    try:
        yield adb, Console(port)
    finally:
        talkback(adb, on=False)
        adb("reverse", "--remove-all")
        adb("uninstall", app)


def talkback(adb, *, on):
    adb("shell", f"settings put secure enabled_accessibility_services {TALKBACK if on else '\'\''};"
                 f"settings put secure accessibility_enabled {int(on)}; sleep 5")


def open_book(device, relay):
    device.launch()
    device.tap("Server address", r"(?s).*Server address.*")
    device.enter(relay.origin)
    device.sign_in()
    device.tap("Start reading")
    device.tap("The Lantern", r"The Lantern\s[\s\S]*")
    device.tap("Start")
    device.tap("More")
    device.wait(WORDS.readerTalk)


def run():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--talkback", type=int, metavar="CONSOLE_PORT")
    port = parser.parse_args().talkback
    assert APK.is_file(), "Build it first: tools/dev/flutter-native emulator"
    with tempfile.TemporaryDirectory() as tmp, reading_server() as (wp, _), voice_relay(wp.origin) as relay:
        with talkback_phone(port) if port else emulator_app(Path(tmp), tv=False, apk=APK) as phone:
            adb, console = phone if port else (phone, None)
            device = Device(adb, relay, True)
            open_book(device, relay)
            if port:
                talkback(adb, on=True)
            verify(device, relay, Spoken(device, console) if port else Screen(device))


if __name__ == "__main__":
    run()
