"""Write, lose the connection, meet an edit from elsewhere, delete and undo on a phone's Notes tab, against the server."""
import argparse
import os
from pathlib import Path
import re
import shutil
import time
from uuid import uuid4

from browser import expect, sync_playwright
from flutter_reader import button, click, older_notes, open_reader, reading_server
from wording import WORDS


def until(check, what, seconds=15):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        found = check()
        if found:
            return found
        time.sleep(.25)
    raise AssertionError(what)


def verify(browser, screens=None):
    errors = []
    with reading_server() as (wp, _):
        page = open_reader(browser, wp.origin, 402, 874, errors)
        _, reader = wp.sign_in()
        page.set_default_timeout(12000)

        def pages():
            return wp.request("me/notebook/pages", session=reader)[0]["pages"]

        def texts(note):
            return [block["text"] for block in wp.request("me/notebook/pages/" + note, session=reader)[0]["blocks"]]

        def edit(note, revision, *operations):
            return wp.request(f"me/notebook/pages/{note}/changes", session=reader, body=dict(
                operationId=str(uuid4()), revision=revision, operations=list(operations)))[0]

        def shot(name):
            page.wait_for_timeout(900)
            if screens:
                page.screenshot(path=screens / (name + ".png"))

        try:
            for label in (WORDS.clientCloseBook, WORDS.commonBack, WORDS.appTabNotes):
                click(page, label)
            shot("home")

            click(page, WORDS.pagesNew)
            page.wait_for_timeout(900)
            click(page, WORDS.commonBack)
            page.wait_for_timeout(1200)
            assert pages() == [], "An empty page was kept"

            click(page, WORDS.pagesNew)
            page.wait_for_timeout(900)
            page.keyboard.type("Why the lantern matters")
            page.keyboard.press("Enter")
            page.wait_for_timeout(400)
            page.keyboard.type("It keeps the quay lit.")
            page.keyboard.press("Enter")
            page.wait_for_timeout(400)
            page.keyboard.type("Jory promised.")
            note = until(lambda: next((p["id"] for p in pages() if p["title"] == "Why the lantern matters"), None),
                         "The page never reached the server")
            until(lambda: texts(note) == ["It keeps the quay lit.", "Jory promised."], "The lines never arrived")
            shot("written")

            with wp.interrupt():
                page.keyboard.type(" He kept it.")
                page.wait_for_timeout(1800)
            until(lambda: texts(note)[-1] == "Jory promised. He kept it.", "Words typed while offline were lost", 45)

            whole = wp.request("me/notebook/pages/" + note, session=reader)[0]
            first, last = whole["blocks"]
            edit(note, whole["page"]["revision"],
                 dict(type="change", block=last["id"], text="Someone else wrote this."),
                 dict(type="change", block=first["id"], text="It keeps the whole quay lit."))
            page.keyboard.type(" Every night.")
            both = ["It keeps the whole quay lit.", "Jory promised. He kept it. Every night.", "Someone else wrote this."]
            until(lambda: texts(note) == both, "Two edits of one line didn't both stay")
            page.wait_for_timeout(900)
            shot("edited-elsewhere")

            click(page, WORDS.commonDone)
            click(page, WORDS.readerChromeMore)
            page.get_by_role("button", name=WORDS.pagesDeletePage).or_(
                page.get_by_role("menuitem", name=WORDS.pagesDeletePage)).first.click()
            until(lambda: pages() == [], "The page wasn't deleted")
            click(page, WORDS.voiceUndo)
            until(lambda: [p["id"] for p in pages()] == [note], "The deleted page didn't come back")
            assert texts(note) == both, texts(note)
            page.wait_for_timeout(900)
            shot("home-with-page")

            page.reload()
            page.locator("flt-semantics-placeholder").first.evaluate("(node) => node.click()")
            page.get_by_role("button", name=re.compile("^Why the lantern matters")).first.wait_for()
            page.get_by_role("button", name="The Lantern, journal").first.click()
            page.wait_for_timeout(1500)
            shot("journal")
            page.get_by_role("button", name=re.compile("lantern|Jory", re.I)).first.wait_for()
            click(page, WORDS.commonBack)
            older_notes(page)
            expect(button(page, "Chapter 1 The Lantern")).to_be_visible()
            assert not errors, errors
            print("write, lost connection, edit elsewhere, delete, undo, journal and older notes passed", flush=True)
        except Exception:
            shot("failed")
            print(page.locator("body").aria_snapshot()[-1800:], flush=True)
            raise


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--screens", type=Path)
    args = parser.parse_args()
    with sync_playwright() as play:
        with play.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        ) as opened:
            verify(opened, args.screens)
