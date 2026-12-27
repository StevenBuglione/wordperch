"""Check the production Focus chapter boundary against a real disposable server."""
from pathlib import Path
import re
from tempfile import TemporaryDirectory
from urllib.parse import urlsplit
from zipfile import ZipFile

from browser import expect, sync_playwright

from flutter_markup import BOOKS
from flutter_reader import button, click, open_reader, playing, reading_modes, reading_server, speed, waiting
from wording import WORDS


def numbered_chapters(folder):
    # The short markup samples are below the server's 1,000-character
    # chapter minimum. Use the same three sections and synthetic prose.
    result = Path(folder) / "focus.epub"
    with ZipFile(BOOKS / "orchard.epub") as source, ZipFile(result, "w") as book:
        for name in source.namelist():
            data = source.read(name)
            if "/chapter-" in name and name.endswith(".xhtml"):
                intro = data[:data.index(b"<body")]
                data = (intro + b"<body><p>" +
                        b"Silversmiths rediscovered extraordinarily beautiful craftsmanship " * 16 +
                        b"at sunrise.</p></body></html>")
            book.writestr(name, data)
    return result


def plain_clicks(engine, width, height):
    """A plain click, as a screen reader sends it, starts and stops reading. The speed still changes from its own control."""
    errors = []
    with TemporaryDirectory() as tmp, reading_server(
            publication=numbered_chapters(tmp)) as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        try:
            reading_modes(page)
            click(page, WORDS.readerChromeModeFocus)
            speed(page, 350)
            for _ in range(2):
                expect(waiting(page)).to_be_attached()
                waiting(page).evaluate("element => element.click()")
                expect(playing(page)).to_be_attached()
                page.wait_for_timeout(700)
                playing(page).evaluate("element => element.click()")
                expect(waiting(page)).to_be_attached()
                page.wait_for_timeout(700)
                expect(playing(page)).to_have_count(0)
            speed(page, 350).click()
            click(page, WORDS.clientFaster)
            page.keyboard.press("Escape")
            changed = button(page, re.compile(f"^{WORDS.readerGesturesPlaybackSpeed}, (?!350 )\\d+ wpm$"))
            expect(changed).to_be_visible()
            assert not errors, errors
            print(engine.name, f"{width} x {height}: a plain click starts and stops Focus, and the speed changes", flush=True)
        finally:
            page.context.close()


def verify(engine):
    errors, completions = [], []
    with TemporaryDirectory() as tmp, reading_server(
            publication=numbered_chapters(tmp)) as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, 402, 874, errors)
        try:
            def record(request):
                if urlsplit(request.url).path.endswith("/chapters/complete"):
                    completions.append(request.post_data_json)

            replies = []
            page.on("request", record)
            page.on("response", lambda response: replies.append(response)
                    if urlsplit(response.url).path.endswith("/chapters/complete") else None)
            reading_modes(page)
            click(page, WORDS.readerChromeModeFocus)
            speed(page, 350)
            click(page, WORDS.settingsDisplay)
            click(page, WORDS.rsvpCustomize)
            pause = page.get_by_role("switch", name=WORDS.readerPausePunctuation)
            expect(pause).to_be_checked()
            pause.click()
            expect(pause).not_to_be_checked()
            click(page, WORDS.commonClose)
            expect(pause).to_have_count(0)
            waiting(page).click()
            expect(button(page, WORDS.readerChapterContinue)).to_be_visible(timeout=30000)
            # The page's accessibility tree is on, as for a screen reader. So the next chapter doesn't start by itself.
            page.wait_for_timeout(12000)
            expect(button(page, WORDS.readerChapterContinue)).to_be_visible()
            expect(button(page, WORDS.focusTurnWait)).to_have_count(0)
            expect(button(page, WORDS.readerChapterLookBack)).to_be_visible()
            expect(button(page, WORDS.commonDone)).to_be_visible()
            # Done leaves the book. A swipe down stays in this chapter.
            page.mouse.move(195, 350)
            page.mouse.down()
            page.mouse.move(195, 450, steps=8)
            page.mouse.up()
            expect(waiting(page)).to_be_visible()
            assert not completions, completions
            waiting(page).click()
            expect(button(page, WORDS.readerChapterContinue)).to_be_visible()
            # The corner buttons' empty layer lies over the page, so Playwright takes the button for covered. A finger gets through.
            button(page, WORDS.readerChapterContinue).click(force=True)
            expect(button(page, WORDS.readerChapterContinue)).to_have_count(0)
            expect(playing(page)).to_be_attached()
            page.mouse.click(195, 350)
            expect(waiting(page)).to_be_visible()
            expect(page.get_by_role("button", name=re.compile("The well"))).to_be_visible()
            # The reader may show the next word while the trailing range
            # awaits its minimum dwell time. Wait for the actual server reply.
            for _ in range(180):
                if replies:
                    break
                page.wait_for_timeout(100)
            assert len(completions) == 1 and completions[0]["mode"] == "focus", completions
            assert completions[0]["href"].endswith("chapter-1.xhtml"), completions
            assert len(replies) == 1 and replies[0].ok, [r.status for r in replies]
            assert completions[0]["href"] in {item["href"] for item in replies[0].json()["chapters"]}
            assert not errors, errors
            print(engine.name, "Focus settings, pause, chapter change and server-confirmed completion passed", flush=True)
        finally:
            page.context.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        for engine in (pw.chromium, pw.webkit):
            plain_clicks(engine, 402, 874)
            plain_clicks(engine, 1194, 834)
            verify(engine)
