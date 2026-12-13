"""Check paired study on a disposable Android TV. No physical device, private server or provider."""
import argparse
from contextlib import closing, contextmanager
import json
import os
from pathlib import Path
import re
import signal
import socket
import sqlite3
import subprocess
import sys
import time
from uuid import uuid4
from xml.etree import ElementTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import ROOT, STORY, fixture_server, sample_publication, stop, synthetic_reading, wait_for_server

APK = ROOT / "apps/android/build/outputs/apk/debug/android-debug.apk"
IMAGE = "system-images;android-36;android-tv;x86_64"
EXPLANATION = "Mara left the iron key with Jory."
RECAP = "Jory promised to keep the lantern lit until morning."
OPENING = "By noon the last ferry had crossed the channel."
# Keep the citation more than a screen from both ends. Opening at zero or at
# the last page must not pass just because the source is somewhere on screen.
CHAPTER = (
    OPENING,
    "From the high path Mara could see its wake folding back into the reeds.",
    "The shopkeeper had given her a basket and a folded map of the islands.",
    "There was a small red circle on the map where the road ended.",
    "She followed the track through the rushes until she heard a bell.",
    "A handful of sheep drifted across the road in front of her.",
    "Beyond the stile a narrow bridge crossed the water.",
    "The planks were smooth with rain and a little slippery.",
    "Someone had tied a boat to the far post with a length of blue cord.",
    "A voice called her name from the landing.",
    "She waved and took the last steps down to the water.",
    STORY,
    "At dusk the wind swung around and the rain stopped.",
    "The boat rocked gently against the old landing.",
    "Jory turned the wick a little higher and set the glass back in place.",
    "He found a dry seat inside the empty ferry office.",
    "On the desk lay a pile of tickets and a tin of pencils.",
    "He took one and began to sketch the outline of the opposite shore.",
    "By the time the moon rose he had filled a whole page.",
    "The clouds lifted and he could see the first stars.",
    "A single light appeared on the hill above the village.",
    "He went outside and listened for the sound of oars.",
    "A curl of white water appeared between the reeds.",
)


def free_pair():
    for port in range(5584, 5680, 2):
        with socket.socket() as console, socket.socket() as device:
            try:
                console.bind(("127.0.0.1", port))
                device.bind(("127.0.0.1", port + 1))
                return port
            except OSError:
                continue
    raise RuntimeError("No free emulator port pair")


@contextmanager
def television(tmp):
    sdk = Path(os.environ.get("ANDROID_HOME", ROOT / ".android-sdk/libexec/android-sdk")).resolve()
    manager = next((sdk / "cmdline-tools").glob("*/bin/avdmanager"), None)
    if not manager or not APK.is_file():
        raise RuntimeError("Build :apps:android:assembleDebug and install Android SDK command line tools first")
    name = "Study" + uuid4().hex[:12]
    avd, home = tmp / "avd", tmp / "android"
    avd.mkdir()
    home.mkdir()
    env = dict(os.environ, ANDROID_HOME=str(sdk), ANDROID_SDK_ROOT=str(sdk),
               ANDROID_AVD_HOME=str(avd), ANDROID_EMULATOR_HOME=str(home))
    subprocess.run([manager, "create", "avd", "-n", name, "-k", IMAGE, "-d", "tv_1080p"],
                   env=env, input=b"no\n", stdout=subprocess.DEVNULL, check=True, timeout=45)
    port = free_pair()

    def adb(*args):
        return subprocess.check_output([sdk / "platform-tools/adb", "-s", f"emulator-{port}", *args],
                                       env=env, timeout=40, stderr=subprocess.DEVNULL)

    def ours():
        try:
            return name.encode() in adb("emu", "avd", "name").splitlines()
        except subprocess.SubprocessError:
            return False

    emulator = subprocess.Popen([sdk / "emulator/emulator", "@" + name, "-port", str(port),
                                 "-no-window", "-no-snapshot", "-no-audio", "-no-boot-anim", "-no-metrics",
                                 "-gpu", "swiftshader", "-cores", "4", "-memory", "3072"],
                                env=env, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
    try:
        deadline = time.monotonic() + 150
        while time.monotonic() < deadline and emulator.poll() is None:
            try:
                if (ours() and adb("shell", "getprop", "sys.boot_completed").strip() == b"1"
                        and b"android.hardware.type.television" in adb("shell", "pm", "list", "features")):
                    break
            except subprocess.SubprocessError:
                pass  # ADB reconnects while Android boots.
            time.sleep(1)
        else:
            raise RuntimeError("Disposable Android TV failed to boot")
        if b"Success" not in adb("install", "--no-streaming", APK):
            raise RuntimeError("Debug app installation failed")
        yield adb
    finally:
        if emulator.poll() is None:
            if ours():
                try:
                    adb("emu", "kill")
                except subprocess.SubprocessError:
                    pass
            else:
                emulator.terminate()
            try:
                emulator.wait(timeout=15)
            except subprocess.TimeoutExpired:
                emulator.kill()
                emulator.wait()


class Remote:
    def __init__(self, adb, screens):
        self.adb = adb
        self.screens = screens

    def press(self, *buttons):
        for button in buttons:
            self.adb("shell", "input", "keyevent", "KEYCODE_" + ("BACK" if button == "back" else "DPAD_" + button.upper()))
            time.sleep(.3)

    def wait(self, label, check, *, focus=None):
        deadline = time.monotonic() + 18
        while time.monotonic() < deadline:
            try:
                result = self.adb("shell", "uiautomator", "dump", "/data/local/tmp/study.xml")
                if b"dumped to:" not in result:
                    continue
                root = ElementTree.fromstring(self.adb("exec-out", "cat", "/data/local/tmp/study.xml"))
            except (ElementTree.ParseError, subprocess.SubprocessError):
                continue
            texts = [e.get("text") for e in root.iter("node") if e.get("text")]
            focused = [n.get("text") for e in root.iter("node") if e.get("focused") == "true"
                       for n in e.iter("node") if n.get("text")]
            if check(texts) and (focus is None or any(s.startswith(focus) for s in focused)):
                return texts
        raise AssertionError(f"TV did not reach {label}" + (f" with focus on {focus}" if focus else ""))

    def screen(self, name, *visible, absent=None, detail=None, focus=None, first_paragraph=None):
        # The list and the right-hand pane must both show the selected text.
        self.wait(name, lambda texts: all(any(value in s for s in texts) for value in visible)
                  and (not detail or sum(detail in s for s in texts) >= 2)
                  and (not first_paragraph or next((s for s in texts if s in CHAPTER), None) == first_paragraph)
                  and (not absent or not any(absent in s for s in texts)), focus=focus or detail)
        if self.screens:
            (self.screens / (name + ".png")).write_bytes(self.adb("exec-out", "screencap", "-p"))
        print("Passed", name, flush=True)

    def pair(self, port, wp, reader):
        self.adb("reverse", "--no-rebind", "tcp:" + port, "tcp:" + port)
        # A cold TV launcher can finish starting after sys.boot_completed.
        for attempt in range(2):
            self.adb("shell", "am", "start", "-W", "-n", "com.wordperch.app/.MainActivity")
            try:
                self.wait("setup", lambda texts: "Connect to your server" in texts)
                break
            except AssertionError:
                if attempt:
                    raise
        # Cold start may focus the field already. Up returns to it in either case.
        self.press("down", "up", "center")
        deadline = time.monotonic() + 12
        while b"mInputShown=true" not in self.adb("shell", "dumpsys", "input_method"):
            if time.monotonic() > deadline:
                raise AssertionError("TV keyboard did not open")
            time.sleep(.25)
        address = "http://127.0.0.1:" + port
        self.adb("shell", "input", "text", address)
        self.press("back")
        self.wait("server address", lambda texts: address in texts)
        self.press("down", "center")
        pattern = re.compile("[A-Z0-9]{4} [A-Z0-9]{4}")
        labels = self.wait("display pairing", lambda texts: any(map(pattern.fullmatch, texts)))
        code, = (s.replace(" ", "") for s in labels if pattern.fullmatch(s))
        candidate = wp.request("pairings/review", body={"code": code}, session=reader)[0]
        wp.request("pairings/" + candidate["id"] + "/approve", body={"code": code}, session=reader, status=204)


def seed(folder, wp, reader):
    book = synthetic_reading(folder, in_context=True, open_book=lambda b: wp.request(
        f"books/{b}/prepare", method="POST", session=reader)[0])
    with closing(sqlite3.connect(folder / "wordperch.sqlite3")) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        for order, kind, body in [(2, "recap", RECAP), (3, "explanation", EXPLANATION)]:
            db.execute("""INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,
                          quote,body,chapter,created_at,updated_at)
                          SELECT ?,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,?,chapter,?,?
                          FROM reader_note WHERE book_id=? AND body LIKE '%#flashcard'""",
                       (str(uuid4()), body + "\n\n#" + kind, order, order, book))
    path = f"books/{book}/intelligence/"
    plan = wp.request(path + "prepare", session=reader, body={
        "mode": "quiz", "choice": "source", "operationId": str(uuid4())})[0]
    run = {k: plan[k] for k in ("operationId", "preparationId")}
    started = json.loads(wp.request(path + "run", session=reader, body=run, binary=True)[0].splitlines()[-1])
    assert len(started["questions"]) > 1
    return book, started


def study(tv, folder, wp, reader, book, started):
    def history():
        with closing(sqlite3.connect(folder / "wordperch.sqlite3")) as db:
            [(state,)] = db.execute("SELECT state FROM reader_study WHERE book_id=?", (book,)).fetchall()
            return json.loads(state)

    questions = started["questions"]

    def grade(index):
        wp.request(f"books/{book}/study", body=dict(mode="grade", session=started["session"],
                   index=index, picks=questions[index]["correct"]), session=reader, binary=True)

    pending = next(i for i, q in enumerate(questions) if i > 0 and len(q["options"]) == 1)
    for index in range(pending):
        grade(index)
    before = history()
    assert before["active"]["session"] == started["session"]
    assert len(before["active"]["results"]) == pending
    position = f"{pending + 1}/{len(questions)}"
    tv.screen("home", "Resume quiz", position, "Saved explanation", "Saved recap", focus="Start reading")
    tv.press("down", "right", "right", "center")
    tv.screen("explanation", "#explanation", detail=EXPLANATION)
    tv.press("right", "down", "down")
    tv.screen("read-action", detail=EXPLANATION, focus="Read passage")
    tv.press("center")
    tv.screen("passage", "Select for controls", first_paragraph=STORY)
    tv.press("back")
    tv.screen("return-note", "#explanation", detail=EXPLANATION)
    tv.press("back")
    tv.screen("return-home", focus="Saved explanation")
    # Activate immediately after Back. This fails if the hero, a neighbour or the first entry took focus.
    tv.press("center")
    tv.screen("reopened", "#explanation", detail=EXPLANATION)
    tv.press("back")
    tv.wait("shortcuts", lambda texts: "Saved recap" in texts)
    tv.press("right", "center")
    tv.screen("recap", "#recap", detail=RECAP)
    tv.press("back")
    tv.screen("return-recap", focus="Saved recap")
    tv.press("left", "left", "left", "center")
    count = f"{pending + 1} of {len(questions)}"
    tv.screen("quiz", count, focus="Reveal answer")
    tv.press("back")
    tv.screen("return-quiz", position, focus="Resume quiz")
    tv.press("center")
    tv.screen("resumed", count, focus="Reveal answer")
    assert history() == before
    for index in range(pending, len(questions)):
        grade(index)
    tv.press("back")
    tv.screen("finished-elsewhere", "Saved explanation", absent="Resume quiz", focus="Start reading")
    tv.press("center")
    tv.screen("fallback", "Select for controls", first_paragraph=OPENING)
    # The label and row position can stay identical after a remote edit.
    tv.press("back")
    tv.wait("book", lambda texts: "Saved explanation" in texts, focus="Start reading")
    tv.press("down", "right", "center")
    tv.screen("before-edit", "#explanation", detail=EXPLANATION)
    notes = wp.request("notebook", session=reader)[0]["notes"]
    note, = (n for n in notes if n["body"].endswith("#explanation"))
    changed, _ = wp.request("notes/" + note["id"], method="PATCH", session=reader, body={
        "body": "Jory has the key.\n\n#explanation", "expectedRevision": note["revision"]})
    assert changed["revision"] == note["revision"] + 1
    tv.press("back")
    tv.screen("changed-elsewhere", "Saved explanation", focus="Start reading")
    final = history()
    assert not final.get("active") and final["lastSession"] == started["session"]
    assert final["record"]["attempts"] == len(questions) and final["record"]["complete"] == 1


def main(screens):
    if not __debug__:
        raise RuntimeError("This check requires Python assertions")
    if screens:
        screens.mkdir(mode=0o700, parents=True)
    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        books.epub = sample_publication(CHAPTER)
        books.inferences = []

        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env,
                                           stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            book, started = seed(tmp / "db", wp, reader)
            receipts = wp.request("me/intelligence/usage", session=reader)[0]
            with television(tmp) as adb:
                tv = Remote(adb, screens)
                tv.pair(env["WORDPERCH_PORT"], wp, reader)
                study(tv, tmp / "db", wp, reader, book, started)
            assert not books.inferences and wp.request("me/intelligence/usage", session=reader)[0] == receipts
        finally:
            stop(process)
    print("Passed paired TV study with no provider calls or new usage")


if __name__ == "__main__":
    # CI-style process cancellation must unwind the temporary AVD and JVM too.
    signal.signal(signal.SIGTERM, lambda number, _: sys.exit(128 + number))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="New directory for synthetic captures after pairing")
    main(parser.parse_args().screens)
