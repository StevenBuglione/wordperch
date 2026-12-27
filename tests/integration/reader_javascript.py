"""Open the JavaScript build of the web reader and wait until it gets past its first request (#357).

    python3 tests/integration/reader_javascript.py [apps/flutter/build/reader]

Browsers without WebAssembly garbage collection or WebGL, such as Safari before 26.2, get main.dart.js instead of
main.dart.wasm. The other checks open the WebAssembly build, and the Flutter tests run on the Dart VM, whose whole
numbers are wider than JavaScript's. Chromium with WebGL off loads the same JavaScript. It needs no WordPerch server:
this page host answers the first request like a server nobody is signed in to, and the reader must then ask for more.
"""
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import threading
import time
from urllib.parse import urlsplit

sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/dev"))
import silent  # noqa: E402,F401  Nothing started here can make a sound.

ROOT = Path(__file__).resolve().parents[2]
WITHIN = 90


class Host(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self, reader):
        super().__init__(("127.0.0.1", 0), Page)
        self.reader, self.loaded, self.asked, self.moved = str(reader), set(), [], threading.Condition()

    def note(self, method, path):
        with self.moved:
            if path.startswith("/reader/main.dart"):
                self.loaded.add(path.rsplit("/", 1)[-1])
            # The reader's report of its own start is not a step of the start.
            elif path.startswith("/api/") and not path.endswith("/diagnostics/reports"):
                self.asked.append(f"{method} {path}")
            self.moved.notify_all()

    def past_first(self):
        return self.asked[:1] == ["GET /api/v2/me"] and len(set(self.asked)) > 1


class Page(SimpleHTTPRequestHandler):
    def __init__(self, request, client, server):
        super().__init__(request, client, server, directory=server.reader)

    def translate_path(self, path):
        return super().translate_path(path.removeprefix("/reader"))

    def do_GET(self):
        path = urlsplit(self.path).path
        self.server.note(self.command, path)
        if not path.startswith("/api/"):
            return super().do_GET()
        self.rfile.read(int(self.headers.get("Content-Length") or 0))
        body = b'{"error":"unauthorized"}' if path == "/api/v2/me" else b'{"error":"not_found"}'
        self.send_response(401 if path == "/api/v2/me" else 404)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    do_POST = do_PUT = do_GET

    def log_message(self, *_):
        pass


def browser():
    names = ("chromium", "chromium-browser", "google-chrome", "google-chrome-stable")
    return os.environ.get("CHROME_BIN") or next(filter(None, map(shutil.which, names)), None)


def main():
    reader = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "apps/flutter/build/reader").resolve()
    if not (reader / "main.dart.js").is_file():
        sys.exit(f"reader_javascript: no web reader in {reader}. Build it with tools/dev/flutter-reader.")
    chrome = browser()
    if not chrome:
        sys.exit("reader_javascript: needs Chromium or Chrome. Set CHROME_BIN to it.")
    with TemporaryDirectory(prefix="wordperch-javascript-", ignore_cleanup_errors=True) as home, Host(reader) as host:
        threading.Thread(target=host.serve_forever, daemon=True).start()
        started = time.monotonic()
        with open(Path(home) / "browser.log", "w") as log:
            page = subprocess.Popen(
                [chrome, "--headless=new", "--disable-3d-apis", "--disable-gpu", "--no-first-run", "--mute-audio",
                 "--disable-background-networking", "--disable-component-update", "--disable-dev-shm-usage",
                 f"--user-data-dir={home}/profile", f"http://127.0.0.1:{host.server_port}/reader/"],
                stdin=subprocess.DEVNULL, stdout=log, stderr=log, env={**os.environ, "HOME": home})
            try:
                with host.moved:
                    host.moved.wait_for(host.past_first, WITHIN)
            finally:
                page.terminate()
                try:
                    page.wait(15)
                except subprocess.TimeoutExpired:
                    page.kill()
                    page.wait()
        host.shutdown()
        if "main.dart.js" not in host.loaded or "main.dart.wasm" in host.loaded:
            sys.exit(f"reader_javascript: the browser loaded {sorted(host.loaded) or 'no reader'}, not main.dart.js\n"
                     + (Path(home) / "browser.log").read_text()[-2000:])
        if not host.past_first():
            sys.exit(f"reader_javascript: the JavaScript reader loaded, then stopped after {host.asked or 'no request'}. "
                     f"Waited {WITHIN} seconds.")
        print(f"The JavaScript reader started and asked for {len(set(host.asked))} things "
              f"in {time.monotonic() - started:.0f}s: {', '.join(dict.fromkeys(host.asked))}")


if __name__ == "__main__":
    main()
