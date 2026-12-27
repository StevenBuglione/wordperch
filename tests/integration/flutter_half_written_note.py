"""A note that was being written when the app was ended comes back, on this device only and only to its reader.

    python3 tests/integration/flutter_half_written_note.py                  # a browser whose page is closed
    tools/dev/lock emulator-phone -- python3 tests/integration/flutter_half_written_note.py --apk APK

APK is what `tools/dev/flutter-native emulator-profile` makes. Android ends the app the way it does to a phone that needs
the room: the process is killed, and the app hears nothing of it.
"""
import argparse
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/dev"))
import sealed_tests  # noqa: E402,F401

from browser import expect, sync_playwright  # noqa: E402
from flutter_reader import NOTE, accessible, button, click, older_notes, open_reader, reading_server  # noqa: E402
from wording import WORDS  # noqa: E402

TYPED = "Half a thought about the lamp"


def notes(wp, book, cookie):
    found = wp.request(f"books/{book}/notes", session=cookie)[0]
    return [note["body"] for note in found["notes"]]


def in_a_browser(browser):
    errors = []
    with reading_server() as (wp, book):
        page = open_reader(browser, wp.origin, 1240, 882, errors, service_workers="block")
        _, cookie = wp.sign_in()
        before = notes(wp, book, cookie)
        click(page, WORDS.clientCloseBook)

        def edit(page):
            click(page, WORDS.appTabNotes)
            older_notes(page)
            click(page, NOTE)
            click(page, "Edit note")
            return page.get_by_role("textbox", name="Answer")

        field = edit(page)
        field.click()
        expect(field).to_have_value(re.compile("Jory promised"))
        page.keyboard.press("Control+Home")
        page.keyboard.type(TYPED + ". ")
        page.wait_for_timeout(1600)
        device = page.context
        page.close(run_before_unload=False)
        assert notes(wp, book, cookie) == before, "Something was sent before Save"

        page = device.new_page()
        page.goto(wp.origin + "/reader/#/library")
        accessible(page)
        field = edit(page)
        expect(page.get_by_text(WORDS.notesDraftKept)).to_be_visible()
        field.click()
        expect(field).to_have_value(re.compile(TYPED))
        click(page, WORDS.commonDiscard)
        expect(field).to_have_value(re.compile("^Jory promised"))
        expect(page.get_by_text(WORDS.notesDraftKept)).to_have_count(0)
        assert notes(wp, book, cookie) == before
        assert not errors, errors
    print("In a browser the half-written note came back after its page was closed, and Discard removed it.")


def on_android(adb, folder):
    from flutter_android_going_back import Phone, until

    with reading_server() as (wp, book):
        _, cookie = wp.sign_in()
        before = notes(wp, book, cookie)
        adb("root")
        adb("wait-for-device")
        time.sleep(2)
        phone = Phone(adb, wp, folder, None)
        phone.seed()
        phone.launch()
        phone.tap("Server address", r"(?s).*(Server address|books\.example\.com).*")
        phone.enter(wp.origin)
        phone.sign_in()

        def edit():
            phone.tap("Notebook")
            phone.wait("All highlights and notes", r"All highlights and notes[\s\S]*")
            width, height = map(int, phone.shell("wm", "size").split()[-1].split(b"x"))
            phone.shell("input", "swipe", width // 2, height * 7 // 10, width // 2, height * 3 // 10, 300)
            time.sleep(1.5)
            phone.tap("All highlights and notes", r"All highlights and notes[\s\S]*")
            phone.tap(NOTE, re.escape(NOTE) + r"[\s\S]*")
            phone.tap("Edit note")

        edit()
        # The passage above the answer has almost the same words, and a tap there gives no field the cursor.
        answer = r"[\s\S]*Jory promised to keep it lit[\s\S]*"
        phone.tap("Answer", answer)
        until(lambda: phone.wait("Answer", answer)[1].get("focused") == "true", "the answer had the cursor")
        phone.shell("input", "keyevent", "KEYCODE_MOVE_HOME")
        phone.shell("input", "text", (TYPED + ". ").replace(" ", "%s"))
        phone.wait("The typed words", rf"[\s\S]*{TYPED}[\s\S]*")
        until(lambda: phone.queued("notes.drafts"), "the words were kept on the phone")
        phone.shell(f"kill -9 $(pidof {phone.app})")
        assert notes(wp, book, cookie) == before, "Something was sent before Save"

        phone.launch()
        phone.wait("Library")
        edit()
        phone.wait("The typed words", rf"[\s\S]*{TYPED}[\s\S]*")
        phone.wait("The line about them", rf"[\s\S]*{re.escape(str(WORDS.notesDraftKept))}[\s\S]*")
        phone.tap("Save")
        until(lambda: any(TYPED in note for note in notes(wp, book, cookie)), "the note reached the server")
        until(lambda: not phone.queued("notes.drafts"), "nothing half-written was left on the phone")
    print("On Android the half-written note came back after the app was killed, and Save kept it.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--apk", type=Path)
    package = parser.parse_args().apk
    if package:
        from android_emulator import emulator_app

        with TemporaryDirectory() as made, emulator_app(Path(made), tv=False, apk=package) as phone_adb:
            on_android(phone_adb, Path(made))
    else:
        with sync_playwright() as pw:
            chromium = pw.chromium.launch()
            in_a_browser(chromium)
            chromium.close()
