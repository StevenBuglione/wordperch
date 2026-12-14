"""Production Wasm study controls with a deterministic, silent system voice and disposable library."""
import argparse
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys

from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intelligence_demo as demo


SILENT_SPEECH = """
localStorage.setItem('wordperch.welcomed', '1');
const remote = {name:'Network',lang:'en-US',voiceURI:'network',localService:false,default:true};
const local = {name:'Installed',lang:'en-US',voiceURI:'device',localService:true,default:false};
window.events = [];
window.spoken = [];
window.voicesForTest = [remote, local];
window.installed = window.voicesForTest;
Object.defineProperty(window, 'SpeechSynthesisUtterance', {value:class extends EventTarget {
    constructor(text) { super(); this.text = text; }
}});
Object.defineProperty(window, 'speechSynthesis', {value:{
    getVoices: () => window.installed,
    speak: u => {
        window.spoken.push(u);
        window.events.push([u.voice?.voiceURI, u.text, u.rate]);
        u.onstart();
    },
    cancel: () => window.events.push(['cancel'])
}});
"""


EVIDENCE = ("At first light Mara crossed the river alone.", "At the bridge Jory hung a bell above the door.",
            demo.STORY, "On the hillside Mara waited until she heard the bell.",
            "Before noon Jory lit the lantern beside the water.")


def check_evidence(page, wp, book, operations, tap, capture):
    def choose(label):
        page.get_by_role("tab", name=label).tap(force=True)
        page.wait_for_timeout(350)

    def check(marker, excerpt):
        tree = page.locator("body").aria_snapshot()
        if " · " in marker:
            person, progress = marker.split(" · ")
            assert page.get_by_role("tab", name=person, selected=True).count() == 1, tree[-850:]
            marker = "Passage " + progress
        assert marker in tree and excerpt in tree, (marker, tree[-850:])
        assert page.evaluate("window.spoken.length") == 1

    def follow(*keys):
        button = page.get_by_role("button", name="Read passage", exact=True)
        box = button.bounding_box()
        assert box and box["y"] >= 0 and box["y"] + box["height"] <= page.viewport_size["height"] + 1, box
        if keys:
            for key in keys:
                page.keyboard.press(key)
                page.wait_for_timeout(350)
        else:
            button.tap(force=True)
        page.wait_for_url(wp.origin + "/reader/#/reader/" + book)
        page.get_by_role("button", name="Display").wait_for()
        page.wait_for_timeout(650)
        page.go_back()
        page.get_by_role("button", name="Resume recap").wait_for()
        page.wait_for_timeout(900)

    tap("Listen to recap")
    page.wait_for_function("window.spoken.length === 1")
    text = page.evaluate("window.spoken[0].text")
    start = text.index(" ") + 1
    page.evaluate("i => window.spoken[0].onboundary({name:'word',charIndex:i})", start)
    tap("Pause recap")
    choose("Timeline")
    tap("Later passage")
    capture("timeline")
    check("Moment 2 of 3", demo.STORY)
    follow()
    capture("timeline-return")
    check("Moment 2 of 3", demo.STORY)
    # First Tab enters the canvas after touch. On a keyboard-only return
    # the same action already has focus without traversing the toolbar.
    follow("Tab", "Enter")
    check("Moment 2 of 3", demo.STORY)
    follow("Enter")
    check("Moment 2 of 3", demo.STORY)
    choose("People")
    choose("Jory")
    tap("Later passage")
    capture("jory")
    check("Jory · 2 of 3", demo.STORY)
    choose("Mara")
    check("Mara · 1 of 3", EVIDENCE[0])
    choose("Jory")
    check("Jory · 2 of 3", demo.STORY)
    for width, height in ((402, 874), (874, 402), (1194, 834)):
        page.set_viewport_size(dict(width=width, height=height))
        capture("people")
        check("Jory · 2 of 3", demo.STORY)
    tap("Later passage")
    page.wait_for_timeout(400)
    check("Jory · 3 of 3", EVIDENCE[-1])
    page.set_viewport_size(dict(width=402, height=874))
    page.wait_for_timeout(600)
    capture("before-return")
    follow()
    capture("people-return")
    check("Jory · 3 of 3", EVIDENCE[-1])
    page.mouse.move(200, 450)
    page.mouse.wheel(0, -1400)
    page.wait_for_timeout(700)
    tap("Resume recap")
    page.wait_for_function("window.spoken.length === 2")
    assert page.evaluate("window.spoken[1].text") == text[start:]
    tap("Pause recap")
    assert operations == ["prepare", "run"] + ["restore"] * 4, operations


def exercise(browser, reader, wp, book, out, size, *, refused=None, notes=False, evidence=False):
    ctx = browser.new_context(viewport=dict(width=size[0], height=size[1]), has_touch=True,
                              locale="en-US", service_workers="block", reduced_motion="reduce")
    try:
        ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = reader.split("=", 1)
        ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = ctx.new_page()
        page.set_default_timeout(13000)
        page.add_init_script(SILENT_SPEECH + {
            None: "",
            "remote-only": "window.installed = [remote];",
            "selected-remote": "localStorage.setItem('wordperch.listen.voice', 'network');",
            "missing": "localStorage.setItem('wordperch.listen.voice', 'removed');",
        }[refused])
        errors, operations = [], []
        page.on("pageerror", lambda err: errors.append(err.name))
        page.on("request", lambda req: operations.append(req.url.rsplit("/", 1)[-1])
                if "/intelligence/" in req.url and req.method == "POST" else None)

        def button(label):
            return page.get_by_role("button", name=label).first

        def capture(state):
            page.wait_for_timeout(340)
            if out and (not refused or state == "unavailable"):
                if browser.browser_type.name == "webkit":
                    # WPE may return the last composited frame on the first snapshot.
                    page.screenshot()
                    page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
                page.screenshot(path=out / f"{browser.browser_type.name}-{page.viewport_size['width']}-{state}.png")

        def tap(label):
            control = button(label)
            control.wait_for()
            control.tap(force=True)

        if notes:
            # Start with the default selection in a split layout. Crossing the
            # split threshold must keep the original answer and paused word.
            page.goto(f"{wp.origin}/reader/#/notebook")
            page.get_by_text("Explain", exact=True).first.tap(force=True)
            button("Listen to explanation").wait_for()
            capture("notes-ready")
            tap("Listen to explanation")
            page.wait_for_function("window.spoken.length === 1")
            text = page.evaluate("window.spoken[0].text")
            start = text.index(" ") + 1
            page.evaluate("i => window.spoken[0].onboundary({name:'word',charIndex:i})", start)
            tap("Pause explanation")
            button("Resume explanation").wait_for()
            tap("Change narration speed")
            page.wait_for_timeout(350)
            for width, height in [(834, 1194), (1194, 834), (402, 874), (874, 402), (1194, 834)]:
                page.set_viewport_size(dict(width=width, height=height))
                capture("notes-paused")
                assert button("Resume explanation").count() == 1, (width, height, operations, errors)
                assert operations == ["prepare", "run"], operations
                assert page.evaluate("window.spoken.length") == 1
            tap("Resume explanation")
            page.wait_for_function("window.spoken.length === 2")
            assert page.evaluate("window.spoken[1].text") == text[start:]
            assert round(page.evaluate("window.spoken[1].rate"), 1) == 1.2
            tap("Pause explanation")
            assert not errors, errors
            return

        page.goto(f"{wp.origin}/reader/#/ask/{book}/Recap")
        # A recap starts with its setup (#61): nothing is prepared until Recap.
        start = page.get_by_role("button", name="Recap", exact=True)
        start.wait_for()
        assert operations == [], operations
        start.tap(force=True)
        button("Listen to recap").wait_for()
        capture("ready")
        assert page.evaluate("window.spoken.length") == 0
        assert operations == ["prepare", "run"], operations
        if evidence:
            check_evidence(page, wp, book, operations, tap, capture)
            assert not errors, errors
            return
        tap("Listen to recap")
        if refused:
            button("Retry recap").wait_for()
            if refused == "remote-only":
                capture("unavailable")
            assert "installed voice" in page.locator("body").aria_snapshot()
            assert page.evaluate("window.spoken.length") == 0
            assert not errors and operations == ["prepare", "run"]
            return
        page.wait_for_function("window.spoken.length === 1")
        assert page.evaluate("window.spoken[0].voice.voiceURI") == "device"
        text = page.evaluate("window.spoken[0].text")
        assert text == demo.STORY.split(". ", 1)[0] + "."
        start = text.index(" ") + 1
        page.evaluate("i => window.spoken[0].onboundary({name:'word',charIndex:i})", start)
        capture("playing")
        tap("Pause recap")
        button("Resume recap").wait_for()
        page.evaluate("window.spoken[0].onend()")
        capture("paused")
        tap("Change narration speed")
        page.wait_for_timeout(350)
        assert page.evaluate("window.spoken.length") == 1
        tap("Resume recap")
        page.wait_for_function("window.spoken.length === 2")
        assert page.evaluate("window.spoken[1].text") == text[start:]
        assert round(page.evaluate("window.spoken[1].rate"), 1) == 1.2
        page.evaluate("window.spoken[0].onboundary({name:'word',charIndex:0})")
        page.evaluate("window.spoken[1].onend()")
        page.wait_for_timeout(400)
        for _ in range(10):
            if button("Replay recap").count():
                break
            page.evaluate("window.spoken.at(-1).onend()")
            page.wait_for_timeout(260)
        button("Replay recap").wait_for()
        capture("ended")
        assert page.evaluate("window.spoken.every(u=>u.voice.voiceURI==='device')")
        tap("Replay recap")
        button("Pause recap").wait_for()
        assert page.evaluate("window.spoken.at(-1).text") == text
        page.evaluate("i => window.spoken.at(-1).onboundary({name:'word',charIndex:i})", start)
        heard = page.evaluate("window.spoken.length")
        tap("Read passage in chapter")
        page.wait_for_url(wp.origin + "/reader/#/reader/" + book)
        page.wait_for_timeout(850)
        assert page.evaluate("window.events.at(-1)[0]") == "cancel"
        page.go_back()
        button("Resume recap").wait_for()
        capture("returned")
        assert page.evaluate("window.spoken.length") == heard
        tap("Resume recap")
        page.wait_for_function("n=>window.spoken.length>n", arg=heard)
        assert page.evaluate("window.spoken.at(-1).text") == text[start:]
        # If the local voice disappears between sentences, never send the next one to the default.
        page.evaluate("() => { window.installed = window.voicesForTest.slice(0, 1); window.spoken.at(-1).onend(); }")
        button("Retry recap").wait_for()
        assert page.evaluate("window.spoken.length") == heard + 1
        page.evaluate("window.installed = window.voicesForTest")
        tap("Retry recap")
        page.wait_for_function("n=>window.spoken.length===n", arg=heard + 2)
        assert page.evaluate("window.spoken.at(-1).voice.voiceURI") == "device"
        assert page.evaluate("window.spoken.at(-1).text").startswith("Jory promised")
        tap("Pause recap")
        assert operations == ["prepare", "run", "restore"], operations
        assert not errors, errors
    finally:
        ctx.close()


def run(out, webkit, evidence=False):
    with demo.fixture_server() as (tmp, books, server, _, env, wp):
        books.epub = demo.sample_publication(EVIDENCE) if evidence else demo.sample_publication()

        def admin(command):
            return subprocess.check_output([server, "admin", command], env=env, stderr=subprocess.DEVNULL,
                                           text=True).strip()

        admin("init-key")
        owner = admin("claim")
        proc = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            demo.wait_for_server(wp, proc)
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            book = demo.synthetic_reading(tmp / "db", open_book=lambda key:
                wp.request(f"books/{key}/prepare", method="POST", session=reader)[0], in_context=evidence)
            with sync_playwright() as p:
                browser = p.webkit.launch() if webkit else p.chromium.launch(
                    executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                    args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
                try:
                    if evidence:
                        notes = wp.request("notebook", session=reader)[0]["notes"]
                        exercise(browser, reader, wp, book, out, (1194, 834), evidence=True)
                        assert wp.request("notebook", session=reader)[0]["notes"] == notes
                        assert wp.request("me/intelligence/usage", session=reader)[0] == []
                        with sqlite3.connect(tmp / "db" / "wordperch.sqlite3") as db:
                            assert db.execute("SELECT count(*) FROM reading_checkpoint").fetchone() == (0,)
                        print("Study evidence passed", browser.version)
                        return
                    exercise(browser, reader, wp, book, out, (1194, 834), notes=True)
                    for size in ((402, 874), (1194, 834)):
                        exercise(browser, reader, wp, book, out, size)
                    for refused in ("remote-only", "selected-remote", "missing"):
                        exercise(browser, reader, wp, book, out, (402, 874), refused=refused)
                    assert wp.request("me/intelligence/usage", session=reader)[0] == []
                    print("Study narration passed", browser.version)
                finally:
                    browser.close()
        finally:
            demo.stop(proc)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("This check requires Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path)
    parser.add_argument("--webkit", action="store_true")
    parser.add_argument("--evidence", action="store_true", help="Follow a person and timeline through resize and citation return")
    args = parser.parse_args()
    os.umask(0o077)
    if args.screens:
        args.screens.mkdir(parents=True, exist_ok=True)
    run(args.screens, args.webkit, args.evidence)
