"""Check what Recap needs, and the evidence and citation return of an explanation, against the Flutter release."""
from contextlib import closing
import json
import sqlite3
import subprocess
from pathlib import Path
import sys
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intelligence_demo as demo
from flutter_reader import accessible, button, choose_tab, click
from study_fixture import EVIDENCE, SILENT_SPEECH

MEANING = "The promise matters to Jory."


def explained(answer, chapter):
    """The real answer to a synthetic account's question: one line of its own about the saved passage, after two earlier ones."""
    [passage] = answer["sources"]
    sources = []
    for quote, names in ((EVIDENCE[0], ["Mara"]), (EVIDENCE[1], ["Jory"]), (demo.STORY, ["Mara", "Jory"])):
        start = chapter.index(quote)
        sources.append({**passage, "quote": quote, "start": start, "end": start + len(quote), "names": names,
                        "highlighted": quote == demo.STORY})
    everything = list(range(len(sources)))
    return {**answer, "sources": sources, "blocks": [
        {"kind": "Meaning", "text": MEANING, "sources": [2], "ai": True},
        {"kind": "Timeline", "text": "", "sources": everything},
        {"kind": "Characters", "text": "", "sources": everything}]}


def open_page(browser, wp, reader, route, width, height, script=""):
    context = browser.new_context(viewport=dict(width=width, height=height), has_touch=True, locale="en-US",
                                  service_workers="block", reduced_motion="reduce")
    context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
    name, value = reader.split("=", 1)
    context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
    page = context.new_page()
    page.set_default_timeout(12000)
    page.add_init_script(SILENT_SPEECH + script)
    operations, errors = [], []
    page.on("pageerror", lambda err: errors.append(err.name))

    def record(request):
        path = urlsplit(request.url).path
        if request.method == "POST" and "/intelligence/" in path:
            operations.append(path.rsplit("/", 1)[-1])
        if "/ai/" in path and request.method != "GET":
            errors.append("Unexpected provider request")

    page.on("request", record)
    page.goto(f"{wp.origin}/reader/#/{route}")
    accessible(page)
    return page, operations, errors


def unconnected(browser, wp, book, reader):
    """Without an AI account, Recap says it needs one and offers to connect it. Nothing stands in for the answer."""
    for width, height in ((1194, 834), (402, 874)):
        page, operations, errors = open_page(browser, wp, reader, f"ask/{book}/Recap", width, height)
        need = page.get_by_text(demo.NEEDS_ACCOUNT)
        if width > 600:
            # A link can supply a draft, never authorization to send it.
            button(page, "Send").wait_for()
            expect(need).to_have_count(0)
            click(page, "Send")
            expect(need).to_be_visible()
            expect(button(page, "Connect an account")).to_be_visible()
        else:
            expect(need).to_be_visible()
            click(page, "Connect an AI account")
            expect(page.get_by_role("heading", name="Connect an AI account")).to_be_visible()
            expect(need).to_be_visible()
        assert not operations and not errors, (operations, errors)
        page.context.close()


def exercise(browser, wp, book, reader, chapter, *, local_voice=True):
    page, operations, errors = open_page(browser, wp, reader, "notebook", 1194, 834,
                                         "" if local_voice else "window.installed = [remote];")

    def answer(route):
        response = route.fetch()
        assert response.ok
        *before, last = response.text().splitlines()
        route.fulfill(response=response, body="\n".join([*before, json.dumps(explained(json.loads(last), chapter))]) + "\n")

    page.route("**/intelligence/run", answer)
    page.route("**/intelligence/restore", answer)
    with closing(page.context):
        click(page, "Chapter 1 The Lantern")
        assert not operations
        choose_tab(page, "Explain")
        button(page, "Listen to explanation").wait_for()
        assert operations == ["prepare", "run"] and not page.evaluate("spoken.length")
        click(page, "Listen to explanation")
        if not local_voice:
            button(page, "Retry explanation").wait_for()
            assert not page.evaluate("spoken.length") and not errors
            return
        page.wait_for_function("spoken.length === 1")
        text = page.evaluate("spoken[0].text")
        assert text == MEANING, text
        offset = text.index(" ") + 1
        page.evaluate("i => spoken[0].onboundary({name: 'word', charIndex: i})", offset)
        click(page, "Pause explanation")

        def choose(label):
            page.get_by_role("checkbox", name=label, exact=True).or_(button(page, label)).click()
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
            button(page, "Resume explanation").wait_for()
            box = button(page, "Read passage").bounding_box()
            assert box and box["height"] >= 44 and box["y"] >= -1, box
            assert box["y"] + box["height"] <= page.viewport_size["height"] + 1, box

        def follow(key=None):
            if key:
                page.keyboard.press(key)
            else:
                button(page, "Read passage").tap()
            page.wait_for_url(f"{wp.origin}/reader/#/reader/{book}")
            button(page, "Reading mode").wait_for()
            page.go_back()
            button(page, "Resume explanation").wait_for()
            page.wait_for_timeout(450)

        choose("Timeline")
        click(page, "Later passage")
        check("Moment 2 of 3", EVIDENCE[1])
        for key in (None, "Enter", "Space"):
            follow(key)
            check("Moment 2 of 3", EVIDENCE[1])
        choose("People")
        person("Jory")
        check("Passage 1 of 2", EVIDENCE[1])
        person("Mara")
        check("Passage 1 of 2", EVIDENCE[0])
        person("Jory")
        for width, height in ((402, 874), (874, 402), (1194, 834)):
            page.set_viewport_size(dict(width=width, height=height))
            page.wait_for_timeout(500)
            check("Passage 1 of 2", EVIDENCE[1])
        click(page, "Later passage")
        page.set_viewport_size(dict(width=402, height=874))
        page.wait_for_timeout(500)
        check("Passage 2 of 2", demo.STORY)
        follow()
        check("Passage 2 of 2", demo.STORY)
        click(page, "Resume explanation")
        page.wait_for_function("spoken.length === 2")
        assert page.evaluate("spoken[1].text") == text[offset:]
        assert page.evaluate("spoken.every(u => u.voice.voiceURI === 'device')")
        click(page, "Pause explanation")
        assert operations == ["prepare", "run"] + ["restore"] * 4, operations
        assert not errors, errors


def verify():
    with demo.fixture_server() as (tmp, books, server, _, env, wp):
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
            with closing(sqlite3.connect(tmp / "db" / "wordperch.sqlite3")) as db:
                [(chapter,)] = db.execute("SELECT text FROM reading_resource").fetchall()
            with sync_playwright() as pw:
                for engine in (pw.chromium, pw.webkit):
                    with engine.launch() as browser:
                        unconnected(browser, wp, book, reader)
                        exercise(browser, wp, book, reader, chapter)
                        exercise(browser, wp, book, reader, chapter, local_voice=False)
                    assert wp.request("notebook", session=reader)[0]["notes"] == notes
                    assert wp.request("me/intelligence/usage", session=reader)[0] == []
                    with closing(sqlite3.connect(tmp / "db" / "wordperch.sqlite3")) as db:
                        assert db.execute("SELECT count(*) FROM reading_checkpoint").fetchone() == (0,)
                    print(engine.name, "account notice, explanation, evidence, rotation, keyboard, local voice and unchanged position passed", flush=True)
        finally:
            demo.stop(process)


if __name__ == "__main__":
    verify()
