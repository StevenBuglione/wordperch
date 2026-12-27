"""Moves the song's place and the volume in the web reader the way a screen reader does.

flutter_music_browser.py [PICTURES]: a book with a generated tone of a minute, in Chromium and then in WebKit. PICTURES
keeps what the music card looked like.
"""
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory

from browser import expect, sync_playwright

from flutter_contract import reading_server
from flutter_films import until
from flutter_music import tone
from flutter_reader import accessible, button, click, open_reader

PLUGIN = "wordperch-music-files"
SONG = "Low tone"
# The song plays from an element that is never on the page.
HEARD = """const play = HTMLMediaElement.prototype.play
HTMLMediaElement.prototype.play = function () { window.heard = this; return play.call(this) }"""
SOUND = "() => window.heard && {at: heard.currentTime, paused: heard.paused, loud: heard.volume, long: heard.duration}"
# A screen reader moves the browser's slider itself and presses no key.
STEP = "(node, by) => { node.value = Number(node.value) + by; node.dispatchEvent(new Event('change')) }"


def set_up(wp, owner, folder):
    """The Music Files plugin with one folder, and its song chosen for the book."""
    sound = Path(folder) / "Sound"
    sound.mkdir()
    tone(sound / f"{SONG}.wav", 220)
    offers, _ = wp.request("admin/marketplace", session=owner)
    offer = next(one for one in offers["items"] if one["id"] == PLUGIN)
    wp.request(f"admin/marketplace/{PLUGIN}/get", session=owner, body={
        "version": offer["version"], "permissions": offer["permissions"], "allow": True}, status=202)
    until("got the plugin", lambda: wp.request("admin/music", session=owner)[0]["sources"], 60)
    wp.request(f"admin/plugins/{PLUGIN}/folders", session=owner, body={"directory": "Sound"})
    me, _ = wp.request("me", session=wp.reader_session)
    wp.request(f"admin/music/sources/{PLUGIN}/readers", method="PUT", session=owner, body={"readers": [me["id"]]})
    songs = until("found the song", lambda: wp.request(
        f"me/music/{PLUGIN}/items?view=tracks", session=wp.reader_session)[0]["items"], 60)
    return songs[0]["id"]


def step(page, slider, by, times, seen):
    """Moves a slider until it has moved so many times. On a busy computer the app can miss a step that comes too soon."""
    for _ in range(times):
        before = seen()

        def moved():
            slider.evaluate(STEP, by)
            page.wait_for_timeout(400)
            return seen() != before
        until("moved", moved)


def card(page, pictures, name):
    """The music card, opened from the page: the song's place and the volume are its two sliders."""
    button(page, "More").click()
    button(page, "Music").click()
    page.wait_for_timeout(900)
    if pictures:
        page.screenshot(path=pictures / f"{page.context.browser.browser_type.name}-{name}.png")
    return page.get_by_role("slider").and_(page.locator("[aria-valuetext*=volume]"))


def percent(volume):
    return int(re.search(r"\d+", volume.get_attribute("aria-valuetext"))[0])


def steps(browser, wp, pictures):
    errors, engine = [], browser.browser_type.name
    page = open_reader(browser, wp.origin, 402, 874, errors)
    try:
        page.evaluate(f"() => {{ {HEARD} }}")
        volume = card(page, pictures, "card")
        click(page, "Play music")
        playing = until("playing", lambda: (one := page.evaluate(SOUND)) and not one["paused"]
                        and one["at"] > 1 and one["loud"] and one)
        before = percent(volume)
        step(page, volume, -1, 5, lambda: percent(volume))
        softer = percent(volume)
        assert softer < before, (before, softer)
        quieter = until("quieter", lambda: (one := page.evaluate(SOUND)) and one["loud"] < playing["loud"] and one)

        click(page, "Pause music")
        still = until("paused", lambda: (one := page.evaluate(SOUND)) and one["paused"] and one)
        place = page.get_by_role("slider").and_(page.locator("[aria-valuetext*='1:00']"))
        step(page, place, 1, 10, lambda: page.evaluate(SOUND)["at"])
        ahead = page.evaluate(SOUND)
        assert 4 < ahead["at"] - still["at"] < 8, (still, ahead)
        step(page, place, -1, 5, lambda: page.evaluate(SOUND)["at"])
        back = page.evaluate(SOUND)
        assert 2 < ahead["at"] - back["at"] < 4, (ahead, back)
        if pictures:
            page.screenshot(path=pictures / f"{engine}-moved.png")

        page.reload()
        accessible(page)
        expect(button(page, "More")).to_be_visible()
        kept = percent(card(page, pictures, "again"))
        assert kept == softer, (softer, kept)
        assert not errors, errors
        print(f"{engine}: volume {before} to {softer} %, heard at {playing['loud']:.2f} then {quieter['loud']:.2f}, "
              f"kept after a reload; place {still['at']:.1f}, {ahead['at']:.1f}, {back['at']:.1f} s", flush=True)
    except Exception:
        print(engine, page.evaluate(SOUND), errors, page.locator("body").aria_snapshot()[-1500:], flush=True)
        raise
    finally:
        page.context.close()


def verify(pictures):
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        with TemporaryDirectory() as shared, reading_server(
                owner=True, settings=dict(WORDPERCH_SHARED_DIR=shared)) as (wp, book, owner):
            song = set_up(wp, owner, shared)
            wp.request(f"me/books/{book}/music", method="PUT", session=wp.reader_session,
                       body={"on": True, "set": "music", "source": PLUGIN, "item": song})
            for browser in (chrome, webkit):
                steps(browser, wp, pictures)


if __name__ == "__main__":
    kept = Path(sys.argv[1]) if len(sys.argv) > 1 else None
    if kept:
        kept.mkdir(parents=True, exist_ok=True)
    verify(kept)
