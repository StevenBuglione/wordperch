"""Open the reader as an app saved to a phone's Home Screen and check that it fills the screen (#358).

    WORDPERCH_RUST_SERVER=target/gate/wordperch python3 tests/integration/flutter_home_screen.py

Chromium reports the safe areas it is told to, as an iPhone does with its clock and home indicator. The page must keep
its full size, with no padding of its own, and Flutter's controls must move inside the safe areas. The bar iOS draws
and the keyboard need an iPhone or its simulator.
"""
import base64
import re

from browser import expect, sync_playwright

from flutter_reader import open_reader, reading_server

UPRIGHT = {"width": 402, "height": 874}
SIDEWAYS = {"width": 874, "height": 402}
CLOCK = {"top": 62, "bottom": 34, "left": 0, "right": 0}
SIDES = {"top": 0, "bottom": 20, "left": 62, "right": 62}
NONE = dict.fromkeys(CLOCK, 0)
SHELL = """() => {
    const box = e => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; };
    const page = getComputedStyle(document.body);
    return {looks: document.documentElement.classList.contains('installed'), view: box(document.querySelector('flutter-view')), screen: [0, 0, innerWidth, innerHeight],
            padding: page.padding, back: page.backgroundColor,
            colour: document.querySelector('meta[name="theme-color"]').content};
}"""


def protect(page, devtools, size, insets):
    """The page at this size with these safe areas. Flutter measures again when the size changes, as in a rotation."""
    devtools.send("Emulation.setSafeAreaInsetsOverride", {"insets": insets})
    page.set_viewport_size({"width": size["width"], "height": size["height"] - 1})
    page.set_viewport_size(size)
    page.wait_for_timeout(700)
    shell = page.evaluate(SHELL)
    assert shell["view"] == shell["screen"], shell
    assert shell["padding"] == "0px", shell
    return shell


def edges(page):
    """The distances from the page's highest and lowest buttons to the top and bottom of the screen."""
    boxes = [b.bounding_box() for b in page.get_by_role("button").all() if b.is_visible()]
    tall = page.viewport_size["height"]
    return min(b["y"] for b in boxes), tall - max(b["y"] + b["height"] for b in boxes)


def fills(browser, origin):
    errors = []
    page = open_reader(browser, origin, UPRIGHT["width"], UPRIGHT["height"], errors)
    try:
        devtools = page.context.new_cdp_session(page)
        plain = protect(page, devtools, UPRIGHT, NONE)
        assert plain["colour"] == "#0a0a0b", "an ordinary tab keeps its colour"
        controls = page.get_by_role("button", name=re.compile("^Reading mode")).first
        if not controls.is_visible():
            page.mouse.click(200, 430)
        expect(controls).to_be_visible()
        top, bottom = edges(page)
        protect(page, devtools, UPRIGHT, CLOCK)
        lower, higher = edges(page)
        assert lower - top > 40 and lower >= CLOCK["top"], f"The top controls moved from {top} to {lower}"
        assert higher > bottom, f"The bottom controls moved from {bottom} to {higher}"
        protect(page, devtools, SIDEWAYS, SIDES)
        for control in page.get_by_role("button").all():
            box = control.bounding_box() if control.is_visible() else None
            if box and box["width"] < 300:
                assert box["x"] >= SIDES["left"] - 1, (control.get_attribute("aria-label"), box)
        protect(page, devtools, UPRIGHT, CLOCK)
        assert edges(page) == (lower, higher), "turning back restores the safe areas"
        assert not errors, errors
    finally:
        page.context.close()


TONES = ("night", "graphite", "sepia", "paper")


def seam(page):
    """How far most of the page's top row is from the colour of the bar above it, 0 to 255. Buttons may shade the rest."""
    return page.evaluate("""async shot => {
        const image = new Image();
        image.src = 'data:image/png;base64,' + shot;
        await image.decode();
        const canvas = Object.assign(document.createElement('canvas'), {width: image.width, height: 1});
        const paint = canvas.getContext('2d');
        paint.drawImage(image, 0, 0);
        const row = paint.getImageData(0, 0, image.width, 1).data;
        const bar = document.querySelector('meta[name="theme-color"]').content;
        const want = [1, 3, 5].map(at => parseInt(bar.slice(at, at + 2), 16));
        const far = [];
        for (let i = 0; i < row.length; i += 4) far.push(Math.max(...want.map((v, c) => Math.abs(row[i + c] - v))));
        return [far.sort((a, b) => a - b)[far.length >> 1], bar];
    }""", base64.b64encode(page.screenshot(clip={"x": 0, "y": 0, "width": UPRIGHT["width"], "height": 1})).decode())


def settled(page):
    for _ in range(20):
        page.wait_for_timeout(400)
        far, bar = seam(page)
        if far <= 2 and page.evaluate("document.documentElement.style.background !== ''"):
            break
    return far, bar


def matches(browser, origin, book):
    """Android and older iOS icons keep a bar above the page. It has the page's colour, where the page has just one."""
    errors, found = [], []
    page = open_reader(browser, origin, UPRIGHT["width"], UPRIGHT["height"], errors, service_workers="block")
    try:
        page.add_init_script("Object.defineProperty(navigator, 'standalone', {value: true})")
        def check(name, address, **saved):
            page.evaluate("saved => Object.entries(saved).forEach(([k, v]) => localStorage.setItem('wordperch.' + k, v))",
                          {"mode": "DARK", "reader.theme": "night", "reader.way": "read", **{k.replace("_", "."): v for k, v in saved.items()}})
            page.goto("about:blank")
            page.goto(origin + "/reader/#/" + address)
            page.wait_for_selector("flutter-view", state="attached")
            far, bar = settled(page)
            shell = page.evaluate(SHELL)
            assert shell["looks"] and shell["view"] == shell["screen"], (name, shell)
            found.append((name, far, bar))

        for mode in ("DARK", "PAPER", "CONTRAST"):
            # The Notebook tab isn't here: a phone shows it under a sky of many colours, as it does a book's own page.
            for address in ("library", "chats", "search", "settings/devices"):
                check(f"{mode} {address.split('/')[0]}", address, mode=mode)
            for tone in TONES:
                check(f"{mode} reading {tone}", "reader/" + book, mode=mode, reader_theme=tone)
            check(f"{mode} focus", "reader/" + book, mode=mode, reader_way="focus")
            check(f"{mode} listen", "reader/" + book, mode=mode, reader_way="listen")
        page.route("**/api/v2/books/" + book + "/**", lambda route: route.fulfill(status=403, json={}))
        check("a book that won't open", "reader/" + book)
        wrong = [each for each in found if each[1] > 2]
        assert not wrong, wrong
        assert {bar for _, _, bar in found} >= {"#151518", "#161514", "#f4f1ea", "#1f1f21", "#f2e8d5", "#faf8f4"}, found
    finally:
        page.context.close()


def signs_in(browser, origin):
    """The sign-in page has a colour of its own, which surrounds it too."""
    for scheme, wanted in (("DARK", "#05060a"), ("PAPER", "#ffffff")):
        context = browser.new_context(viewport=UPRIGHT, service_workers="block", reduced_motion="reduce")
        context.add_init_script("Object.defineProperty(navigator, 'standalone', {value: true});"
                                f"localStorage.setItem('wordperch.mode', '{scheme}');")
        page = context.new_page()
        page.goto(origin + "/reader/")
        page.wait_for_selector("flutter-view", state="attached")
        far, bar = settled(page)
        assert bar == wanted, (scheme, far, bar)
        context.close()


# Where the line under the book lies on this screen: the sign-in page's place for its book, then 58 points below it.
BOOK = 443


def opens(browser, origin):
    """The opening and recovery pages, in each look, before Flutter has started."""
    for mode, back, colour in (("DARK", "rgb(21, 21, 24)", "#151518"), ("PAPER", "rgb(244, 241, 234)", "#f4f1ea"),
                               ("CONTRAST", "rgb(21, 21, 24)", "#151518")):
        context = browser.new_context(viewport=UPRIGHT, service_workers="block")
        context.add_init_script("Object.defineProperty(navigator, 'standalone', {value: true});"
                                f"localStorage.setItem('wordperch.mode', '{mode}');")
        context.route("**/flutter_bootstrap.js", lambda route: route.fulfill(body="", content_type="text/javascript"))
        page = context.new_page()
        context.new_cdp_session(page).send("Emulation.setSafeAreaInsetsOverride", {"insets": CLOCK})
        page.goto(origin + "/reader/")
        found = page.evaluate("""() => {
            const at = id => { const e = document.getElementById(id), s = getComputedStyle(e);
              return [s.paddingTop, s.paddingBottom, s.backgroundColor, e.getBoundingClientRect().height]; };
            const opening = at('opening');
            const line = Math.round(document.querySelector('#opening .line').getBoundingClientRect().top);
            document.getElementById('recovery').showModal();
            return {opening, line, recovery: at('recovery'), back: getComputedStyle(document.body).backgroundColor,
                    colour: document.querySelector('meta[name="theme-color"]').content};
        }""")
        assert found == {"opening": ["0px", "0px", back, 874], "line": BOOK, "recovery": ["86px", "58px", back, 874],
                         "back": back, "colour": colour}, (mode, found)
        context.close()


IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Mobile/15E148 Safari/604.1"


def covers(browser, origin):
    """iOS makes an app under the clock shorter than the screen until its document is as tall as the screen."""
    for name, given, clock, sideways, wanted in (
            ("under the clock", 812, 62, False, 874), ("an older icon with a bar", 812, 0, False, 812),
            ("a screen that is given whole", 874, 62, False, 874), ("less than the clock explains", 700, 62, False, 700),
            ("sideways", 402, 0, True, 402)):
        size = {"width": 874 if sideways else 402, "height": given}
        context = browser.new_context(viewport=size, screen=UPRIGHT, user_agent=IPHONE, service_workers="block")
        context.add_init_script("Object.defineProperty(navigator, 'standalone', {value: true});"
                                "Object.defineProperty(navigator, 'platform', {value: 'iPhone'});")
        page = context.new_page()
        context.new_cdp_session(page).send("Emulation.setSafeAreaInsetsOverride", {"insets": dict(CLOCK, top=clock)})
        page.goto(origin + "/reader/")
        opening = page.evaluate("document.getElementById('opening')?.getBoundingClientRect().height")
        assert opening in (None, wanted), (name, opening)
        page.wait_for_selector("flutter-view", state="attached")
        page.wait_for_timeout(1500)
        found = page.evaluate("""() => [document.querySelector('flutter-view').getBoundingClientRect().height,
            document.body.getBoundingClientRect().height,
            document.documentElement.getBoundingClientRect().height, wordperchBlurs(),
            [document.documentElement, document.body].map(e => getComputedStyle(e).overflow).join()]""")
        cut = "hidden,hidden" if wanted == given else "visible,visible"
        assert found == [wanted, wanted, wanted, True, cut], (name, found)
        context.close()


COUNT = """() => {
    const root = document.documentElement, count = window.passes = {resizes: 0, layouts: 0, changes: 0, reads: 0};
    const more = name => () => { count[name]++; };
    addEventListener('resize', more('resizes'));
    visualViewport.addEventListener('resize', more('resizes'));
    const sizes = new ResizeObserver(more('layouts'));
    for (const each of [root, document.body, document.querySelector('flutter-view')]) sizes.observe(each);
    new MutationObserver(more('changes')).observe(root, {attributes: true, attributeFilter: ['class', 'style']});
    const height = Object.getOwnPropertyDescriptor(root, 'clientHeight').get;
    Object.defineProperty(root, 'clientHeight', {configurable: true, get() { count.reads++; return height.call(root); }});
}"""


def rests(browser, origin, seconds=4):
    """Filling the screen changes the page's size, which is what asks for it. It must settle, also after a turn.

    The sign-in page moves, and Flutter reads the page's height for every frame, so this asks for reduced motion."""
    context = browser.new_context(viewport=UPRIGHT, screen=UPRIGHT, user_agent=IPHONE, service_workers="block",
                                  reduced_motion="reduce")
    context.add_init_script("Object.defineProperty(navigator, 'standalone', {value: true});"
                            "Object.defineProperty(navigator, 'platform', {value: 'iPhone'});")
    page = context.new_page()
    devtools = context.new_cdp_session(page)

    def turn(size, insets):
        devtools.send("Emulation.setSafeAreaInsetsOverride", {"insets": insets})
        devtools.send("Emulation.setDeviceMetricsOverride", {
            **size, "deviceScaleFactor": 1, "mobile": False, "screenWidth": 402, "screenHeight": 874})

    short = {"width": 402, "height": 812}
    turn(short, CLOCK)
    page.goto(origin + "/reader/")
    page.wait_for_selector("flutter-view", state="attached")
    page.wait_for_timeout(2000)
    page.evaluate(COUNT)
    found = []
    for turned in (False, True):
        if turned:
            turn(SIDEWAYS, SIDES)
            page.wait_for_timeout(1000)
            turn(short, CLOCK)
            page.wait_for_timeout(2000)
            moved = page.evaluate("passes")
            assert all(moved.values()), moved
        page.evaluate("() => new Promise(done => setTimeout(() => { for (const k in passes) passes[k] = 0; done(); }, 100))")
        page.wait_for_timeout(seconds * 1000)
        found.append(page.evaluate("passes"))
        assert page.evaluate("document.documentElement.getBoundingClientRect().height") == 874
    context.close()
    assert all(not any(each.values()) for each in found), found
    return found


def starts_whole(browser, origin):
    """A cold start gives the whole screen and then takes the clock's height back, and a turned phone gives it again."""
    context = browser.new_context(viewport=UPRIGHT, screen=UPRIGHT, user_agent=IPHONE, service_workers="block")
    context.add_init_script("Object.defineProperty(navigator, 'standalone', {value: true});")
    context.route("**/flutter_bootstrap.js", lambda route: route.fulfill(body="", content_type="text/javascript"))
    page = context.new_page()
    devtools = context.new_cdp_session(page)
    devtools.send("Emulation.setSafeAreaInsetsOverride", {"insets": CLOCK})
    page.goto(origin + "/reader/")
    for size, wanted in ((UPRIGHT, 874), ({"width": 402, "height": 812}, 874), (SIDEWAYS, 402),
                         ({"width": 402, "height": 812}, 874), (UPRIGHT, 874)):
        # Unlike set_viewport_size, this leaves the screen's own size alone, as a phone does.
        devtools.send("Emulation.setDeviceMetricsOverride", {
            **size, "deviceScaleFactor": 1, "mobile": False, "screenWidth": 402, "screenHeight": 874})
        page.wait_for_timeout(300)
        found = page.evaluate("document.documentElement.getBoundingClientRect().height")
        assert found == wanted, (size, found)
    context.close()


def blurs(browser, origin):
    """The page leaves its blur behind the clock to iOS only where iOS is known to draw one."""
    for version, installed, wanted in (("27.2", True, True), ("27.10", True, True), ("28.0", True, True),
                                       ("27.1", True, False), ("26.5", True, False), ("27.2", False, False)):
        agent = re.sub(r"Version/[\d.]+", f"Version/{version}", IPHONE)
        assert f"Version/{version} " in agent
        context = browser.new_context(viewport=UPRIGHT, user_agent=agent, service_workers="block")
        context.add_init_script(f"Object.defineProperty(navigator, 'standalone', {{value: {str(installed).lower()}}});")
        context.route("**/flutter_bootstrap.js", lambda route: route.fulfill(body="", content_type="text/javascript"))
        page = context.new_page()
        context.new_cdp_session(page).send("Emulation.setSafeAreaInsetsOverride", {"insets": CLOCK})
        page.goto(origin + "/reader/")
        assert page.evaluate("wordperchBlurs()") is wanted, (version, installed)
        context.close()


def settles(browser, origin):
    """iOS scrolls an installed app when the phone is turned back upright. It returns, unless a keyboard moved it."""
    for installed, keyboard, left in ((True, False, 0), (True, True, 62), (False, False, 62)):
        context = browser.new_context(viewport=UPRIGHT, service_workers="block")
        context.add_init_script(f"Object.defineProperty(navigator, 'standalone', {{value: {str(installed).lower()}}});"
                                + ("Object.defineProperty(visualViewport, 'height', {value: 500});" if keyboard else ""))
        context.route("**/flutter_bootstrap.js", lambda route: route.fulfill(body="", content_type="text/javascript"))
        page = context.new_page()
        page.goto(origin + "/reader/")
        moved = page.evaluate("""async () => {
            document.documentElement.style.cssText = 'height: 1200px; overflow: visible';
            document.body.style.cssText = 'height: 1200px; overflow: visible; position: static';
            scrollTo(0, 62);
            const first = scrollY;
            await new Promise(done => setTimeout(done, 300));
            return [first, scrollY];
        }""")
        assert moved == [62, left], (installed, keyboard, moved)
        context.close()


if __name__ == "__main__":
    with reading_server() as (wp, book), sync_playwright() as pw, pw.chromium.launch() as chromium:
        opens(chromium, wp.origin)
        covers(chromium, wp.origin)
        signs_in(chromium, wp.origin)
        rests(chromium, wp.origin)
        starts_whole(chromium, wp.origin)
        blurs(chromium, wp.origin)
        settles(chromium, wp.origin)
        fills(chromium, wp.origin)
        matches(chromium, wp.origin, book)
        print("The reader fills a Home Screen app and keeps its controls inside the safe areas")
