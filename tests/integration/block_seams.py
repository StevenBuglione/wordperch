"""A paragraph the server's reading blocks cut in two still reads as one paragraph in the browser reader.

The server cuts each section into blocks of 8,192 characters with no regard to paragraphs. This opens a long
synthetic chapter in the production Wasm reader, finds each paragraph a block edge falls inside, and checks that
the reader shows it whole, with no piece of it on its own, when scrolling on desktop (Chromium) and phone (WebKit)
and in Pages. No model, provider or private account is involved.
"""
import argparse
from contextlib import closing
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import sys
from uuid import uuid4

from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import fixture_server, sample_publication, stop, synthetic_reading, wait_for_server
from notebook_offline import PROFILES
from two_devices import BOOK, captured

BREAK = re.compile(r"\n\s*\n")


def seams(chapter, edges):
    """Each paragraph a block edge falls inside: its text, the piece before the edge and the piece after."""
    out, at = [], 0
    for m in list(BREAK.finditer(chapter)) + [None]:
        stop_at = m.start() if m else len(chapter)
        raw = chapter[at:stop_at]
        start = at + len(raw) - len(raw.lstrip())
        body = raw.strip()
        for edge in edges:
            if start < edge < start + len(body):
                out.append((body, body[:edge - start].strip(), body[edge - start:].strip(), chapter[edge - 1:edge + 1]))
        at = m.end() if m else len(chapter)
    return out


def reach(page, text, step, steps=120):
    """Scrolls or turns pages until [text] is on screen as one piece of text."""
    shown = page.get_by_text(text, exact=True)
    height = page.viewport_size["height"]
    for _ in range(steps):
        box = shown.first.bounding_box() if shown.count() else None
        # On screen, not only laid out further down the list.
        if box and box["y"] >= 0 and box["y"] + min(box["height"], 80) <= height:
            return shown.first
        step()
        page.wait_for_timeout(250)
    raise AssertionError(f"never saw the paragraph {text[:40]!r}…")


def check(engine, profile, layout, origin, session, book, opening, found, screens, opens_on=None):
    """Reads past every cut paragraph in [found]; with [opens_on], checks the book opens with that paragraph on screen."""
    with engine.launch(**({"executable_path": os.environ["CHROME_BIN"], "args": ["--enable-unsafe-swiftshader"]}
                         if engine.name == "chromium" and os.environ.get("CHROME_BIN") else {})) as browser:
        ctx = browser.new_context(service_workers="block", reduced_motion="reduce", **profile)
        ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(origin + "/") else r.abort())
        name, value = session.split("=", 1)
        ctx.add_cookies([dict(name=name, value=value, url=origin, httpOnly=True)])
        ctx.add_init_script('localStorage.setItem("wordperch.welcomed","1");'
                            f'localStorage.setItem("wordperch.reader.layout",{layout!r})')
        page = ctx.new_page()
        page.set_default_timeout(15000)
        errors = []
        page.on("pageerror", lambda e: errors.append(e.name))
        page.goto(f"{origin}/reader/#/reader/{book}")
        if opens_on:
            with captured(page):
                page.wait_for_timeout(3000)
                reach(page, opens_on, lambda: page.wait_for_timeout(500), steps=16)
                print(f"{engine.name}-{layout}: opened on the paragraph holding a place saved at a block's start")
                if screens:
                    page.screenshot(path=screens / f"seam-{engine.name}-{layout}-opened.png")
            assert not errors, errors
            return
        page.get_by_text(opening, exact=True).first.wait_for()
        size = page.viewport_size
        page.mouse.move(size["width"] / 2, size["height"] / 2)
        if layout == "pages":
            # A tap near the right edge turns the page, as on a phone or tablet.
            step = lambda: page.mouse.click(size["width"] * 0.92, size["height"] / 2)
        else:
            step = lambda: page.mouse.wheel(0, 300)
        label = f"{engine.name}-{layout}"
        with captured(page):
            for n, (body, before, after, cut) in enumerate(found):
                reach(page, body, step)
                # Neither half shows as a paragraph of its own.
                for piece in (before, after):
                    assert page.get_by_text(piece, exact=True).count() == 0, f"{label}: {piece[:40]!r} stands alone"
                print(f"{label}: one paragraph across the cut {cut!r}")
                if screens:
                    page.wait_for_timeout(400)
                    page.screenshot(path=screens / f"seam-{label}-{n}.png")
        assert not errors, errors


def run(screens):
    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        books.epub = sample_publication(BOOK)
        admin = lambda a: subprocess.check_output([server, "admin", a], env=env, stderr=subprocess.DEVNULL, text=True).strip()
        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            book = synthetic_reading(tmp / "db", in_context=True,
                                     open_book=lambda b: wp.request(f"books/{b}/prepare", method="POST", session=reader)[0])
            with closing(sqlite3.connect(tmp / "db" / "wordperch.sqlite3")) as db:
                [(edition, found_href, chapter)] = db.execute("SELECT edition_id, href, text FROM reading_resource").fetchall()
                [(principal,)] = db.execute("SELECT id FROM library_reader").fetchall()
                edges = [end for (end,) in db.execute(
                    "SELECT end_utf16 FROM reading_block WHERE edition_id=? ORDER BY end_utf16", (edition,))][:-1]
            found = seams(chapter, edges)
            opening = BREAK.split(chapter.strip(), 1)[0].strip()
            assert len(edges) >= 2 and len(found) == len(edges), (edges, len(found))
            # The chapter is long enough that at least one edge falls inside a word.
            assert any(cut.isalpha() for *_, cut in found), [cut for *_, cut in found]
            with sync_playwright() as play:
                check(play.chromium, PROFILES["desktop"], "scroll", wp.origin, reader, book, opening, found, screens)
                check(play.webkit, dict(viewport=PROFILES["phone"]["viewport"]), "scroll", wp.origin, reader, book, opening, found, screens)
                check(play.chromium, PROFILES["desktop"], "pages", wp.origin, reader, book, opening, found, screens)
                # A place saved before paragraphs read across blocks can be a block's first character, inside the
                # paragraph the block before began. The book opens on that paragraph.
                current, _ = wp.request(f"editions/{edition}/progress", session=reader, status=(200, 204))
                guard = {"If-Match": f'"{current["revision"]}"'} if current and current.get("revision") else {"If-None-Match": "*"}
                wp.request(f"editions/{edition}/progress", method="PUT", session=reader, status=(200, 201),
                           body={"href": found_href, "offset": edges[0]},
                           extra_headers={**guard, "Idempotency-Key": uuid4().hex, "WordPerch-Reader": principal})
                for engine, profile, layout in ((play.chromium, PROFILES["desktop"], "scroll"),
                                                (play.webkit, dict(viewport=PROFILES["phone"]["viewport"]), "scroll"),
                                                (play.chromium, PROFILES["desktop"], "pages")):
                    check(engine, profile, layout, wp.origin, reader, book, opening, found, screens, opens_on=found[0][0])
        finally:
            stop(process)
    print("Block seams passed: every paragraph cut by a reading block reads whole.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="Folder for screenshots of each reader")
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(parents=True, exist_ok=True)
    run(args.screens)
