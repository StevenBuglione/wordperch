"""Check the Kotlin recap and citation return workflow against the Flutter release."""
from contextlib import closing
import sqlite3
import subprocess
from pathlib import Path
import sys
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intelligence_demo as demo
from flutter_reader import accessible, button, click
from study_fixture import EVIDENCE, SILENT_SPEECH


def exercise(browser, wp, book, reader, *, local_voice=True):
    operations, errors = [], []
    with browser.new_context(viewport=dict(width=1194, height=834), has_touch=True,
                             locale="en-US", service_workers="block", reduced_motion="reduce") as context:
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = reader.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.set_default_timeout(12000)
        page.add_init_script(SILENT_SPEECH + ("" if local_voice else "window.installed = [remote];"))
        page.on("pageerror", lambda err: errors.append(err.name))

        def record(request):
            path = urlsplit(request.url).path
            if request.method == "POST" and "/intelligence/" in path:
                operations.append(path.rsplit("/", 1)[-1])
            if "/ai/" in path and request.method != "GET":
                errors.append("Unexpected provider request")

        page.on("request", record)
        page.goto(f"{wp.origin}/reader/#/ask/{book}/Recap")
        accessible(page)
        # A link can supply a draft, never authorization to send it.
        button(page, "Send question").wait_for()
        assert not operations
        click(page, "Send question")
        button(page, "Recap").wait_for()
        assert not operations
        click(page, "Recap")
        button(page, "Listen to recap").wait_for()
        assert operations == ["prepare", "run"] and not page.evaluate("spoken.length")
        click(page, "Listen to recap")
        if not local_voice:
            button(page, "Retry recap").wait_for()
            assert not page.evaluate("spoken.length") and not errors
            return
        page.wait_for_function("spoken.length === 1")
        text = page.evaluate("spoken[0].text")
        assert text == demo.STORY.split(". ", 1)[0] + "."
        offset = text.index(" ") + 1
        page.evaluate("i => spoken[0].onboundary({name: 'word', charIndex: i})", offset)
        click(page, "Pause recap")

        def choose(label):
            page.get_by_role("checkbox", name=label, exact=True).click()
            page.wait_for_timeout(300)

        def person(label):
            tab = page.get_by_role("tab", name=label, exact=True)
            tab.click()
            expect(tab).to_have_attribute("aria-selected", "true")
            page.wait_for_timeout(300)

        def check(marker, excerpt):
            tree = page.locator("body").aria_snapshot()
            assert marker in tree and excerpt in tree, (marker, tree[-1400:])
            assert page.evaluate("spoken.length") == 1
            button(page, "Resume recap").wait_for()
            box = button(page, "Read passage").bounding_box()
            assert box and box["height"] >= 44 and box["y"] >= -1, box
            assert box["y"] + box["height"] <= page.viewport_size["height"] + 1, box

        def follow(key=None):
            if key:
                page.keyboard.press(key)
            else:
                button(page, "Read passage").tap()
            page.wait_for_url(f"{wp.origin}/reader/#/reader/{book}")
            button(page, "Display").wait_for()
            page.go_back()
            button(page, "Resume recap").wait_for()
            page.wait_for_timeout(450)

        choose("Timeline")
        click(page, "Later passage")
        check("Moment 2 of 3", demo.STORY)
        for key in (None, "Enter", "Space"):
            follow(key)
            check("Moment 2 of 3", demo.STORY)
        choose("People")
        person("Jory")
        click(page, "Later passage")
        check("Passage 2 of 3", demo.STORY)
        person("Mara")
        check("Passage 1 of 3", EVIDENCE[0])
        person("Jory")
        for width, height in ((402, 874), (874, 402), (1194, 834)):
            page.set_viewport_size(dict(width=width, height=height))
            page.wait_for_timeout(500)
            check("Passage 2 of 3", demo.STORY)
        click(page, "Later passage")
        page.set_viewport_size(dict(width=402, height=874))
        page.wait_for_timeout(500)
        check("Passage 3 of 3", EVIDENCE[-1])
        follow()
        check("Passage 3 of 3", EVIDENCE[-1])
        click(page, "Resume recap")
        page.wait_for_function("spoken.length === 2")
        assert page.evaluate("spoken[1].text") == text[offset:]
        assert page.evaluate("spoken.every(u => u.voice.voiceURI === 'device')")
        click(page, "Pause recap")
        assert operations == ["prepare", "run"] + ["restore"] * 4, operations
        assert not errors, errors


def verify():
    with demo.fixture_server(flutter=True) as (tmp, books, server, _, env, wp):
        books.epub = demo.sample_publication(EVIDENCE)

        def admin(task):
            return subprocess.check_output([server, "admin", task], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        code = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            demo.wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=code, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            book = demo.synthetic_reading(tmp / "db", in_context=True, open_book=lambda key:
                                          wp.request(f"books/{key}/prepare", method="POST", session=reader)[0])
            notes = wp.request("notebook", session=reader)[0]["notes"]
            with sync_playwright() as pw:
                for engine in (pw.chromium, pw.webkit):
                    with engine.launch() as browser:
                        exercise(browser, wp, book, reader)
                        exercise(browser, wp, book, reader, local_voice=False)
                    assert wp.request("notebook", session=reader)[0]["notes"] == notes
                    assert wp.request("me/intelligence/usage", session=reader)[0] == []
                    with closing(sqlite3.connect(tmp / "db" / "wordperch.sqlite3")) as db:
                        assert db.execute("SELECT count(*) FROM reading_checkpoint").fetchone() == (0,)
                    print(engine.name, "recap, evidence, rotation, keyboard, local voice and unchanged position passed", flush=True)
        finally:
            demo.stop(process)


if __name__ == "__main__":
    verify()
