#!/usr/bin/env python3
"""Private Linux preview of the reader and its independent approval window.

The account handler is the normal desktop bridge. The local host alone can answer
a single review over the launcher's private pipe. No terminal input, callback
forwarding, personal library, background requests or persistent browser profile.
"""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import queue
import re
import resource
import shutil
import subprocess
import sys
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lab_state  # noqa: E402  Every lab refuses to run inside an automated test (#163).
from codex_voice_lab import ROOT, library, report, require

PASSAGE = "Mara left the old iron key with Jory by the river."
HIGHLIGHT = PASSAGE + " Jory promised Mara he would keep the lantern lit until morning."
ASSETS = ROOT / "apps/web-kmp/build/approval/dist/wasmJs/productionExecutable"
# A synthetic origin intercepted inside an empty browser context. No server
# listens on this address. No network request is forwarded, even on asset errors.
WINDOW = "https://review.wordperch.invalid/"
USAGE = "https://chatgpt.com/settings/usage"
CONFIRM = """args => {
    if (window !== top || window.opener || location.href !== args.origin) return;
    let decision = null;
    const choose = allow => {
        if (decision !== null || typeof allow !== 'boolean') return;
        if (allow && (document.hidden || !document.hasFocus() ||
            !navigator.userActivation.isActive || Date.now() >= args.expires * 1000)) return;
        decision = allow;
    };
    window.wpReview = Object.seal({
        ready: false, model: args.model, passage: args.passage, live: args.live, requester: args.requester || "",
        decide: choose, get decision() { return decision; }
    });
    addEventListener('keydown', e => {
        // Compose can paint focus on Cancel before the browser focuses the canvas.
        if (e.key === 'Escape' || (document.activeElement === document.body &&
            (e.key === 'Enter' || e.key === ' '))) {
            e.preventDefault();
            choose(false);
        }
    }, true);
    addEventListener('pagehide', () => choose(false));
}"""


def validate(review, live, highlight=False):
    if highlight:
        require(not live and review.get("model") == "Practice reader", "Highlight practice cannot access a paid model")
    keys = {"id", "model", "passage", "live", "expires"}
    if "requester" in review:
        require(not live and not highlight and isinstance(review["requester"], str) and
                re.fullmatch(r"(TV|Reader) [0-9]{6}", review["requester"]), "Invalid requesting screen")
        keys.add("requester")
    require(set(review) == keys and
            review["live"] is live and review["passage"] == (HIGHLIGHT if highlight else PASSAGE) and
            type(review["expires"]) is int and time.time() < review["expires"] <= time.time() + 90 and
            re.fullmatch(r"[A-Za-z0-9_-]{43}", review["id"]) and
            re.fullmatch(r"[A-Za-z0-9 ._+():/-]{1,100}", review["model"]) and "://" not in review["model"],
            "Unrecognized approval")


FLUTTER_REVIEW = ROOT / "apps/flutter/build/approval"
FLUTTER_FILES = {
    "index.html", "main.dart.js", "flutter_bootstrap.js",
    "assets/FontManifest.json", "assets/AssetManifest.bin.json", "assets/AssetManifest.bin",
    "assets/fonts/MaterialIcons-Regular.otf", "assets/fonts/fallback/Roboto-Regular.ttf",
    "assets/assets/newsreader.ttf", "assets/assets/inter.ttf",
    "assets/shaders/stretch_effect.frag", "assets/shaders/ink_sparkle.frag",
    *(f"canvaskit/{variant}canvaskit.{ext}" for variant in ("", "chromium/") for ext in ("js", "wasm"))
}


def asset(route, *, flutter=False):
    req = route.request
    if req.method != "GET" or not req.url.startswith(WINDOW):
        return route.abort()
    relative = req.url[len(WINDOW):] or "index.html"
    types = {".html":"text/html", ".js":"application/javascript", ".ttf":"font/ttf", ".wasm":"application/wasm"}
    root = FLUTTER_REVIEW if flutter else ASSETS
    if flutter:
        if relative not in FLUTTER_FILES:
            return route.abort()
        types.update({".otf": "font/otf", ".json": "application/json", ".frag": "application/octet-stream",
                      ".bin": "application/octet-stream"})
    path = (root / relative).resolve()
    if (not path.is_relative_to(root.resolve()) or not path.is_file() or
        (not flutter and relative not in ("index.html", "wordperch.js") and path.suffix not in (".wasm", ".ttf"))):
        return route.abort()
    route.fulfill(path=str(path), content_type=types[path.suffix], headers={
        "Cache-Control":"no-store", "Referrer-Policy":"no-referrer", "X-Content-Type-Options":"nosniff",
        "Content-Security-Policy":"default-src 'none'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; "
            "style-src 'unsafe-inline'; img-src data:; connect-src 'self'; font-src 'self'; "
            "base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
    })


@contextmanager
def review_window(browser, review, live, highlight=False, *, flutter=False):
    require(not (flutter and live), "Flutter comparison uses practice only")
    validate(review, live, highlight)
    context = browser.new_context(service_workers="block", viewport={"width":500, "height":660})
    try:
        context.route("**/*", lambda route: asset(route, flutter=flutter))
        dialog = context.new_page()
        params = {k:review[k] for k in ("model", "passage", "live", "expires")}
        params["requester"] = review.get("requester", "")
        dialog.add_init_script("(" + CONFIRM + ")(" + json.dumps(dict(params, origin=WINDOW)) + ")")
        dialog.goto(WINDOW, timeout=9000)
        dialog.bring_to_front()
        dialog.wait_for_selector("#splash", state="detached", timeout=9000)
        require(dialog.evaluate("window.wpReview?.ready === true"), "Review did not load")
        yield dialog
    finally:
        context.close()


class Host:
    def __init__(self, origin, live, highlight=False, notes=False):
        require(not (highlight and live), "Cannot use a live provider for highlight practice")
        self.live = live
        self.highlight = highlight
        self.notes = notes
        mode = "--highlight" if highlight else "--chatgpt" if live else "--practice"
        if notes:
            mode = "--notes-chatgpt" if live else "--notes-practice"
        self.lines = queue.Queue(32)
        cp = os.pathsep.join(str(ROOT/"apps/connector/build"/name)
                             for name in ("classes/kotlin/lab", "classes/kotlin/test", "install/wordperch-connector/lib/*"))
        self.process = subprocess.Popen(["java", "-XX:-HeapDumpOnOutOfMemoryError", "-XX:-CreateCoredumpOnCrash",
            "-cp", cp, "wordperch.connector.ApprovalLab", origin, mode],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        def read():
            for line in self.process.stdout:
                self.lines.put(line.rstrip("\n"))
            self.lines.put(None)
        threading.Thread(target=read, daemon=True).start()

    def send(self, line):
        require("\n" not in line and "\r" not in line, "Unexpected command")
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()

    def receive(self, timeout=10):
        line = self.lines.get(timeout=timeout)
        require(line is not None, "Desktop connection closed")
        return line

    def pair(self, wp, reader):
        # Only the launcher has the synthetic reader cookie. Pair it with this new process.
        kind = "highlight-practice" if self.highlight else "chatgpt-lab" if self.live else "chatgpt-fixture"
        if self.notes:
            kind = "notes-chatgpt-lab" if self.live else "notes-fixture"
        offer = wp.request("intelligence/pairings", session=reader, method="POST")[0]
        self.send(offer["code"])
        confirmation = self.receive()
        link = wp.request("intelligence/pairings", session=reader)[0]
        require(link["kind"] == kind and link["code"] == offer["code"] and link["confirmation"] == confirmation,
                "Device confirmation mismatch")
        device = wp.request("intelligence/pairings/confirm", session=reader,
                            body=dict(code=link["code"], confirmation=confirmation))[0]
        require(device["kind"] == kind, "Device type mismatch")
        self.send("PAIRED")
        return self.receive(), device["id"]

    def close(self):
        self.process.stdin.close()
        try:
            require(self.process.wait(timeout=45) == 0, "Desktop cleanup unconfirmed")
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
            raise RuntimeError("Cleanup timed out. Check connected apps in ChatGPT settings.")
        while True:
            line = self.receive()
            if line.startswith("CLOSED "):
                require(line in ("CLOSED REVOKED", "CLOSED NONE"), "Check connected apps in ChatGPT settings.")
                report("Session revocation confirmed." if line == "CLOSED REVOKED" else "No active sample session.")
                return


def enable_usage_link(page, settings, *, notebook=None):
    """Only the system browser has the user's OpenAI sign-in. Never forward a supplied URL."""
    def open_usage(source):
        if source["page"] != page or source["frame"] != page.main_frame or page.url not in (settings, notebook):
            return
        subprocess.Popen(["xdg-open", USAGE], stdin=subprocess.DEVNULL,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    page.expose_binding("wordperchUsage", open_usage)
    page.add_init_script("""(() => {
        const open = window.open.bind(window);
        window.open = (url, ...args) => {
            if (url !== %s) return open(url, ...args);
            if (window === top && document.hasFocus() && !document.hidden && navigator.userActivation.isActive)
                window.wordperchUsage();
            return null;
        };
    })()""" % json.dumps(USAGE))


@contextmanager
def preview(browser, live, highlight=False, *, notes=False, companion=False, after_disable=None, flutter=False):
    require(not (flutter and live), "Flutter comparison uses practice only")
    require(not companion or not (live or highlight or notes), "Companion preview requires standalone practice")
    require(not (highlight and (live or notes)), "Separate practice and plan previews")
    with library(paired=not (highlight or notes), highlight=highlight, notes=notes, companion=companion,
                 after_disable=after_disable, flutter=flutter) as (wp, reader, book):
        host = Host(wp.origin, live, highlight, notes)
        context = browser.new_context(service_workers="block", viewport={"width":1194, "height":834})
        try:
            launch, device = host.pair(wp, reader)
            if highlight:
                require(launch == "HIGHLIGHT", "Practice host not ready")
                context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
                name, value = reader.split("=", 1)
                context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
                page = context.new_page()
                page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
                page.goto(wp.origin + "/reader/#/notebook")
                page.wait_for_selector("canvas")
                yield page, host, wp, reader, device, None
                return
            settings = wp.origin + "/reader/#/settings/intelligence"
            require(launch.startswith(settings + "?personal="), "Unknown desktop handoff")
            port, ticket, marker = launch.split("?personal=")[1].split(".")
            require(marker == "sample" and re.fullmatch("[A-Za-z0-9_-]{43}",ticket), "Invalid handoff")
            bridge = "http://127.0.0.1:" + str(int(port))
            context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(
                (wp.origin + "/", bridge + "/")) else r.abort())
            name, value = reader.split("=", 1)
            context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
            page = context.new_page()
            if live:
                enable_usage_link(page, settings, notebook=wp.origin + "/reader/#/notebook" if notes else None)
            page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
            page.set_default_timeout(12000)
            with page.expect_response(bridge + "/attach") as attached:
                page.goto(launch)
            require(attached.value.ok, "Desktop refused handoff")
            page.wait_for_url(settings, timeout=4000)
            yield page, host, wp, reader, device, bridge
        finally:
            try:
                host.close()
            finally:
                context.close()


def pending(wp, reader, device, review):
    rows = wp.request("me/intelligence/devices", session=reader)[0]
    if len(rows) != 1 or rows[0]["id"] != device:
        return False
    task = rows[0].get("trial") or {}
    handoff = rows[0].get("handoff")
    if handoff or "requester" in review:
        if not handoff or handoff.get("status") != "pending" or handoff.get("operation") != task.get("operation"):
            return False
        if review.get("requester") != f"{handoff.get('target')} {handoff.get('code')}":
            return False
    return task.get("status") == "pending" and task.get("model") == review["model"]


def prompt(browser, page, host, wp, reader, device, review, *, flutter=False):
    from playwright.sync_api import Error
    approved = False
    try:
        expected = wp.origin + ("/reader/#/notebook" if host.highlight or host.notes else "/reader/#/settings/intelligence")
        if "requester" in review:
            require(not host.notes and pending(wp, reader, device, review), "Request ended or changed")
        with review_window(browser, review, host.live, host.highlight, flutter=flutter) as dialog:
            next_check = 0
            try:
                while not page.is_closed() and not dialog.is_closed() and time.time() < review["expires"]:
                    if dialog.url != WINDOW or page.url != expected:
                        break
                    answer = dialog.evaluate("window.wpReview.decision")
                    if answer is not None:
                        approved = answer is True and pending(wp, reader, device, review)
                        break
                    # Reader and runtime share the server's rate limit with this window.
                    if time.monotonic() >= next_check:
                        if not pending(wp, reader, device, review):
                            break
                        next_check = time.monotonic() + 3
                    dialog.wait_for_timeout(180)
            except Error:
                if not dialog.is_closed() and not page.is_closed():
                    raise
    finally:
        host.send(("ALLOW " if approved else "DECLINE ") + review["id"])
        if not page.is_closed():
            page.bring_to_front()


def starts_companion(response, bridge):
    if response.url != bridge + "/account" or response.request.method != "POST" or not response.ok:
        return False
    reply = response.json()
    return reply.get("sample") == "PRACTICE" and reply.get("state") == "PLAN" and not reply.get("ended")


def companion_reader(browser, host, wp, reader, device):
    """A second synthetic reader session with no desktop bridge or access to the first cookie."""
    require(not (host.live or host.notes or host.highlight), "Companion requires the free sample")
    rows = wp.request("me/intelligence/devices", session=reader)[0]
    require(len(rows) == 1 and rows[0]["id"] == device and rows[0]["kind"] == "chatgpt-fixture" and
            rows[0].get("choices"), "Sample computer unavailable")
    _, second = wp.request("auth/kavita", body={"key":"synthetic-reader"})
    require(second != reader and wp.request("me/intelligence", session=second)[0].get("companionPractice"),
            "Second session unavailable")
    context = browser.new_context(service_workers="block", viewport={"width":402, "height":874})
    try:
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = second.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        phone = context.new_page()
        phone.set_default_timeout(9000)
        phone.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        phone.goto(wp.origin + "/reader/#/settings/intelligence")
        phone.wait_for_selector("canvas")
        phone.bring_to_front()
        def end_session(*_):
            # Closing a browser window need not run widget disposal. Revoke only
            # this synthetic session, even while the independent review is open.
            try:
                wp.request("auth/logout", method="POST", session=second, status=204, timeout=2)
            except OSError:
                pass  # The disposable server has already stopped.
        phone.on("close", end_session)
        return phone, second
    except Exception:
        context.close()
        raise


def run(live, highlight=False, notes=False, companion=False, *, flutter=False):
    from playwright.sync_api import Error, sync_playwright
    require(not (live and flutter), "Flutter comparison uses practice only")
    approval = FLUTTER_REVIEW/"main.dart.js" if flutter else ASSETS/"wordperch.js"
    require(approval.is_file(), "Build the confirmation window first")
    with sync_playwright() as pw:
        browser = pw.chromium.launch(headless=False, executable_path=shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        try:
            with preview(browser, live, highlight, notes=notes, companion=companion, flutter=flutter) as fixture:
                page, host, wp, reader, device, bridge = fixture
                ready = False
                phone = None
                if companion:
                    def sample_started(response):
                        nonlocal ready
                        if not ready and starts_companion(response, bridge):
                            ready = True
                    page.on("response", sample_started)
                deadline = time.monotonic() + 600
                asked = False
                while not page.is_closed() and time.monotonic() < deadline:
                    try:
                        page.wait_for_timeout(200)
                    except Error:
                        if page.is_closed():
                            break
                        raise
                    if companion and ready and phone is None:
                        phone, _ = companion_reader(browser, host, wp, reader, device)
                    if not host.lines.empty():
                        line = host.receive()
                        if line.startswith("REVIEW "):
                            require(not asked, "No follow-up permitted")
                            asked = True
                            prompt(browser, page, host, wp, reader, device, json.loads(line[7:]), flutter=flutter)
                        else:
                            require(line in ("FINISHED", "STOPPED"), "Unexpected host reply")
        finally:
            browser.close()


if __name__ == "__main__":
    lab_state.start()
    os.umask(0o077)
    resource.setrlimit(resource.RLIMIT_CORE, (0,0))
    flutter = "--flutter" in sys.argv[1:]
    if flutter:
        sys.argv.remove("--flutter")
    require(sys.argv[1:] in (["--practice"], ["--companion"], ["--chatgpt"], ["--highlight"], ["--notes-practice"], ["--notes-chatgpt"]), "Choose a preview")
    try:
        run(sys.argv[1] in ("--chatgpt", "--notes-chatgpt"), sys.argv[1] == "--highlight", sys.argv[1].startswith("--notes-"),
            companion=sys.argv[1] == "--companion", flutter=flutter)
    except Exception:
        sys.exit("WordPerch Personal ended early. Check connected apps if access was granted.")
