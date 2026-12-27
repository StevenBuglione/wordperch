"""Play a drawn film in the web reader: its subtitles, seeking, and going on where it stopped in another browser.

One language is inside the film. The others are in files beside it: one in an older encoding, one only for the parts
in another language.

flutter_films.py PLUGIN [PICTURES]: Chromium starts the film and WebKit goes on, then the other way round. PLUGIN is the
Video Files package plugins/draft/allowed.sha256 names, since only that one may use the interface for films while it is
a draft. PICTURES keeps what each step looked like.
"""
from pathlib import Path
import re
import shutil
import sys
from tempfile import TemporaryDirectory
import time

from browser import expect, sync_playwright

from flutter_contract import reading_server
from flutter_reader import accessible, button, click, note_errors, sign_in

ROOT = Path(__file__).resolve().parents[2]
FILM = ROOT / "tests/fixtures/films/walk.mp4"
PLUGIN = "wordperch-video-files"
PLACE, THUMB, SECONDS_AHEAD = "Place in the film", 22, 30
NAME, LENGTH = "The Long Walk", 100
VIDEO = """() => {
    const seen = root => [...root.querySelectorAll('*')].flatMap(e => e.shadowRoot ? [e, ...seen(e.shadowRoot)] : [e])
    const film = seen(document).find(e => e.tagName === 'VIDEO')
    return film && {at: film.currentTime, paused: film.paused, seeking: film.seeking, ready: film.readyState,
                    wide: film.videoWidth, frames: film.getVideoPlaybackQuality?.().totalVideoFrames ?? 0,
                    problem: film.error?.message}
}"""

WATCH = """() => {
    const seen = root => [...root.querySelectorAll('*')].flatMap(e => e.shadowRoot ? [e, ...seen(e.shadowRoot)] : [e])
    const film = seen(document).find(e => e.tagName === 'VIDEO'), log = window.heldUp = {events: []}
    for (const name of ['pause', 'waiting', 'stalled', 'emptied', 'seeking'])
        film.addEventListener(name, () => log.events.push(name))
    const at = film.currentTime, since = performance.now()
    log.behind = () => performance.now() - since - (film.currentTime - at) * 1000
    log.same = () => seen(document).filter(e => e.tagName === 'VIDEO').every(e => e === film) && film.isConnected
    log.box = () => film.getBoundingClientRect().toJSON()
}"""
HELD_UP = "() => ({events: heldUp.events, behind: heldUp.behind(), same: heldUp.same(), box: heldUp.box()})"


def until(what, look, seconds=20):
    end = time.monotonic() + seconds
    while True:
        found = look()
        if found:
            return found
        if time.monotonic() > end:
            raise AssertionError(f"never {what}: {found!r}")
        time.sleep(.1)


def spanish_rows():
    """A subtitle file as older programs wrote them: Windows line ends, and accents in the encoding of its country."""
    for at in range(0, LENGTH, 5):
        yield from (str(at // 5 + 1), f"00:{at // 60:02}:{at % 60:02},000 --> 00:{at // 60:02}:{at % 60 + 4:02},900",
                    f"<i>Mañana, línea {at}.</i>", "")


def french_rows():
    """Lines for the parts in another language only, as WebVTT with a place on the picture."""
    yield from ("WEBVTT", "")
    for at in range(0, LENGTH, 5):
        yield from (f"{at // 60:02}:{at % 60:02}.000 --> {at // 60:02}:{at % 60 + 4:02}.900 line:10%",
                    f"<v Anna>Déjà la ligne {at}.", "")


def set_up(wp, owner, package):
    """One film in a folder, seen through the plugin, for the reader."""
    films = Path(wp.env["WORDPERCH_SHARED_DIR"]) / "Films"
    films.mkdir(parents=True, exist_ok=True)
    shutil.copy(FILM, films / f"{NAME} (2021).mp4")
    beside = films / "Subs" / f"{NAME} (2021).es.srt"
    beside.parent.mkdir(exist_ok=True)
    beside.write_bytes("\r\n".join(spanish_rows()).encode("windows-1252"))
    (films / f"{NAME} (2021).fr.forced.vtt").write_text("\n".join(french_rows()))
    wp.request("admin/plugin-developer", method="PUT", session=owner, body={"on": True})
    plugins = Path(wp.env["WORDPERCH_PLUGINS_DIR"])
    plugins.mkdir(exist_ok=True)
    shutil.copy(package, plugins)

    def listed():
        found, _ = wp.request("admin/plugins", session=owner)
        return next((one for one in found["plugins"] if one["id"] == PLUGIN), None)

    plugin = until("listed", listed, 60)
    wp.request(f"admin/plugins/{PLUGIN}/approve", session=owner, body={"permissions": plugin["permissions"]})
    wp.request(f"admin/plugins/{PLUGIN}/folders", session=owner, body={"directory": "Films"})
    until("found the film", lambda: wp.request("admin/screen/films", session=owner)[0]["films"], 60)
    me, _ = wp.request("me", session=wp.reader_session)
    wp.request(f"admin/video/sources/{PLUGIN}/readers", method="PUT", session=owner, body={"readers": [me["id"]]})

    def measured():
        works = wp.request("me/video", session=wp.reader_session)[0]["works"]
        return works and works[0].get("durationMs") and works[0]

    film = until("measured the film", measured, 60)
    assert film["title"] == NAME and abs(film["durationMs"] - LENGTH * 1000) < 1000, film
    return film["work"]


def saved(wp, work):
    page, _ = wp.request(f"me/video/works/{work}", session=wp.reader_session)
    return page["card"].get("place")


class Screen:
    def __init__(self, browser, wp, size, pictures):
        self.engine, self.pictures, self.errors = browser.browser_type.name, pictures, []
        self.context = browser.new_context(viewport=dict(width=size[0], height=size[1]), device_scale_factor=2)
        self.context.set_default_timeout(15000)
        note_errors(self.context, wp.origin, self.errors)
        self.page, self.size = self.context.new_page(), size
        self.asked = []
        self.context.on("response", self.note)
        self.page.goto(wp.origin + "/reader/")
        accessible(self.page)
        sign_in(self.page)
        begins = button(self.page, "Start reading")
        home = self.page.get_by_role("tab", name="Library", exact=True).or_(button(self.page, "Library")).first
        expect(begins.or_(home).first).to_be_visible()
        if begins.count():
            click(self.page, "Start reading")

    def note(self, answer):
        path = answer.url.partition("?")[0].rpartition("/v2/")[2]
        if path.startswith("play/"):
            self.asked.append((answer.status, path))

    def shot(self, name):
        if self.pictures:
            self.page.screenshot(path=self.pictures / f"{self.engine}-{self.size[0]}-{name}.png")

    def film(self):
        return self.page.evaluate(VIDEO)

    def open_film(self):
        page = self.page
        page.get_by_role("tab", name="Library", exact=True).or_(button(page, "Library")).first.click()
        page.wait_for_timeout(600)
        poster = page.get_by_role("button", name=re.compile(f"^{NAME}")).first
        page.mouse.move(self.size[0] / 2, self.size[1] / 2)
        for _ in range(40):
            box = poster.bounding_box() if poster.count() else None
            if box and box["y"] > 60 and box["y"] + box["height"] < self.size[1] * .85:
                break
            page.mouse.wheel(0, 240)
            page.wait_for_timeout(120)
        self.shot("library")
        poster.click()
        page.wait_for_timeout(900)
        self.shot("film-page")

    def plays_from(self, least, most):
        def look():
            film = self.film()
            return film and not film["paused"] and film["ready"] >= 2 and least <= film["at"] <= most and film
        try:
            return until(f"plays between {least} and {most} s", look)
        except AssertionError as problem:
            self.shot("stuck")
            raise AssertionError(f"{problem} · {self.film()} · {self.asked}") from None

    def shown(self):
        """The controls stay while the page is read aloud, as it is here. Elsewhere they leave after a few seconds."""
        expect(button(self.page, "Close")).to_be_visible()

    def drag(self, seconds):
        """Drags the place in the film with the mouse."""
        place = self.page.get_by_role("slider", name=PLACE)
        box = until("drawn the place in the film", place.bounding_box)
        # Reading the page aloud lays the browser's own slider over ours. Someone with a mouse doesn't have it.
        place.evaluate("(node) => { node.style.pointerEvents = node.parentElement.style.pointerEvents = 'none' }")
        share = self.film()["at"] / LENGTH
        left, room = box["x"] + THUMB, box["width"] - THUMB * 2
        x, y = left + room * share, box["y"] + box["height"] / 2
        self.page.mouse.move(x, y)
        self.page.mouse.down()
        # While the page is read aloud, Flutter takes a press shorter than 200 ms for a tap on what lies there.
        self.page.wait_for_timeout(300)
        self.page.mouse.move(x + room * seconds / LENGTH, y, steps=12)
        self.page.mouse.up()

    def words_in(self, language):
        self.page.get_by_role("checkbox", name=language).click()

    def says_what_plays(self, row=r"Row (\d+)\."):
        """The row under the picture belongs to the five seconds the film is in."""
        def look():
            rows = re.findall(row, self.page.locator("body").aria_snapshot())
            said = rows[-1] if rows else None
            at = self.film()["at"]
            return said and abs(int(said) - at // 5 * 5) <= (5 if at % 5 < 1 or at % 5 > 4 else 0) and said
        return until("shown the subtitles of this moment", look)

    def minimizes(self):
        """The film shrinks into the bar and runs on through tabs and pages, one element that never stops, and back."""
        page = self.page
        page.evaluate(WATCH)
        self.shown()
        full = page.evaluate(HELD_UP)["box"]
        click(page, "Minimize")
        bar = page.get_by_role("button", name=re.compile("^Open Player, "))
        expect(bar).to_be_visible()
        page.wait_for_timeout(900)
        self.shot("minimized")
        small = page.evaluate(HELD_UP)["box"]
        assert small["width"] < full["width"] / 3 and small["y"] > self.size[1] * .7, (full, small)
        for tab in ("Home", "Library", "Notebook", "Library"):
            page.get_by_role("tab", name=tab, exact=True).or_(button(page, tab)).first.click()
            page.wait_for_timeout(900)
            expect(bar).to_be_visible()
            there = page.evaluate(HELD_UP)["box"]
            assert abs(there["width"] - small["width"]) < 2 and abs(there["y"] - small["y"]) < 2, (tab, small, there)
        self.shot("minimized-elsewhere")
        page.get_by_role("tab", name="Chats", exact=True).or_(button(page, "Chats")).first.click()
        page.wait_for_timeout(900)
        expect(bar).to_be_visible()
        self.shot("minimized-in-chats")
        held = page.evaluate(HELD_UP)
        assert not {"pause", "emptied", "seeking"} & set(held["events"]) and abs(held["behind"]) < 150, held
        click(page, "Pause")
        until("paused in the bar", lambda: self.film()["paused"])
        click(page, "Play")
        until("went on in the bar", lambda: not self.film()["paused"])
        page.wait_for_timeout(600)
        bar.click()
        self.shown()
        page.wait_for_timeout(900)
        self.shot("full-size-again")
        after = page.evaluate(HELD_UP)
        assert after["same"] and after["events"].count("pause") == 1, after
        assert not {"emptied", "seeking"} & set(after["events"]), after
        assert abs(after["box"]["width"] - full["width"]) < 2, (full, after)
        return f"the film's clock was {held['behind']:.0f} ms behind after shrinking and five tabs"

    def history(self):
        """What was watched has a page of its own, which a reload finds again, as it does the film's page."""
        page = self.page
        film = button(page, "More")
        for _ in range(2):
            expect(film).to_be_visible()
            assert "/watch/" in page.url, page.url
            page.reload()
            accessible(page)
        page.goto(page.url.partition("#")[0] + "#/films/history")
        for _ in range(2):
            expect(button(page, "Clear Watch History")).to_be_visible()
            expect(page.get_by_role("button", name=re.compile(f"^{NAME}")).first).to_be_visible()
            self.shot("history")
            page.reload()
            accessible(page)
        # A reload cuts off what the page was asking for, and WebKit reports each of those as an error of the page.
        self.errors[:] = [one for one in self.errors if not one.endswith("due to access control checks.")]

    def opens_quietly(self, wp, work):
        """The film's title in the bar opens it at its place and waits. Only Play starts it."""
        page = self.page
        page.goto(page.url.partition("#")[0] + "#/library")
        page.reload()
        accessible(page)
        bar = page.get_by_role("button", name=re.compile(f"^Resume {NAME}")).first
        expect(bar).to_be_visible()
        self.shot("rests-in-the-bar")
        place = saved(wp, work)["positionMs"] / 1000
        bar.click()
        self.shown()
        rested = until("ready to play", lambda: (film := self.film()) and film["ready"] >= 2 and film)
        page.wait_for_timeout(2500)
        film = self.film()
        assert film["paused"] and film["at"] == rested["at"] and abs(film["at"] - place) < 1.5, (place, rested, film)
        self.shot("opened-from-the-bar")
        click(page, "Play")
        self.plays_from(place - 1.5, place + 8)
        click(page, "Close")
        self.errors[:] = [one for one in self.errors if not one.endswith("due to access control checks.")]

    def turn(self):
        """Lays a phone on its side. The film goes on and fills the new height."""
        if self.size[0] < self.size[1]:
            was, self.size = self.film()["at"], self.size[::-1]
            self.page.set_viewport_size(dict(width=self.size[0], height=self.size[1]))
            self.plays_from(was, was + 12)
            self.shown()

    def close(self):
        self.context.close()


def goes_on(starts, follows, wp, work, size, pictures):
    first = Screen(starts, wp, size, pictures)
    try:
        first.open_film()
        click(first.page, "Play")
        began = first.plays_from(0, 12)
        assert began["wide"] == 256, began
        first.shot("plays")

        print(first.engine, "minimized", first.minimizes(), flush=True)

        first.shown()
        click(first.page, "Subtitles")
        first.shot("subtitles-menu")
        first.words_in("English")
        line = first.says_what_plays()
        first.shot("subtitles")
        first.shown()
        click(first.page, "Subtitles")
        first.words_in("Spanish")
        first.says_what_plays(r"Mañana, línea (\d+)\.")
        first.shot("subtitles-from-a-file")
        first.shown()
        click(first.page, "Subtitles")
        first.words_in("English")
        line = first.says_what_plays()

        before = first.film()["at"]
        first.page.keyboard.press("ArrowRight")
        first.plays_from(before + 9, before + 16)
        first.page.keyboard.press("ArrowLeft")
        first.plays_from(before - 1, before + 8)

        first.shown()
        was = first.film()["at"]
        first.drag(SECONDS_AHEAD)
        there = first.plays_from(was + SECONDS_AHEAD - 6, was + SECONDS_AHEAD + 16)
        after = first.says_what_plays()
        assert after != line, after
        first.shot("after-the-jump")

        first.shown()
        click(first.page, "Pause")
        stopped = until("paused", lambda: (film := first.film()) and film["paused"] and film)
        # A screen reader moves the browser's slider itself and presses no key. A step is one hundredth of the film.
        for _ in range(3):
            first.page.get_by_role("slider", name=PLACE).evaluate(
                "(node) => { node.value = Number(node.value) + 1; node.dispatchEvent(new Event('change')) }")
            first.page.wait_for_timeout(700)
        stepped = first.film()
        assert 1 < stepped["at"] - stopped["at"] < 4, (stopped, stepped)
        kept = until("kept its place", lambda: (one := saved(wp, work))
                     and abs(one["positionMs"] / 1000 - stepped["at"]) < .5 and one)
        assert not first.errors, first.errors
    except Exception:
        print(first.engine, first.film(), first.asked[-6:], first.errors,
              first.page.locator("body").aria_snapshot()[-1200:], flush=True)
        raise
    finally:
        first.close()

    second = Screen(follows, wp, size, pictures)
    try:
        second.open_film()
        expect(second.page.get_by_text("Stopped on")).to_be_visible()
        second.page.get_by_role("button", name=re.compile("^Resume, ")).click()
        at = kept["positionMs"] / 1000
        second.plays_from(at - 1, at + 8)
        second.shot("goes-on")
        second.turn()
        second.shot("turned")
        second.shown()
        click(second.page, "Subtitles")
        second.shot("subtitles-menu-again")
        second.words_in("French · Only other languages")
        second.says_what_plays(r"Déjà la ligne (\d+)\.")
        second.shot("forced-subtitles-from-a-file")
        second.shown()
        click(second.page, "Subtitles")
        second.words_in("English")
        second.says_what_plays()
        click(second.page, "Close")
        until("kept where the second browser stopped",
              lambda: (one := saved(wp, work)) and one["positionMs"] > kept["positionMs"])
        expect(second.page.get_by_role("button", name=re.compile("^Resume, "))).to_be_in_viewport()
        second.shot("film-page-after")
        page = second.page.url
        second.opens_quietly(wp, work)
        second.page.goto(page)
        second.history()
        assert not second.errors, second.errors
    except Exception:
        print(second.engine, second.film(), second.asked[-6:], second.errors,
              second.page.locator("body").aria_snapshot()[-1200:], flush=True)
        raise
    finally:
        second.close()
    print(f"{starts.browser_type.name} played with subtitles and jumped to {there['at']:.0f} s; "
          f"{follows.browser_type.name} went on at {at:.0f} s, {size[0]} by {size[1]}", flush=True)


def verify(package, pictures):
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        for starts, follows, size in ((chrome, webkit, (402, 874)), (webkit, chrome, (1280, 800))):
            with TemporaryDirectory() as shared, reading_server(
                    owner=True, settings=dict(WORDPERCH_SHARED_DIR=shared)) as (wp, _, owner):
                goes_on(starts, follows, wp, set_up(wp, owner, package), size, pictures)


if __name__ == "__main__":
    kept = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    if kept:
        kept.mkdir(parents=True, exist_ok=True)
    verify(sys.argv[1], kept)
