"""Verify study shortcuts against a temporary Kotlin server and a synthetic library."""
import argparse
from contextlib import closing, contextmanager
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intelligence_demo as demo
from tv_study import CHAPTER, EXPLANATION, RECAP, seed


@contextmanager
def saved_study():
    """Grade up to a self-check on one reader, then let a different client resume it."""
    with demo.fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        books.epub = demo.sample_publication(CHAPTER)
        books.inferences = []

        def admin(command):
            return subprocess.check_output([server, "admin", command], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            demo.wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            book, started = seed(tmp / "db", wp, reader)
            questions = started["questions"]
            pending = next(i for i, q in enumerate(questions) if i > 0 and len(q["options"]) == 1)
            for index in range(pending):
                wp.request(f"books/{book}/study", body=dict(mode="grade", session=started["session"],
                           index=index, picks=questions[index]["correct"]), session=reader, binary=True)

            def snapshot():
                with closing(sqlite3.connect(tmp / "db/wordperch.sqlite3")) as db:
                    [(state,)] = db.execute("SELECT state FROM reader_study WHERE book_id=?", (book,)).fetchall()
                    notes = db.execute("""SELECT id, body, quote, href, start_offset, end_offset FROM reader_note
                                           WHERE book_id=? ORDER BY id""", (book,)).fetchall()
                    checkpoints = db.execute("SELECT * FROM reading_checkpoint ORDER BY principal_id, edition_id").fetchall()
                return json.loads(state)["active"], notes, checkpoints, wp.request("me/intelligence/usage", session=reader)[0]

            before = snapshot()
            assert before[0]["session"] == started["session"] and len(before[0]["results"]) == pending
            assert len(before[1]) == 3
            yield wp, env["WORDPERCH_PORT"], f"{pending + 1} of {len(questions)}"
            after = snapshot()
            assert not books.inferences and before[3] == after[3], "Unexpected inference or usage change"
            assert before[0] == after[0], "The original quiz or grades changed"
            assert before[1] == after[1], "The saved notes or their citations changed"
            assert before[2] == after[2], "Reviewing the citation moved the reading position"
        finally:
            demo.stop(process)


def exercise(browser, wp, reader, out, sizes, *, touch=True):
    # WebKit keeps the screen's short edge across resizes. A resized phone remains a phone.
    screen = dict(width=sizes[0][0], height=sizes[0][1])
    context = browser.new_context(viewport=screen, screen=screen, service_workers="block",
                                  has_touch=touch, reduced_motion="reduce")
    try:
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = reader.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.set_default_timeout(15000)
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors, requests = [], []
        page.on("pageerror", lambda e: errors.append(e.name))
        page.on("request", lambda r: requests.append(r.method) if "/intelligence/" in r.url else None)
        page.goto(wp.origin + "/reader/#/")

        def capture(name):
            if out:
                if browser.browser_type.name == "webkit":
                    page.screenshot()
                    page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
                page.screenshot(path=out / f"{browser.browser_type.name}-{name}.png")

        def button(name):
            return page.get_by_role("button", name=name)

        button("Resume quiz").wait_for()
        for width, height in sizes:
            page.set_viewport_size(dict(width=width, height=height))
            page.wait_for_timeout(550)
            if width == 320:
                page.mouse.move(width // 2, height // 2)
                page.mouse.wheel(0, 440)
                page.wait_for_timeout(600)
            capture(str(width))
            for label in ["Resume quiz", "1 card due", "Saved explanation", "Saved recap"]:
                control = button(label)
                control.wait_for()
                bounds = control.bounding_box()
                assert bounds and bounds["x"] >= 0 and bounds["x"] + bounds["width"] <= width + 1, (width, label, bounds)
                assert bounds["y"] >= 0 and bounds["y"] + bounds["height"] <= height + 1, (height, label, bounds)
                assert bounds["height"] >= 44, (width, label, bounds)
            if width == 320:
                page.mouse.wheel(0, -1000)
                page.wait_for_timeout(500)

        for label, body in [("Saved recap", RECAP), ("Saved explanation", EXPLANATION)]:
            if touch:
                button(label).tap(force=True)
            else:
                button(label).click(force=True)
            page.get_by_role("heading", name=body, exact=True).wait_for()
            button("Read passage").wait_for()
            page.wait_for_timeout(350)
            capture(f"{sizes[0][0]}-{label.split()[1]}")
        assert not errors and not requests, (errors, requests)
    finally:
        context.close()


def run(out, webkit):
    from playwright.sync_api import sync_playwright

    with saved_study() as (wp, _, _), sync_playwright() as p:
        _, peer = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        browser = p.webkit.launch() if webkit else p.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        try:
            exercise(browser, wp, peer, out, [(402, 874), (320, 568), (874, 402), (402, 874)])
            exercise(browser, wp, peer, out, [(834, 1194), (1194, 834)])
            exercise(browser, wp, peer, out, [(1440, 900)], touch=False)
            print("Verified saved study shortcuts", browser.browser_type.name, browser.version)
        finally:
            browser.close()


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Python assertions must be enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path)
    parser.add_argument("--webkit", action="store_true")
    args = parser.parse_args()
    os.umask(0o077)
    if args.screens:
        args.screens.mkdir(parents=True, exist_ok=True)
    run(args.screens, args.webkit)
