"""Verify the locally built Studio with a browser. Only loopback Studio origins are accepted."""
import argparse
import asyncio
import base64
import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
import shutil
import traceback
from urllib.parse import urlencode, urlsplit

from PIL import Image, ImageChops
from browser import async_expect as expect, async_playwright


async def restrict_network(page, origin, errors):
    async def restrict(route):
        if route.request.url.startswith((origin, "data:", "blob:")):
            return await route.continue_()
        errors.append("Unexpected network request")
        await route.abort()
    await page.route("**/*", restrict)


def record_page_errors(page, errors):
    def record(error):
        # WebKit reports a blob image that a navigation cancels as an access
        # failure. Requests to other sites are caught by restrict_network.
        if not str(error).endswith("due to access control checks."):
            errors.append(str(error))
    page.on("pageerror", record)


def told(error):
    """The line of this script that failed, and why."""
    here = [step for step in traceback.extract_tb(error.__traceback__) if step.filename.endswith("flutter_review.py")]
    return f"line {here[-1].lineno}, {here[-1].line}: {error}"[:1500]


async def command(page, name):
    result = await page.evaluate("name => wpStudio(name)", name)
    assert not result.startswith("Failed:"), result
    return json.loads(result)


async def open_screen(page, origin, display, scene, *, library=None):
    options = {"display": display, "scene": scene}
    if library:
        options["state"] = library
    if scene.startswith("admin"):
        options["state"] = "owner"
    await page.goto(origin + "flutter/index.html?" + urlencode(options))
    await page.wait_for_function("typeof wpStudio === 'function'")
    marker = {"pdf": "@print", "comic": "@print", "scan": "@print", "reader": "@page", "focus": "@focus", "listen": "@listen",
              "home": "Continue reading", "details": "Chapters", "notes": "@notebook"}.get(scene)
    missing_jacket = library == "missing" and scene in ("home", "library", "details")
    if missing_jacket and scene == "library":
        marker = "Sort and view" if display == "phone" else "Books"
    if marker:
        await page.wait_for_function(
            "async value => JSON.parse(await wpStudio('probe')).controls.includes(value)",
            arg=marker, timeout=12000, polling=125)
    # A missing jacket never sends the decoded-art signal. Wait for the
    # corresponding usable screen instead, including on a direct Library visit.
    if missing_jacket:
        await page.wait_for_timeout(950)
    elif (scene in ("home", "library", "details", "author", "series", "search", "pdf", "comic", "scan", "listen")
            or scene == "focus" and display == "phone" and library is None
            or display == "tv" and scene.startswith("listen")):
        await command(page, "settle")
        await page.wait_for_timeout(950)
    elif scene in ("ask", "bookAsk", "notes", "picker", "models", "editor", "note"):
        await page.wait_for_timeout(2100)
    else:
        await page.wait_for_timeout(800 if marker else 1650)
    result = await command(page, "probe")
    assert result["display"] == display, result
    if display == "tv":
        marker = {"signin": "New code", "mode": "Focus", "pageMore": "Bookmarks",
                  "listenMore": "Sleep timer", "listenXray": "Close X-Ray",
                  "listenVoice": "Preview Device default"}.get(scene)
        if marker:
            assert marker in result["controls"], (scene, result["controls"])
    return result


_PHONE_SURFACES = {
    "home", "case-missing", "home-tabs", "listen-expand", "library", "search", "results", "details", "author", "series",
    "notes", "note", "ask", "conversation", "bookAsk", "selection-expand", "listenXray", "pdf", "scan", "comic",
    "home-scroll", "home-minimize", "home-home", "details-chapterLight",
    "details-coverLight", "details-minimize", "ask-prompt",
    "focus", "focus-pace", "focus-shelf", "focus-reopen", "focus-shelfPage", "focus-openPage",
    "focus-modes", "focus-choose", "focus-listen", "focus-chooseFocus", "focus-return",
    "catalogueTrip-shelf", "catalogueTrip-current", "catalogueTrip-next",
}


def check_phone_surface(frame, name):
    if frame.size != (402, 874) or not name.startswith("phone-"):
        return
    if name == "phone-signin" or (name.startswith("phone-admin") and name.count("-") == 1):
        rgb = frame.convert("RGB")
        for y in (54, 840):
            before, after = (rgb.getpixel((3, row)) for row in (y - 1, y))
            assert max(abs(a - b) for a, b in zip(before, after)) <= 4, (name, y, before, after)
        return
    if name in ("phone-focus", "phone-focus-pause", "phone-focus-reopen", "phone-focus-return"):
        rgb = frame.convert("RGB")
        # The synthetic jacket is teal at the upper right. The controls can
        # become interactive before the image decoder has finished painting.
        red, green, blue = rgb.getpixel((386, 10))
        assert min(green, blue) - red >= 12, (name, red, green, blue)
        for x in (8, 200, 393):
            for row in (1, 54, 840):
                above, below = (rgb.getpixel((x, y)) for y in (row - 1, row))
                assert max(above) > 12 and max(abs(a - b) for a, b in zip(above, below)) <= 6, (name, x, row, above, below)
    if name.removeprefix("phone-").split("-frame")[0] not in _PHONE_SURFACES:
        return
    rgb = frame.convert("RGB")
    if name in ("phone-pdf", "phone-scan"):
        for x in (8, 393):
            above, below = (rgb.getpixel((x, y)) for y in (839, 840))
            assert max(abs(a - b) for a, b in zip(above, below)) <= 12, (name, x, above, below)
            assert max(rgb.getpixel((x, 870))) > 80, f"{name} lost the paper under the page strip"
    sample = range(3, 402, 8)
    run = 0
    for y in range(874):
        if max(rgb.getpixel((3, y))) <= 12 and max(rgb.getpixel((398, y))) <= 12:
            dark = sum(max(rgb.getpixel((x, y))) <= 12 for x in sample)
            if dark >= len(sample) * .85:
                run += 1
                assert run < 8, f"{name} black band at rows {y - run + 1}–{y}"
                continue
        run = 0


def check_navigation_color(frame, name):
    # The left margin is outside the tab glass and book content at 402 × 874.
    rgb = frame.convert("RGB")
    chapter = rgb.getpixel((7, 700))
    edge = rgb.getpixel((7, 858))
    assert max(edge) >= 16, f"{name} lost the book color below the tabs: {edge}"
    assert max(abs(a - b) for a, b in zip(chapter, edge)) <= 12, (name, chapter, edge)
    if name == "phone-catalogueTrip-current":
        assert edge[0] > edge[2], f"{name} lost the warm jacket tint: {edge}"
    if name == "phone-catalogueTrip-next":
        assert edge[2] > edge[0], f"{name} lost the cool jacket tint: {edge}"


async def capture(page, name, args):
    pixels = await page.screenshot()
    with Image.open(BytesIO(pixels)) as frame:
        assert max(high - low for low, high in frame.getextrema()[:3]) > 30, f"Empty canvas at {name}"
        check_phone_surface(frame, name)
        if name in ("phone-details", "phone-catalogueTrip-current", "phone-catalogueTrip-next",
                    "phone-catalogueTrip-shelf", "phone-series", "phone-author"):
            check_navigation_color(frame, name)
    if args.output:
        (args.output / (name + ".png")).write_bytes(pixels)
    if args.baseline and name.count("-") == 1:
        reference = args.baseline / (name + ".png")
        assert reference.read_bytes() == pixels, f"Visual difference at {name}"
    return hashlib.sha256(pixels).hexdigest()


async def turn_page(page, display, state):
    if display == "tv":
        assert "@remote" in state["controls"]
    if display not in ("tv", "web", "compact", "phone", "small"):
        return
    if display in ("phone", "small"):
        # A book opens with its controls showing. A tap hides them and another brings them back.
        assert "Reading mode" in state["controls"]
        for shown in ("!", ""):
            await page.touchscreen.tap(200, 335)
            await page.wait_for_function(
                f"async () => {shown}JSON.parse(await wpStudio('probe')).controls.includes('Reading mode')", timeout=5000)
    for forward in (True, False):
        if display == "tv":
            await page.keyboard.press("ArrowRight" if forward else "ArrowLeft")
        elif display in ("phone", "small"):
            # Beside the text a tap turns the page. In the middle it hides or shows the controls.
            await page.touchscreen.tap(page.viewport_size["width"] - 24 if forward else 24, 420)
        else:
            size = page.viewport_size
            await page.mouse.move(size["width"] / 2, size["height"] / 2)
            for _ in range(5):
                await page.mouse.wheel(0, 164 if forward else -580)
                await page.wait_for_timeout(110)
        for _ in range(16):
            await page.wait_for_timeout(180)
            position = (await command(page, "probe"))["offset"]
            if (position > state["offset"]) == forward:
                break
        assert (position > state["offset"] if forward else position == state["offset"]), (
            display, "page turn", forward, state["offset"], position)


async def swipe_spread(page, display, output, tablet_layout):
    width, height = page.viewport_size["width"], page.viewport_size["height"]
    session = await page.context.new_cdp_session(page)
    stem = f"{display}-controls"

    async def touch(kind, x=None):
        points = [] if x is None else [{"x": x, "y": int(height * .44), "id": 1}]
        await session.send("Input.dispatchTouchEvent", {"type": "touch" + kind, "touchPoints": points})

    async def pull(direction, end="End", reverse=False):
        xs = [width * (.5 + direction * (.15 - .03 * step)) for step in range(11)]
        await touch("Start", xs[0])
        for x in xs[1:] + (xs[-2::-1] if reverse else []):
            await touch("Move", x)
            await page.wait_for_timeout(27)
        await page.wait_for_timeout(165)
        await touch(end)

    async def position():
        await page.wait_for_timeout(310)
        return (await command(page, "probe"))["offset"]

    async def frame(index):
        await page.screenshot(path=output / f"{stem}-frame{index}.png")

    try:
        await session.send("Emulation.setTouchEmulationEnabled", {"enabled": True})
        await touch("Start", width // 2)
        await touch("End")
        await page.wait_for_timeout(600)
        first = await position()
        await frame(0)
        await pull(1, end="Cancel")
        assert await position() == first, f"{display} cancelled turn moved"
        await pull(1, reverse=True)
        assert await position() == first, f"{display} reversed turn moved"
        await pull(1)
        await frame(1)
        await frame(2)
        assert await position() > first, f"{display} slow turn failed over selectable text"
        await frame(3)
        await pull(-1)
        assert await position() == first, f"{display} previous spread was not restored"
        if tablet_layout == "landscape":
            await touch("Start", width // 2)
            await touch("End")
            await page.wait_for_timeout(600)
            assert "More" in (await command(page, "probe"))["controls"]
        (output / f"{stem}.json").write_text(json.dumps([{} for _ in range(4)]))
    finally:
        await session.send("Emulation.setTouchEmulationEnabled", {"enabled": False})
        await session.detach()


async def sample_step(page, action, stem, output):
    result = await command(page, "sample/" + action)
    frames = result["frames"]
    assert frames, f"Missing samples for {action}"
    for index, frame in enumerate(frames):
        png = base64.b64decode(frame.pop("png"), validate=True)
        sample = f"{stem}-frame{index}"
        (output / f"{sample}.png").write_bytes(png)
        if stem.startswith("phone-") and stem[6:] in _PHONE_SURFACES:
            with Image.open(BytesIO(png)) as surface:
                check_phone_surface(surface, sample)
    (output / f"{stem}.json").write_text(json.dumps(frames))
    return result["state"]


async def menu_motion(page, display, args, checks, model):
    # Run last. The virtual clock spans navigations in this browser context.
    # Between paints the browser may spend longer on readback than the whole
    # animation. Real-time samples above remain independent of this tap replay.
    await page.clock.install()
    if "listen" in checks:
        await player_motion(page, display, args, panels=display in model["reviewLayouts"])
        if display == "phone":
            await menu_taps(page, display, args, "listen", "Sleep timer", (350, 822), (83, 742))
            await page.clock.resume()
    if display in model["reviewLayouts"]:
        return
    if "settings" in checks:
        for tour in ("formReview", "settingsReview"):
            initial = await open_screen(page, args.url, display, "settings")
            await page.clock.pause_at((await page.evaluate("Date.now()") + 1500) / 1000)
            await phone_preferences(page, display, initial, args, model[tour], timed=True)
            await page.clock.resume()
    if "accessibility" in checks:
        await switch_motion(page, display, args)
        await page.clock.resume()
    if "listenXray" in checks:
        # The sheet starts below the cover. Its heading takes the pull, and its three ranges are always in view.
        book, heading = {"phone": ((315, 379), 306), "small": ((281, 354), 290), "landscape": ((597, 150), 82)}[display]
        await menu_taps(page, display, args, "listenXray", "Mara, 8 mentions  ·  First in Chapter 1", book, (64, 210))
        await page.clock.resume()
        await open_screen(page, args.url, display, "listenXray")
        await page.clock.pause_at((await page.evaluate("Date.now()") + 1500) / 1000)
        await swipe_pair(page, display, args, (page.viewport_size["width"] / 2, heading), (61, 156), ("pullCancel", "pullClose"),
                         ("Close X-Ray", "Reading mode"), vertical=True, scene="listenXray")
        await page.clock.resume()
    if "profile" in checks:
        avatar = {"phone": (362, 84), "small": (320, 58), "landscape": (778, 27)}[display]
        await menu_taps(page, display, args, "profile", "Close", avatar, None, start="home")
        await page.clock.resume()
        await settings_swipes(page, display, args)
        await page.clock.resume()
    if "ask" in checks:
        plus = {"phone": (103, 809), "small": (99, 745), "landscape": (153, 195)}[display]
        marker = "Catch me up" if display == "landscape" else "Close"
        await menu_taps(page, display, args, "ask", marker, plus, (5, 90))
        await page.clock.resume()
    if "notes" in checks:
        more = {"phone": (359, 137), "small": (318, 106), "landscape": (781, 72)}[display]
        # The menu is on "All highlights and notes", one page behind the notebook. Its search opens and leaves that page.
        await menu_taps(page, display, args, "notes", "Select notes", more, (16, 135),
                        before=("sample/notebook/search", "sample/notebook/cancel"))


async def phone_tab_motion(page, args):
    session = await page.context.new_cdp_session(page) if args.engine == "chromium" else None

    async def gesture(kind, x=None):
        if session:
            points = [] if x is None else [{"x": x, "y": 809, "id": 1}]
            await session.send("Input.dispatchTouchEvent", {"type": "touch" + kind, "touchPoints": points})
        elif kind == "Start":
            await page.mouse.move(x, 809)
            await page.mouse.down()
        elif kind == "Move":
            await page.mouse.move(x, 809, steps=3)
        else:
            await page.mouse.up()

    async def record(step):
        name = "phone-home-tabs-frame" + step
        await capture(page, name, args)
        with Image.open(args.output / (name + ".png")) as frame:
            rgb = frame.convert("RGB")
            if step in ("Across", "Reverse"):
                centers = (63, 132) if step == "Across" else (132, 201)
                for x in centers:
                    for y, end, minimum in ((789, 816, 90), (816, 832, 12)):
                        patch = rgb.crop((x - 25, y, x + 25, end))
                        # Halfway between two tabs, each has only a part of the blue: pale, but not white.
                        ink = sum(n for n, (r, g, b) in patch.getcolors(1500) if b > 208 and g > 115 and b - r > 30)
                        assert ink >= minimum, f"Tab ink disappeared at {step}, {x}, {y}"
            return rgb.crop((12, 768, 390, 850))

    def changes(a, b):
        delta = ImageChops.difference(a, b).convert("L").histogram()
        return sum(delta[24:])

    rest = await record("Rest")
    await gesture("Start", 63)
    try:
        await page.wait_for_timeout(260)
        held = await record("Hold")
        assert changes(rest, held) > 120, "The Home tab did not lift"
        for step, x in [("Across", 97), ("Library", 132), ("Chats", 201),
                        ("Notebook", 270), ("Search", 339), ("Reverse", 166), ("Home", 63)]:
            await gesture("Move", x)
            await page.wait_for_timeout(110)
            current = await record(step)
            if step == "Search":
                assert changes(held, current) > 500, "The lifted tab did not follow the pointer"
    finally:
        await gesture("Cancel")
        if session:
            await session.detach()
    for _ in range(6):
        await page.wait_for_timeout(500)
        after = await record("Restored")
        if changes(rest, after) < 80:
            break
    assert changes(rest, after) < 80, "Tab or hover lens remained after the gesture"
    assert "Continue reading" in (await command(page, "probe"))["controls"]


async def phone_dock_scroll(page, args):
    await page.mouse.move(182, 459)
    for label, amount, expected in (("fold", 243, "Navigation"), ("restore", -243, "Home")):
        await page.mouse.wheel(0, amount)
        await page.wait_for_function("""async expected => {
            const {controls} = JSON.parse(await wpStudio("probe"));
            return controls.includes("@nowReading") && controls.includes(expected);
        }""", arg=expected, timeout=3500)
        await page.wait_for_timeout(380)
        await capture(page, "phone-home-wheel-" + label, args)


async def phone_journey(page, display, args, steps):
    previous = 0
    for step, _, _ in steps:
        name = f"{display}-home-{step}"
        state = await sample_step(page, "phoneJourney/" + step, name, args.output)
        if step == "reopen":
            await page.wait_for_function("""async () => {
                const {controls} = JSON.parse(await wpStudio('probe'));
                return controls.includes('@listen') && !controls.includes('@mini');
            }""", timeout=3000)
            state = await command(page, "probe")
        controls = state["controls"]
        if step == "chapter":
            assert state["href"] == "a" and state["offset"] == 0, state
        if step in ("listen", "pause"):
            assert state["narrating"] is False, state
        if step in ("play", "minimize", "home", "scroll", "reopen", "reverse"):
            assert state["narrating"] and state["offset"] >= previous, state
            previous = state["offset"]
            docked = step in ("minimize", "home", "scroll")
            assert ("@mini" in controls) == docked and ("@listen" in controls) != docked, state
        if step == "scroll":
            assert state["compact"] == (display in ("phone", "small", "landscape")), state
        if step == "return":
            # The bar takes a quarter of a second to make way for Home's own Resume.
            for _ in range(20):
                if display != "phone" or "@nowReading" not in controls:
                    break
                await page.wait_for_timeout(80)
                state = await command(page, "probe")
                controls = state["controls"]
            assert "@mini" not in controls and "@listen" not in controls, state
            if display == "phone":
                assert {"Resume", "Page"} <= set(controls) and "@nowReading" not in controls, state
        await capture(page, name, args)
        if display == "phone" and step == "scroll":
            for phase in (25, 50, 75):
                held = await command(page, f"pull/{phase}")
                assert held.get("lift") == phase / 100 and held["narrating"], held
                assert "@mini" in held["controls"] and "@listen" not in held["controls"], held
                await capture(page, f"phone-expand{phase}", args)
            dock = await command(page, "pull/0")
            assert "lift" not in dock and dock["compact"] and dock["narrating"], dock


async def chapter_journey(page, args, steps):
    await open_screen(page, args.url, "phone", "home")
    await capture(page, "phone-chapterTrip", args)
    reading = None
    offset = 0
    for step, _, _ in steps:
        name = f"phone-chapterTrip-{step}"
        state = await sample_step(page, "chapterJourney/" + step, name, args.output)
        controls = state["controls"]
        if step == "chapter":
            reading = (state["href"], state["visible"], state["offset"])
            assert reading[0] == "a" and reading[1], state
        if step in ("answered", "read", "page"):
            assert (state["href"], state["visible"], state["offset"]) == reading, state
        if step == "explain":
            assert "@bookChat" in controls and "@voicePanel" not in controls, state
        if step in ("listen", "pause"):
            assert state["narrating"] is False, state
        if step in ("play", "dock", "home", "scroll", "reopen", "reverse"):
            assert state["narrating"] and state["offset"] >= offset, state
            offset = state["offset"]
        if step in ("dock", "home", "scroll"):
            assert "@mini" in controls, state
        if step in ("listen", "reopen", "pause"):
            assert "@listen" in controls, state
        if step == "return":
            assert {"Resume", "Page"} <= set(controls), state
            assert "@listen" not in controls and "@mini" not in controls, state
        await capture(page, name, args)


async def phone_catalogue_review(page, args, steps):
    await open_screen(page, args.url, "phone", "author", library="catalogue")
    await capture(page, "phone-catalogueTrip", args)
    for step, _, _ in steps:
        name = f"phone-catalogueTrip-{step}"
        state = await sample_step(page, "catalogueReview/" + step, name, args.output)
        controls = state["controls"]
        if step == "return":
            assert {"@author", "The North Line, 2 of 6 finished"}.issubset(controls), state
        if step in ("current", "next"):
            assert "Chapters" in controls, state
        await capture(page, name, args)


async def phone_discovery_review(page, args, steps):
    for step, _, _ in steps:
        name = f"phone-search-{step}"
        state = await sample_step(page, "discoveryReview/" + step, name, args.output)
        controls = state["controls"]
        if step in ("writer", "collection", "volume", "volumes", "firstVolume", "bookList", "catalogue"):
            assert {"Home", "Library", "Search"}.issubset(controls), state
        if step == "matches":
            assert {"Clear search", "Mae Linden"}.issubset(controls), state
        if step == "clear":
            assert "Clear search" not in controls and "The Last Light" not in controls, state
        await capture(page, name, args)


async def phone_book_review(page, display, args, steps):
    for step, _, _ in steps:
        name = f"{display}-details-{step}"
        state = await sample_step(page, "bookReview/" + step, name, args.output)
        if display == "phone" and step in ("author", "series"):
            assert {"Home", "Library", "Search"}.issubset(state["controls"]), state
        if step == "source":
            assert state["href"] == "a", state
        if step in ("listen", "minimize"):
            assert state["narrating"] is False, state
        if step == "minimize":
            assert "Listen" not in state["controls"] and "Chapter 1" in state["controls"], state
        await capture(page, name, args)


async def mobile_focus_appearance(page, display, args, steps, start):
    saved = start["offset"]
    for step, _ in steps:
        name = f"{display}-focusStyle-{step}"
        state = await sample_step(page, "focusStyle/" + step, name, args.output)
        assert state["href"] == start["href"] and state["speed"] == start["speed"], state
        if step == "play":
            assert "@playing" in state["controls"], state
        else:
            if step == "pause":
                assert state["offset"] > saved, state
                saved = state["offset"]
            assert "@paused" in state["controls"] and state["offset"] == saved, state
        await capture(page, name, args)


async def mobile_focus_pace(page, display, args, steps, start):
    targets = {
        "word": "extraordinary",
        "conversation": "Conversation",
        "responsibility": "Responsibility",
        "unexpected": "Unexpectedly,",
    }
    speeds = {
        "label": 370, "beginner": 250, "expert": 750, "maximum": 1200,
        "intermediate": 370, "scroll": 400, "step": 390, "edge": 440,
    }
    speed, offset = start["wpm"], start["offset"]
    for step, _ in steps:
        name = f"{display}-pace-{step}"
        state = await sample_step(page, "focusPace/" + step, name, args.output)
        speed = speeds.get(step, speed)
        assert state["wpm"] == speed and state["href"] == start["href"], state
        if step in targets:
            assert state["word"] == targets[step] and state["offset"] > offset, state
        elif step in ("start", "edge", "pause"):
            assert state["offset"] >= offset, state
            if step != "pause":
                assert state["offset"] > offset, state
        else:
            assert state["offset"] == offset, state
        offset = state["offset"]
        assert ("@playing" in state["controls"]) == (step in ("start", "edge")), state
        assert ("@ruler" in state["controls"]) == (step in (
            "open", "beginner", "expert", "maximum", "intermediate", "scroll", "step"
        )), state
        await capture(page, name, args)


async def phone_focus_review(page, args, steps, start):
    assert "@paused" in start["controls"], start
    saved = None
    for step, _, _ in steps:
        name = f"phone-focus-{step}"
        state = await sample_step(page, "focusReview/" + step, name, args.output)
        controls = state["controls"]
        if step in ("shelf", "shelfPage"):
            assert "Resume" in controls, state
        else:
            assert state["href"] == start["href"], state
            if step == "pause":
                saved = state["offset"]
            if saved is not None:
                assert state["offset"] == saved, state
            if step in ("pace", "start", "pause", "reopen", "return"):
                assert state["wpm"] == start["wpm"] + 20, state
                assert ("@playing" if step == "start" else "@paused") in controls, state
            if step in ("page", "openPage"):
                first, end = state["visible"]
                assert first <= saved < end, state
            if step in ("listen", "chooseFocus"):
                assert "@silent" in controls, state
        await capture(page, name, args)


async def phone_passage_review(page, display, args, steps, start):
    pace = paused = None
    for step, _, _ in steps:
        name = f"{display}-controls-{step}"
        state = await sample_step(page, "passageReview/" + step, name, args.output)
        if step == "focus":
            pace = state.get("wpm", state["speed"])
        if step in ("focus", "faster", "slower", "resume", "pause"):
            assert "@paused" in state["controls"], state
            delta = 20 if "wpm" in state else 1
            assert state.get("wpm", state["speed"]) == pace + delta * (step == "faster"), state
        if step == "pause":
            paused = state["offset"]
        if step == "page":
            assert state["offset"] == paused, state
            first, end = state["visible"]
            assert first <= paused < end, state
        if step == "play":
            assert "@playing" in state["controls"], state
        if step in ("read", "page"):
            assert state["href"] == start["href"], state
            if step == "read":
                assert state["offset"] == start["offset"], state
        await capture(page, name, args)


async def player_motion(page, display, args, *, panels):
    initial = await open_screen(page, args.url, display, "listen")
    assert "@listen" in initial["controls"] and initial["narrating"] is False, initial
    width, height = page.viewport_size["width"], page.viewport_size["height"]
    sideways = display == "landscape"
    touch_x = width / 2
    dock_x = width * .72 if sideways else touch_x
    browser = display in ("web", "compact")
    top = 22 if browser else 20 if sideways else 76 if display == "phone" else 50
    dock = height - (52 if sideways else 61 if panels else 129 if display == "phone" else 117)
    await page.clock.pause_at((await page.evaluate("Date.now()") + 1500) / 1000)
    session = await page.context.new_cdp_session(page)

    async def touch(kind, y=None):
        points = [] if y is None else [{"x": touch_x, "y": y, "id": 1}]
        await session.send("Input.dispatchTouchEvent", {"type": "touch" + kind, "touchPoints": points})

    async def follow(start, end):
        for i in range(1, 7):
            await touch("Move", start + (end - start) * i / 6)
            await page.clock.run_for(32)

    async def record(step, expanded, times, docked=True):
        stem = f"{display}-listen-{step}"
        previous = 0
        for index, ms in enumerate(times):
            await page.clock.run_for(ms - previous)
            await capture(page, f"{stem}-frame{index}", args)
            previous = ms
        await page.clock.run_for(192)
        state = await command(page, "probe")
        assert ("@listen" in state["controls"]) == expanded, (step, state)
        assert ("@mini" in state["controls"]) == (docked and not expanded), (step, state)
        if docked or expanded:
            assert state["narrating"] is False and state["offset"] == initial["offset"], (step, state)
        await capture(page, stem, args)
        (args.output / f"{stem}.json").write_text(json.dumps([{"virtualMs": ms} for ms in times]))

    origin, held = height * .27, height * .66

    async def hold():
        await touch("Start", origin)
        await follow(origin, held)
        state = await command(page, "probe")
        assert .25 <= state["touchPull"] <= .40, ("Held pull", state["touchPull"])

    try:
        await session.send("Emulation.setTouchEmulationEnabled", {"enabled": True})
        await hold()
        await follow(held, origin + (16 if sideways else 64))
        pull = (await command(page, "probe"))["touchPull"]
        assert pull < .12, ("Reverse pull", pull)
        await touch("End")
        await record("reverse", True, (16, 64, 128, 224))
        await hold()
        await touch("Cancel")
        await record("cancel", True, (16, 64, 128, 224))
        await hold()
        await page.clock.run_for(160)
        await touch("End")
        await record("release", False, (16, 80, 160, 240), docked=display != "phone")
        if display == "phone":
            # Home keeps the bar away while its own Resume can be seen, and brings it back once that is scrolled off.
            await page.mouse.move(width / 2, height / 2)
            for turn in (900, -120):
                await page.mouse.wheel(0, turn)
                await page.clock.run_for(900)
            state = await command(page, "probe")
            assert "@mini" in state["controls"] and state["narrating"] is False, state
            assert state["offset"] == initial["offset"], state
        pointer = page.mouse.click if browser else page.touchscreen.tap
        await pointer(dock_x, dock)
        await record("expand", True, (128, 224, 336, 448) if display == "phone" else (96, 192, 288, 400))
        # On an upright phone the middle of the top opens the book's own page, so the player closes with its button.
        await pointer(38 if display in ("phone", "small") else width / 2, top)
        await record("shrink", False, (80, 160, 240, 336))
        touch_x = dock_x
        await touch("Start", dock)
        await follow(dock, dock - 138)
        await touch("End")
        await record("lift", True, (96, 192, 288, 400))
    finally:
        await session.send("Emulation.setTouchEmulationEnabled", {"enabled": False})
        await session.detach()
        await page.clock.resume()


async def switch_motion(page, display, args):
    await open_screen(page, args.url, display, "accessibility")
    # Scroll the switch into view while frames still run on their own.
    await command(page, "accessSwitch")
    await page.clock.pause_at((await page.evaluate("Date.now()") + 1500) / 1000)
    state = await command(page, "accessSwitch")
    assert not state["value"]
    x, y = state["x"], state["y"]
    for step, sign, expected in (("solidOn", 1, True), ("solidOff", -1, False)):
        stem = f"{display}-accessibility-{step}"
        await page.mouse.move(x - sign * 12, y)
        await page.mouse.down()
        for i, dx in enumerate((-12, 0, 12)):
            await page.mouse.move(x + sign * dx, y, steps=5)
            await page.clock.run_for(80)
            assert (await command(page, "accessSwitch"))["value"] != expected
            await capture(page, f"{stem}-frame{i}", args)
        await page.mouse.up()
        await page.clock.run_for(80)
        await capture(page, f"{stem}-frame3", args)
        await page.clock.run_for(320)
        assert (await command(page, "accessSwitch"))["value"] == expected, stem
        await capture(page, stem, args)
        (args.output / f"{stem}.json").write_text(json.dumps([{"virtualMs": ms} for ms in (80, 160, 240, 320)]))


async def settings_swipes(page, display, args):
    await open_screen(page, args.url, display, "profile")
    await command(page, "accountMenu/reading")
    await page.clock.pause_at((await page.evaluate("Date.now()") + 1500) / 1000)
    w, h = page.viewport_size["width"], page.viewport_size["height"]
    # A browser swipes back by itself, so a drag from the edge leaves the page where it is.
    await swipe_pair(page, display, args, (2, h * .47), (w * .19, w * .71), ("edgeShort", "edgeLong"),
                     ("Back", "Back"))
    await page.clock.resume()
    await open_screen(page, args.url, display, "profile")
    await page.clock.pause_at((await page.evaluate("Date.now()") + 1500) / 1000)
    top = {"phone": 96, "small": 71, "landscape": 34}[display]
    await swipe_pair(page, display, args, (w / 2, top), (h * .14, h * .63), ("pullCancel", "pullClose"),
                     ("Close", "Account"), vertical=True)


async def swipe_pair(page, display, args, origin, distances, steps, markers, vertical=False, scene="profile"):
    x, y = origin
    for i, (step, distance) in enumerate(zip(steps, distances)):
        stem = f"{display}-{scene}-{step}"
        await page.mouse.move(x, y)
        await page.mouse.down()
        for tick in range(3):
            delta = distance * (tick + 1) / 3
            await page.mouse.move(x if vertical else x + delta, y + delta if vertical else y, steps=4)
            await page.clock.run_for(80)
            await capture(page, f"{stem}-frame{tick}", args)
        await page.clock.run_for(120)
        await page.mouse.up()
        await page.clock.run_for(80)
        await capture(page, f"{stem}-frame3", args)
        await page.clock.run_for(480)
        controls = (await command(page, "probe"))["front"]
        assert markers[i] in controls, (stem, controls[:12])
        if markers[0] != markers[1] and (not vertical or i):
            assert markers[1-i] not in controls, (stem, controls[:12])
        await capture(page, stem, args)
        stamps = [{"virtualMs": ms} for ms in (80, 160, 240, 440)]
        (args.output / f"{stem}.json").write_text(json.dumps(stamps))


async def menu_taps(page, display, args, scene, marker, trigger, outside, start=None, before=()):
    await open_screen(page, args.url, display, start or scene)
    for step in before:
        await command(page, step)
    await page.clock.pause_at((await page.evaluate("Date.now()") + 1500) / 1000)
    # Exercise the touch targets in the standard sample, including the scrim.
    taps = [("unfold", trigger, marker, True)]
    if outside:
        taps.append(("dismiss", outside, marker, False))
    if scene == "listen":
        # The final tap lands on Previous sentence. Dismissing a menu must consume it.
        taps = [("rate", (201, 833), "1.5×", True), ("rateClose", (201, 215), "1.5×", False),
                ("tools", trigger, marker, True), ("timer", (257, 768), "15 minutes", True),
                ("timerClose", outside, "15 minutes", False)]
    if scene == "listenXray":
        taps = [("scopeBook", trigger, marker, True), ("outsideClose", outside, "Close X-Ray", False)]
    for step, target, control, visible in taps:
        stem = f"{display}-{scene}-{step}"
        await page.touchscreen.tap(*target)
        times = []
        previous = 0
        for i, ms in enumerate((48, 112, 192, 288)):
            await page.clock.run_for(ms - previous)
            await capture(page, f"{stem}-frame{i}", args)
            times.append({"virtualMs": ms})
            previous = ms
        # A menu shrinks back into its button for about half a second.
        await page.clock.run_for(512)
        state = await command(page, "probe")
        assert (control in state["controls"]) == visible, (stem, state["controls"])
        if scene == "listen":
            assert state["narrating"] is False and "Playback speed, 1×" in state["controls"], (stem, state["controls"])
        await capture(page, stem, args)
        (args.output / f"{stem}.json").write_text(json.dumps(times))


async def phone_listening_guide(page, display, initial, args):
    assert {"More", "Close X-Ray", "Play", "Previous sentence", "Next sentence"} <= set(initial["controls"])
    # A phone's player has round buttons in its corners. A larger screen has a grip that minimizes it.
    player = "Reading mode" if display in ("phone", "small", "landscape") else "Minimize"
    for step, expected in (
        ("scope", "Book"), ("book", "Close X-Ray"), ("person", "Back to X-Ray"),
        ("back", "Close X-Ray"), ("dismiss", player), ("tools", "Sleep timer"), ("return", "Close X-Ray"),
    ):
        name = f"{display}-listenXray-{step}"
        current = await sample_step(page, "listenGuide/" + step, name, args.output)
        assert expected in current["controls"], (step, current)
        assert "Pause" not in current["controls"], step
        await capture(page, name, args)


async def timed_preference(page, step, name, args):
    await page.evaluate("""action => {
        window.preferenceResult = null;
        wpStudio(action).then(reply => { window.preferenceResult = reply; });
    }""", "settingsReview/" + step)
    times = (144, 208, 288, 400)
    previous = 0
    for index, ms in enumerate(times):
        await page.clock.run_for(ms - previous)
        await capture(page, f"{name}-frame{index}", args)
        previous = ms
    await page.clock.run_for(416)
    for _ in range(20):
        result = await page.evaluate("window.preferenceResult")
        if result is not None:
            break
        await page.clock.run_for(256)
    assert result and not result.startswith("Failed:"), (step, result)
    (args.output / f"{name}.json").write_text(json.dumps([{"virtualMs": ms} for ms in times]))


async def phone_preferences(page, display, initial, args, steps, timed=False):
    assert "Close" in initial["controls"]
    for step, _ in steps:
        name = f"{display}-settings-{step}"
        if timed:
            await timed_preference(page, step, name, args)
        else:
            await sample_step(page, "settingsReview/" + step, name, args.output)
        expected = "Close" if step.endswith("Done") and step not in ("exportDone", "forgetDone", "dataDone", "sourcesDone") else "Back"
        if step.endswith("Back"):
            expected = "Close"
        if step in ("goals", "key"):
            expected = "@input"
        if step == "warning":
            await capture(page, name, args)
            continue
        for _ in range(20):
            controls = (await command(page, "probe"))["controls"]
            if expected in controls:
                break
            if timed:
                await page.clock.run_for(80)
            else:
                await page.wait_for_timeout(80)
        else:
            raise AssertionError((display, step, expected))
        if step in ("feedback", "problem"):
            assert "@input" in controls and "Send" not in controls, (display, step, controls)
        await capture(page, name, args)


async def phone_admin(page, display, initial, args, steps):
    assert "Close administration" in initial["controls"] and "Refresh" not in initial["controls"]
    for step, _, scene in steps:
        name = f"{display}-admin-{step}"
        await sample_step(page, "ownerReview/" + step, name, args.output)
        back = ("Close administration", "Back")
        expected, absent = back if scene == "admin" else reversed(back)
        for _ in range(20):
            state = await command(page, "probe")
            if expected in state["front"] and absent not in state["front"]:
                break
            await page.wait_for_timeout(80)
        assert expected in state["front"] and absent not in state["front"], (step, scene, state["front"])
        await capture(page, name, args)


async def phone_account(page, display, initial, args):
    assert "Close" in initial["controls"], initial
    steps = (
        ("inbox", {"Mark all as read", "Back"}, {"Close"}),
        ("inboxBack", {"Close"}, {"Back"}),
        ("activity", {"Back"}, {"Close"}),
        ("activityBack", {"Close"}, {"Back"}),
        ("reading", {"Back"}, {"Close"}),
        ("textSize", {"Back"}, {"Close"}),
        ("sizeBack", {"Back"}, {"Close"}),
        ("back", {"Close"}, {"Back"}),
        ("news", {"Back"}, {"Close"}),
        ("newsBack", {"Close"}, {"Back"}),
        ("close", {"Account"}, {"Close"}),
        ("reopen", {"Close"}, {"Back"}),
    )
    for step, present, absent in steps:
        name = f"{display}-profile-{step}"
        await sample_step(page, "accountMenu/" + step, name, args.output)
        # Sample collection can span the last frame of a retiring route in WebKit.
        # Verify the settled controls independently of the real-time samples.
        for _ in range(20):
            state = await command(page, "probe")
            # A menu lies over its page, whose own buttons still count. A page below another one doesn't.
            controls = set(state["controls"]) - (absent - set(state["front"]))
            if present <= controls and not absent & controls:
                break
            await page.wait_for_timeout(80)
        assert present <= controls and not absent & controls, (step, present - controls, absent & controls)
        await capture(page, name, args)


async def phone_ask(page, display, initial, args):
    assert "@book" in initial["controls"] and "Send" not in initial["controls"]
    for step in ("books", "prompt", "models", "resume", "history", "return"):
        name = f"{display}-ask-{step}"
        current = await sample_step(page, "askDraft/" + step, name, args.output)
        if step in ("prompt", "resume", "return"):
            assert {"@model", "Send", "@book"} <= set(current["controls"]), current
        await capture(page, name, args)


async def phone_question(page, display, initial, args, steps):
    assert initial['href'] and 'Selected passage' in initial['controls'], initial
    for step, _, _ in steps:
        name = f"{display}-selection-{step}"
        state = await sample_step(page, "questionReview/" + step, name, args.output)
        if step in ("draft", "expand", "sheet", "restore", "save"):
            assert {"@questionDraft", "Send", "Selected passage"} <= set(state["controls"]), state
        if step in ("minimize", "read"):
            assert "@questionDraft" not in state["controls"] and "@page" in state["controls"], state
            assert (state["href"], state["offset"]) == (initial["href"], initial["offset"]), state
        if step == "citation":
            assert "Add note" not in state["controls"], state
        await capture(page, name, args)


async def phone_note(page, display, initial, args):
    assert {"Practice", "Read passage", "Edit note"} <= set(initial["controls"])
    for step in ("practice", "reveal", "again", "note", "source", "back", "filter", "clear", "reopen"):
        name = f"{display}-note-{step}"
        current = await sample_step(page, "reviewNote/" + step, name, args.output)
        if step == "source":
            assert current["href"] == "a" and current["offset"] == len("The crossing\n\n"), current
        if step == "filter":
            assert any(c.startswith("The pull of the Moon ") for c in current["controls"]), current
        if step in ("back", "reopen"):
            assert {"#maps", "Read passage", "Edit note"} <= set(current["controls"]), (step, current)
        await capture(page, name, args)


async def phone_notebook(page, display, initial, args):
    assert {"Talk about it", "Write"} <= set(initial["controls"]), initial
    for step in ("tools", "select", "mark", "stop", "highlights", "return", "search", "cancel"):
        name = f"{display}-notes-{step}"
        current = await sample_step(page, "notebook/" + step, name, args.output)
        if step in ("stop", "return", "cancel"):
            assert {"Notebook tools", "The missing bridge The River Gate"} <= set(current["controls"]), step
        await capture(page, name, args)


async def phone_contents(page, display, initial, args):
    assert "Bookmarks" in initial["controls"], initial
    for step in ("marks", "list", "dismiss", "reveal", "open"):
        name = f"{display}-chapters" + ("" if step == "open" else "-" + step)
        current = await sample_step(page, "contents/" + step, name, args.output)
        assert current["href"] == initial["href"] and current["offset"] == initial["offset"], step
        assert ("Bookmarks" in current["controls"]) == (step not in ("dismiss", "reveal")), (step, current)
        if step != "open":
            await capture(page, name, args)


async def phone_appearance(page, display, initial, args, actions):
    assert "Customize" in initial["controls"], "Missing Themes & Settings"
    phone = display == "phone"
    steps = [action[0] for action in actions] if phone else ("parchment", "customize", "back", "perch", "dismiss", "open")
    for step in steps:
        name = f"{display}-display" + ("-" + step if phone or step != "open" else "")
        current = await sample_step(page, "appearance/" + step, name, args.output)
        assert current["href"] == initial["href"] and current["offset"] == initial["offset"], step
        expected = "perch" if step in ("perch", "done", "dismiss", "open") else "parchment"
        assert current["pageTone"] == expected, (step, current["pageTone"])
        if phone:
            assert current["pageSerif"] == (step not in ("inter", "bold")), step
        if step in ("dismiss", "done"):
            assert "Customize" not in current["controls"], "Sheet still open"
        if phone or step != "open":
            await capture(page, name, args)


async def walkthrough(page, display, name, steps, args):
    await open_screen(page, args.url, display, "home")
    previous = None
    for index in range(len(steps)):
        action = f"step/{name}/{index}"
        stem = f"{display}-{name.replace(' ', '-')}-{index}"
        # Saving a note on a phone already returns to the page, so the last step rests there.
        rests = name == "From passage to note" and index == 6 and display in ("phone", "small", "landscape")
        if args.motion and index and not rests:
            state = await sample_step(page, action, stem, args.output)
        else:
            state = await command(page, action)
        if name == "From passage to note":
            if index == 0:
                location = (state["href"], state["offset"])
            elif index in (3, 4):
                assert "@annotation" in state["controls"], state
            elif index == 5:
                assert "@annotation" not in state["controls"], state
                assert ("Selected passage" in state["controls"]) != (display in ("phone", "small", "landscape")), state
            elif index == 6:
                assert "Selected passage" not in state["controls"], state
                assert location == (state["href"], state["offset"]), state
        if name == "Read and listen":
            if index in (3, 4, 17):
                await command(page, "settle")
            if index in (8, 15):
                assert state["narrating"] is False, state
            if 9 <= index <= 14:
                assert state["narrating"] is True, state
                assert state["offset"] >= previous["offset"], state
            if index in (10, 11, 12):
                assert "@mini" in state["controls"] and "@listen" not in state["controls"], state
            if index == 12 and display in ("phone", "small"):
                assert state["compact"] is True, state
            if index in (16, 17):
                assert "@mini" not in state["controls"] and "@listen" not in state["controls"], state
        if name == "Read a chapter" and index == 2:
            assert state["offset"] == 0, state
            await turn_page(page, display, state)
        if name == "Focus reading" and index == 4:
            assert state.get("wpm", state["speed"]) > previous.get("wpm", previous["speed"]), state
        if name == "Focus reading" and index == 5:
            await page.wait_for_timeout(480)
            assert (await command(page, "probe"))["offset"] > state["offset"], state
        await capture(page, stem, args)
        if args.motion and name == "Read and listen" and index == 8 and display != "tv":
            for phase in (25, 50, 75):
                result = await command(page, f"pull/{phase}")
                assert abs(result["pull"] - (1 - phase / 100)) < .01, result
                await capture(page, f"{display}-pull{phase}", args)
            await sample_step(page, "release", display + "-cancel", args.output)
            await capture(page, f"{display}-cancel", args)
        previous = state


async def variations(page, display, args, failures):
    cases = {
        **{key: {"state": key} for key in ("empty", "unshared", "loading", "error", "offline", "missing", "long")},
        "restricted": {"state": "restricted", "scene": "ask"},
        "noAccount": {"state": "noAccount", "scene": "bookAsk"},
        "contrast": {"theme": "contrast"},
        "solid": {"material": "solid"},
        "largeType": {"scale": 2},
        "reduced": {"motion": "reduced", "scene": "listen"},
    }
    for name, params in cases.items():
        try:
            if name == "missing" and display == "phone":
                state = await open_screen(page, args.url, display, "home", library=name)
                assert "@art" not in state["controls"], state
                await capture(page, "phone-case-missing", args)
                continue
            options = {"display": display, "scene": "home", **params}
            await page.goto(args.url + "flutter/index.html?" + urlencode(options))
            await page.wait_for_function("typeof wpStudio === 'function'")
            await page.wait_for_timeout(1900 if name != "loading" else 550)
            if name in ("long", "contrast", "solid", "largeType"):
                await command(page, "settle")
            result = await command(page, "probe")
            assert result["display"] == display, result
            if display in ("phone", "small", "compact") and name in ("empty", "unshared", "error"):
                label = "Try again" if name == "error" else "Check again"
                assert label in result["controls"], result
            if name == "restricted":
                assert "Chats" not in result["controls"], result
            if name == "noAccount" and display in ("phone", "small"):
                assert "Connect an AI account" in result["controls"], result
            await capture(page, f"{display}-case-{name}", args)
            if name == "error":
                await command(page, "retry")
                await command(page, "settle")
                await capture(page, f"{display}-case-retry", args)
        except Exception as error:
            failures.append((name, told(error)))


async def display_check(browser, model, display, args, limit):
    async with limit:
        _, w, h = model["displays"][display]
        page = await browser.new_page(viewport={"width": w, "height": h}, has_touch=display in model["touchTours"])
        errors = []
        await restrict_network(page, args.url, errors)
        record_page_errors(page, errors)
        page.on("response", lambda r: errors.append(f"{r.status} {urlsplit(r.url).path}")
                if r.status >= 400 else None)
        failures = []
        checks = {}
        try:
            if args.variants:
                await variations(page, display, args, failures)
            tablet_layout = model["reviewLayouts"].get(display)
            reader_tours = display in model["touchTours"] or bool(tablet_layout)
            phone_forms = reader_tours and not tablet_layout
            for scene in args.scenes if args.scenes is not None else model["scenes"]:
                try:
                    state = await open_screen(page, args.url, display, scene)
                    if scene in ("reader", "focus", "listen"):
                        marker = {"pdf": "@print", "comic": "@print", "scan": "@print", "reader": "@page", "focus": "@focus", "listen": "@listen"}[scene]
                        assert marker in state["controls"], state
                    checks[scene] = await capture(page, f"{display}-{scene}", args)
                    if (scene == "controls" and args.motion and args.engine == "chromium"
                            and w >= 1000 and display != "tv"):
                        await swipe_spread(page, display, args.output, tablet_layout)
                    if tablet_layout and args.motion and scene in model["tabletReview"]:
                        plan = model["landscapeNavigation"] if tablet_layout == "landscape" and scene == "library" else model["tabletReview"][scene]
                        for step, _, _ in plan:
                            name = f"{display}-{scene}-{step}"
                            state = await sample_step(page, f"tabletReview/{scene}/{step}", name, args.output)
                            if scene == "listenChapters":
                                if step in ("next", "close"):
                                    # Slow frame readback can leave the outgoing list in the tree.
                                    await page.wait_for_function(
                                        "async () => !JSON.parse(await wpStudio('probe')).controls.includes('Bookmarks')",
                                        timeout=3500, polling=80)
                                    state = await command(page, "probe")
                                assert "@silent" in state["controls"], state
                                assert state["href"] == ("a" if step in ("marks", "list") else "b"), state
                                assert ("Bookmarks" in state["controls"]) == (step not in ("next", "close")), state
                            if scene == "library":
                                if step == "collapse":
                                    # The recorded state predates readback of the last frame. Wait for
                                    # the outgoing sidebar to unmount before inspecting the shelf.
                                    await page.wait_for_function(
                                        "async () => !JSON.parse(await wpStudio('probe')).controls.includes('Authors')",
                                        timeout=3500, polling=80)
                                    state = await command(page, "probe")
                                controls = state["controls"]
                                if tablet_layout == "landscape" and step in ("show", "home", "collapse"):
                                    assert "Navigation" in controls and ("Authors" in controls) == (step != "collapse"), state
                                else:
                                    assert ("Close" in controls) == (step in ("show", "overlay", "panel")), state
                            await capture(page, name, args)
                    if scene == "home" and args.motion and reader_tours:
                        if display == "phone":
                            await phone_tab_motion(page, args)
                            await phone_dock_scroll(page, args)
                        await phone_journey(page, display, args, model["phoneJourney"])
                        if display == "phone":
                            await chapter_journey(page, args, model["chapterJourney"])
                    if scene in ("pdf", "comic", "scan") and args.motion and reader_tours:
                        for step, _ in model["printReview"]:
                            name = f"{display}-{scene}-{step}"
                            state = await sample_step(page, "printReview/" + step, name, args.output)
                            expected = 2 if step in ("next", "zoom") else 1
                            assert f"@printPage{expected}" in state["controls"], state
                            await capture(page, name, args)
                    if scene == "focus" and display in ("phone", "small", "landscape") and args.motion:
                        if display == "phone":
                            await phone_focus_review(page, args, model["focusReview"], state)
                            state = await open_screen(page, args.url, display, scene)
                        await mobile_focus_appearance(page, display, args, model["focusStyle"], state)
                        state = await open_screen(page, args.url, display, scene)
                        await mobile_focus_pace(page, display, args, model["focusPace"], state)
                    if scene == "controls" and args.motion and reader_tours:
                        await phone_passage_review(page, display, args, model["passageReview"], state)
                    if scene == "author" and args.motion and display == "phone":
                        await phone_catalogue_review(page, args, model["catalogueReview"])
                    if scene == "search" and args.motion and display == "phone":
                        await phone_discovery_review(page, args, model["discoveryReview"])
                    if scene == "details" and args.motion and reader_tours:
                        plan = "phoneBookReview" if display == "phone" else "bookReview"
                        await phone_book_review(page, display, args, model[plan])
                    if scene == "listenXray" and args.motion and reader_tours:
                        await phone_listening_guide(page, display, state, args)
                    if (scene == "settings" and args.motion and args.engine != "chromium"
                            and phone_forms):
                        await phone_preferences(page, display, state, args, model["settingsReview"])
                        state = await open_screen(page, args.url, display, scene)
                        await phone_preferences(page, display, state, args, model["formReview"])
                    if scene == "admin" and args.motion and reader_tours:
                        await phone_admin(page, display, state, args, model["serverReview"])
                    if scene == "profile" and args.motion and phone_forms:
                        await phone_account(page, display, state, args)
                    if scene == "person" and args.motion and reader_tours:
                        for step, _, _ in model["connectionReview"]:
                            name = f"{display}-person-{step}"
                            state = await sample_step(page, "connectionReview/" + step, name, args.output)
                            if step == "source":
                                assert state["href"] == "a" and state["citation"][0] > 200, state
                                assert "Close X-Ray" not in state["controls"], state
                            await capture(page, name, args)
                    if scene == "signin" and args.motion and display == "phone":
                        for step, _, _ in model["accessReview"]:
                            name = f"phone-signin-{step}"
                            state = await sample_step(page, "accessReview/" + step, name, args.output)
                            form = step in ("reject", "invited", "reader")
                            if step != "help":
                                await page.wait_for_function(
                                    """async form => {
                                        const keys = JSON.parse(await wpStudio('probe')).controls;
                                        return keys.includes('Sign in') === form &&
                                               keys.includes('Back') !== form;
                                    }""", arg=form, timeout=4000, polling=80)
                                state = await command(page, "probe")
                                assert "@input" in state["controls"], state
                            assert "Account" not in state["controls"], state
                            await capture(page, name, args)
                    if scene == "talk" and args.motion and tablet_layout:
                        for step, _, _ in model["voiceReview"]:
                            name = f"{display}-talk-{step}"
                            state = await sample_step(page, "voiceReview/" + step, name, args.output)
                            if step != "end":
                                assert "@simulatedVoice" in state["controls"], state
                            if step == "interrupt":
                                assert "@voiceTurn0" in state["controls"], state
                            if step == "end":
                                assert "@voicePanel" not in state["controls"] and state["href"] == "a", state
                            else:
                                assert "End conversation" in state["controls"], state
                            await capture(page, name, args)
                    if scene == "editor" and args.motion and reader_tours:
                        for step, _, _ in model["writingReview"]:
                            name = f"{display}-editor-{step}"
                            state = await sample_step(page, "writingReview/" + step, name, args.output)
                            if step == "passage":
                                assert state["href"] == "a" and state["citation"][0] == 14, state
                            if step in ("save", "back", "return"):
                                assert "@detail" in state["controls"] and "@annotation" not in state["controls"], state
                            await capture(page, name, args)
                    if scene == "bookAsk" and args.motion and reader_tours:
                        for step, _, _ in model["studyReview"]:
                            name = f"{display}-bookAsk-{step}"
                            state = await sample_step(page, "studyReview/" + step, name, args.output)
                            if step in ("recap", "return"):
                                assert "@cited" in state["controls"], state
                            if step == "evidence" and display not in ("phone", "small"):
                                assert "Close" in state["controls"], state
                            await capture(page, name, args)
                    if scene == "selection" and args.motion and tablet_layout:
                        await phone_question(page, display, state, args, model["questionReview"])
                    if scene == "ask" and args.motion and reader_tours:
                        await phone_ask(page, display, state, args)
                    if scene == "note" and args.motion and reader_tours:
                        await phone_note(page, display, state, args)
                    if scene == "notes" and args.motion and reader_tours:
                        await phone_notebook(page, display, state, args)
                    if scene == "chapters" and args.motion and reader_tours:
                        await phone_contents(page, display, state, args)
                    if scene == "display" and args.motion and reader_tours:
                        await phone_appearance(page, display, state, args, model["appearanceReview"])
                except Exception as error:
                    failures.append((scene, told(error)))
            eligible = {name: value for name, value in checks.items() if display != "tv" or
                        (not name.startswith("admin") and name not in ("versions","draft","editor","talk","devices"))}
            if display == "tv":
                for parent, children in (("controls", ("mode", "pageMore")),
                                         ("listen", ("listenVoice", "listenMore", "listenChapters", "listenSleep", "listenXray"))):
                    for child in children:
                        if child in checks and checks[child] == checks.get(parent):
                            failures.append((child, f"TV screen still shows {parent}"))
            if len(eligible) >= 10 and len(set(eligible.values())) < 10:
                failures.append(("scenes", "Too many identical screens"))
            for name in args.journeys if args.journeys is not None else model["journeys"]:
                if display == "tv" and name in model["privateJourneys"]:
                    continue
                try:
                    await walkthrough(page, display, name, model["journeys"][name], args)
                except Exception as error:
                    failures.append((name, told(error)))
                    if args.output:
                        await page.screenshot(path=args.output / f"{display}-failure-{name}.png")
            if (args.engine == "chromium" and args.motion and checks.keys() & {"notes", "ask", "profile", "listen", "listenXray", "accessibility", "settings"}
                    and reader_tours):
                try:
                    await menu_motion(page, display, args, checks, model)
                except Exception as error:
                    failures.append(("Player and menus", told(error)))
        finally:
            await page.close()
        print(display, len(checks), "screens", failures or "passed", errors[:4], flush=True)
        return not failures and not errors


async def phone_trip(page, url):
    await page.goto(url + "#display=small&scene=home&flow=Read+from+Home")
    flow = page.locator("#flow")
    steps = page.locator("#track .seen")
    await expect(flow).to_have_value("Read from Home")
    await page.click("#next")
    await expect(steps).to_have_count(1)
    for device in ("phone", "landscape", "pad", "tablet", "android", "slate", "mini", "large", "web", "compact", "small"):
        await page.select_option("#device", device)
        await expect(page.locator("#play")).to_be_enabled(timeout=30000)
        await expect(flow).to_have_value("Read from Home")
        await expect(steps).to_have_count(1)
    await page.reload()
    await expect(page.locator("#play")).to_be_enabled(timeout=30000)
    await expect(steps).to_have_count(1)
    await page.select_option("#device", "tv")
    await expect(flow).to_have_value("Read and listen")
    await expect(steps).to_have_count(0)


async def phone_opening_review(browser, url):
    page = await browser.new_page()
    errors = []
    await restrict_network(page, url, errors)
    try:
        model = await (await page.request.get(url + "manifest.json")).json()
        key = "phone-listen-expand"
        times = (128, 224, 336, 448)
        evidence = {
            "model": model, "builds": {"phone": "sample"},
            "times": {key: [{"virtualMs": ms} for ms in times]},
            "guides": {
                "iPhone-tabsHold": ["flutter/assets/assets/river-gate.jpg", "Apple Music · iPhone"],
                "iPhone-ask": ["flutter/assets/assets/river-gate.jpg", "Claude · iPhone"],
                "iPhone-models": ["flutter/assets/assets/river-gate.jpg", "Claude · iPhone"],
            },
            "images": {name + ".png": "flutter/assets/assets/river-gate.jpg" for name in (
                "Review/" + key, "Review/phone-expand25",
                "Kit/phone-ask", "Review/phone-ask", "Review/phone-ask-books", "Review/phone-ask-models",
                "Before/phone-ask", "Before/phone-ask-books",
                "Review/phone-home-tabs-frameHold", "Review/phone-home-tabs-frameAcross",
                "Before/phone-home-tabs-frameAcross", "Review/phone-home-tabs-frameRestored",
                *(f"Review/{key}-frame{i}" for i in range(4)),
                *(f"Kit/phone-expand{phase}" for phase in (25, 50, 75, 100)),
            )},
        }
        await page.add_init_script("window.localEvidence=" + json.dumps(evidence))
        await page.goto(url + "frames.html#display=phone&scene=listen-expand")
        timeline = page.locator("#time")
        await expect(timeline).to_have_attribute("max", "4")
        await timeline.press("Home")
        for i, ms in enumerate(times):
            if i:
                await timeline.press("ArrowRight")
            await expect(page.locator("#right")).to_contain_text(f"{ms} ms on test clock")
            await expect(page.locator("#left")).to_contain_text("Expanded" if i == 3 else f"Expand {25 * (i + 1)}%")
        await page.select_option("#item", "expand25")
        await expect(page.locator("#status")).to_contain_text("finger travel")
        await expect(timeline).to_be_hidden()
        await page.select_option("#item", "home-tabs")
        await expect(timeline).to_have_attribute("max", "2")
        await expect(page.locator("#left")).to_contain_text("No reference")
        await timeline.press("Home")
        await expect(page.locator("#left")).to_contain_text("Apple Music")
        await expect(page.locator("#right")).to_contain_text("Hold Home")
        await timeline.press("ArrowRight")
        await expect(page.locator("#left")).to_contain_text("Earlier Studio")
        await expect(page.locator("#right")).to_contain_text("Cross to Library")
        selector = page.locator("#compare")
        await expect(selector).to_be_hidden()
        await page.select_option("#item", "ask")
        left = page.locator("#left")
        await expect(left).to_contain_text("Kit")
        await selector.select_option(label="Claude")
        await expect(left).to_contain_text("Claude · iPhone · interaction reference")
        await selector.select_option(label="Earlier Studio")
        await expect(left).to_contain_text("Earlier Studio")
        await timeline.press("Home")
        await expect(selector).to_be_hidden()
        await expect(left).to_contain_text("Kit")
        await timeline.press("ArrowRight")
        await expect(left).to_contain_text("Earlier Studio · Choose a book")
        await timeline.press("ArrowRight")
        await expect(left).to_contain_text("Claude · iPhone · interaction reference")
        await timeline.press("End")
        await expect(left).to_contain_text("Earlier Studio")
        await page.select_option("#item", "expand25")
        await expect(selector).to_be_hidden()
        await expect(left).to_contain_text("Expand 25%")
        assert not errors, errors
    finally:
        await page.close()


async def review_retake(browser, url):
    page = await browser.new_page()
    errors = []
    await restrict_network(page, url, errors)
    try:
        model = await (await page.request.get(url + "manifest.json")).json()
        step = "mini-home-" + model["phoneJourney"][0][0]
        evidence = {
            "model": model, "builds": {"mini": "chromium build1"},
            "revisions": {step: "chromium build1"},
            "images": {f"Review/{name}.png": "flutter/assets/assets/river-gate.jpg"
                       for name in ("mini-home", step, step + "-frame0")},
        }
        await page.add_init_script("window.localEvidence=" + json.dumps(evidence))
        await page.goto(url + "frames.html#display=mini&scene=home")
        timeline = page.locator("#time")
        await expect(timeline).to_have_attribute("max", "3")
        for stamp in ("chromium build2", "webkit build1"):
            await page.evaluate("([key,value]) => localEvidence.revisions[key] = value", [step, stamp])
            await page.locator("#item").dispatch_event("change")
            await expect(timeline).to_have_attribute("max", "0")
        assert not errors, errors
    finally:
        await page.close()


async def workspace(browser, args):
    await phone_opening_review(browser, args.url)
    await review_retake(browser, args.url)
    page = await browser.new_page(viewport={"width": 1520, "height": 960})
    errors = []
    record_page_errors(page, errors)
    await restrict_network(page, args.url, errors)
    page.set_default_timeout(30000)

    async def ready():
        await expect(page.locator("#status")).to_be_hidden(timeout=30000)
        await expect(page.locator("#play")).to_be_enabled(timeout=30000)

    async def snap(name):
        await page.wait_for_timeout(1000)
        if args.output:
            await page.screenshot(path=args.output / f"studio-{name}.png")

    try:
        await phone_trip(page, args.url)
        await page.goto(args.url + "#display=web&scene=home")
        await expect(page.locator("#device option")).to_have_count(12)
        await ready()
        await expect(page.locator("#flow")).to_have_value("Read and listen")
        sizes = await page.evaluate("Object.values(model.displays)")
        for label, width, height in sizes:
            await page.set_viewport_size(dict(width=int(width), height=int(height)))
            await page.evaluate("() => new Promise(r => requestAnimationFrame(()=>requestAnimationFrame(r)))")
            for selector in ("#play", "#next", "#device", "#reset", "#live", "#grid", "#compare", "#pin"):
                box = await page.locator(selector).bounding_box()
                assert box and box["x"] >= 0 and box["x"] + box["width"] <= width + 1, (label, selector, box)
                assert box["y"] >= 0 and box["y"] + box["height"] <= height + 1, (label, selector, box)
        await page.set_viewport_size(dict(width=1520, height=960))
        await command(page.frames[1], "settle")
        await snap("home")
        sample = await page.locator("#frame").screenshot()
        await page.set_input_files("#kitFiles", [
            {"name": "web-home.png", "mimeType": "image/png", "buffer": sample},
            {"name": "ignore.png", "mimeType": "image/png", "buffer": sample},
        ])
        await expect(page.locator("#kitLabel")).to_have_text("1 local")
        await expect(page.locator("#comparison")).to_contain_text("Kit · Home")
        assert await page.locator("#reference img").evaluate("img => img.src.startsWith('blob:')")
        await page.select_option("#kitState", "library")
        await expect(page.locator("#comparison")).to_contain_text("Missing · Library")
        assert await page.locator("#reference img").get_attribute("src") is None
        await page.click("#forget")
        await expect(page.locator("#kitState")).to_be_hidden()
        await page.click("#pin")
        await expect(page.locator("#message")).to_contain_text("Captured")
        await page.select_option("#theme", "paper")
        await ready()
        await page.click("#compare")
        await expect(page.locator("#reference img")).to_be_visible()
        await command(page.frames[1], "settle")
        await snap("comparison")
        for mode in ("wipe", "diff"):
            await page.select_option("#mode", mode)
            await expect(page.locator("#wipe")).to_have_count(1)
            assert await page.is_visible("#wipe") == (mode == "wipe")
        await page.click("#forget")
        await expect(page.locator("#reference")).to_be_hidden()
        await page.click("#defaults")
        await ready()
        assert await page.input_value("#theme") == "dark"
        await page.click("#grid")
        cards = page.locator("#gallery button[data-ready=true]")
        await expect(cards).to_have_count(12, timeout=55000)
        await page.wait_for_function("Array.from(document.querySelectorAll('#gallery img')).every(i=>i.naturalWidth)")
        await snap("gallery")
        await cards.first.click()
        await ready()
        await page.set_viewport_size(dict(width=390, height=844))
        await page.select_option("#flow", "Read a chapter")
        await page.click("#next")
        await expect(page.locator("#track .seen")).to_have_count(1, timeout=20000)
        await page.click("#next")
        await expect(page.locator("#track .seen")).to_have_count(2)
        assert "step=2" in page.url
        await page.reload()
        await ready()
        await expect(page.locator("#track .seen")).to_have_count(2)
        assert "Chapters" in (await command(page.frames[1], "probe"))["controls"]
        await snap("resume")
        await page.click("#play")
        await expect(page.locator("#step")).to_contain_text("Complete", timeout=30000)
        await page.click("#play")
        await expect(page.locator("#track .seen")).to_have_count(1, timeout=15000)
        await page.click("#play")
        await expect(page.locator("#play")).to_have_attribute("aria-label", "Play journey")
        await page.locator("#frame iframe").click(position={"x": 16, "y": 32})
        await expect(page.locator("#step")).to_contain_text("Exploring freely")
        assert "step=" not in page.url
        await page.click("#reset")
        await ready()
        await page.click("#environment")
        await page.check("#motion")
        await ready()
        await page.select_option("#scale", "1.5")
        await ready()
        await page.select_option("#material", "solid")
        await ready()
        assert all(field in page.url for field in ("motion=reduced", "scale=1.5", "material=solid"))
        await page.click("#environment")
        await page.click("#full")
        await expect(page.locator("#leave")).to_be_visible()
        await page.keyboard.press("Escape")
        await expect(page.locator("#leave")).to_be_hidden()
        await page.goto(args.url + "#display=phone&scene=listen")
        await expect(page.locator("#material")).to_have_value("glass")
        await ready()
        frame = page.frames[1]
        await frame.wait_for_function("async () => JSON.parse(await wpStudio('probe')).controls.includes('@listen')")
        await page.wait_for_timeout(750)
        await page.click("#environment")
        for phase, value in (("25", .75), ("50", .5), ("75", .25), ("0", None)):
            await page.select_option("#pull", phase)
            await frame.wait_for_function(
                "async v => JSON.parse(await wpStudio('probe')).pull === v", arg=value, timeout=5000)
        await page.click("#environment")
        failed = []
        for scene, tour, count in (
            ("display", "Adjust the page", 10), ("chapters", "Find a chapter", 5),
            ("search", "Find a book by author", 11),
            ("details", "Explore the book", 13),
            ("controls", "Read with X-Ray", 18),
            ("selection", "Keep a question open", 12),
            ("person", "Follow a connection", 4), ("bookAsk", "Recap and test yourself", 5),
            ("comic", "Inspect original pages", 5),
            ("listenXray", "Explore while listening", 7),
            ("profile", "Explore settings", 12), ("ask", "Prepare a question", 6),
            ("talk", "Talk about the crossing", 7),
            ("editor", "Edit and revisit a note", 10),
            ("notes", "Organize notes", 8), ("note", "Review and trace a note", 9),
            ("settings", "Review preferences", 17),
            ("settings", "Review forms", 17),
            ("admin", "Review Your server", 24),
        ):
            try:
                role = "&state=owner" if scene == "admin" else ""
                if tour == "Review forms":
                    role = "&flow=Review+forms"
                size = "tablet" if scene in ("selection", "talk") else "phone"
                await page.goto(args.url + "#display=" + size + "&scene=" + scene + role)
                await expect(page.locator("#flow")).to_have_value(tour)
                await ready()
                original = page.frames[1]
                await page.click("#next")
                await expect(page.locator("#track .seen")).to_have_count(1)
                assert page.frames[1] == original
                await page.reload()
                await ready()
                await expect(page.locator("#track .seen")).to_have_count(1)
                await page.click("#play")
                await expect(page.locator("#step")).to_contain_text("Complete", timeout=max(30000, count * 3200))
                await expect(page.locator("#track .seen")).to_have_count(count)
                assert "scene=" + scene in page.url
                await snap(("forms" if tour == "Review forms" else scene) + "-tour")
                if scene == "admin":
                    await expect(page.locator("#state")).to_have_value("owner")
                    await page.click("#next")
                    await expect(page.locator("#track .seen")).to_have_count(1)
                    await expect(page.locator("#state")).to_have_value("owner")
                    await page.goto(args.url + "#display=phone&scene=admin&state=standard")
                    await ready()
                    await expect(page.locator("#flow")).to_have_value("Read and listen")
            except Exception as problem:
                failed.append(f"{tour}: {str(problem).splitlines()[0]} ({await page.locator('#step').text_content()})")
                print("FAILED", failed[-1], flush=True)
            else:
                print("passed", tour, flush=True)
        assert not failed, f"{len(failed)} tours failed:\n" + "\n".join(failed)
        await page.select_option("#device", "tablet")
        await ready()
        await expect(page.locator("#flow")).to_have_value("Read and listen")
        assert "step=" not in page.url
        assert not errors, errors
        print("Studio comparison, gallery, replay, takeover, restore, player and phone tours passed")
    finally:
        await page.close()


async def run(args):
    location = urlsplit(args.url)
    if (location.scheme != "http" or location.hostname not in ("127.0.0.1", "localhost", "::1")
            or location.path not in ("", "/") or location.query or location.fragment or location.username):
        raise ValueError("Use a loopback server at the Studio build root")
    args.url = args.url.rstrip("/") + "/"
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
        if args.baseline and args.output.resolve() == args.baseline.resolve():
            raise ValueError("Keep the reference and actual captures separate")
    async with async_playwright() as pw:
        options = {}
        if args.engine == "chromium":
            options = dict(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                           args=["--enable-unsafe-swiftshader", "--disable-background-networking"])
        browser = await getattr(pw, args.engine).launch(**options)
        try:
            context = await browser.new_context(service_workers="block")
            model = await (await context.request.get(args.url + "manifest.json", max_redirects=0)).json()
            assert len(model["displays"]) == 12 and len(model["journeys"]) == 7
            if args.workspace or not any((args.devices, args.scenes is not None, args.journeys is not None)):
                await workspace(browser, args)
                if args.workspace:
                    return
            devices = args.devices or model["displays"]
            if args.output:
                app = await context.request.get(args.url + "flutter/main.dart.js", max_redirects=0)
                assert app.ok, "Missing Studio application"
                fingerprint = hashlib.sha256(await app.body()).hexdigest()
                shader = await context.request.get(args.url + "flutter/assets/shaders/glass.frag", max_redirects=0)
                assert shader.ok and await shader.body(), "Missing glass shader"
                ink = hashlib.sha256(await shader.body()).hexdigest()[:12]
                for device in devices:
                    assert device in model["displays"]
                    record = args.output / f"{device}-build.txt"
                    stamp = f"{args.engine} · CanvasKit · simulated · ink {ink} · {fingerprint}\n"
                    temporary = record.with_suffix(f".{os.getpid()}.tmp")
                    temporary.write_text(stamp)
                    try:
                        os.link(temporary, record)
                    except FileExistsError:
                        if record.read_text() != stamp:
                            raise ValueError("Use a fresh output directory for this build and engine")
                    finally:
                        temporary.unlink()
            limit = asyncio.Semaphore(args.jobs)
            results = await asyncio.gather(*(display_check(browser, model, d, args, limit) for d in devices))
            assert all(results), "Studio matrix failed"
        finally:
            await browser.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("url")
    parser.add_argument("--engine", choices=["chromium", "webkit"], default="chromium")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--jobs", type=int, choices=range(1, 7), default=3)
    parser.add_argument("--workspace", action="store_true", help="Check only the Studio shell")
    parser.add_argument("--devices", nargs="+")
    parser.add_argument("--scenes", nargs="*")
    parser.add_argument("--journeys", nargs="*")
    parser.add_argument("--variants", action="store_true", help="Also review recovery, fallback and accessibility states")
    parser.add_argument("--motion", action="store_true", help="Sample transitions and inspect the player drag")
    arguments = parser.parse_args()
    if arguments.motion and not arguments.output:
        parser.error("--motion requires --output")
    asyncio.run(run(arguments))
