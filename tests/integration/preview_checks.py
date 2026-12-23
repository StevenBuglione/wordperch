"""Checks for the WordPerch Preview install, run by tools/release/preview (never by automated tests:
the Preview shares the real upstream Kavita library and keeps a real database).

    python3 -I tests/integration/preview_checks.py web chromium webkit   # then opens a few books
    python3 -I tests/integration/preview_checks.py read                  # only opens the books
    python3 -I tests/integration/preview_checks.py tv [pair] [approve] [restart] [navigate]
    python3 -I tests/integration/preview_checks.py install <build> <previous-build>

The TV commands need the `bravia` device lock (tools/dev/lock bravia -- ...), which the release tool takes.
"""
import json
import os
import re
import sys
import time
from hashlib import sha256
from urllib.parse import quote
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from kavita_contract import WordPerch  # noqa: E402

ROOT = Path(os.environ.get("WORDPERCH_PREVIEW_ROOT", Path.home() / ".local/state/wordperch-flutter-preview"))
PRIVATE = ROOT / "private"
PORT = 18798
LOCAL = f"http://127.0.0.1:{PORT}"
APP = "com.wordperch.app.preview"

wp = WordPerch(PORT)
wp.origin = LOCAL + "/preview"


def call(path, **kwargs):
    return wp.request(path, extra_headers={"Origin": LOCAL}, **kwargs)


def reader_key():
    """The admitted reader's Kavita key, read from the development stack that holds it (never printed)."""
    stack = Path(os.environ.get("WORDPERCH_PREVIEW_DEV_STACK", Path.home() / "Work/wordperch-v2"))
    origin = json.loads((stack / ".dev-stack/stack.json").read_text())["kavita"]
    assert origin.rstrip("/") == (stack / ".dev-stack-playground/origin").read_text().strip().rstrip("/")
    key = next(line.partition("=")[2].strip().strip("\"'") for line in (stack / ".env").read_text().splitlines()
               if line.startswith("KAVITA_API_KEY="))
    assert key
    return origin, key


def sign_in():
    return call("auth/kavita", body={"key": reader_key()[1]})[1]


def logout(session):
    call("auth/logout", method="POST", session=session, status=(200, 204))


# --- web -------------------------------------------------------------------------------------------

def web(engines):
    from playwright.sync_api import sync_playwright

    origin = (PRIVATE / "origin").read_text().strip()
    url = origin + "/preview/reader/"

    def check(engine, device):
        with engine.launch() as browser:
            c = browser.new_context(**device)
            c.set_default_timeout(25000)
            # An unrelated cookie with the household name must survive: the proxy renames the Preview's own.
            c.add_cookies([dict(name="wordperch-reader", value="unrelated-test-cookie", url=origin + "/",
                                secure=True, httpOnly=True)])
            p = c.new_page()
            failures = []
            p.on("pageerror", lambda _: failures.append("client error"))
            p.on("response", lambda r: failures.append(r.status) if r.status >= 500 else None)

            def deny(route):
                req = route.request
                allowed_api = req.url.startswith(origin + "/preview/api/") and (
                    req.method == "GET" or req.url.endswith(("/auth/kavita", "/auth/logout", "/auth/session")))
                if req.url.startswith(url) or allowed_api or req.url.startswith(("blob:", "data:")):
                    route.continue_()
                else:
                    route.abort()

            def accessible():
                p.locator("#opening").wait_for(state="detached")
                p.locator("flt-semantics-placeholder").first.evaluate("(node) => node.click()")

            def button(name):
                return p.get_by_role("button", name=name, exact=True).first

            def text():
                return p.evaluate("()=>document.body.innerText + [...document.querySelectorAll('[aria-label]')]"
                                  ".map(e=>e.getAttribute('aria-label')).join(' ')")

            p.route("**/*", deny)
            assert p.goto(url).status == 200
            assert p.evaluate("window.isSecureContext") and p.locator("meta[name=wordperch-flutter-reader]").count() == 1
            accessible()
            if device.get("is_mobile"):
                button("More sign-in options").click()
            button("Use a Kavita API key").wait_for()
            print(engine.name, "PWA sign-in ready", flush=True)
            button("Use a Kavita API key").click()
            p.wait_for_timeout(600)
            p.get_by_role("textbox", name="Kavita API key").first.click()
            p.wait_for_timeout(420)
            p.keyboard.type(reader_key()[1])
            with p.expect_response(lambda r: r.url == origin + "/preview/api/v2/auth/kavita") as reply:
                button("Sign in").click()
            assert reply.value.status == 200
            print(engine.name, "Kavita sign-in ok", flush=True)

            def signed_in():
                p.wait_for_timeout(2400)
                if "Start reading" in text() and "Library" not in text():
                    button("Start reading").click()
                    p.wait_for_timeout(1000)
                p.wait_for_function("() => /Library/.test(document.body.innerText + [...document.querySelectorAll("
                                    "'[aria-label]')].map(e=>e.getAttribute('aria-label')).join(' '))")
                cookies = {x["name"]: x for x in c.cookies(url)}
                assert cookies["wordperch-reader"]["value"] == "unrelated-test-cookie"
                session = cookies["wpui-reader"]
                assert session["secure"] and session["httpOnly"] and session["path"] == "/preview"

            try:
                signed_in()
                scope = p.evaluate("async () => {const r=await Promise.race([navigator.serviceWorker.ready, "
                                   "new Promise(ok=>setTimeout(()=>ok(null),20000))]);return r?.scope}")
                assert scope == url, scope
                p.reload()
                accessible()
                signed_in()
                print(engine.name, "service worker, reload and cookie separation passed", flush=True)

                def go(label):
                    button(label).click()
                    p.wait_for_timeout(510)

                go("Search")
                p.get_by_role("textbox").first.wait_for()
                go("Home" if device.get("is_mobile") else "Back")
                button("Search").wait_for()
                go("Library")
                go("More filters")
                for option in ("Authors", "Series"):
                    button(option).wait_for()
                p.keyboard.press("Escape")
                p.wait_for_timeout(550)
                assert p.evaluate("crossOriginIsolated")
                go("Chats")
                if device.get("is_mobile"):
                    go("Write a question")
                # A phone whose reader has no AI account shows a button to connect one where the box would be.
                ask = p.get_by_role("textbox", name=re.compile(r"^Ask ")).first
                ask.or_(button("Connect an AI account")).first.wait_for()
                go("Choose a book")
                go("Close")
                go("All chats")
                button("New chat").wait_for()
                go("Close")
                if device.get("is_mobile") and button("Show tabs").count():
                    # Its box reaches under the button beside it, so this taps the end that can be seen.
                    box = button("Show tabs").bounding_box()
                    p.touchscreen.tap(box["x"] + 25, box["y"] + box["height"] / 2)
                    p.wait_for_timeout(900)
                go("Notebook")
                if device.get("is_mobile"):
                    p.get_by_role("button", name=re.compile("^All highlights and notes")).first.click()
                    p.wait_for_timeout(600)
                p.get_by_role("button", name=re.compile(r"^Highlights(?: Highlights)?$")).click()
                button("Notes").wait_for()
                go("Home")
                p.get_by_role("heading", name=re.compile(r"^Details(?: |$)")).first.click()
                button("Book actions").wait_for()
                go("Back")
                print(engine.name, "Home, Search, Library, Chats, Notebook, Highlights and details passed",
                      flush=True)
                assert not failures, failures[:4]
            finally:
                res = c.request.post(origin + "/preview/api/v2/auth/logout", headers={"Origin": origin})
                assert res.status in (200, 204)
                assert "wpui-reader" not in {x["name"] for x in c.cookies(url)}
            c.close()

    with sync_playwright() as pw:
        devices = {
            "webkit": (pw.webkit, dict(viewport={"width": 393, "height": 852}, device_scale_factor=3, is_mobile=True,
                                       has_touch=True)),
            "chromium": (pw.chromium, dict(viewport={"width": 1440, "height": 960})),
        }
        for name in engines:
            engine, device = devices[name]
            check(engine, device)


# --- reading ---------------------------------------------------------------------------------------

def reading(count=6):
    """Open a few of the reader's books the way the reader does, without saving any reading place: prepare each
    (reusing an edition already prepared, or preparing it now), then fetch its first chapter or a drawn page.
    Prints text versions and counts only, never titles."""
    session = sign_in()
    try:
        page = call("books", session=session)[0]
        books = list(page["books"])
        while page["nextCursor"] is not None and len(books) < 2000:
            page = call("books?cursor=" + quote(page["nextCursor"], safe=""), session=session)[0]
            books += page["books"]
        # One book from each library first (books opened before ahead of new ones), so each format is covered.
        books.sort(key=lambda b: b["progressPercent"] == 0)
        chosen = list({b["library"]: b for b in reversed(books)}.values())
        chosen += [b for b in books if b not in chosen][:max(0, count - len(chosen))]
        assert chosen, "the reader has no books"
        versions = {}
        for book in chosen:
            copy = call(f"books/{book['id']}/prepare", method="POST", body={}, session=session, timeout=180)[0]
            edition = copy["editionId"]
            if copy["layout"] is not None:
                layout = call(f"editions/{edition}/pages", session=session)[0]
                assert layout["pages"], "a paged book without pages"
                image, headers = call(f"editions/{edition}/pages/1?width={layout['widths'][0]}", session=session,
                                      binary=True, timeout=120)
                assert image and headers.get("ETag"), "a page drawn without bytes or an ETag"
            else:
                blocks = call(f"editions/{edition}/manifest", session=session)[0]["blocks"]
                assert blocks, "a book without text"
                href = blocks[0]["href"]
                markup = call(f"editions/{edition}/markup?href={quote(href, safe='')}", session=session)[0]
                assert markup, "a chapter without markup"
            versions[copy["textVersion"]] = versions.get(copy["textVersion"], 0) + 1
        print("reading passed:", len(chosen), "books opened,", ", ".join(f"{v} x{n}" for v, n in sorted(versions.items())),
              flush=True)
    finally:
        logout(session)


# --- TV --------------------------------------------------------------------------------------------

def bravia():
    import flutter_bravia as f
    # Use the Preview's own adb, the one its forwarding timer runs, so the two never restart each other's server.
    own = ROOT / "bin/adb-dist/libexec/android-sdk/platform-tools/adb"
    if own.is_file():
        f.ADB = own
    return f, f.connect_bravia()


def install(number, previous):
    """Update the Preview app in place on the pinned TV, keeping its data, pairing and signing identity."""
    f, adb = bravia()
    from flutter_bravia_navigation import has_focus, no_playback

    apk = ROOT / "releases" / str(number) / "preview.apk"
    badging = f.run(f.SDK / "build-tools/36.0.0/aapt", "dump", "badging", apk)
    assert badging.startswith(f"package: name='{APP}' ") and "application-debuggable" not in badging
    # A build that didn't rebuild the TV app carries an earlier build's, with that build's versionCode.
    code = int(re.search(r"versionCode='(\d+)'", badging).group(1))
    assert 0 < code <= number, f"the release holds a TV app with versionCode {code}"
    f.run(f.SDK / "build-tools/36.0.0/apksigner", "verify", apk)

    def shell(*args):
        return adb("shell", *args)

    assert shell("getprop", "ro.product.model") == "BRAVIA 4K VH2"
    assert shell("getprop", "ro.product.cpu.abi") == "armeabi-v7a"
    originals = json.loads((PRIVATE / "original-packages.json").read_text())
    assert originals == {p: shell("pm", "path", p) for p in originals}, "the regular WordPerch apps changed"
    serial = shell("getprop", "ro.serialno")
    assert serial and (PRIVATE / "device.sha256").read_text() == sha256(serial.encode()).hexdigest()
    old = shell("pm", "path", APP).removeprefix("package:")
    assert re.fullmatch(r"/data/app/[a-zA-Z0-9_=./~-]+/base\.apk", old)
    installed = shell("sha256sum", old).split()[0]
    # Any earlier Preview build counts, not just the previous one: an update the TV refused (screen off, in use)
    # leaves it a build or more behind, and Android itself refuses to go back to a lower versionCode.
    expected = {sha256(release.read_bytes()).hexdigest() for release in (ROOT / "releases").glob("*/preview.apk")
                if release.parent.name.isdigit() and int(release.parent.name) <= number}
    assert installed in expected, "the TV has a Preview app this tool did not make"
    if installed == sha256(apk.read_bytes()).hexdigest():
        print("The TV already has the TV app of build", code, flush=True)
        return
    assert has_focus(shell, "launcher") or has_focus(shell, "com.google.android.apps.tv.dreamx") \
        or has_focus(shell, APP + "/"), "the TV is in use by another application"
    assert no_playback(shell), "media is playing on the TV"
    assert int(shell("df", "-k", "/data").splitlines()[-1].split()[3]) * 1024 > apk.stat().st_size * 4
    assert "Success" in adb("install", "--no-streaming", "-r", apk, timeout=240).splitlines()
    path = shell("pm", "path", APP).removeprefix("package:")
    assert shell("sha256sum", path).split()[0] == sha256(apk.read_bytes()).hexdigest()
    info = shell("dumpsys", "package", APP)
    for label in ("android.intent.category.LEANBACK_LAUNCHER", "primaryCpuAbi=armeabi-v7a", f"versionCode={code}"):
        assert label in info, label
    assert originals == {p: shell("pm", "path", p) for p in originals}, "the regular WordPerch apps changed"
    print(f"Updated the TV to the TV app of build {code} in place; the regular apps are unchanged", flush=True)


def tv(options):
    """Drive the Preview app with the D-pad: optional pairing, home and library, cold restart, navigation."""
    f, adb = bravia()
    from flutter_bravia_navigation import ElementTree, has_focus, idle_launcher, no_playback

    def shell(*args):
        return adb("shell", *args)

    def focused(name):
        return has_focus(shell, name)

    def guard():
        if not focused(APP + "/") or not no_playback(shell):
            raise SystemExit("Stopped because the Preview lost focus or media started.")

    def wait(label, pattern=None, *, field=False):
        deadline = time.monotonic() + 37
        while time.monotonic() < deadline:
            guard()
            if field:
                ime = shell("dumpsys", "input_method")
                if re.search(r"(?i)inputShown=true", ime) and APP in ime:
                    return None
            dump = adb("shell", "-tt", "uiautomator", "dump", "/dev/tty")
            end = dump.find("</hierarchy>")
            if end >= 0:
                try:
                    tree = ElementTree.fromstring(dump[:end + len("</hierarchy>")])
                except ElementTree.ParseError:
                    continue
                for node in tree.iter("node"):
                    if node.get("package") != APP:
                        continue
                    if field:
                        if node.get("focused") == "true" and node.get("class") == "android.widget.EditText":
                            return None
                        continue
                    for value in (node.get("text"), node.get("content-desc")):
                        if value and (re.fullmatch(pattern, value) if pattern else value == label):
                            return value
            time.sleep(.5)
        raise SystemExit("The TV did not reach " + label)

    def key(button):
        guard()
        shell("input", "keyevent", button)
        time.sleep(.6)

    def launch():
        if not focused("launcher") or not no_playback(shell) or "mWakefulness=Awake" not in shell("dumpsys", "power"):
            raise SystemExit("The TV is not idle on the launcher.")
        result = shell("am", "start", "-W", "-n", APP + "/com.wordperch.app.MainActivity")
        timing = re.search(r"TotalTime:\s*(\d+)", result)
        if timing and "LaunchState: COLD" in result:
            print(f"TV cold start drawn in {timing[1]} ms", flush=True)

    def home():
        deadline = time.monotonic() + 50
        while time.monotonic() < deadline:
            guard()
            ui = adb("shell", "-tt", "uiautomator", "dump", "/dev/tty")
            if all(word in ui for word in ("Library", "Home")):
                return True
            time.sleep(.5)
        return False

    assert [f"tcp:{PORT}", f"tcp:{PORT}"] in [line.split()[-2:] for line in adb("reverse", "--list").splitlines()]
    dreaming = focused("com.google.android.apps.tv.dreamx") and "mWakefulness=Dreaming" in shell("dumpsys", "power")
    if dreaming:
        assert no_playback(shell)
        shell("input", "keyevent", "WAKEUP")
        time.sleep(4)
    standby = False
    if focused(APP + "/") and "mWakefulness=Asleep" in shell("dumpsys", "power"):
        # The TV went to sleep with the Preview still in front, so nothing is drawn until it wakes.
        assert no_playback(shell)
        shell("input", "keyevent", "WAKEUP")
        time.sleep(4)
    if not focused(APP + "/"):
        standby = idle_launcher(shell, True)
        if standby:
            shell("input", "keyevent", "WAKEUP")
            time.sleep(4)
        launch()
    if "pair" in options:
        wait("Connect to your server")
        key("DPAD_DOWN")
        key("DPAD_CENTER")
        wait("server address focus", field=True)
        guard()
        shell("input", "text", wp.origin)
        wait("local server field", re.escape(wp.origin))
        key("ENTER")
    if "pair" in options or "approve" in options:
        code = wait("pairing code", r"[A-Z0-9]{8}")
        reader = sign_in()
        try:
            match, _ = call("pairings/review", body={"code": code}, session=reader)
            guard()
            assert code == wait("same code", r"[A-Z0-9]{8}")
            call("pairings/" + match["id"] + "/approve", body={"code": code}, session=reader, status=204)
            print("Approved only the matching Preview display", flush=True)
        finally:
            logout(reader)
    assert home(), "Home tabs missing"
    print("TV home and library verified", flush=True)
    if "restart" in options:
        guard()
        shell("am", "force-stop", APP)
        time.sleep(3)
        launch()
        assert home()
        print("The paired TV kept its server through a cold start", flush=True)
    if "navigate" in options:
        wait("Home")
        key("DPAD_RIGHT")
        key("DPAD_CENTER")
        wait("Search")
        wait("More filters")
        print("D-pad Library and filters verified", flush=True)
        key("BACK")
        assert home()
    originals = json.loads((PRIVATE / "original-packages.json").read_text())
    assert originals == {p: shell("pm", "path", p) for p in originals}, "the regular WordPerch apps changed"
    if (dreaming or standby) and focused(APP + "/") and no_playback(shell):
        shell("input", "keyevent", "HOME")
        time.sleep(2)
        if standby and focused("launcher") and no_playback(shell):
            shell("input", "keyevent", "SLEEP")


if __name__ == "__main__":
    command, *rest = sys.argv[1:] or ["help"]
    if command == "web":
        web(rest or ["chromium", "webkit"])
        reading()
    elif command == "read":
        reading()
    elif command == "tv":
        tv(set(rest))
    elif command == "install" and len(rest) == 2:
        install(int(rest[0]), int(rest[1]))
    else:
        sys.exit(__doc__)
