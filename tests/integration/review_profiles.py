"""IQ-18. Two disposable Chromium profiles on loopback or a private, isolated Linux Ethernet pair."""
import argparse
from contextlib import ExitStack, closing, contextmanager, suppress
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
from threading import Thread
from uuid import uuid4

from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import (check_edit_tabs, fixture_server, reveal_card, stop, synthetic_reading,
                               wait_for_server)


@contextmanager
def network(lan):
    """Start the browser driver in a different network namespace from the server, with no default route."""
    if not lan:
        with sync_playwright() as play:
            yield play, "127.0.0.1"
        return

    def ip(*args):
        subprocess.run(["ip", *args], check=True)

    # Requires unshare --user --map-root-user on Linux. Never attach an interface to the host.
    os.unshare(os.CLONE_NEWNET)
    ip("link", "set", "lo", "up")
    with open("/proc/self/ns/net", "rb") as server:
        os.unshare(os.CLONE_NEWNET)
        ip("link", "add", "browser", "type", "veth", "peer", "name", "book", "netns",
           f"/proc/{os.getpid()}/fd/{server.fileno()}")
        ip("link", "set", "lo", "up")
        ip("addr", "add", "192.168.42.2/30", "dev", "browser")
        ip("link", "set", "browser", "up")
        with sync_playwright() as play:
            os.setns(server.fileno(), os.CLONE_NEWNET)
            ip("addr", "add", "192.168.42.1/30", "dev", "book")
            ip("link", "set", "book", "up")
            yield play, "192.168.42.1"


def sign_in(context, wp, session):
    name, value = session.split("=", 1)
    context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])


def evict(context, tab):
    # A real discard replaces the renderer without a page close or an unload callback.
    background = context.new_page()
    background.bring_to_front()
    assert context.pages == [tab, background]
    worker = context.service_workers[0]
    discarded = worker.evaluate("""async () => {
        const [book] = await chrome.tabs.query({active:false});
        return (await chrome.tabs.discard(book.id)).discarded;
    }""")
    assert discarded
    with context.expect_page() as restored:
        worker.evaluate("""async () => {
            const [book] = await chrome.tabs.query({discarded:true});
            await chrome.tabs.update(book.id, {active:true});
        }""")
    page = restored.value
    page.wait_for_selector("canvas")
    assert page.evaluate("document.wasDiscarded")
    background.close()
    return page


def grade(wp, context, card, key, recalled, output, lan):
    tab = context.pages[0]
    reveal_card(wp, tab, card)
    assert tab.evaluate("[isSecureContext, Boolean(navigator.locks)]") == [not lan, not lan]
    target = "**/api/v2/notebook/review"
    attempted = []

    def interrupt(route):
        # Lose one response after commit and one request before commit.
        if recalled and not attempted:
            assert route.fetch().ok
        attempted.append(route.request.post_data_json)
        route.abort()

    context.route(target, interrupt)
    x = 301 if recalled else 92
    tab.evaluate("""() => {
        for (let size = 262144; size >= 1; size >>= 1) {
            try {
                for (let n = 0; n < 128; n++)
                    localStorage.setItem("fill." + localStorage.length, "x".repeat(size));
                throw Error("Fixture storage quota unexpectedly high");
            } catch (e) {
                if (e.name !== "QuotaExceededError") throw e;
            }
        }
    }""")
    tab.mouse.click(x, 827)
    tab.wait_for_timeout(650)
    assert not attempted and not tab.evaluate("k => localStorage.getItem(k)", key)
    tab.screenshot(path=output / f"storage-{int(recalled)}.png")
    tab.evaluate("""() => Object.keys(localStorage).filter(k => k.startsWith("fill."))
                    .forEach(k => localStorage.removeItem(k))""")
    with tab.expect_event("requestfailed", predicate=lambda r: r.url.endswith("/notebook/review")):
        tab.mouse.click(x, 827)
    [op] = tab.evaluate("k => JSON.parse(localStorage.getItem(k))", key)
    assert attempted == [op] and set(op) == {"reviewId", "operationId", "revision", "recalled"}
    assert op["reviewId"] == card["review"]["id"] and op["revision"] == 0 and op["recalled"] == recalled
    return tab, op, interrupt


def reconnect(wp, context, pending, key, session, other, *, discard):
    tab, op, interrupt = pending
    target = "**/api/v2/notebook/review"
    url = wp.origin + "/reader/#/notebook"
    if discard:
        tab = evict(context, tab)
    else:
        tab.unroute("**/api/v2/notebook")
        tab.reload()
        tab.wait_for_selector("canvas")
    assert tab.evaluate("k => JSON.parse(localStorage.getItem(k))", key) == [op]
    tab.goto(wp.origin + "/api/v2/setup/status")
    context.unroute(target, interrupt)
    sent = []
    tab.on("request", lambda r: sent.append(r) if r.url.endswith("/notebook/review") else None)
    sign_in(context, wp, other)
    with tab.expect_response("**/api/v2/notebook") as empty:
        tab.goto(url)
    assert empty.value.json()["notes"] == []
    tab.wait_for_timeout(1100)
    assert not sent and tab.evaluate("k => JSON.parse(localStorage.getItem(k))", key) == [op]
    tab.goto(wp.origin + "/api/v2/setup/status")
    sign_in(context, wp, session)
    with tab.expect_response(target) as ack:
        tab.goto(url)
    assert ack.value.ok
    tab.wait_for_function("k => !localStorage.getItem(k)", arg=key)
    assert [r.post_data_json for r in sent] == [op]
    assert sent[0].headers["x-wordperch-reader"] == key.split(".reader.")[-1]
    # Keep the persistent profile open as the reader moves to the editor.
    tab.goto("about:blank")


def profiles(play, wp, tmp, output, lan):
    sessions = [wp.request("auth/kavita", body={"key": "synthetic-reader"})[1] for _ in range(2)]
    assert sessions[0] and sessions[0] != sessions[1]
    synthetic_reading(tmp / "db")
    with closing(sqlite3.connect(tmp / "db/wordperch.sqlite3")) as db, db:
        [(owner,)] = db.execute("SELECT principal_id FROM reader_note")
        db.execute("""INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,
                      quote,body,chapter,created_at,updated_at)
                      SELECT ?,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,?,1,2,2 FROM reader_note""",
                   (str(uuid4()), "Who has the key?\n\nJory.\n\n#flashcard"))
    key = "wordperch.cards.waiting." + wp.origin + ".reader." + owner
    cards = wp.request("notebook", session=sessions[0])[0]["notes"]
    assert len(cards) == 2 and all(n["review"]["due"] for n in cards)
    _, other = wp.request("auth/kavita", body={"key": "synthetic-other"})
    # This private extension has no permissions. It can discard a tab in the disposable profile.
    extension = tmp / "discard"
    extension.mkdir()
    (extension / "manifest.json").write_text(json.dumps(dict(
        manifest_version=3, name="Discard fixture tab", version="1.0", background={"service_worker": "discard.js"})))
    (extension / "discard.js").write_text("chrome.runtime.onInstalled.addListener(() => {});")
    errors = []
    contexts = []
    pending = []
    with ExitStack() as stack:
        for i, session in enumerate(sessions):
            context = play.chromium.launch_persistent_context(tmp / str(i), service_workers="block",
                executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                args=["--disable-background-networking", "--enable-unsafe-swiftshader",
                      f"--disable-extensions-except={extension}", f"--load-extension={extension}"])
            stack.callback(context.close)
            context.set_default_timeout(16000)
            context.on("weberror", lambda e: errors.append(e.error.name))
            context.add_init_script('if (location.pathname === "/reader/") localStorage.setItem("wordperch.welcomed","1")')
            sign_in(context, wp, session)
            contexts.append(context)
            pending.append(grade(wp, context, cards[i], key, i == 0, output, lan))
        assert pending[0][1]["operationId"] != pending[1][1]["operationId"]
        before = {n["review"]["id"]: n["review"] for n in wp.request("notebook", session=sessions[0])[0]["notes"]}
        assert [before[op["reviewId"]]["revision"] for _, op, _ in pending] == [1, 0]
        for i, context in enumerate(contexts):
            reconnect(wp, context, pending[i], key, sessions[i], other, discard=i == 0)
        notes = wp.request("notebook", session=sessions[1])[0]["notes"]
        after = {n["review"]["id"]: n["review"] for n in notes}
        assert after[pending[0][1]["reviewId"]] == before[pending[0][1]["reviewId"]]
        for _, op, _ in pending:
            review = after[op["reviewId"]]
            assert review["revision"] == 1 and review["streak"] == int(op["recalled"]) and not review["due"]
        print("Two profiles passed • quota, dropped request and acknowledgment, discard, reload, reader switch and one revision per grade")
        first = notes[0]
        wp.request("notes/" + first["id"], session=sessions[0], method="PATCH",
                   body=dict(body="The lantern is still lit.", expectedRevision=first["revision"]))
        check_edit_tabs(wp, sessions[0], contexts[0], errors, output, peer=contexts[1])
        assert not errors, errors
        assert wp.request("me/intelligence/usage", session=sessions[0])[0] == []


@contextmanager
def browser_origin(wp, host):
    """Keep the production HTTPS rule. Only the isolated browser link uses an HTTP test proxy."""
    if host == "127.0.0.1":
        yield
        return
    upstream = wp.origin

    clients = set()

    class Bridge(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def forward(self):
            if self.path == "/reader/":
                clients.add(self.client_address[0])
            origin = self.headers.get("Origin")
            if origin is not None and origin != wp.origin:
                self.send_error(403)
                return
            headers = {k: v for k, v in self.headers.items() if k.lower() in
                       {"cookie", "content-type", "x-wordperch-reader", "accept", "accept-encoding"}}
            if origin:
                headers["Origin"] = upstream
            data = self.rfile.read(int(self.headers.get("Content-Length", 0)))
            with closing(HTTPConnection(upstream.removeprefix("http://"), timeout=15)) as local:
                local.request(self.command, self.path, data, headers)
                with local.getresponse() as response:
                    self.send_response(response.status)
                    for k, v in response.getheaders():
                        if k.lower() not in {"connection", "transfer-encoding", "date", "server"}:
                            self.send_header(k, v)
                    self.end_headers()
                    # A discarded renderer may drop an asset transfer mid-response.
                    with suppress(BrokenPipeError, ConnectionResetError):
                        shutil.copyfileobj(response, self.wfile)

        do_GET = do_POST = do_PATCH = forward

    with ThreadingHTTPServer((host, 0), Bridge) as bridge:
        wp.origin = f"http://{host}:{bridge.server_port}"
        Thread(target=bridge.serve_forever, daemon=True).start()
        try:
            wp.request("setup/status", extra_headers={"Origin": "http://invalid.example"}, status=403, binary=True)
            yield
            assert clients == {"192.168.42.2"}, clients
        finally:
            bridge.shutdown()
            wp.origin = upstream


def run(output, lan):
    os.umask(0o077)
    output.mkdir(parents=True, exist_ok=True)
    with network(lan) as (play, host), fixture_server() as (tmp, _, server, _, env, wp):
        subprocess.run([server, "admin", "init-key"], env=env, check=True, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        code = subprocess.check_output([server, "admin", "claim"], env=env, stderr=subprocess.DEVNULL, text=True).strip()
        process = subprocess.Popen([server], env=env, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=code, name="Review"), status=201)
            with browser_origin(wp, host):
                profiles(play, wp, tmp, output, lan)
        finally:
            stop(process)
    print("IQ-18 passed •", "isolated HTTP Ethernet pair without Web Locks" if lan else "loopback HTTP with Web Locks")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, required=True)
    parser.add_argument("--lan", action="store_true", help="Use a Linux veth pair in fresh network namespaces")
    args = parser.parse_args()
    run(args.screens, args.lan)
