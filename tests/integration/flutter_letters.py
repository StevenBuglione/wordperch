"""Watch the italics and code letters arrive in a browser, with a saved place inside an italic paragraph.

    python3 tests/integration/flutter_letters.py [OUT]

The opening must ask for none of them. On a slow connection the page being read must not move when they arrive.
Pictures go to OUT when it is given.
"""
from contextlib import closing
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from secrets import token_urlsafe
from tempfile import TemporaryDirectory
from zipfile import ZipFile
import re
import sqlite3
import sys
import time

from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, note_errors, reading_server, sign_in
from wording import WORDS

LATE = ("newsreader-italic.ttf", "inter-italic.ttf", "jetbrains-mono.ttf")
PLACE = "until the lamp"
PLAIN = "The harbor was quiet and the boats lay close together under the wall. "
SLANTED = "She counted the waves as they came, one after another, " + PLACE + " went out across the water. "


def publication():
    """Three chapters, each with long italic paragraphs between plain ones."""
    chapter = "".join(f"<p>{PLAIN * 4}</p><p><em>{SLANTED * 5}</em></p>" for _ in range(8))
    names = ("a", "b", "c")
    buffer = BytesIO()
    with ZipFile(buffer, "w") as book:
        book.writestr("mimetype", "application/epub+zip")
        book.writestr("META-INF/container.xml", """<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
            <rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>""")
        items = "".join(f'<item id="{n}" href="{n}.xhtml" media-type="application/xhtml+xml"/>' for n in names)
        spine = "".join(f'<itemref idref="{n}"/>' for n in names)
        book.writestr("book.opf", f"""<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
            <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">lantern</dc:identifier>
            <dc:language>en</dc:language><dc:title>The Lantern</dc:title></metadata>
            <manifest>{items}</manifest><spine>{spine}</spine></package>""")
        for name in names:
            book.writestr(f"{name}.xhtml", f"""<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{name}</title></head>
                <body><h1>Chapter {name}</h1>{chapter}</body></html>""")
    return buffer.getvalue()


def keep_place(wp, book):
    """Save a place in the middle of the third italic paragraph of the second chapter."""
    session = wp.reader_session
    edition = wp.request(f"books/{book}/prepare", method="POST", session=session)[0]["editionId"]
    with closing(sqlite3.connect(wp.state / "db" / "wordperch.sqlite3")) as db:
        [(text,)] = db.execute("SELECT text FROM reading_resource WHERE edition_id=? AND href='b.xhtml'", (edition,))
        [(reader,)] = db.execute("SELECT id FROM library_reader")
    offset = -1
    for _ in range(13):
        offset = text.index(PLACE, offset + 1)
    wp.request(f"editions/{edition}/progress", method="PUT", session=session, body={"href": "b.xhtml", "offset": offset},
               extra_headers={"Idempotency-Key": token_urlsafe(24), "If-None-Match": "*", "WordPerch-Reader": reader})
    return edition, offset


def place(wp, edition):
    return wp.request(f"editions/{edition}/progress", session=wp.reader_session)[0]


def resume(page):
    """Home's own button, or the bar with the book being read."""
    return page.get_by_role("button", name=re.compile(f"^{WORDS.libraryBookResume}\\b")).first


def watch(engine, wp, edition, offset, out, *, delay):
    errors, asked, arrived, frames = [], [], {}, []
    with engine.launch() as browser:
        context = browser.new_context(viewport=dict(width=402, height=874), service_workers="block")
        context.set_default_timeout(20000)
        note_errors(context, wp.origin, errors)
        page = context.new_page()
        held = []
        started = time.monotonic()

        def seen(request):
            name = request.url.rsplit("/", 1)[-1]
            if name in LATE:
                asked.append((name, time.monotonic() - started))
        page.on("request", seen)
        page.on("requestfinished", lambda r: arrived.setdefault(r.url.rsplit("/", 1)[-1], time.monotonic() - started))
        if delay:
            page.route(re.compile("|".join(map(re.escape, LATE))), lambda route: held.append(route))

        page.goto(wp.origin + "/reader/")
        accessible(page)
        assert not asked, f"The opening asked for {asked}"
        sign_in(page)
        click(page, WORDS.libraryStart)
        expect(resume(page)).to_be_visible()
        at_home = time.monotonic() - started
        if not delay:
            page.wait_for_timeout(6000)
            assert {n for n, _ in asked} == set(LATE), asked
        page.reload()
        accessible(page)
        # The reload cancels letters still held back above, and WebKit calls that an error.
        errors[:] = [e for e in errors if not (e.endswith("due to access control checks.") and any(n in e for n in LATE))]
        resume(page).click()
        opened = time.monotonic()
        changed = 0
        # The number of pages is counted while the page already shows, so wait until nothing changes for three seconds.
        while (at := time.monotonic() - opened) < 4 or at - changed < 3:
            assert at < 60, "The page never came to rest"
            shot = page.screenshot()
            digest = sha256(shot).hexdigest()
            if frames and digest != frames[-1][1]:
                changed = at
            frames.append((at, digest, shot))
        settled = frames[-1]
        if out:
            for i, (at, digest, shot) in enumerate(frames):
                if i == 0 or digest != frames[i - 1][1]:
                    (out / f"{engine.name}-{'slow' if delay else 'fast'}-{i:02}-{int(at * 1000):04}ms.png").write_bytes(shot)
        if delay:
            assert held, "Nothing asked for the italics"
            for route in held:
                route.continue_()
            page.unroute_all(behavior="wait") if hasattr(page, "unroute_all") else None
            page.wait_for_timeout(5000)
            late = page.screenshot()
            if out:
                (out / f"{engine.name}-slow-arrived.png").write_bytes(late)
            assert sha256(late).hexdigest() == settled[1], "The page moved when the letters arrived"
        saved = place(wp, edition)
        assert (saved["href"], saved["offset"]) == ("b.xhtml", offset), saved
        page.keyboard.press("PageDown")
        assert not errors, errors
        print(f"{engine.name} {'slow' if delay else 'normal'}: home after {at_home:.1f} s, "
              f"asked {[(n, round(t, 1)) for n, t in asked]}, {len({f[1] for f in frames})} different pictures while opening",
              flush=True)


def main(out=None):
    if out:
        out.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as folder:
        file = Path(folder) / "italics.epub"
        file.write_bytes(publication())
        with reading_server(publication=file) as (wp, book), sync_playwright() as pw:
            edition, offset = keep_place(wp, book)
            for engine in (pw.chromium, pw.webkit):
                for delay in (False, True):
                    watch(engine, wp, edition, offset, out, delay=delay)


if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else None)
