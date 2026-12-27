"""Scroll Library under its glass in the real Firefox, and fail when a frame takes far too long (#362).

    python3 tests/integration/reader_firefox.py [apps/flutter/build/reader]
    python3 tests/integration/reader_firefox.py --without-fix    # must fail on NVIDIA under Linux: about 700 ms a frame

It needs Firefox (or FIREFOX_BIN), but no WordPerch server: this page host answers with an invented reader and 60
invented books. The limit is ten times slower than a busy computer needed, so only a fault like the one in #362 passes
it. That fault was NVIDIA's alone, so the graphics card is printed. reader_firefox_canvas.py checks its cause on every
computer.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import threading
from urllib.parse import urlsplit

from reader_javascript import ROOT, WITHIN, Host, Page

LIMIT = 200
CANT_RUN = 77  # tools/dev/test-files names the check as not run, and the gate fails
FIX = "/^NVIDIA/"
TITLES = ("The Harbour Lamp", "Marchwood", "Seven Doors", "Orchard", "Night Ferry", "A Quiet Shelf")
ANSWERS = {
    "/api/v2/me": {"id": "sample", "name": "Alex", "role": "reader", "wordPerchAccount": True, "username": "alex",
                   "libraryAvailable": True},
    "/api/v2/me/preferences": {"values": {}, "revision": 0},
    "/api/v2/books": {"libraries": ["Books"], "total": 60, "books": [
        {"id": str(i), "title": f"{TITLES[i % len(TITLES)]} {i}", "author": "Ada Wren", "library": "Books",
         "coverState": "none", "progressPercent": 0} for i in range(60)]},
}
PREFERENCES = """user_pref("app.update.enabled", false);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("network.captive-portal-service.enabled", false);
user_pref("toolkit.telemetry.enabled", false);
"""
# Glass copies the page out of the canvas. Counting those copies shows that glass was drawn while the page moved.
MEASURE = """<script>{
localStorage.setItem('wordperch.welcomed', '1');
let copies = 0, card = '';
const gl = WebGL2RenderingContext.prototype;
for (const name of ['blitFramebuffer', 'copyTexSubImage2D', 'copyTexImage2D']) {
  const copy = gl[name];
  gl[name] = function (...given) { copies++; return copy.apply(this, given); };
}
const ask = gl.getParameter;
gl.getParameter = function (name) {
  const said = ask.call(this, name);
  if (name === this.RENDERER) card = said;
  return said;
};
const rest = time => new Promise(done => setTimeout(done, time));
const at = (x, y) => document.elementFromPoint(x, y) ?? document.body;
const all = {bubbles: true, cancelable: true, composed: true};
const touch = (kind, buttons) => at(166, 830).dispatchEvent(new PointerEvent(kind, {
  ...all, clientX: 166, clientY: 830, buttons, pointerId: 1, pointerType: 'mouse', isPrimary: true}));
async function openLibrary() {
  for (let tries = 0; tries < 30 && location.hash !== '#/library'; tries++) {
    await rest(1000);
    touch('pointermove', 0);
    touch('pointerdown', 1);
    await rest(60);
    touch('pointerup', 0);
    await rest(500);
  }
  await rest(4000);
}
async function scroll() {
  const frames = [], before = copies, end = performance.now() + 6000;
  let last = performance.now();
  for (let i = 0; last < end; i++) {
    at(200, 450).dispatchEvent(new WheelEvent('wheel', {
      ...all, clientX: 200, clientY: 450, deltaY: Math.floor(i / 40) % 2 ? -30 : 30}));
    const now = await new Promise(requestAnimationFrame);
    frames.push(now - last);
    last = now;
  }
  frames.sort((a, b) => a - b);
  return {card, page: location.hash, copies: copies - before, frames: frames.length,
    middle: Math.round(frames[frames.length >> 1]), longest: Math.round(frames.at(-1))};
}
addEventListener('load', async () => {
  await openLibrary();
  fetch('/measured', {method: 'POST', body: JSON.stringify(await scroll())});
});
}</script>"""


class Library(Page):
    def do_GET(self):
        path = urlsplit(self.path).path
        if path == "/reader/":
            return self.say((Path(self.server.reader) / "index.html").read_text().replace("<head>", "<head>" + MEASURE, 1))
        if path == "/reader/flutter_bootstrap.js" and self.server.without_fix:
            script = (Path(self.server.reader) / "flutter_bootstrap.js").read_text()
            return self.say(script.replace(FIX, "/^nothing/"), "text/javascript")
        if self.command == "GET" and path in ANSWERS:
            return self.say(json.dumps(ANSWERS[path]), "application/json")
        return super().do_GET()

    def do_POST(self):
        if self.path != "/measured":
            return super().do_GET()
        with self.server.moved:
            self.server.measured = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            self.server.moved.notify_all()
        self.say("")

    def say(self, words, kind="text/html"):
        body = words.encode()
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def measure(firefox, reader, without_fix):
    with TemporaryDirectory(prefix="wordperch-firefox-", ignore_cleanup_errors=True) as home, Host(reader) as host:
        host.RequestHandlerClass, host.measured, host.without_fix = Library, None, without_fix
        threading.Thread(target=host.serve_forever, daemon=True).start()
        profile = Path(home) / "profile"
        profile.mkdir()
        (profile / "user.js").write_text(PREFERENCES)
        with open(Path(home) / "browser.log", "w") as log:
            page = subprocess.Popen(
                [firefox, "--headless", "--no-remote", "--profile", str(profile),
                 f"http://127.0.0.1:{host.server_port}/reader/"],
                stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                env={**os.environ, "HOME": home, "MOZ_HEADLESS_WIDTH": "402", "MOZ_HEADLESS_HEIGHT": "960"})
            try:
                with host.moved:
                    host.moved.wait_for(lambda: host.measured, WITHIN)
            finally:
                page.terminate()
                try:
                    page.wait(15)
                except subprocess.TimeoutExpired:
                    page.kill()
                    page.wait()
        host.shutdown()
        if not host.measured:
            sys.exit(f"reader_firefox: Library didn't open and scroll within {WITHIN} seconds. The reader loaded "
                     f"{sorted(host.loaded) or 'nothing'} and asked for {sorted(set(host.asked))}.\n"
                     + (Path(home) / "browser.log").read_text()[-2000:])
        return host.measured


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("reader", nargs="?", type=Path, default=ROOT / "apps/flutter/build/reader")
    parser.add_argument("--without-fix", action="store_true", help="take out the fix, to see this check fail")
    asked = parser.parse_args()
    reader = asked.reader.resolve()
    if not (reader / "main.dart.js").is_file():
        sys.exit(f"reader_firefox: no web reader in {reader}. Build it with tools/dev/flutter-reader.")
    firefox = os.environ.get("FIREFOX_BIN") or shutil.which("firefox")
    if not firefox:
        print("no Firefox here, so nothing was measured. Install it or set FIREFOX_BIN to it.")
        sys.exit(CANT_RUN)
    if asked.without_fix and FIX not in (reader / "flutter_bootstrap.js").read_text():
        sys.exit("reader_firefox: flutter_bootstrap.js no longer has the fix that --without-fix takes out.")
    found = measure(firefox, reader, asked.without_fix)
    if found["page"] != "#/library" or found["copies"] < found["frames"]:
        sys.exit(f"reader_firefox: Library didn't scroll under glass, so nothing was measured: {found}")
    if found["middle"] > LIMIT:
        sys.exit(f"reader_firefox: a frame of Library takes {found['middle']} ms in Firefox, over {LIMIT}: {found}. "
                 "Glass has become slow there again. See #362.")
    print(f"Library scrolls under glass in Firefox at {found['middle']} ms a frame: {found}")


if __name__ == "__main__":
    main()
