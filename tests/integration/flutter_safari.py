"""Exercise the production Flutter sign-in screen in fresh Mobile Safari simulators on macOS.

With --typing it fills the sign-in fields in Safari instead, the way a password manager does, with a screen reader's
tree on. A script in the page does it and tells this program what the app then sent. Every text is made up.
"""
import argparse
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import ssl
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread
import time
from urllib.parse import urlsplit
from uuid import uuid4

from flutter_apple import BUILD, HOST, sim
from runpy import run_path

WEB = BUILD / "reader"
OUT = BUILD / "safari-check"
APPLICATION = {"/reader/main.dart.js", "/reader/main.dart.wasm"}
CODE = APPLICATION | {"/reader/flutter_bootstrap.js"}


# Fills both fields before Flutter gets a turn. "together" presses Sign in a moment later, "pressed" in the same go,
# and "hurry" gives each field its own turn.
FILLING = """<script>(async () => {
  const tell = said => fetch('/told', {method: 'POST', body: JSON.stringify(said)});
  try {
  const rest = time => new Promise(done => setTimeout(done, time));
  var all = (root, wanted) => [...root.querySelectorAll('*')].flatMap(
    node => [...(node.matches(wanted) ? [node] : []), ...(node.shadowRoot ? all(node.shadowRoot, wanted) : [])]);
  const field = name => all(document, `[aria-label="${name}"]`)[0];
  const button = () => all(document, '[role=button]').find(node => node.textContent.trim() === 'Sign in');
  const fill = (name, text) => {
    const node = field(name);
    if (!node) throw new Error(`no ${name}`);
    node.focus();
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(node, text);
    node.dispatchEvent(new Event('input', {bubbles: true}));
  };
  // On a phone Flutter takes only a tap in the very middle as a screen reader's, and stops listening after 20 others.
  const screenReader = async () => {
    let wall;
    while (!(wall = all(document, 'flt-semantics-placeholder')[0]) || document.hidden) await rest(100);
    const {left, top, width, height} = wall.getBoundingClientRect();
    wall.dispatchEvent(new MouseEvent('click', {bubbles: true, clientX: left + width / 2, clientY: top + height / 2}));
  };
  const shown = async () => {
    for (let steady = 0; steady < 15;) {
      steady = !document.hidden && field('Username') && field('Password') && button() ? steady + 1 : 0;
      await rest(100);
    }
  };
  await screenReader();
  for (const way of ['together', 'pressed', 'hurry']) for (let n = 0; n < 10; n++) {
    const wanted = {username: `${way}${n}`, password: `a made-up password ${way}${n}`};
    await shown();
    await tell({way, wanted});
    fill('Username', wanted.username);
    if (way === 'hurry') await rest(0);
    fill('Password', wanted.password);
    if (way !== 'pressed') await rest(1200);
    button().click();
    await rest(1500);
  }
  await tell({done: navigator.userAgent});
  } catch (error) {
    const seen = all(document, 'input, [aria-label], [role]').map(node => node.outerHTML.slice(0, 160));
    await tell({failed: String(error), line: error.line, focused: document.hasFocus(), hidden: document.hidden, seen});
  }
})()</script></body>"""


class Fixture(SimpleHTTPRequestHandler):
    def __init__(self, *args):
        super().__init__(*args, directory=str(WEB))

    def log_message(self, *args):
        pass

    def end_headers(self):
        # Prevent the HTTP cache from satisfying the second launch.
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_GET(self):
        path = urlsplit(self.path).path
        self.server.requested.add(path)
        if self.server.filling is not None and path in ("/reader/", "/reader/sw.js", "/reader/typing.js"):
            if path == "/reader/sw.js":
                self.send_error(404)
            elif path == "/reader/":
                self.answer(200, "text/html", (WEB / "index.html").read_text().replace("</body>", FILLING).encode())
            else:
                self.answer(200, "text/javascript", (WEB / "typing.js").read_bytes() if self.server.filling else b"")
            return
        if path in CODE and self.server.block_scripts:
            self.send_error(503)
            return
        if path.startswith("/reader/"):
            self.path = path[len("/reader"):]
            super().do_GET()
            return
        values = {
            "/api/v2/setup/status": {"state": "owner_ready"},
            "/api/v2/capabilities": {"libraryConfigured": True},
            "/api/v2/auth/methods": {"wordPerch": True, "kavita": False},
            "/api/v2/auth/session": {"state": "signed_out"},
        }
        if path in ("/api/v2/me", "/api/v2/admin/overview"):
            self.send_response(401)
            data = b'{"code": "sign_in_required", "message": "Sign in"}'
        elif path in values:
            self.send_response(200)
            data = json.dumps(values[path]).encode()
        else:
            self.send_error(404)
            return
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        said = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        path = urlsplit(self.path).path
        if path == "/told":
            self.server.told.append(said)
            self.answer(200, "application/json", b"{}")
        elif path == "/api/v2/auth/wordperch":
            self.server.told.append({"sent": said})
            self.answer(401, "application/json", b'{"code": "sign_in_failed", "message": "no"}')
        else:
            self.send_error(404)

    def answer(self, status, kind, data):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def secure(server, tmp):
    def openssl(*args):
        subprocess.run(["openssl", *args], cwd=tmp, check=True, stderr=subprocess.DEVNULL)

    key = ("-newkey", "rsa:2048", "-nodes")
    openssl("req", "-x509", *key, "-days", "1", "-subj", "/CN=WordPerch Simulator Test",
            "-addext", "basicConstraints=critical,CA:TRUE", "-keyout", "root.key", "-out", "root.pem")
    openssl("req", "-new", *key, "-subj", f"/CN={HOST}", "-keyout", "host.key", "-out", "host.csr")
    (tmp / "host.ext").write_text(f"subjectAltName=IP:{HOST}\nbasicConstraints=CA:FALSE\n"
                                  "extendedKeyUsage=serverAuth\nkeyUsage=digitalSignature,keyEncipherment\n")
    openssl("x509", "-req", "-in", "host.csr", "-CA", "root.pem", "-CAkey", "root.key",
            "-CAcreateserial", "-days", "1", "-sha256", "-extfile", "host.ext", "-out", "host.pem")
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(tmp / "host.pem", tmp / "host.key")
    # A connection Safari opens and leaves waiting must not keep the others out.
    server.socket = context.wrap_socket(server.socket, server_side=True, do_handshake_on_connect=False)


def exercise(server, runtime, kind, name, root):
    identifier = sim("create", "WordPerch-Safari-" + uuid4().hex, "com.apple.CoreSimulator.SimDeviceType." + kind, runtime)
    try:
        sim("bootstatus", identifier, "-b")
        sim("keychain", identifier, "add-root-cert", root)
        origin = f"https://{HOST}:{server.server_port}/reader/"
        for stage, suffix in [("fresh", ""), ("cached", "index.html?launch=2")]:
            server.block_scripts = stage == "cached"
            server.requested.clear()
            sim("openurl", identifier, origin + suffix)
            for _ in range(90):
                if "/api/v2/auth/methods" in server.requested:
                    break
                time.sleep(.4)
            print(name, stage, "received", len(server.requested), "distinct requests", flush=True)
            assert "/api/v2/auth/methods" in server.requested
            if stage == "fresh":
                assert APPLICATION & server.requested
                assert {"/reader/flutter_bootstrap.js", "/reader/sw.js"} <= server.requested
            else:
                assert "/reader/index.html" in server.requested
            # A request alone does not prove Safari presented the first frame.
            # A new simulator can need a while for it.
            asked, screenshot = time.monotonic(), OUT / f"{name}-{stage}.png"
            while True:
                time.sleep(3)
                sim("io", identifier, "screenshot", screenshot)
                took = time.monotonic() - asked
                if subprocess.run(["swift", Path(__file__).with_name("flutter_signin.swift"), screenshot]).returncode == 0:
                    break
                assert took < 90, "Safari never drew the sign-in page"
            print(name, stage, f"rendered sign-in, seen {took:.0f} s after its last request", flush=True)
    finally:
        try:
            sim("shutdown", identifier)
        finally:
            sim("delete", identifier)


def lost(told):
    """How many tries of each way there were, and what the app sent wrong or not at all."""
    tries, wrong, wanted = {}, {}, None
    for said in told + [{"way": None}]:
        if "way" in said:
            if wanted:
                got = next((s["sent"] for s in since if "sent" in s), {})
                tries[way] = tries.get(way, 0) + 1
                wrong[way] = wrong.get(way, 0) + sum(got.get(name) != text for name, text in wanted.items())
            way, wanted, since = said["way"], said.get("wanted"), []
        elif wanted:
            since.append(said)
    return tries, wrong


def fills(server, runtime, root):
    identifier = sim("create", "WordPerch-Safari-" + uuid4().hex, "com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro", runtime)
    try:
        sim("bootstatus", identifier, "-b")
        sim("keychain", identifier, "add-root-cert", root)
        found = {}
        # A new simulator's Safari needs a while for its first page. Opening the reader twice would hide the first tab.
        sim("openurl", identifier, f"https://{HOST}:{server.server_port}/reader/version.json")
        for _ in range(180):
            if "/reader/version.json" in server.requested:
                break
            time.sleep(1)
        time.sleep(20)
        for kept in (True, False):
            server.filling, server.told = kept, []
            sim("openurl", identifier, f"https://{HOST}:{server.server_port}/reader/?typing={kept}")
            for _ in range(300):
                if any("done" in said or "failed" in said for said in server.told):
                    break
                time.sleep(1)
            sim("io", identifier, "screenshot", OUT / f"typing-{kept}.png")
            agent = next((said["done"] for said in server.told if "done" in said), None)
            assert agent, ("the page never finished", server.told[-3:], sorted(server.requested))
            tries, wrong = lost(server.told)
            print(agent, flush=True)
            for way in tries:
                print(f"{'with' if kept else 'without'} typing.js, {way}: {wrong[way]} of {2 * tries[way]} fields lost", flush=True)
            assert tries == dict.fromkeys(("together", "pressed", "hurry"), 10), tries
            found[kept] = sum(wrong.values())
        assert found[True] == 0, "Safari lost text"
        assert found[False], "Safari keeps the text without typing.js too, so this shows nothing"
    finally:
        try:
            sim("shutdown", identifier)
        finally:
            sim("delete", identifier)


def run(typing=False):
    run_path(str(BUILD.parent / "tool/offline_shell.py"))["verify"](WEB)
    OUT.mkdir(exist_ok=True)
    runtimes = json.loads(sim("list", "runtimes", "-j"))["runtimes"]
    available = [r for r in runtimes if r["isAvailable"] and ".iOS-" in r["identifier"]]
    runtime = max(available, key=lambda r: tuple(map(int, r["version"].split("."))))["identifier"]
    print(runtime, flush=True)
    with TemporaryDirectory() as folder, ThreadingHTTPServer((HOST, 0), Fixture) as server:
        server.requested, server.block_scripts, server.filling, server.told = set(), False, None, []
        secure(server, Path(folder))
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            if typing:
                fills(server, runtime, Path(folder) / "root.pem")
                return
            for kind, name in [("iPhone-17-Pro", "phone"), ("iPad-Pro-11-inch-M5-12GB", "tablet")]:
                exercise(server, runtime, kind, name, Path(folder) / "root.pem")
        finally:
            server.shutdown()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--typing", action="store_true", help="fill the sign-in fields instead, with and without typing.js")
    run(parser.parse_args().typing)
