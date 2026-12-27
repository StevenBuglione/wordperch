"""Check the production Focus chapter boundary against a real disposable server."""
from pathlib import Path
import re
from tempfile import TemporaryDirectory
from urllib.parse import urlsplit
from zipfile import ZipFile

from browser import expect, sync_playwright

from flutter_markup import BOOKS
from flutter_reader import button, click, open_reader, reading_modes, reading_server, speed

CLICK = "node => node.click()"
FASTER = "node => { node.value = Number(node.value) + 1; node.dispatchEvent(new Event('change')) }"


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
            click(page, "Focus")
            # Some screen readers click without a touch or a mouse before it.
            speed(page, 350)
            button(page, "Play").evaluate(CLICK)
            expect(button(page, "Pause")).to_be_visible()
            button(page, "Pause").evaluate(CLICK)
            expect(button(page, "Play")).to_be_visible()
            speed(page, 350).evaluate(CLICK)
            page.get_by_role("slider", name="Playback speed").evaluate(FASTER)
            page.keyboard.press("Escape")
            expect(button(page, "Playback speed, 350 wpm")).to_have_count(0)
            expect(page.get_by_role("button", name=re.compile(r"^Playback speed, \d+ wpm$"))).to_be_visible()
            click(page, "Display")
            click(page, "Larger Size 4 of 8")
            expect(button(page, "Larger Size 5 of 8")).to_be_visible()
            page.keyboard.press("Escape")
            expect(button(page, "Larger Size 5 of 8")).to_have_count(0)
            click(page, "Play")
            expect(button(page, "Continue")).to_be_visible(timeout=30000)
            # The next chapter starts by itself unless the reader waits.
            # An empty layer over the page's end catches swipes and lets a press through to the button below it.
            button(page, "Wait").click(force=True)
            expect(button(page, "Look back")).to_be_visible()
            expect(button(page, "Done")).to_be_visible()
            # Done leaves the book. A swipe down stays in this chapter.
            page.mouse.move(195, 350)
            page.mouse.down()
            page.mouse.move(195, 450, steps=8)
            page.mouse.up()
            expect(button(page, "Play")).to_be_visible()
            assert not completions, completions
            click(page, "Play")
            expect(button(page, "Continue")).to_be_visible()
            button(page, "Continue").click(force=True)
            expect(button(page, "Continue")).to_have_count(0)
            expect(button(page, "Pause")).to_be_visible()
            page.mouse.click(195, 350)
            expect(button(page, "Play")).to_be_visible()
            expect(page.get_by_role("button", name=re.compile(r"^The Lantern, The well, "))).to_be_visible()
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
        verify(pw.chromium)
        verify(pw.webkit)
